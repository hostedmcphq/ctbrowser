//! Windows: every request of a tab goes through the core's engine (`check_request`, the path
//! Android's shouldInterceptRequest takes, ADR-16 budget); a blocked one gets an empty 403 before
//! it reaches the network. WebView2 has no content blocker JSON.
//!
//! The page logic is pagekit's (docs/superpowers/plans/2026-12-08-desktop-blocking.md, Task 7):
//! `NavigationStarting` is the main frame's, so it gets `pagekit::decide`; frames get
//! `pagekit::subframe_allowed`; the page's scripts are set once per tab, so a host's CSS and
//! scriptlets come through fallback.js's `cosmetic` message, a little after the page starts.
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::page_shot::{Picture, Shot};

use ct_core::domain::model::{RequestInfo, SitePermission, Verdict};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_NAVIGATION_KIND, COREWEBVIEW2_NAVIGATION_KIND_BACK_OR_FORWARD,
    COREWEBVIEW2_NAVIGATION_KIND_RELOAD, COREWEBVIEW2_PERMISSION_KIND,
    COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
    COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER,
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW, COREWEBVIEW2_WEB_ERROR_STATUS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET, COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED,
    COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE, COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
    COREWEBVIEW2_WEB_ERROR_STATUS_VALID_AUTHENTICATION_CREDENTIALS_REQUIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_VALID_PROXY_AUTHENTICATION_REQUIRED,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT, ICoreWebView2, ICoreWebView2_2,
    ICoreWebView2_8, ICoreWebView2_10, ICoreWebView2_14, ICoreWebView2_16, ICoreWebView2_18,
    ICoreWebView2_22, ICoreWebView2Controller, ICoreWebView2Environment,
    ICoreWebView2NavigationCompletedEventArgs2, ICoreWebView2NavigationStartingEventArgs,
    ICoreWebView2NavigationStartingEventArgs3, ICoreWebView2PermissionRequestedEventArgs3,
    ICoreWebView2Settings, ICoreWebView2Settings2, ICoreWebView2Settings5, ICoreWebView2Settings8,
    ICoreWebView2WebResourceRequestedEventArgs,
};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, BasicAuthenticationRequestedEventHandler,
    CallDevToolsProtocolMethodCompletedHandler, ContentLoadingEventHandler,
    CreateCoreWebView2ControllerCompletedHandler, DOMContentLoadedEventHandler,
    DevToolsProtocolEventReceivedEventHandler, LaunchingExternalUriSchemeEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, ProcessFailedEventHandler,
    ServerCertificateErrorDetectedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows_core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR};

use super::Engine;
use super::frame_scripts::Held;
use crate::pagekit::{self, Decision, NavKind, Post};
use crate::problem::{self, Ended, Kind};

// `problem::from_webview2` maps these numbers.
const _: () = {
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT.0 == 1);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID.0 == 5);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE.0 == 6);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT.0 == 7);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED.0 == 9);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET.0 == 10);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED.0 == 11);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT.0 == 12);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED.0 == 13);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED.0 == 14);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED.0 == 15);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_VALID_AUTHENTICATION_CREDENTIALS_REQUIRED.0 == 17);
    assert!(COREWEBVIEW2_WEB_ERROR_STATUS_VALID_PROXY_AUTHENTICATION_REQUIRED.0 == 18);
};

#[derive(Default)]
pub struct WinEngine;

/// The held images that a tab's page may load all the same (`show_image`), as `image_key`s, until
/// its next page.
static SHOWN: Mutex<BTreeMap<u32, Vec<String>>> = Mutex::new(BTreeMap::new());

/// Tabs whose next navigation is the simplified view's document (`load_html`), which
/// `pagekit::decide` would not know, with the address of the page it shows.
static READER_NEXT: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());

/// The privacy headers of the load each tab's app started (WinEngine::load): the address of its
/// document and the headers, for its request (WebResourceRequested).
type Headers = Vec<(String, String)>;
static LOAD_HEADERS: Mutex<BTreeMap<u32, (String, Headers)>> = Mutex::new(BTreeMap::new());

/// What asks for a script in every frame of a tab (WebView2 runs a document-created script in all
/// of them). Each has a place of its own, so the network, which only the data saver follows, never
/// takes the privacy scripts off a page that is loading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Asker {
    Privacy,
    Saver,
}

static HELD: Mutex<BTreeMap<(u32, Asker), Held>> = Mutex::new(BTreeMap::new());

/// Puts the scripts the settings ask for now, on the network as it is, on tab `id`'s `core`.
unsafe fn set_frame_scripts(core: &ICoreWebView2, id: u32) {
    // Unreadable settings change nothing: the switches may be on.
    let Ok(settings) = ct_core::api::settings::get_settings() else {
        return;
    };
    let privacy = crate::privacy::switches(&settings).join("\n;\n");
    let saver = crate::privacy::saver(&settings, crate::network_cost::expensive());
    unsafe {
        hold(core, (id, Asker::Privacy), &privacy);
        hold(core, (id, Asker::Saver), &saver.unwrap_or_default());
    }
}

unsafe fn hold(core: &ICoreWebView2, place: (u32, Asker), source: &str) {
    let change = HELD.lock().unwrap().entry(place).or_default().want(source);
    unsafe { remove(core, change.remove) };
    let Some(turn) = change.add else { return };
    let later = core.clone();
    let done = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
        move |_, script: String| {
            let gone = match HELD.lock().unwrap().get_mut(&place) {
                Some(held) => held.added(turn, script),
                None => vec![script], // The tab closed.
            };
            unsafe { remove(&later, gone) };
            Ok(())
        },
    ));
    if let Err(e) =
        unsafe { core.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(source), &done) }
    {
        eprintln!("frame scripts: {e}");
    }
}

/// Puts the engine's page scripts on a new view and takes wry's and Tauri's off it: a page needs
/// none of them, and without them a site cannot see __TAURI_INTERNALS__ and tell the browser is
/// Tauri. WebView2 has no list of a view's scripts but numbers them in order from 1: its own come
/// first (`own` of them, the page's chrome.webview among them), then wry's and Tauri's, then ours.
/// Ours is waited for (wry waits for its own the same way), so all is done before the view's first
/// page starts.
unsafe fn put_ours(core: &ICoreWebView2, scripts: &HSTRING, own: u32) {
    let ours = match unsafe { add_waited(core, scripts) } {
        Ok(ours) => ours,
        Err(e) => {
            eprintln!("scripts: {e}");
            return;
        }
    };
    match ours.parse::<u32>() {
        Ok(n) => unsafe { remove(core, (own + 1..n).map(|i| i.to_string()).collect()) },
        Err(_) => eprintln!("scripts: {ours:?} is not a number"),
    }
}

/// Adds `script` to `core` and waits for its number.
unsafe fn add_waited(core: &ICoreWebView2, script: &HSTRING) -> Result<String, String> {
    let got = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let id = got.clone();
    let view = core.clone();
    let script = script.clone();
    AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
        Box::new(move |done| unsafe {
            view.AddScriptToExecuteOnDocumentCreated(&script, &done)
                .map_err(Into::into)
        }),
        Box::new(move |result, number| {
            *id.borrow_mut() = number;
            result
        }),
    )
    .map_err(|e| format!("{e:?}"))?;
    Ok(got.borrow().clone())
}

/// How many scripts WebView2 puts on a view itself before an app adds one (put_ours keeps them).
/// The runtime updates itself, so they are counted once a run, on a view of nothing else.
unsafe fn webview2_scripts(environment: &ICoreWebView2Environment, parent: HWND) -> u32 {
    static OWN: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *OWN.get_or_init(
        || match unsafe { count_webview2_scripts(environment, parent) } {
            Ok(n) => n,
            Err(e) => {
                eprintln!("scripts: {e}");
                1 // The runtime's count in December 2026.
            }
        },
    )
}

unsafe fn count_webview2_scripts(
    environment: &ICoreWebView2Environment,
    parent: HWND,
) -> Result<u32, String> {
    let made = std::rc::Rc::new(std::cell::RefCell::new(None::<ICoreWebView2Controller>));
    let slot = made.clone();
    let env = environment.clone();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |done| unsafe {
            env.CreateCoreWebView2Controller(parent, &done)
                .map_err(Into::into)
        }),
        Box::new(move |result, controller| {
            *slot.borrow_mut() = controller;
            result
        }),
    )
    .map_err(|e| format!("{e:?}"))?;
    let controller = made.borrow_mut().take().ok_or("no view")?;
    let first = unsafe {
        let _ = controller.SetIsVisible(false);
        controller
            .CoreWebView2()
            .map_err(|e| e.to_string())
            .and_then(|view| add_waited(&view, &HSTRING::from(";")))
    };
    let _ = unsafe { controller.Close() };
    let first = first?;
    first
        .parse::<u32>()
        .map(|n| n.saturating_sub(1))
        .map_err(|_| format!("{first:?} is not a number"))
}

unsafe fn remove(core: &ICoreWebView2, scripts: Vec<String>) {
    for script in scripts {
        if let Err(e) =
            unsafe { core.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(script)) }
        {
            eprintln!("frame scripts: {e}");
        }
    }
}

/// `then` once DevTools says script context `context` is the page's main frame: a frame, of any
/// site, can call the binding too.
unsafe fn main_frame_only(core: &ICoreWebView2, context: i64, then: impl Fn() + Send + 'static) {
    let params = serde_json::json!({
        "expression": "window===window.top",
        "contextId": context,
        "returnByValue": true,
        "userGesture": false,
    });
    let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
        if super::devtools_value(hr.is_ok(), &json) == "true" {
            then();
        }
        Ok(())
    }));
    if let Err(e) = unsafe {
        core.CallDevToolsProtocolMethod(
            &HSTRING::from("Runtime.evaluate"),
            &HSTRING::from(params.to_string()),
            &done,
        )
    } {
        eprintln!("messages: {e}");
    }
}

/// Lets the document now in `core` post to the app (pagekit::BINDING), then sends what it posted
/// before (pagekit::FLUSH). DevTools adds a binding to documents made later only while its
/// Runtime domain is on, which a page can tell: each new document gets it here instead.
unsafe fn bind(core: &ICoreWebView2) {
    let calls = [
        (
            "Runtime.addBinding",
            serde_json::json!({ "name": pagekit::BINDING }),
        ),
        (
            "Runtime.evaluate",
            serde_json::json!({ "expression": pagekit::FLUSH, "userGesture": false }),
        ),
    ];
    for (method, params) in calls {
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
            if let Err(e) = hr {
                eprintln!("{method}: {e} {json}");
            }
            Ok(())
        }));
        if let Err(e) = unsafe {
            core.CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params.to_string()),
                &done,
            )
        } {
            eprintln!("{method}: {e}");
        }
    }
}

/// A DevTools `method` on `webview`; `done` gets whether it worked and its answer as JSON.
pub fn devtools(
    webview: &tauri::Webview,
    method: &'static str,
    params: serde_json::Value,
    done: impl Fn(bool, String) + Send + 'static,
) -> Result<(), String> {
    let params = params.to_string();
    webview
        .with_webview(move |platform| unsafe {
            let Ok(core) = platform.controller().CoreWebView2() else {
                return;
            };
            let handler =
                CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
                    done(hr.is_ok(), json);
                    Ok(())
                }));
            if let Err(e) = core.CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params),
                &handler,
            ) {
                eprintln!("{method}: {e}");
            }
        })
        .map_err(|e| e.to_string())
}

/// Back (or forward) in `webview`'s history from the browser: Chromium drops a page's own
/// `history.back()` without a gesture while a navigation the browser started is under way.
pub fn step(webview: &tauri::Webview, back: bool) -> Result<(), String> {
    webview
        .with_webview(move |platform| unsafe {
            let Ok(core) = platform.controller().CoreWebView2() else {
                return;
            };
            let _ = if back {
                core.GoBack()
            } else {
                core.GoForward()
            };
        })
        .map_err(|e| e.to_string())
}

/// The browser's print panel for `webview`'s page. wry's print is the page's `window.print()` by
/// ExecuteScript, which hands the page its person's gesture.
pub fn print(webview: &tauri::Webview) -> Result<(), String> {
    webview
        .with_webview(move |platform| unsafe {
            let Ok(core) = platform.controller().CoreWebView2() else {
                return;
            };
            match core.cast::<ICoreWebView2_16>() {
                Ok(core) => {
                    if let Err(e) = core.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER) {
                        eprintln!("print: {e}");
                    }
                }
                Err(e) => eprintln!("print: {e}"),
            }
        })
        .map_err(|e| e.to_string())
}

/// `js` in the page's main world with DevTools' Runtime.evaluate, which has no user gesture
/// (engine::run); `done` gets the value as JSON.
pub fn evaluate(
    webview: &tauri::Webview,
    js: String,
    done: Option<Box<dyn Fn(String) + Send>>,
) -> Result<(), String> {
    let params = serde_json::json!({
        "expression": js,
        "returnByValue": true,
        "userGesture": false,
    });
    devtools(webview, "Runtime.evaluate", params, move |ok, json| {
        if let Some(done) = &done {
            done(super::devtools_value(ok, &json));
        }
    })
}

/// One tab's state, shared by its event handlers (and gone with them).
struct Tab {
    id: u32,
    /// Whether requests are checked: off where ad blocking is off for the site, or the page was
    /// opened anyway.
    rules: AtomicBool,
    /// The main frame's document being loaded: its request is the navigation, not a frame's.
    main: Mutex<String>,
    /// A shield update is on its way: at most one per 500 ms, the last one after the last block.
    count_due: AtomicBool,
    /// The page may open windows without a click (Site settings).
    popups: AtomicBool,
    /// Images from the network are held back (Site settings, or Only on Wi-Fi on a network that
    /// costs money).
    images_held: AtomicBool,
    /// The browser's own user agent, for the sites without one of their own.
    own_agent: String,
    /// WebView2 put its own error page up for the navigation under way (ContentLoading).
    error_page: AtomicBool,
    /// The address that loads once the navigation it replaces (its id) has ended: WebView2 ends a
    /// cancelled navigation after its event, and a load started before that goes with it.
    again: Mutex<Option<(u64, String)>>,
}

/// Whether the navigation that `ended` is the one `again` waits for: its address, once.
fn restart_due(again: &mut Option<(u64, String)>, ended: u64) -> Option<String> {
    again.take_if(|(id, _)| *id == ended).map(|(_, url)| url)
}

/// Puts the page's JavaScript and user agent on the tab's settings; true when the user agent
/// changed. JavaScript holds for the navigation that is starting (its document is not read yet);
/// the user agent it asks with was set before.
unsafe fn apply_policy(
    settings: &ICoreWebView2Settings,
    own_agent: &str,
    policy: &crate::site_policy::Policy,
) -> windows_core::Result<bool> {
    unsafe {
        let mut changed = false;
        let mut script = BOOL::default();
        settings.IsScriptEnabled(&mut script)?;
        if script.as_bool() != policy.javascript {
            settings.SetIsScriptEnabled(policy.javascript)?;
        }
        if let Ok(named) = settings.cast::<ICoreWebView2Settings2>() {
            let mut now = PWSTR::null();
            named.UserAgent(&mut now)?;
            let wanted = policy.user_agent.as_deref().unwrap_or(own_agent);
            if !wanted.is_empty() && take_pwstr(now) != wanted {
                named.SetUserAgent(&HSTRING::from(wanted))?;
                changed = true;
            }
        }
        Ok(changed)
    }
}

impl Tab {
    fn counted(self: &Arc<Self>) {
        if self.count_due.swap(true, Ordering::AcqRel) {
            return;
        }
        let tab = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            tab.count_due.store(false, Ordering::Release);
            crate::tabs::counted(tab.id);
        });
    }
}

/// Puts the privacy headers of the load tab `tab`'s app started on that document's request.
unsafe fn add_load_headers(
    tab: u32,
    args: &ICoreWebView2WebResourceRequestedEventArgs,
) -> windows_core::Result<()> {
    let mut pending = LOAD_HEADERS.lock().unwrap();
    let Some((want, _)) = pending.get(&tab) else {
        return Ok(());
    };
    let request = unsafe { args.Request()? };
    let mut uri = PWSTR::null();
    unsafe { request.Uri(&mut uri)? };
    if no_fragment(&take_pwstr(uri)) != want.as_str() {
        return Ok(());
    }
    let Some((_, headers)) = pending.remove(&tab) else {
        return Ok(());
    };
    let to = unsafe { request.Headers()? };
    for (name, value) in headers {
        unsafe { to.SetHeader(&HSTRING::from(name), &HSTRING::from(value))? };
    }
    Ok(())
}

/// An address as a request carries it: without its fragment.
fn no_fragment(url: &str) -> &str {
    url.split('#').next().unwrap_or(url)
}

/// An image's address as `SHOWN` keeps it. WebView2 asks for a page's http image over https.
fn image_key(url: &str) -> &str {
    let url = no_fragment(url);
    url.split_once("://").map_or(url, |(_, rest)| rest)
}

/// WebView2 runs document-created scripts in frames too; these are the main frame's.
fn top_only(script: &str) -> String {
    format!("if(window===window.top){{\n{script}\n}}")
}

/// The request type as an Accept header, for the core's resource kind (docs/09 §3.3).
fn accept(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> Option<String> {
    let a = match context {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "text/html",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "text/css",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image/*",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST
        | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "application/json",
        _ => return None,
    };
    Some(a.into())
}

/// The status, reason and headers that refuse a request of this type (the handler says why).
fn refusal(context: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> (i32, &'static str, &'static str) {
    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
        (403, "Blocked", "")
    } else {
        (302, "Blocked", "Location: data:,")
    }
}

unsafe fn kind(args: &ICoreWebView2NavigationStartingEventArgs) -> NavKind {
    unsafe {
        if let Ok(a3) = args.cast::<ICoreWebView2NavigationStartingEventArgs3>() {
            let mut k = COREWEBVIEW2_NAVIGATION_KIND::default();
            if a3.NavigationKind(&mut k).is_ok() {
                if k == COREWEBVIEW2_NAVIGATION_KIND_RELOAD {
                    return NavKind::Reload;
                }
                if k == COREWEBVIEW2_NAVIGATION_KIND_BACK_OR_FORWARD {
                    return NavKind::BackForward;
                }
            }
        }
        let mut user = BOOL::default();
        let _ = args.IsUserInitiated(&mut user);
        if user.as_bool() {
            NavKind::Link
        } else {
            NavKind::Other
        }
    }
}

impl Engine for WinEngine {
    /// The core's engine is already loaded (`adblock.loadEngine` at start).
    fn prepare(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }

    /// WebView2 has no call that downloads an address: a click on `<a download>` in the page does,
    /// for the page's own origin and `data:` (page_menu::downloadable keeps to those).
    fn download(&self, webview: &tauri::Webview, url: &str) -> Result<(), String> {
        let href = serde_json::to_string(url).map_err(|e| e.to_string())?;
        // Without a gesture (engine::run): the page gets no click of its person from this.
        evaluate(
            webview,
            format!(
                "(() => {{ const a = document.createElement('a'); a.href = {href}; a.download = ''; \
                 (document.body || document.documentElement).appendChild(a); a.click(); a.remove(); }})()"
            ),
            None,
        )
    }

    /// The privacy headers go on the document's own request, in WebResourceRequested
    /// (`add_load_headers`).
    fn load(
        &self,
        webview: &tauri::Webview,
        url: &url::Url,
        headers: &[(&str, &str)],
    ) -> Result<(), String> {
        if let Some(tab) = webview
            .label()
            .strip_prefix("tab-")
            .and_then(|n| n.parse::<u32>().ok())
        {
            let mut pending = LOAD_HEADERS.lock().unwrap();
            if headers.is_empty() {
                pending.remove(&tab);
            } else {
                let headers = headers
                    .iter()
                    .map(|(n, v)| (n.to_string(), v.to_string()))
                    .collect();
                pending.insert(tab, (no_fragment(url.as_str()).to_string(), headers));
            }
        }
        webview.navigate(url.clone()).map_err(|e| e.to_string())
    }

    fn privacy_changed(&self, webview: &tauri::Webview, tab: u32) {
        let _ = webview.with_webview(move |platform| unsafe {
            if let Ok(core) = platform.controller().CoreWebView2() {
                set_frame_scripts(&core, tab);
            }
        });
    }

    fn forget(&self, tab: u32) {
        HELD.lock().unwrap().retain(|(id, _), _| *id != tab);
        LOAD_HEADERS.lock().unwrap().remove(&tab);
        READER_NEXT.lock().unwrap().remove(&tab);
        SHOWN.lock().unwrap().remove(&tab);
    }

    fn show_image(&self, webview: &tauri::Webview, tab: u32, url: &str) -> Result<(), String> {
        let key = image_key(url).to_string();
        {
            let mut shown = SHOWN.lock().unwrap();
            let shown = shown.entry(tab).or_default();
            // A page can post addresses without end.
            if shown.len() < 1000 {
                shown.push(key);
            }
        }
        super::run(webview, pagekit::image_event(url))
    }

    fn scripts_settled(&self) -> bool {
        !HELD.lock().unwrap().values().any(Held::waiting)
    }

    /// WebView2 takes a document without an address of its own (Readability's addresses are
    /// absolute); its navigation is let through once (`READER_NEXT`).
    fn load_html(
        &self,
        webview: &tauri::Webview,
        html: &str,
        base_url: &str,
    ) -> Result<(), String> {
        if let Some(id) = webview
            .label()
            .strip_prefix("tab-")
            .and_then(|n| n.parse::<u32>().ok())
        {
            READER_NEXT.lock().unwrap().insert(id, base_url.to_string());
        }
        let html = html.to_string();
        webview
            .with_webview(move |platform| unsafe {
                if let Ok(core) = platform.controller().CoreWebView2()
                    && let Err(e) = core.NavigateToString(&HSTRING::from(html))
                {
                    eprintln!("simplified view: {e}");
                }
            })
            .map_err(|e| e.to_string())
    }

    /// Chromium's MHTML of the page (DevTools `Page.captureSnapshot`), written as it comes.
    fn save_page(&self, webview: &tauri::Webview, path: &Path, done: super::Saved) {
        let path = path.to_path_buf();
        let finish = super::once(done);
        let failed = finish.clone();
        let result = webview.with_webview(move |platform| unsafe {
            let inner = finish.clone();
            let started = (|| -> windows_core::Result<()> {
                let core = platform.controller().CoreWebView2()?;
                let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                    move |hr, json| {
                        inner(hr.map_err(|e| e.to_string()).and_then(|_| {
                            let v: serde_json::Value =
                                serde_json::from_str(&json).map_err(|e| e.to_string())?;
                            let data = v["data"].as_str().ok_or("no snapshot")?;
                            std::fs::write(&path, data.as_bytes()).map_err(|e| e.to_string())
                        }));
                        Ok(())
                    },
                ));
                core.CallDevToolsProtocolMethod(
                    &HSTRING::from("Page.captureSnapshot"),
                    &HSTRING::from(r#"{"format":"mhtml"}"#),
                    &handler,
                )
            })();
            if let Err(e) = started {
                finish(Err(e.to_string()));
            }
        });
        if let Err(e) = result {
            failed(Err(e.to_string()));
        }
    }

    /// The DevTools protocol takes the whole page at once.
    fn picture(&self, shot: &Shot) -> Result<Picture, String> {
        let page = shot.page()?;
        let window = shot.webview.window();
        let screen = window.scale_factor().map_err(|e| e.to_string())?;
        // The protocol counts in pixels of a screen without scaling: the page's own times its zoom.
        let zoom = page.density / screen;
        // Chromium draws nothing below 16,384 px of a picture.
        let plan = shot.plan(page.width * zoom, page.height * zoom, screen, 16_000.0)?;
        let asked = serde_json::json!({
            "format": "jpeg",
            "quality": 90,
            "captureBeyondViewport": true,
            "clip": {
                "x": 0,
                "y": 0,
                "width": f64::from(plan.width) / plan.scale,
                "height": f64::from(plan.height) / plan.scale,
                "scale": plan.scale / screen,
            },
        })
        .to_string();
        let (tx, rx) = std::sync::mpsc::channel::<Result<Vec<u8>, String>>();
        shot.webview
            .with_webview(move |platform| unsafe {
                let answer = tx.clone();
                let started = (|| -> windows_core::Result<()> {
                    let core = platform.controller().CoreWebView2()?;
                    let handler = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                        move |hr, json| {
                            let _ = answer.send(hr.map_err(|e| e.to_string()).and_then(|_| {
                                use base64::Engine as _;
                                let v: serde_json::Value =
                                    serde_json::from_str(&json).map_err(|e| e.to_string())?;
                                let data = v["data"].as_str().ok_or("no picture")?;
                                base64::engine::general_purpose::STANDARD
                                    .decode(data)
                                    .map_err(|e| e.to_string())
                            }));
                            Ok(())
                        },
                    ));
                    core.CallDevToolsProtocolMethod(
                        &HSTRING::from("Page.captureScreenshot"),
                        &HSTRING::from(asked.as_str()),
                        &handler,
                    )
                })();
                if let Err(e) = started {
                    let _ = tx.send(Err(e.to_string()));
                }
            })
            .map_err(|e| e.to_string())?;
        let jpeg = shot.wait(&rx)??;
        Ok(Picture {
            cut: plan.cut,
            write: Box::new(move |path| std::fs::write(path, jpeg).map_err(|e| e.to_string())),
        })
    }

    fn install(&self, webview: &tauri::Webview, id: u32) -> Result<(), String> {
        webview
            .with_webview(move |platform| unsafe {
                let environment = platform.environment();
                let Ok(core) = platform.controller().CoreWebView2() else {
                    eprintln!("no CoreWebView2");
                    return;
                };
                let page_settings = core.Settings().ok();
                // Safe Browsing (P3 Task 8): SmartScreen, always on as on Android.
                if let Some(smart) = page_settings
                    .as_ref()
                    .and_then(|s| s.cast::<ICoreWebView2Settings8>().ok())
                {
                    if let Err(e) = smart.SetIsReputationCheckingRequired(true) {
                        eprintln!("SmartScreen for tab {id}: {e}");
                    }
                    #[cfg(feature = "e2e")]
                    crate::e2e::record("safebrowsing", &id.to_string());
                }
                // No web messages: Tauri's IPC reads every one, and answers a message it cannot
                // read with an ExecuteScript, which counts as the page's person's click (for 5 s
                // the page could open windows and other apps and play sound). The page posts
                // through DevTools' binding (below).
                if let Some(s) = &page_settings
                    && let Err(e) = s.SetIsWebMessageEnabled(false)
                {
                    eprintln!("web messages for tab {id}: {e}");
                }
                // Pinch zoom on a touchpad or screen (P4 Task 10): wry ties it to the zoom
                // hotkeys, which stay off; the browser's own zoom keys are in its menu.
                if let Some(pinch) = page_settings
                    .as_ref()
                    .and_then(|s| s.cast::<ICoreWebView2Settings5>().ok())
                    && let Err(e) = pinch.SetIsPinchZoomEnabled(true)
                {
                    eprintln!("pinch zoom for tab {id}: {e}");
                }
                let own_agent = page_settings
                    .as_ref()
                    .and_then(|s| s.cast::<ICoreWebView2Settings2>().ok())
                    .and_then(|s| {
                        let mut agent = PWSTR::null();
                        s.UserAgent(&mut agent).ok().map(|()| take_pwstr(agent))
                    })
                    .unwrap_or_default();
                let tab = Arc::new(Tab {
                    id,
                    rules: AtomicBool::new(true),
                    main: Mutex::default(),
                    count_due: AtomicBool::new(false),
                    popups: AtomicBool::new(false),
                    images_held: AtomicBool::new(false),
                    own_agent,
                    error_page: AtomicBool::new(false),
                    again: Mutex::default(),
                });
                let mut token = 0i64;

                let scripts = HSTRING::from(top_only(
                    &pagekit::static_scripts(Post::WebView2).join("\n;\n"),
                ));
                let mut parent = HWND::default();
                let _ = platform.controller().ParentWindow(&mut parent);
                let own = webview2_scripts(&environment, parent);
                put_ours(&core, &scripts, own);
                // A tab that slept comes back with a new view, which has none of them.
                HELD.lock().unwrap().retain(|(tab, _), _| *tab != id);
                set_frame_scripts(&core, id);

                let sound = core.cast::<ICoreWebView2_8>().ok();
                // Added after wry's, so this handler's cancel is the one that stands.
                let nav = tab.clone();
                let navigating =
                    NavigationStartingEventHandler::create(Box::new(move |view, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut uri = PWSTR::null();
                        args.Uri(&mut uri)?;
                        let url = take_pwstr(uri);
                        nav.error_page.store(false, Ordering::Relaxed);
                        SHOWN.lock().unwrap().remove(&nav.id);
                        let reads = READER_NEXT.lock().unwrap().remove(&nav.id);
                        if let Some(page) = reads {
                            // Its images wait as the page's would if it loaded now.
                            let images = crate::site_policy::for_url(&page).images;
                            nav.images_held.store(!images, Ordering::Relaxed);
                            if let Some(view) = &view {
                                set_frame_scripts(view, nav.id);
                            }
                            return Ok(());
                        }
                        // WebView2 does not say whether a form posts: every navigation counts as GET.
                        let how = kind(&args);
                        match pagekit::decide(&url, how, true, nav.id) {
                            Decision::Deny => args.SetCancel(true)?,
                            Decision::Blocked => {
                                args.SetCancel(true)?;
                                crate::tabs::blocked(nav.id, url);
                            }
                            Decision::Rewrite(clean) | Decision::Upgrade(clean) => {
                                args.SetCancel(true)?;
                                let mut cancelled = 0u64;
                                args.NavigationId(&mut cancelled)?;
                                *nav.again.lock().unwrap() = Some((cancelled, clean));
                            }
                            Decision::NoHttps(original) => {
                                args.SetCancel(true)?;
                                crate::tabs::failed(
                                    nav.id,
                                    Kind::NoHttps,
                                    Some(original),
                                    None,
                                    None,
                                );
                            }
                            Decision::External(target) => {
                                args.SetCancel(true)?;
                                crate::tabs::external(nav.id, target, how == NavKind::Link);
                            }
                            Decision::Allow { rules } => {
                                // Site settings for the page about to load (Android
                                // `applySite`). A new user agent was not the one this
                                // navigation asks with: it starts again, once, after the
                                // cancelled one has ended (`again`). Its request may have gone
                                // out, so only then.
                                let policy = crate::site_policy::for_url(&url);
                                nav.popups.store(policy.popups, Ordering::Relaxed);
                                nav.images_held.store(!policy.images, Ordering::Relaxed);
                                if let Some(sound) = &sound {
                                    sound.SetIsMuted(!policy.sound)?;
                                }
                                if let Some(settings) = &page_settings
                                    && apply_policy(settings, &nav.own_agent, &policy)?
                                    && how != NavKind::BackForward
                                {
                                    args.SetCancel(true)?;
                                    let mut cancelled = 0u64;
                                    args.NavigationId(&mut cancelled)?;
                                    *nav.again.lock().unwrap() = Some((cancelled, url));
                                    return Ok(());
                                }
                                // The network may cost money since the last page (data saver):
                                // nothing happens while the scripts stay the same.
                                if let Some(view) = &view {
                                    set_frame_scripts(view, nav.id);
                                }
                                nav.rules.store(rules, Ordering::Relaxed);
                                *nav.main.lock().unwrap() = no_fragment(&url).to_string();
                            }
                        }
                        Ok(())
                    }));
                if let Err(e) = core.add_NavigationStarting(&navigating, &mut token) {
                    eprintln!("navigation: {e}");
                }

                // A window a page asks for without a click opens only where Site settings allow
                // pop-ups. wry's handler ran first and gave the address to the app (tabs.rs
                // `popup`), which opens its tab after this event: the mark stops it.
                let pop = tab.clone();
                let windows = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut user = BOOL::default();
                    args.IsUserInitiated(&mut user)?;
                    if !user.as_bool() && !pop.popups.load(Ordering::Relaxed) {
                        let mut uri = PWSTR::null();
                        args.Uri(&mut uri)?;
                        crate::site_policy::refuse_window(pop.id, &take_pwstr(uri));
                        args.SetHandled(true)?;
                    }
                    Ok(())
                }));
                if let Err(e) = core.add_NewWindowRequested(&windows, &mut token) {
                    eprintln!("windows: {e}");
                }

                let frames = NavigationStartingEventHandler::create(Box::new(|_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut uri = PWSTR::null();
                    args.Uri(&mut uri)?;
                    if !pagekit::subframe_allowed(&take_pwstr(uri)) {
                        args.SetCancel(true)?;
                    }
                    Ok(())
                }));
                if let Err(e) = core.add_FrameNavigationStarting(&frames, &mut token) {
                    eprintln!("frames: {e}");
                }

                // The page's messages come through DevTools' binding (pagekit::BINDING). Every
                // frame of the page's process has the binding, so only the main frame's are read
                // (main_frame_only). WebView2's web messages are off (above).
                let messages = DevToolsProtocolEventReceivedEventHandler::create(Box::new(
                    move |core, args| {
                        let (Some(core), Some(args)) = (core, args) else {
                            return Ok(());
                        };
                        let mut json = PWSTR::null();
                        args.ParameterObjectAsJson(&mut json)?;
                        if let Some((context, body)) = super::binding_payload(&take_pwstr(json)) {
                            main_frame_only(&core, context, move || {
                                crate::tabs::page_message(id, body.clone());
                            });
                        }
                        Ok(())
                    },
                ));
                match core.GetDevToolsProtocolEventReceiver(&HSTRING::from("Runtime.bindingCalled"))
                {
                    Ok(receiver) => {
                        if let Err(e) =
                            receiver.add_DevToolsProtocolEventReceived(&messages, &mut token)
                        {
                            eprintln!("messages: {e}");
                        }
                    }
                    Err(e) => eprintln!("messages: {e}"),
                }
                bind(&core);
                // Each new document again, as soon as it is there; once it has its content and
                // once it has loaded too, in case DevTools reached the one before.
                let bound: ICoreWebView2 = core.clone();
                let parsed = DOMContentLoadedEventHandler::create(Box::new(move |_, _| {
                    bind(&bound);
                    Ok(())
                }));
                if let Err(e) = core
                    .cast::<ICoreWebView2_2>()
                    .and_then(|core| core.add_DOMContentLoaded(&parsed, &mut token))
                {
                    eprintln!("parsed: {e}");
                }

                // Whether the page coming is WebView2's own error page (problem::webview2_end).
                let loading = tab.clone();
                let bound: ICoreWebView2 = core.clone();
                let content = ContentLoadingEventHandler::create(Box::new(move |_, args| {
                    bind(&bound);
                    let Some(args) = args else { return Ok(()) };
                    let mut own = BOOL::default();
                    args.IsErrorPage(&mut own)?;
                    loading.error_page.store(own.as_bool(), Ordering::Relaxed);
                    Ok(())
                }));
                if let Err(e) = core.add_ContentLoading(&content, &mut token) {
                    eprintln!("content: {e}");
                }

                // What failed (P2 Task 4): an error status, then the network's errors.
                let page: ICoreWebView2 = core.clone();
                let ending = tab.clone();
                let completed =
                    NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                        bind(&page);
                        let Some(args) = args else { return Ok(()) };
                        let mut ended = 0u64;
                        args.NavigationId(&mut ended)?;
                        let next = restart_due(&mut ending.again.lock().unwrap(), ended);
                        if let Some(url) = next {
                            crate::tabs::load(id, url);
                            return Ok(());
                        }
                        let mut source = PWSTR::null();
                        page.Source(&mut source)?;
                        let url = take_pwstr(source);
                        let mut status = 0;
                        if let Ok(args2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>()
                        {
                            args2.HttpStatusCode(&mut status)?;
                        }
                        let mut ok = BOOL::default();
                        args.IsSuccess(&mut ok)?;
                        let mut error = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        args.WebErrorStatus(&mut error)?;
                        let own_page = ending.error_page.load(Ordering::Relaxed);
                        match problem::webview2_end(status, ok.as_bool(), error.0, own_page) {
                            // wry's own handler runs before this one and cannot tell a failure
                            // from a page that loaded, so the https try ends here.
                            Ended::Answered => crate::https_first::landed(id, &url),
                            Ended::HttpError(status) => {
                                // The site answered over https, if with an error.
                                crate::https_first::landed(id, &url);
                                crate::tabs::http_error(id, url, status);
                            }
                            Ended::HttpFailed(status) => {
                                crate::https_first::landed(id, &url);
                                let code = Some(format!("HTTP {status}"));
                                let kind = problem::from_http(status);
                                crate::tabs::failed(id, kind, Some(url), code, None);
                            }
                            Ended::Failed(kind) => {
                                let code = problem::code("COREWEBVIEW2_WEB_ERROR_STATUS", error.0);
                                let reason = (kind == Kind::Certificate)
                                    .then(|| problem::cert_reason_webview2(error.0));
                                crate::tabs::failed(id, kind, Some(url), Some(code), reason);
                            }
                            Ended::Nothing => {}
                        }
                        Ok(())
                    }));
                if let Err(e) = core.add_NavigationCompleted(&completed, &mut token) {
                    eprintln!("completed: {e}");
                }

                let page: ICoreWebView2 = core.clone();
                let ended = ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    args.ProcessFailedKind(&mut kind)?;
                    if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                        let mut source = PWSTR::null();
                        page.Source(&mut source)?;
                        let url = Some(take_pwstr(source));
                        crate::tabs::failed(id, Kind::Crashed, url, None, None);
                    }
                    Ok(())
                }));
                if let Err(e) = core.add_ProcessFailed(&ended, &mut token) {
                    eprintln!("process: {e}");
                }

                // HTTP sign-in (P2 Task 6): the sheet, with a deferral until it is answered. The
                // Secure DNS proxy's own challenge is answered in secure_dns/windows.rs.
                match core.cast::<ICoreWebView2_10>() {
                    Ok(core10) => {
                        let auth = BasicAuthenticationRequestedEventHandler::create(Box::new(
                            move |_, args| {
                                let Some(args) = args else { return Ok(()) };
                                let mut challenge = PWSTR::null();
                                args.Challenge(&mut challenge)?;
                                if take_pwstr(challenge).contains(crate::secure_dns::REALM) {
                                    return Ok(());
                                }
                                let mut uri = PWSTR::null();
                                args.Uri(&mut uri)?;
                                let url = take_pwstr(uri);
                                let host = crate::web_host(&url).unwrap_or_default();
                                let deferral = args.GetDeferral()?;
                                let held = crate::prompts::OnMain::new((args, deferral));
                                crate::tabs::sign_in(
                                    id,
                                    host,
                                    url.starts_with("http://"),
                                    Box::new(move |answer| {
                                        let (args, deferral) = held.into_inner();
                                        match crate::prompts::credentials(answer) {
                                            Some((user, password)) => {
                                                if let Ok(response) = args.Response() {
                                                    let _ =
                                                        response.SetUserName(&HSTRING::from(user));
                                                    let _ = response
                                                        .SetPassword(&HSTRING::from(password));
                                                }
                                            }
                                            None => {
                                                let _ = args.SetCancel(true);
                                            }
                                        }
                                        let _ = deferral.Complete();
                                    }),
                                );
                                Ok(())
                            },
                        ));
                        if let Err(e) = core10.add_BasicAuthenticationRequested(&auth, &mut token) {
                            eprintln!("sign-in: {e}");
                        }
                    }
                    Err(e) => eprintln!("sign-in: {e}"),
                }

                // Camera, microphone and location (P2 Task 7): the site's setting or the sheet,
                // with a deferral until it is answered. WebView2 keeps no answer of its own (the
                // site settings do), and other kinds keep its default.
                let permissions =
                    PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                        args.PermissionKind(&mut kind)?;
                        // A file that waited for a cheaper network starts again from the page's
                        // script (wifi_wait::press), which WebView2 counts as the site's next
                        // download without its person: that one is allowed, and not kept for the
                        // site. Other pages' repeated downloads keep WebView2's own question.
                        if kind == COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS {
                            if crate::wifi_wait::starting_in(id) {
                                if let Ok(args3) =
                                    args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()
                                {
                                    args3.SetSavesInProfile(false)?;
                                }
                                args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                            }
                            return Ok(());
                        }
                        let wanted = match kind {
                            COREWEBVIEW2_PERMISSION_KIND_CAMERA => SitePermission::Camera,
                            COREWEBVIEW2_PERMISSION_KIND_MICROPHONE => SitePermission::Microphone,
                            COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION => SitePermission::Location,
                            _ => return Ok(()),
                        };
                        if let Ok(args3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()
                        {
                            args3.SetSavesInProfile(false)?;
                        }
                        let mut uri = PWSTR::null();
                        args.Uri(&mut uri)?;
                        let origin =
                            crate::prompts::page_origin(&take_pwstr(uri)).unwrap_or_default();
                        let deferral = args.GetDeferral()?;
                        let held = crate::prompts::OnMain::new((args, deferral));
                        crate::tabs::permission(
                            id,
                            origin,
                            vec![wanted],
                            Box::new(move |allow| {
                                let (args, deferral) = held.into_inner();
                                let _ = args.SetState(if allow {
                                    COREWEBVIEW2_PERMISSION_STATE_ALLOW
                                } else {
                                    COREWEBVIEW2_PERMISSION_STATE_DENY
                                });
                                let _ = deferral.Complete();
                            }),
                        );
                        Ok(())
                    }));
                if let Err(e) = core.add_PermissionRequested(&permissions, &mut token) {
                    eprintln!("permissions: {e}");
                }

                // Another app's address that WebView2 would hand to Windows itself (P2 Task 8):
                // the same path as NavigationStarting's External.
                match core.cast::<ICoreWebView2_18>() {
                    Ok(core18) => {
                        let launching = LaunchingExternalUriSchemeEventHandler::create(Box::new(
                            move |_, args| {
                                let Some(args) = args else { return Ok(()) };
                                args.SetCancel(true)?;
                                let mut uri = PWSTR::null();
                                args.Uri(&mut uri)?;
                                let mut user = BOOL::default();
                                args.IsUserInitiated(&mut user)?;
                                crate::tabs::external(id, take_pwstr(uri), user.as_bool());
                                Ok(())
                            },
                        ));
                        if let Err(e) =
                            core18.add_LaunchingExternalUriScheme(&launching, &mut token)
                        {
                            eprintln!("apps: {e}");
                        }
                    }
                    Err(e) => eprintln!("apps: {e}"),
                }

                // A certificate that failed the check (P2 Task 5): a host the person continued to
                // is allowed; the others go WebView2's default way, which ends the navigation with
                // a certificate status (the warning, from NavigationCompleted).
                let certificates =
                    ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut uri = PWSTR::null();
                        args.RequestUri(&mut uri)?;
                        let url = take_pwstr(uri);
                        if crate::web_host(&url).is_some_and(|h| problem::proceeded(&h)) {
                            args.SetAction(
                                COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_ALWAYS_ALLOW,
                            )?;
                        }
                        Ok(())
                    }));
                match core.cast::<ICoreWebView2_14>() {
                    Ok(core14) => {
                        if let Err(e) =
                            core14.add_ServerCertificateErrorDetected(&certificates, &mut token)
                        {
                            eprintln!("certificates: {e}");
                        }
                    }
                    Err(e) => eprintln!("certificates: {e}"),
                }

                // Every frame's requests: the older filter brings the main frame's and those of
                // its frames from the same origin only, so a frame of another site would load what
                // the rules or Site settings keep away. A runtime without the newer call still has
                // the older one.
                let all = HSTRING::from("*");
                let filtered = core
                    .cast::<ICoreWebView2_22>()
                    .and_then(|core| {
                        core.AddWebResourceRequestedFilterWithRequestSourceKinds(
                            PCWSTR(all.as_ptr()),
                            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                            COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
                        )
                    })
                    .or_else(|_| {
                        core.AddWebResourceRequestedFilter(
                            PCWSTR(all.as_ptr()),
                            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                        )
                    });
                if let Err(e) = filtered {
                    eprintln!("filter: {e}");
                    return;
                }
                let page: ICoreWebView2 = core.clone();
                let handler = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut context = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut context)?;
                    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT {
                        add_load_headers(tab.id, &args)?;
                    }
                    let (held, rules) = (
                        tab.images_held.load(Ordering::Relaxed),
                        tab.rules.load(Ordering::Relaxed),
                    );
                    if !held && !rules {
                        return Ok(());
                    }
                    // WebView2 has no call that cancels a request, and for a page any answer, a 403
                    // too, is a request that worked (`fetch` with `no-cors`, as ad block test pages
                    // ask). A redirect to a data: address is a network error by the Fetch standard.
                    // A frame keeps the empty 403: its box shows what the engine puts there.
                    let refuse = || {
                        let (status, reason, headers) = refusal(context);
                        let reason = HSTRING::from(reason);
                        let headers = HSTRING::from(headers);
                        let response = environment.CreateWebResourceResponse(
                            None,
                            status,
                            PCWSTR(reason.as_ptr()),
                            PCWSTR(headers.as_ptr()),
                        )?;
                        args.SetResponse(&response)
                    };
                    let replace = |kind: &str, body: &[u8]| {
                        let reason = HSTRING::from("OK");
                        // Google's own tag asks for its script with `crossorigin`: without the
                        // second line the page would not get the replacement.
                        let headers = HSTRING::from(format!(
                            "Content-Type: {kind}\r\nAccess-Control-Allow-Origin: *"
                        ));
                        let response = environment.CreateWebResourceResponse(
                            SHCreateMemStream(Some(body)).as_ref(),
                            200,
                            PCWSTR(reason.as_ptr()),
                            PCWSTR(headers.as_ptr()),
                        )?;
                        args.SetResponse(&response)
                    };
                    let mut uri = PWSTR::null();
                    args.Request()?.Uri(&mut uri)?;
                    let url = take_pwstr(uri);
                    // Images held back for this site: those from the network, not `data:` ones.
                    if held
                        && context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE
                        && url.starts_with("http")
                        && !SHOWN
                            .lock()
                            .unwrap()
                            .get(&tab.id)
                            .is_some_and(|shown| shown.iter().any(|s| s == image_key(&url)))
                    {
                        return refuse();
                    }
                    if !rules {
                        return Ok(());
                    }
                    if context == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT
                        && *tab.main.lock().unwrap() == no_fragment(&url)
                    {
                        return Ok(()); // the navigation itself: decided in NavigationStarting
                    }
                    let mut source = PWSTR::null();
                    page.Source(&mut source)?;
                    let request = RequestInfo {
                        url,
                        source_url: take_pwstr(source),
                        is_main_frame: false,
                        accept: accept(context),
                        tab_id: tab.id,
                    };
                    match ct_core::api::adblock::check_request(request) {
                        Verdict::Block => refuse()?,
                        // The lists replace the common ad scripts, so that a page which waits for
                        // one goes on (docs/09 §3).
                        Verdict::Redirect { data_url } => match super::replacement(&data_url) {
                            Some((kind, body)) => replace(kind, &body)?,
                            None => refuse()?,
                        },
                        Verdict::Allow | Verdict::Rewrite { .. } => return Ok(()),
                    }
                    tab.counted();
                    Ok(())
                }));
                if let Err(e) = core.add_WebResourceRequested(&handler, &mut token) {
                    eprintln!("handler: {e}");
                }
            })
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;

    #[test]
    fn only_a_frame_gets_an_answer_when_refused() {
        assert_eq!(refusal(COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT).0, 403);
        for context in [
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,
        ] {
            assert_eq!(refusal(context), (302, "Blocked", "Location: data:,"));
        }
    }

    #[test]
    fn an_image_is_known_with_either_scheme_and_without_its_fragment() {
        let key = image_key("https://a.example/i.svg?s=1#icon");
        assert_eq!(key, "a.example/i.svg?s=1");
        assert_eq!(image_key("http://a.example/i.svg?s=1"), key);
        assert_ne!(image_key("https://a.example/i.svg?s=2"), key);
    }

    #[test]
    fn a_load_waits_for_the_end_of_the_one_it_replaces() {
        let mut again = Some((7, "https://a.example/?b".to_string()));
        assert_eq!(restart_due(&mut again, 6), None, "another navigation ended");
        assert!(again.is_some());
        assert_eq!(
            restart_due(&mut again, 7).as_deref(),
            Some("https://a.example/?b")
        );
        assert_eq!(restart_due(&mut again, 7), None, "only once");
    }

    #[test]
    fn a_closed_tab_leaves_nothing_behind() {
        let headers = vec![("Sec-GPC".to_string(), "1".to_string())];
        LOAD_HEADERS
            .lock()
            .unwrap()
            .insert(9001, ("https://a.example/".into(), headers));
        READER_NEXT
            .lock()
            .unwrap()
            .insert(9001, "https://a.example/".into());
        WinEngine.forget(9001);
        assert!(!LOAD_HEADERS.lock().unwrap().contains_key(&9001));
        assert!(!READER_NEXT.lock().unwrap().contains_key(&9001));
    }
}
