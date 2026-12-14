//! Typed JNI for `com.ctbrowser.core.CtCore` (docs/03 §10.2): calls made per
//! request, per navigation or while drawing, plus init and the byte-heavy filter calls. Each
//! function runs inside `with_env`, which catches panics; a failure answers as "allow" or null.

use jni::errors::LogErrorAndDefault;
use jni::objects::{JByteArray, JClass, JString};
use jni::refs::Reference;
use jni::sys::{jboolean, jint, jlong};
use jni::{Env, EnvUnowned};
use serde_json::json;

use crate::api::dto::CtError;
use crate::domain::model::{CoreConfig, RequestInfo, Verdict};
use crate::platform::dispatch::kind;

fn read(env: &Env, s: &JString) -> Option<String> {
    if s.is_null() {
        return None;
    }
    s.try_to_string(env).ok()
}

fn bytes(env: &Env, b: &JByteArray) -> Vec<u8> {
    if b.is_null() {
        return Vec::new();
    }
    env.convert_byte_array(b).unwrap_or_default()
}

/// `{"ok": value}` or `{"err": {...}}`, the dispatcher's shape (docs/03 §1).
fn answer<T: serde::Serialize>(r: Result<T, CtError>) -> String {
    match r {
        Ok(v) => json!({ "ok": v }).to_string(),
        Err(e) => json!({ "err": { "kind": kind(&e), "message": e.to_string() } }).to_string(),
    }
}

/// Opens the core once per process: `CoreConfig` as JSON in, `InitResult` as JSON out.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_initCore<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    config: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            super::logcat::init();
            let json = read(env, &config).unwrap_or_default();
            let result = serde_json::from_str::<CoreConfig>(&json)
                .map_err(|e| CtError::InvalidInput(format!("config: {e}")))
                .and_then(crate::api::init::init_core);
            env.new_string(answer(result))
        })
        .resolve::<LogErrorAndDefault>()
}

/// Every other `api` function (ADR-25). Never called on the UI thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_call<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    method: JString<'caller>,
    args: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let method = read(env, &method).unwrap_or_default();
            let args = read(env, &args).unwrap_or_default();
            env.new_string(crate::platform::dispatch::call(&method, &args))
        })
        .resolve::<LogErrorAndDefault>()
}

/// Null to allow, "" to block with an empty body, or a `data:` URL to serve instead.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_check<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
    source_url: JString<'caller>,
    is_main_frame: jboolean,
    accept: JString<'caller>,
    tab_id: jint,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let (Some(url), Some(source_url)) = (read(env, &url), read(env, &source_url)) else {
                return Ok(JString::default());
            };
            let Ok(ctx) = crate::app::ctx() else {
                return Ok(JString::default());
            };
            let verdict = ctx.adblock.check(&RequestInfo {
                url,
                source_url,
                is_main_frame,
                accept: read(env, &accept),
                tab_id: tab_id as u32,
            });
            match verdict {
                Verdict::Allow | Verdict::Rewrite { .. } => Ok(JString::default()),
                Verdict::Block => env.new_string(""),
                Verdict::Redirect { data_url } => env.new_string(data_url),
            }
        })
        .resolve::<LogErrorAndDefault>()
}

/// A main-frame navigation through the filters (docs/09 §3.7): null to go ahead, "" when a rule
/// blocks the page itself, or the address without its tracking parameters (`removeparam`).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_checkNavigation<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let Some(url) = read(env, &url) else {
                return Ok(JString::default());
            };
            let Ok(ctx) = crate::app::ctx() else {
                return Ok(JString::default());
            };
            match ctx.adblock.check_navigation(&url) {
                Verdict::Allow | Verdict::Redirect { .. } => Ok(JString::default()),
                Verdict::Block => env.new_string(""),
                Verdict::Rewrite { url } => env.new_string(url),
            }
        })
        .resolve::<LogErrorAndDefault>()
}

/// True when a page opened `url` in a new tab and it is a pop-up ad to close (docs/09 §3.7).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_checkPopup<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
    opener: JString<'caller>,
    tab_id: jint,
) -> jboolean {
    unowned
        .with_env(|env| -> jni::errors::Result<jboolean> {
            let (Some(url), Some(opener)) = (read(env, &url), read(env, &opener)) else {
                return Ok(false);
            };
            let Ok(ctx) = crate::app::ctx() else {
                return Ok(false);
            };
            Ok(ctx.adblock.check_popup(&url, &opener, tab_id as u32))
        })
        .resolve::<LogErrorAndDefault>()
}

/// Document-start script for the host of `url`, or null when there is nothing to inject.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_hostScript<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let Some(url) = read(env, &url) else {
                return Ok(JString::default());
            };
            let Ok(ctx) = crate::app::ctx() else {
                return Ok(JString::default());
            };
            match ctx.adblock.host_script(&url) {
                s if s.is_empty() => Ok(JString::default()),
                s => env.new_string(s),
            }
        })
        .resolve::<LogErrorAndDefault>()
}

/// The host's cosmetic payload as JSON for the redirect fallback script, or null.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_cosmeticJson<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let Some(url) = read(env, &url) else {
                return Ok(JString::default());
            };
            let Ok(ctx) = crate::app::ctx() else {
                return Ok(JString::default());
            };
            let p = ctx.adblock.cosmetic(&url);
            if p.css.is_empty() && p.script.is_empty() && !p.generichide {
                return Ok(JString::default());
            }
            env.new_string(serde_json::to_string(&p).unwrap_or_default())
        })
        .resolve::<LogErrorAndDefault>()
}

/// Blocked requests in the tab since its last main-frame navigation: `blocked << 32 | trackers`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_tabStats<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    tab_id: jint,
) -> jlong {
    unowned
        .with_env(|_env| -> jni::errors::Result<jlong> {
            let s = crate::api::adblock::tab_stats(tab_id as u32);
            Ok(((s.blocked as i64) << 32) | s.trackers as i64)
        })
        .resolve::<LogErrorAndDefault>()
}

/// A new main-frame navigation of the tab: its counters start again.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_resetTab<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    tab_id: jint,
) {
    unowned
        .with_env(|_env| -> jni::errors::Result<()> {
            crate::api::adblock::reset_tab_stats(tab_id as u32);
            Ok(())
        })
        .resolve::<LogErrorAndDefault>()
}

/// `DisplayUrl` as JSON (`{sub, domain, rest, secure}`), for domain-first URLs while drawing.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_displayUrl<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let url = read(env, &url).unwrap_or_default();
            let d = crate::api::omnibox::display_url(url);
            env.new_string(serde_json::to_string(&d).unwrap_or_default())
        })
        .resolve::<LogErrorAndDefault>()
}

/// Ad blocking on for the site of `url` (shield and site sheets, before they open).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_isSiteEnabled<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
) -> jboolean {
    unowned
        .with_env(|env| -> jni::errors::Result<jboolean> {
            let url = read(env, &url).unwrap_or_default();
            Ok(crate::api::adblock::is_site_enabled(url))
        })
        .resolve::<LogErrorAndDefault>()
}

/// The site setting that applies to `url` for permission number `permission` (order of
/// `SitePermission::ALL`): 0 ask/default, 1 allow, 2 block. Before main-frame loads and when a
/// page asks for the camera, microphone or location (docs/03 §6.9).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_sitePermission<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
    permission: jint,
) -> jint {
    unowned
        .with_env(|env| -> jni::errors::Result<jint> {
            let url = read(env, &url).unwrap_or_default();
            let Some(p) = crate::domain::model::SitePermission::from_index(permission as u32)
            else {
                return Ok(0);
            };
            Ok(crate::api::sites::site_permission(url, p).code() as jint)
        })
        .resolve::<LogErrorAndDefault>()
}

/// `InputKind` as JSON for the omnibox (Enter, the suggestion that says what Enter does).
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_classifyInput<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    text: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let text = read(env, &text).unwrap_or_default();
            let kind = crate::api::omnibox::classify_input(text);
            env.new_string(serde_json::to_string(&kind).unwrap_or_default())
        })
        .resolve::<LogErrorAndDefault>()
}

/// The menu star.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_isBookmarked<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    url: JString<'caller>,
) -> jboolean {
    unowned
        .with_env(|env| -> jni::errors::Result<jboolean> {
            let url = read(env, &url).unwrap_or_default();
            Ok(crate::api::bookmarks::is_bookmarked(url))
        })
        .resolve::<LogErrorAndDefault>()
}

/// A downloaded filter list (megabytes), passed as bytes instead of JSON.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_applyList<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: JString<'caller>,
    status: jint,
    body: JByteArray<'caller>,
    etag: JString<'caller>,
    last_modified: JString<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let result = crate::api::filters::apply_list(
                read(env, &id).unwrap_or_default(),
                status as u16,
                bytes(env, &body),
                read(env, &etag),
                read(env, &last_modified),
            );
            env.new_string(answer(result))
        })
        .resolve::<LogErrorAndDefault>()
}

/// One `!#include` sub-file of a list.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_ctbrowser_core_CtCore_applyInclude<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _class: JClass<'caller>,
    id: JString<'caller>,
    url: JString<'caller>,
    body: JByteArray<'caller>,
) -> JString<'caller> {
    unowned
        .with_env(|env| -> jni::errors::Result<JString<'caller>> {
            let result = crate::api::filters::apply_include(
                read(env, &id).unwrap_or_default(),
                read(env, &url).unwrap_or_default(),
                bytes(env, &body),
            );
            env.new_string(answer(result))
        })
        .resolve::<LogErrorAndDefault>()
}
