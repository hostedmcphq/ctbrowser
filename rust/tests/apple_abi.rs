//! The C ABI the iOS and macOS apps call (ADR-25, docs/decisions/2026-12-04-minggu22-ios-spike.md
//! §4.1), exercised from the Mac host. One test: the core is opened once per process.
#![cfg(target_os = "macos")]

mod common;

use std::ffi::{c_char, CStr, CString};
use std::ptr::{null, null_mut};

use common::TempDir;
use ct_core::platform::apple::*;
use serde_json::Value;

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

/// Reads an out string and gives it back to Rust.
fn take(p: *mut c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string();
    unsafe { ct_string_free(p) };
    Some(s)
}

fn json(p: *mut c_char) -> Value {
    serde_json::from_str(&take(p).expect("an answer")).expect("JSON")
}

#[test]
fn abi_round_trip() {
    unsafe {
        // Before init: absent values and NotInitialized, never a crash.
        let v = json(ct_call(
            c("settings.getSettings").as_ptr(),
            c("{}").as_ptr(),
        ));
        assert_eq!(v["err"]["kind"], "NotInitialized", "{v}");
        let url = c("https://example.org/");
        assert!(!ct_check_popup(url.as_ptr(), url.as_ptr(), 1));
        assert!(take(ct_host_script(url.as_ptr())).is_none());
        assert!(take(ct_check_navigation(url.as_ptr())).is_none());

        let dir = TempDir::new("apple_abi");
        let config = serde_json::to_string(&common::config(&dir, "en", 4096)).unwrap();
        let v = json(ct_init(c(&config).as_ptr()));
        assert!(v.get("ok").is_some(), "{v}");

        let v = json(ct_call(
            c("settings.getSettings").as_ptr(),
            c("{}").as_ptr(),
        ));
        assert_eq!(v["ok"]["search_engine"], "duckduckgo", "{v}");

        let v = json(ct_call(null(), null()));
        assert_eq!(v["err"]["kind"], "InvalidInput", "{v}");

        let body = b"[Adblock Plus 2.0]\n||ads.example^\n";
        let v = json(ct_apply_list(
            c("easylist").as_ptr(),
            200,
            body.as_ptr(),
            body.len(),
            null(),
            null(),
        ));
        assert!(v["ok"].get("Updated").is_some(), "{v}");
        let v = json(ct_call(
            c("filters.rebuildEngine").as_ptr(),
            c("{}").as_ptr(),
        ));
        assert!(v.get("ok").is_some(), "{v}");

        assert_eq!(
            take(ct_check_navigation(c("https://ads.example/").as_ptr())).as_deref(),
            Some("")
        );
        assert!(take(ct_check_navigation(url.as_ptr())).is_none());

        // A NULL body and freeing NULL are fine.
        let v = json(ct_apply_include(
            c("easylist").as_ptr(),
            url.as_ptr(),
            null(),
            0,
        ));
        assert!(v.get("ok").is_some() || v.get("err").is_some(), "{v}");
        ct_reset_tab(1);
        ct_string_free(null_mut());
    }
}
