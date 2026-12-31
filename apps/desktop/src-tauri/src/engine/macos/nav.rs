//! The page's navigation delegate (docs/superpowers/plans/2026-12-08-desktop-blocking.md, Task 2).
//! wry asks `on_navigation` about every frame without saying which one, so this proxy takes the
//! decision itself: frames get `pagekit::subframe_allowed`, the main frame `pagekit::decide`, its
//! filter lists and its document-start scripts. It also sees what fails (P2 Task 4): the status
//! page's kind, and the main document's HTTP status. Everything else goes to wry's own delegate.
use std::cell::Cell;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use block2::{DynBlock, RcBlock};
use objc2::encode::{Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{ClassType, Message};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{
    NSError, NSHTTPURLResponse, NSMutableURLRequest, NSString, NSURL, NSURLAuthenticationChallenge,
    NSURLCredential, NSURLCredentialPersistence, NSURLRequest,
    NSURLSessionAuthChallengeDisposition,
};
use objc2_web_kit::{
    WKContentWorld, WKNavigation, WKNavigationAction, WKNavigationActionPolicy,
    WKNavigationDelegate, WKNavigationResponse, WKNavigationResponsePolicy, WKNavigationType,
    WKUserContentController, WKUserScript, WKUserScriptInjectionTime, WKWebView,
    WKWebpagePreferences,
};

use super::Lists;
use crate::pagekit::{self, Decision, NavKind, Post};

pub struct NavIvars {
    tab: u32,
    inner: Retained<ProtocolObject<dyn WKNavigationDelegate>>,
    lists: Arc<Mutex<Lists>>,
    /// The engine's set of lists (MacEngine::generation) and the one this tab's controller holds.
    generation: Arc<AtomicU64>,
    seen: Cell<u64>,
    /// Whether the tab's controller holds the filter lists now.
    rules_on: Cell<bool>,
    /// The list that holds network images back (MacEngine::images), and whether the tab's
    /// controller holds it now.
    images: Arc<Mutex<Lists>>,
    images_held: Cell<bool>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = NavIvars]
    pub struct CtNavigation;

    impl CtNavigation {
        /// WebKit reads which delegate methods exist when the delegate is set: ours and wry's.
        #[unsafe(method(respondsToSelector:))]
        fn responds_to_selector(&self, sel: Sel) -> bool {
            let mine: bool = unsafe { msg_send![super(self), respondsToSelector: sel] };
            mine || unsafe { msg_send![&*self.ivars().inner, respondsToSelector: sel] }
        }

        /// What this class does not implement, wry's delegate answers.
        #[unsafe(method(forwardingTargetForSelector:))]
        fn forwarding_target(&self, _sel: Sel) -> *mut AnyObject {
            Retained::as_ptr(&self.ivars().inner) as *mut AnyObject
        }
    }

    unsafe impl NSObjectProtocol for CtNavigation {}

    unsafe impl WKNavigationDelegate for CtNavigation {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide_policy(
            &self,
            web_view: &WKWebView,
            action: &WKNavigationAction,
            handler: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            unsafe { self.decide(web_view, action, None, handler) }
        }

        /// WebKit asks this one when it exists: the page's JavaScript is decided with the
        /// navigation (Site settings, P3 Task 1). wry's delegate has only the form above.
        #[unsafe(method(webView:decidePolicyForNavigationAction:preferences:decisionHandler:))]
        fn decide_policy_with_preferences(
            &self,
            web_view: &WKWebView,
            action: &WKNavigationAction,
            preferences: &WKWebpagePreferences,
            handler: &DynBlock<dyn Fn(WKNavigationActionPolicy, NonNull<WKWebpagePreferences>)>,
        ) {
            let (full, kept) = (handler.copy(), preferences.retain());
            let page = kept.clone();
            let plain = RcBlock::new(move |policy: WKNavigationActionPolicy| {
                full.call((policy, NonNull::from(&*kept)));
            });
            unsafe { self.decide(web_view, action, Some(&page), &plain) }
        }

        /// The main document's status, for the empty error page check; wry decides the rest.
        #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
        fn decide_response(
            &self,
            web_view: &WKWebView,
            response: &WKNavigationResponse,
            handler: &DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
        ) {
            unsafe {
                if response.isForMainFrame()
                    && let Some(http) = response.response().downcast_ref::<NSHTTPURLResponse>()
                {
                    let status = u16::try_from(http.statusCode()).unwrap_or(0);
                    crate::problem::set_status(self.ivars().tab, status);
                }
                let inner = &self.ivars().inner;
                let sel = objc2::sel!(webView:decidePolicyForNavigationResponse:decisionHandler:);
                if inner.respondsToSelector(sel) {
                    inner.webView_decidePolicyForNavigationResponse_decisionHandler(
                        web_view, response, handler,
                    );
                } else {
                    handler.call((WKNavigationResponsePolicy::Allow,));
                }
            }
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn did_fail_provisional(
            &self,
            web_view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            error: &NSError,
        ) {
            self.failed(web_view, error);
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn did_fail(&self, web_view: &WKWebView, _navigation: Option<&WKNavigation>, error: &NSError) {
            self.failed(web_view, error);
        }

        /// A server's certificate (P2 Task 5): accepted for a host the person continued to past
        /// the warning; else WebKit's own check, which fails with the warning. Sign-in goes on to
        /// wry's delegate if it answers, else WebKit's default.
        #[unsafe(method(webView:didReceiveAuthenticationChallenge:completionHandler:))]
        fn challenge(
            &self,
            web_view: &WKWebView,
            challenge: &NSURLAuthenticationChallenge,
            handler: &DynBlock<dyn Fn(NSURLSessionAuthChallengeDisposition, *mut NSURLCredential)>,
        ) {
            let space = challenge.protectionSpace();
            let method = space.authenticationMethod().to_string();
            let host = space.host().to_string();
            match crate::problem::trust_decision(&host, &method) {
                crate::problem::TrustDecision::Accept => {
                    let trust: *mut SecTrust = unsafe { msg_send![&*space, serverTrust] };
                    if trust.is_null() {
                        return handler.call((
                            NSURLSessionAuthChallengeDisposition::PerformDefaultHandling,
                            std::ptr::null_mut(),
                        ));
                    }
                    let credential: Retained<NSURLCredential> = unsafe {
                        msg_send![NSURLCredential::class(), credentialForTrust: trust]
                    };
                    handler.call((
                        NSURLSessionAuthChallengeDisposition::UseCredential,
                        Retained::as_ptr(&credential) as *mut NSURLCredential,
                    ));
                }
                crate::problem::TrustDecision::Default => handler.call((
                    NSURLSessionAuthChallengeDisposition::PerformDefaultHandling,
                    std::ptr::null_mut(),
                )),
                // HTTP sign-in (P2 Task 6): the sheet, at most three tries; a proxy's request
                // (the Secure DNS proxy's 407) keeps its own path below.
                crate::problem::TrustDecision::Other
                    if is_sign_in(&method)
                        && !space.isProxy()
                        && challenge.previousFailureCount() < 3 =>
                {
                    let http = space.protocol().is_some_and(|p| p.to_string() == "http");
                    let held = crate::prompts::OnMain::new(handler.copy());
                    crate::tabs::sign_in(
                        self.ivars().tab,
                        host,
                        http,
                        Box::new(move |answer| {
                            let handler = held.into_inner();
                            match crate::prompts::credentials(answer) {
                                Some((user, password)) => {
                                    // For this run only, incognito or not (never stored).
                                    let credential =
                                        NSURLCredential::credentialWithUser_password_persistence(
                                            &NSString::from_str(&user),
                                            &NSString::from_str(&password),
                                            NSURLCredentialPersistence::ForSession,
                                        );
                                    handler.call((
                                        NSURLSessionAuthChallengeDisposition::UseCredential,
                                        Retained::as_ptr(&credential) as *mut NSURLCredential,
                                    ));
                                }
                                None => handler.call((
                                    NSURLSessionAuthChallengeDisposition::CancelAuthenticationChallenge,
                                    std::ptr::null_mut(),
                                )),
                            }
                        }),
                    );
                }
                crate::problem::TrustDecision::Other => {
                    let inner = &self.ivars().inner;
                    let sel =
                        objc2::sel!(webView:didReceiveAuthenticationChallenge:completionHandler:);
                    if inner.respondsToSelector(sel) {
                        unsafe {
                            inner.webView_didReceiveAuthenticationChallenge_completionHandler(
                                web_view, challenge, handler,
                            )
                        };
                    } else {
                        handler.call((
                            NSURLSessionAuthChallengeDisposition::PerformDefaultHandling,
                            std::ptr::null_mut(),
                        ));
                    }
                }
            }
        }

        /// The page's process ended: its status page, then wry's own handling.
        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn process_ended(&self, web_view: &WKWebView) {
            let url = unsafe { web_view.URL() }
                .and_then(|u| u.absoluteString())
                .map(|s| s.to_string());
            crate::tabs::failed(self.ivars().tab, crate::problem::Kind::Crashed, url, None, None);
            let inner = &self.ivars().inner;
            if inner.respondsToSelector(objc2::sel!(webViewWebContentProcessDidTerminate:)) {
                unsafe { inner.webViewWebContentProcessDidTerminate(web_view) };
            }
        }
    }
);

/// A site's own sign-in (not a client certificate or server trust).
fn is_sign_in(method: &str) -> bool {
    matches!(
        method,
        "NSURLAuthenticationMethodHTTPBasic"
            | "NSURLAuthenticationMethodHTTPDigest"
            | "NSURLAuthenticationMethodNTLM"
    )
}

/// Security's `SecTrustRef` target, encoded as Foundation's methods declare it.
#[repr(C)]
struct SecTrust {
    _private: [u8; 0],
}

unsafe impl RefEncode for SecTrust {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__SecTrust", &[]));
}

/// The address that failed, from the error (the web view still has the page before it).
/// `NSErrorFailingURLKey` is the one every system fills; macOS 27 left the string key out.
fn failing_url(error: &NSError) -> Option<String> {
    let info = error.userInfo();
    let at = |key: &str| info.objectForKey(&NSString::from_str(key));
    at("NSErrorFailingURLKey")
        .and_then(|any| any.downcast_ref::<NSURL>()?.absoluteString())
        .or_else(|| {
            at("NSErrorFailingURLStringKey")
                .and_then(|any| any.downcast_ref::<NSString>().map(|s| s.retain()))
        })
        .map(|s| s.to_string())
}

fn kind(t: WKNavigationType) -> NavKind {
    match t {
        WKNavigationType::LinkActivated => NavKind::Link,
        WKNavigationType::FormSubmitted | WKNavigationType::FormResubmitted => NavKind::Form,
        WKNavigationType::BackForward => NavKind::BackForward,
        WKNavigationType::Reload => NavKind::Reload,
        _ => NavKind::Other,
    }
}

/// The request for `url` that takes the place of `request` (a cleaned or an https address). It
/// keeps the privacy headers `request` carried: the app puts them on the loads it starts
/// (privacy.rs); a link's request has none.
fn instead(request: &NSURLRequest, url: &str) -> Option<Retained<NSMutableURLRequest>> {
    let u = NSURL::URLWithString(&NSString::from_str(url))?;
    let next = NSMutableURLRequest::requestWithURL(&u);
    for name in ["DNT", "Sec-GPC"] {
        let name = NSString::from_str(name);
        if let Some(value) = request.valueForHTTPHeaderField(&name) {
            next.setValue_forHTTPHeaderField(Some(&value), &name);
        }
    }
    Some(next)
}

impl CtNavigation {
    /// A main-frame load failed: its status page. A load that was stopped or became a download
    /// ends without any page load event, so the tab stops loading here and shows the page it has.
    fn failed(&self, web_view: &WKWebView, error: &NSError) {
        let domain = error.domain().to_string();
        let code = error.code() as i64;
        let tab = self.ivars().tab;
        match crate::problem::from_nsurl(&domain, code) {
            Some(kind) => {
                let text = crate::problem::code(&domain, code);
                let reason = (kind == crate::problem::Kind::Certificate)
                    .then(|| crate::problem::cert_reason_nsurl(code));
                crate::tabs::failed(tab, kind, failing_url(error), Some(text), reason);
            }
            // Not when another load took its place (it runs on).
            None if !unsafe { web_view.isLoading() } => {
                let url = unsafe { web_view.URL() }
                    .and_then(|u| u.absoluteString())
                    .map(|s| s.to_string());
                crate::tabs::settled(tab, url);
            }
            None => {}
        }
    }

    pub fn new(
        mtm: MainThreadMarker,
        tab: u32,
        inner: Retained<ProtocolObject<dyn WKNavigationDelegate>>,
        lists: Arc<Mutex<Lists>>,
        images: Arc<Mutex<Lists>>,
        generation: Arc<AtomicU64>,
    ) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(NavIvars {
            tab,
            seen: Cell::new(generation.load(Ordering::SeqCst)),
            inner,
            lists,
            generation,
            rules_on: Cell::new(true),
            images,
            images_held: Cell::new(false),
        });
        unsafe { msg_send![super(this), init] }
    }

    /// Puts the filter lists on `controller` or takes them off, and with `hold_images` the list
    /// that holds network images back.
    unsafe fn set_rules(&self, controller: &WKUserContentController, on: bool, hold_images: bool) {
        self.ivars()
            .seen
            .set(self.ivars().generation.load(Ordering::SeqCst));
        unsafe {
            controller.removeAllContentRuleLists();
            if on {
                for list in &self.ivars().lists.lock().unwrap().0 {
                    controller.addContentRuleList(list);
                }
            }
            if hold_images {
                for list in &self.ivars().images.lock().unwrap().0 {
                    controller.addContentRuleList(list);
                }
            }
        }
        self.ivars().rules_on.set(on);
        self.ivars().images_held.set(hold_images);
    }

    /// Runs `js`, which gives a held image its address again, with the image list off. WebKit asks
    /// its lists in that moment and takes these calls in order, so no other image comes with it.
    pub unsafe fn show_image(&self, web_view: &WKWebView, js: &str) {
        let controller = unsafe { web_view.configuration().userContentController() };
        let images = self.ivars().images.lock().unwrap();
        let held = if self.ivars().images_held.get() {
            &images.0[..]
        } else {
            &[]
        };
        unsafe {
            for list in held {
                controller.removeContentRuleList(list);
            }
            web_view.evaluateJavaScript_completionHandler(&NSString::from_str(js), None);
            for list in held {
                controller.addContentRuleList(list);
            }
        }
    }

    unsafe fn decide(
        &self,
        web_view: &WKWebView,
        action: &WKNavigationAction,
        preferences: Option<&WKWebpagePreferences>,
        handler: &DynBlock<dyn Fn(WKNavigationActionPolicy)>,
    ) {
        let allow = || handler.call((WKNavigationActionPolicy::Allow,));
        let cancel = || handler.call((WKNavigationActionPolicy::Cancel,));
        unsafe {
            let frame = action.targetFrame();
            if action.shouldPerformDownload() || frame.is_none() {
                return self
                    .ivars()
                    .inner
                    .webView_decidePolicyForNavigationAction_decisionHandler(
                        web_view, action, handler,
                    );
            }
            let request = action.request();
            let Some(url) = request
                .URL()
                .and_then(|u| u.absoluteString())
                .map(|s| s.to_string())
            else {
                return cancel();
            };
            if !frame.is_some_and(|f| f.isMainFrame()) {
                return if pagekit::subframe_allowed(&url) {
                    allow()
                } else {
                    cancel()
                };
            }
            // A new main-frame load: no status from the one before (a download, a cached page).
            let _ = crate::problem::take_status(self.ivars().tab);
            let kind = kind(action.navigationType());
            let get = request
                .HTTPMethod()
                .is_none_or(|m| m.to_string().eq_ignore_ascii_case("GET"));
            match pagekit::decide(&url, kind, get, self.ivars().tab) {
                Decision::Deny => cancel(),
                Decision::Blocked => {
                    cancel();
                    crate::tabs::blocked(self.ivars().tab, url);
                }
                Decision::Rewrite(clean) | Decision::Upgrade(clean) => {
                    cancel();
                    if let Some(next) = instead(&request, &clean) {
                        web_view.loadRequest(&next);
                    }
                }
                Decision::NoHttps(original) => {
                    cancel();
                    let kind = crate::problem::Kind::NoHttps;
                    crate::tabs::failed(self.ivars().tab, kind, Some(original), None, None);
                }
                Decision::External(target) => {
                    cancel();
                    crate::tabs::external(self.ivars().tab, target, kind == NavKind::Link);
                }
                Decision::Allow { rules } => {
                    let controller = web_view.configuration().userContentController();
                    // A new set of lists (My filters saved, lists updated) counts as a change.
                    let stale = rules
                        && self.ivars().seen.get()
                            != self.ivars().generation.load(Ordering::SeqCst);
                    // Site settings for the page about to load (Android `applySite`).
                    let policy = crate::site_policy::for_url(&url);
                    let mut again = false;
                    if rules != self.ivars().rules_on.get()
                        || stale
                        || policy.images == self.ivars().images_held.get()
                    {
                        self.set_rules(&controller, rules, !policy.images);
                        again = true;
                    }
                    if let Some(p) = preferences {
                        p.setAllowsContentJavaScript(policy.javascript);
                    }
                    web_view
                        .configuration()
                        .preferences()
                        .setJavaScriptCanOpenWindowsAutomatically(policy.popups);
                    // The site's own choice, else the browser's (agent.rs).
                    let agent = web_view.customUserAgent().map(|s| s.to_string());
                    let wanted = policy.user_agent.as_deref().unwrap_or(super::agent::own());
                    if agent.as_deref() != Some(wanted) {
                        web_view.setCustomUserAgent(Some(&NSString::from_str(wanted)));
                        again = true;
                    }
                    // The lists and the user agent reach WebKit before the page only when the
                    // load starts after the change: the navigation starts again, once (as iOS).
                    if again && get && kind != NavKind::BackForward {
                        cancel();
                        // Simplified view is no page of the address it has.
                        if !crate::tabs::reader_again(self.ivars().tab, &url) {
                            web_view.loadRequest(&request);
                        }
                        return;
                    }
                    controller.removeAllUserScripts();
                    let mtm = MainThreadMarker::from(self);
                    let world = WKContentWorld::pageWorld(mtm);
                    for source in pagekit::page_scripts(
                        &url,
                        Post::WebKit,
                        crate::tabs::incognito(self.ivars().tab),
                    ) {
                        let script =
                            WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                                WKUserScript::alloc(mtm),
                                &NSString::from_str(&source),
                                WKUserScriptInjectionTime::AtDocumentStart,
                                true,
                                &world,
                            );
                        controller.addUserScript(&script);
                    }
                    // What the site's settings need a script for runs in every frame.
                    for source in pagekit::frame_scripts(&policy) {
                        let script =
                            WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
                                WKUserScript::alloc(mtm),
                                &NSString::from_str(&source),
                                WKUserScriptInjectionTime::AtDocumentStart,
                                false,
                                &world,
                            );
                        controller.addUserScript(&script);
                    }
                    allow();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2_foundation::NSDictionary;

    use super::*;

    fn error(info: &[(&str, Retained<AnyObject>)]) -> Retained<NSError> {
        let keys: Vec<_> = info.iter().map(|(k, _)| NSString::from_str(k)).collect();
        let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
        let values: Vec<_> = info.iter().map(|(_, v)| v.clone()).collect();
        let info = NSDictionary::<NSString, AnyObject>::from_retained_objects(&keys, &values);
        let domain = NSString::from_str("NSURLErrorDomain");
        unsafe { NSError::errorWithDomain_code_userInfo(&domain, -1200, Some(&info)) }
    }

    fn address(url: &str) -> Retained<AnyObject> {
        let url = NSURL::URLWithString(&NSString::from_str(url)).unwrap();
        Retained::into_super(Retained::into_super(url))
    }

    fn text(s: &str) -> Retained<AnyObject> {
        Retained::into_super(Retained::into_super(NSString::from_str(s)))
    }

    /// macOS 27 names the address by `NSErrorFailingURLKey` only.
    #[test]
    fn the_failing_address_comes_from_the_url_key() {
        let e = error(&[("NSErrorFailingURLKey", address("https://a.example/p?q"))]);
        assert_eq!(failing_url(&e).as_deref(), Some("https://a.example/p?q"));
    }

    #[test]
    fn the_string_key_of_an_older_system_still_names_it() {
        let e = error(&[("NSErrorFailingURLStringKey", text("https://a.example/old"))]);
        assert_eq!(failing_url(&e).as_deref(), Some("https://a.example/old"));
    }

    /// The app's own loads carry the privacy headers; the address that replaces one keeps them.
    #[test]
    fn a_replaced_load_keeps_its_privacy_headers() {
        let first = NSURL::URLWithString(&NSString::from_str("http://a.example/p?utm=1")).unwrap();
        let typed = NSMutableURLRequest::requestWithURL(&first);
        typed.setValue_forHTTPHeaderField(
            Some(&NSString::from_str("1")),
            &NSString::from_str("DNT"),
        );
        typed.setValue_forHTTPHeaderField(
            Some(&NSString::from_str("https://a.example/")),
            &NSString::from_str("Referer"),
        );
        let header = |r: &NSURLRequest, name: &str| {
            r.valueForHTTPHeaderField(&NSString::from_str(name))
                .map(|v| v.to_string())
        };
        let next = instead(&typed, "https://a.example/p").unwrap();
        let address = next.URL().and_then(|u| u.absoluteString()).unwrap();
        assert_eq!(address.to_string(), "https://a.example/p");
        assert_eq!(header(&next, "DNT").as_deref(), Some("1"));
        assert_eq!(header(&next, "Sec-GPC"), None);
        assert_eq!(header(&next, "Referer"), None);
        // A link's request has none to keep.
        let link = NSURLRequest::requestWithURL(&first);
        let next = instead(&link, "https://a.example/p").unwrap();
        assert_eq!(header(&next, "DNT"), None);
    }

    #[test]
    fn an_error_without_an_address_names_none() {
        let e = error(&[("NSLocalizedDescription", text("no address"))]);
        assert_eq!(failing_url(&e), None);
    }
}
