//! C ABI for the iOS and macOS apps (ADR-25, docs/decisions/2026-12-04-minggu22-ios-spike.md §4.1).
//! The same functions as the Android JNI hot path (`platform/android/hot.rs`) plus the JSON
//! dispatcher. Header: `apps/ios/CtCore/include/ct_core.h`.
//!
//! Strings in are NUL-terminated UTF-8 or NULL (absent). Strings out belong to Rust and go back
//! through `ct_string_free`; NULL out is Kotlin's `null`. No function unwinds into the caller: a
//! panic gives the absent value, or `{"err": {"kind": "Panic"}}` where the answer is JSON.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;

use serde_json::json;

use crate::api::dto::CtError;
use crate::api::{adblock, filters};
use crate::domain::model::{CoreConfig, Verdict};
use crate::platform::dispatch::{self, kind};

/// # Safety
/// `p` is NULL or a NUL-terminated string that stays valid during the call.
unsafe fn read(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(p) }
        .to_str()
        .ok()
        .map(str::to_string)
}

/// # Safety
/// `body` is NULL or valid for `len` bytes during the call.
unsafe fn bytes(body: *const u8, len: usize) -> Vec<u8> {
    if body.is_null() || len == 0 {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(body, len) }.to_vec()
}

/// An out string; NULL when it holds a NUL byte (never the case for JSON or URLs).
fn give(s: String) -> *mut c_char {
    CString::new(s).map_or(null_mut(), CString::into_raw)
}

fn answer<T: serde::Serialize>(r: Result<T, CtError>) -> String {
    match r {
        Ok(v) => json!({ "ok": v }).to_string(),
        Err(e) => json!({ "err": { "kind": kind(&e), "message": e.to_string() } }).to_string(),
    }
}

fn panicked(what: &str) -> String {
    json!({ "err": { "kind": "Panic", "message": format!("panic in {what}") } }).to_string()
}

/// Opens the core once per process: `CoreConfig` JSON in, `{"ok": InitResult}` or `{"err"}` out.
///
/// # Safety
/// `config_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_init(config_json: *const c_char) -> *mut c_char {
    let json = unsafe { read(config_json) }.unwrap_or_default();
    let out = catch_unwind(|| {
        answer(
            serde_json::from_str::<CoreConfig>(&json)
                .map_err(|e| CtError::InvalidInput(format!("config: {e}")))
                .and_then(crate::api::init::init_core),
        )
    });
    give(out.unwrap_or_else(|_| panicked("ct_init")))
}

/// The JSON door to every `api` function (`platform::dispatch::call`).
///
/// # Safety
/// `method` and `args_json` are NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_call(method: *const c_char, args_json: *const c_char) -> *mut c_char {
    let method = unsafe { read(method) }.unwrap_or_default();
    let args = unsafe { read(args_json) }.unwrap_or_default();
    give(dispatch::call(&method, &args))
}

/// A main-frame navigation through the filters: NULL to go ahead, "" when a rule blocks the page,
/// or the address without its tracking parameters.
///
/// # Safety
/// `url` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_check_navigation(url: *const c_char) -> *mut c_char {
    let Some(url) = (unsafe { read(url) }) else {
        return null_mut();
    };
    match catch_unwind(|| adblock::check_navigation(url)) {
        Ok(Verdict::Block) => give(String::new()),
        Ok(Verdict::Rewrite { url }) => give(url),
        _ => null_mut(),
    }
}

/// True for a pop-up ad opened by `opener` in tab `tab_id`, to close.
///
/// # Safety
/// `url` and `opener` are NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_check_popup(
    url: *const c_char,
    opener: *const c_char,
    tab_id: i32,
) -> bool {
    let (Some(url), Some(opener)) = (unsafe { read(url) }, unsafe { read(opener) }) else {
        return false;
    };
    catch_unwind(|| adblock::check_popup(url, opener, tab_id as u32)).unwrap_or(false)
}

/// Document-start script for the host of `url`; NULL when there is nothing to inject.
///
/// # Safety
/// `url` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_host_script(url: *const c_char) -> *mut c_char {
    let Some(url) = (unsafe { read(url) }) else {
        return null_mut();
    };
    match catch_unwind(|| adblock::host_script(url)) {
        Ok(s) if !s.is_empty() => give(s),
        _ => null_mut(),
    }
}

/// `CosmeticPayload` JSON for `url`; NULL when it holds nothing.
///
/// # Safety
/// `url` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_cosmetic_json(url: *const c_char) -> *mut c_char {
    let Some(url) = (unsafe { read(url) }) else {
        return null_mut();
    };
    match catch_unwind(|| adblock::cosmetic_for_url(url)) {
        Ok(p) if !(p.css.is_empty() && p.script.is_empty() && !p.generichide) => {
            give(serde_json::to_string(&p).unwrap_or_default())
        }
        _ => null_mut(),
    }
}

/// A new main-frame navigation of the tab: its counters start again.
#[unsafe(no_mangle)]
pub extern "C" fn ct_reset_tab(tab_id: i32) {
    let _ = catch_unwind(|| adblock::reset_tab_stats(tab_id as u32));
}

/// A downloaded filter list: `{"ok": ApplyOutcome}` or `{"err"}`.
///
/// # Safety
/// Strings are NULL or NUL-terminated; `body` is NULL or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_apply_list(
    id: *const c_char,
    status: i32,
    body: *const u8,
    len: usize,
    etag: *const c_char,
    last_modified: *const c_char,
) -> *mut c_char {
    let id = unsafe { read(id) }.unwrap_or_default();
    let body = unsafe { bytes(body, len) };
    let (etag, last_modified) = (unsafe { read(etag) }, unsafe { read(last_modified) });
    let out = catch_unwind(AssertUnwindSafe(|| {
        answer(filters::apply_list(
            id,
            status as u16,
            body,
            etag,
            last_modified,
        ))
    }));
    give(out.unwrap_or_else(|_| panicked("ct_apply_list")))
}

/// One `!#include` sub-file of a list: `{"ok": ApplyOutcome}` or `{"err"}`.
///
/// # Safety
/// Strings are NULL or NUL-terminated; `body` is NULL or valid for `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_apply_include(
    id: *const c_char,
    url: *const c_char,
    body: *const u8,
    len: usize,
) -> *mut c_char {
    let id = unsafe { read(id) }.unwrap_or_default();
    let url = unsafe { read(url) }.unwrap_or_default();
    let body = unsafe { bytes(body, len) };
    let out = catch_unwind(AssertUnwindSafe(|| {
        answer(filters::apply_include(id, url, body))
    }));
    give(out.unwrap_or_else(|_| panicked("ct_apply_include")))
}

/// Gives back a string this library returned. NULL is ignored.
///
/// # Safety
/// `s` is NULL or a pointer returned by a `ct_*` function and not freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ct_string_free(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}
