//! A Linux tab's main-frame documents and page messages
//! (docs/superpowers/plans/2026-12-08-desktop-blocking.md, Task 6). WebKitGTK asks `decide-policy`
//! about every frame's navigation without saying which frame, and Tauri's handler (frames' rule,
//! `pagekit::subframe_allowed`) answers those first. What WebKitGTK does say (2.40) is which
//! response is the main frame's document: there the tab gets `pagekit::decide`, its filters and its
//! document-start scripts. The request has reached the site by then, so a blocked page is asked for
//! but never shown, and `removeparam` is left out. Failed loads and the main document's HTTP
//! status feed the status page (P2 Task 4).
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use glib::prelude::Cast;
use javascriptcore::ValueExt;
use webkit2gtk::{
    AuthenticationRequestExt, PolicyDecision, PolicyDecisionExt, PolicyDecisionType,
    ResponsePolicyDecision, ResponsePolicyDecisionExt, SettingsExt, URIRequestExt, URIResponseExt,
    UserContentInjectedFrames, UserContentManager, UserContentManagerExt, UserScript,
    UserScriptInjectionTime, WebContextExt, WebView, WebViewExt,
};

use super::Filters;
use crate::pagekit::{self, Decision, NavKind, Post};

/// The document-start scripts of the main frame (`top`) and of every frame (`all`), in place of
/// the ones the view had.
pub fn set_scripts(manager: &UserContentManager, top: Vec<String>, all: Vec<String>) {
    manager.remove_all_scripts();
    let frames = [
        (top, UserContentInjectedFrames::TopFrame),
        (all, UserContentInjectedFrames::AllFrames),
    ];
    for (sources, frames) in frames {
        for source in sources {
            manager.add_script(&UserScript::new(
                &source,
                frames,
                UserScriptInjectionTime::Start,
                &[],
                &[],
            ));
        }
    }
}

/// Takes the tab's `ct` messages and its main-frame documents.
pub fn attach(
    webview: &WebView,
    manager: &UserContentManager,
    tab: u32,
    filters: Filters,
    generation: Arc<AtomicU64>,
) {
    manager.register_script_message_handler("ct");
    manager.connect_script_message_received(Some("ct"), move |_, result| {
        if let Some(body) = result.js_value().filter(|v| v.is_string()) {
            crate::tabs::page_message(tab, body.to_str().into());
        }
    });
    // Filters are on for a new tab (`install` adds them).
    let rules_on = Cell::new(true);
    let seen = Cell::new(generation.load(Ordering::SeqCst));
    // The browser's own user agent, for the sites without one of their own (Site settings).
    let own_agent = WebViewExt::settings(webview)
        .and_then(|s| s.user_agent())
        .map(|a| a.to_string())
        .unwrap_or_default();
    webview.connect_decide_policy(move |view, decision, kind| {
        let fresh = generation.load(Ordering::SeqCst);
        let stale = seen.replace(fresh) != fresh;
        kind == PolicyDecisionType::Response
            && answered(tab, &filters, &rules_on, stale, &own_agent, view, decision)
    });
    // True: the status page shows in place of WebKitGTK's own error page.
    webview.connect_load_failed(move |_, _, uri, error| {
        let domain = error.domain().as_str().to_string();
        let code = gerror_code(error);
        let Some(kind) = crate::problem::from_gerror(&domain, code) else {
            return false;
        };
        let text = crate::problem::code(&domain, code);
        crate::tabs::failed(tab, kind, Some(uri.to_string()), Some(text), None);
        true
    });
    // A certificate that failed the check (P2 Task 5): the warning; for a host the person
    // continued to, this view's context accepts the certificate and the page loads again.
    webview.connect_load_failed_with_tls_errors(move |view, uri, certificate, flags| {
        let host = glib::Uri::parse(uri, glib::UriFlags::NONE)
            .ok()
            .and_then(|u| u.host())
            .map(|h| h.to_string())
            .unwrap_or_default();
        if crate::problem::proceeded(&host)
            && let Some(context) = view.context()
        {
            context.allow_tls_certificate_for_host(certificate, &host);
            view.load_uri(uri);
            return true;
        }
        let code = crate::problem::code("GTlsCertificateFlags", flags.bits());
        let reason = crate::problem::cert_reason_tls(flags.bits());
        let kind = crate::problem::Kind::Certificate;
        crate::tabs::failed(tab, kind, Some(uri.to_string()), Some(code), Some(reason));
        true
    });
    // HTTP sign-in (P2 Task 6): the sheet; a proxy's request (the Secure DNS proxy's 407) is
    // left to its own handler.
    webview.connect_authenticate(move |_, request| {
        if request.is_for_proxy() {
            return false;
        }
        let host = request.host().map(|h| h.to_string()).unwrap_or_default();
        let http = request
            .security_origin()
            .and_then(|o| o.protocol())
            .is_some_and(|p| p == "http");
        let held = crate::prompts::OnMain::new(request.clone());
        crate::tabs::sign_in(
            tab,
            host,
            http,
            Box::new(move |answer| {
                let request = held.into_inner();
                use glib::translate::ToGlibPtr;
                // Without a credential the load goes on and shows the server's own page, as
                // Chrome does on Cancel; `cancel()` would end the load with nothing shown.
                let credential = crate::prompts::credentials(answer).map(|(user, password)| {
                    // For this run only, incognito or not (never stored).
                    webkit2gtk::Credential::new(
                        &user,
                        &password,
                        webkit2gtk::CredentialPersistence::ForSession,
                    )
                });
                let raw: *mut webkit2gtk_sys::WebKitCredential = match &credential {
                    Some(c) => c.to_glib_none().0,
                    None => std::ptr::null_mut(),
                };
                unsafe {
                    webkit2gtk_sys::webkit_authentication_request_authenticate(
                        request.to_glib_none().0,
                        raw,
                    );
                }
            }),
        );
        true
    });
    webview.connect_web_process_terminated(move |view, _| {
        let url = view.uri().map(|u| u.to_string());
        crate::tabs::failed(tab, crate::problem::Kind::Crashed, url, None, None);
    });
    // Camera, microphone and location (P2 Task 7): the site's setting or the sheet. WebKitGTK
    // names no requesting frame, so the page's own origin is the site. Anything else (screen
    // sharing, notifications, pointer lock) is refused.
    webview.connect_permission_request(move |view, request| {
        use ct_core::domain::model::SitePermission;
        use webkit2gtk::{
            GeolocationPermissionRequest, PermissionRequestExt, UserMediaPermissionRequest,
            UserMediaPermissionRequestExt,
        };
        let wanted = if let Some(media) = request.downcast_ref::<UserMediaPermissionRequest>() {
            let mut wanted = Vec::new();
            if media.is_for_video_device() {
                wanted.push(SitePermission::Camera);
            }
            if media.is_for_audio_device() {
                wanted.push(SitePermission::Microphone);
            }
            wanted
        } else if request
            .downcast_ref::<GeolocationPermissionRequest>()
            .is_some()
        {
            vec![SitePermission::Location]
        } else {
            Vec::new()
        };
        let origin = view
            .uri()
            .and_then(|u| crate::prompts::page_origin(&u))
            .unwrap_or_default();
        let held = crate::prompts::OnMain::new(request.clone());
        crate::tabs::permission(
            tab,
            origin,
            wanted,
            Box::new(move |allow| {
                let request = held.into_inner();
                if allow {
                    request.allow();
                } else {
                    request.deny();
                }
            }),
        );
        true
    });
}

/// The error's number in its domain (glib's `Error` only matches it against a known enum).
fn gerror_code(error: &glib::Error) -> i32 {
    use glib::translate::ToGlibPtr;
    let raw: *const glib::ffi::GError = error.to_glib_none().0;
    unsafe { (*raw).code }
}

/// The main frame's document answers. True when this handler took the decision.
fn answered(
    tab: u32,
    filters: &Filters,
    rules_on: &Cell<bool>,
    stale: bool,
    own_agent: &str,
    view: &WebView,
    decision: &PolicyDecision,
) -> bool {
    let Some(response) = decision.downcast_ref::<ResponsePolicyDecision>() else {
        return false;
    };
    // Frames' documents and downloads: WebKit's own decision.
    if !response.is_main_frame_main_resource() || !response.is_mime_type_supported() {
        return false;
    }
    // For the empty error page check when the page finishes.
    if let Some(status) = response.response().map(|r| r.status_code()) {
        crate::problem::set_status(tab, u16::try_from(status).unwrap_or(0));
    }
    let Some(request) = response.request() else {
        return false;
    };
    let Some(url) = request.uri().map(|u| u.to_string()) else {
        return false;
    };
    let get = request
        .http_method()
        .is_none_or(|m| m.eq_ignore_ascii_case("GET"));
    // What started the navigation is not known here: every GET is checked as a document.
    let verdict = match pagekit::decide(&url, NavKind::Other, get, tab) {
        // Too late for `removeparam`: the site has the address already.
        Decision::Rewrite(_) => pagekit::decide(&url, NavKind::Reload, get, tab),
        d => d,
    };
    match verdict {
        Decision::Deny => {
            decision.ignore();
            true
        }
        Decision::Blocked => {
            decision.ignore();
            crate::tabs::blocked(tab, url);
            true
        }
        // Caught before (tabs.rs `on_navigation`): there is no document of another app.
        Decision::Rewrite(_) | Decision::External(_) => false,
        // A link or a redirect inside a page to an http address (what the app loads itself is
        // tried over https before it asks, tabs.rs `navigate`). The http answer is dropped
        // unread and the https address loads instead.
        Decision::Upgrade(secure) => {
            decision.ignore();
            view.load_uri(&secure);
            true
        }
        Decision::NoHttps(original) => {
            decision.ignore();
            crate::tabs::failed(
                tab,
                crate::problem::Kind::NoHttps,
                Some(original),
                None,
                None,
            );
            true
        }
        Decision::Allow { rules } => {
            let Some(manager) = view.user_content_manager() else {
                return false;
            };
            // A new set of filters (My filters saved, lists updated) counts as a change.
            if rules != rules_on.get() || (rules && stale) {
                // The page's own requests start after this answer, so they meet the new filters;
                // no second load (it would add a history entry on Back).
                manager.remove_all_filters();
                if rules {
                    super::add_filters(&manager, filters);
                }
                rules_on.set(rules);
            }
            // Site settings for the document about to be read (Android `applySite`).
            let policy = crate::site_policy::for_url(&url);
            view.set_is_muted(!policy.sound);
            if let Some(settings) = WebViewExt::settings(view) {
                settings.set_enable_javascript(policy.javascript);
                settings.set_javascript_can_open_windows_automatically(policy.popups);
                // Off holds images from the network back; a `data:` image still shows.
                settings.set_auto_load_images(policy.images);
                let wanted = policy.user_agent.as_deref().unwrap_or(own_agent);
                if settings.user_agent().as_deref() != Some(wanted) {
                    settings.set_user_agent(Some(wanted));
                    // This document was asked for with the other string: once more, with this
                    // one. (What started the load is not known here; a Back becomes a new load.)
                    if get {
                        decision.ignore();
                        view.load_request(&request);
                        return true;
                    }
                }
            }
            set_scripts(
                &manager,
                pagekit::page_scripts(&url, Post::WebKit, crate::tabs::incognito(tab)),
                pagekit::frame_scripts(&policy),
            );
            false
        }
    }
}
