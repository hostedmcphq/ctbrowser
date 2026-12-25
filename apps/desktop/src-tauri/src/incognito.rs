//! Incognito tabs share one cookie jar and site data, kept in memory only and dropped once the
//! last incognito tab closes (docs/09 §5, ADR-23; docs/superpowers/plans/2026-12-08-desktop-daily.md,
//! Task 5). On macOS wry would give every incognito webview a jar of its own, so a sign-in in one
//! incognito tab would not reach the next; here each incognito tab gets a configuration on one
//! shared non-persistent store. Linux the same: wry gives each incognito webview an ephemeral
//! context of its own, so a new incognito tab is made related to an open one and lives on that
//! one's context. WebView2's InPrivate already shares one session per profile.
#[cfg(target_os = "macos")]
mod mac {
    use std::cell::RefCell;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_foundation::NSDate;
    use objc2_web_kit::{WKWebViewConfiguration, WKWebsiteDataStore};

    thread_local! {
        /// The incognito store while an incognito tab is open (main thread only, as WebKit).
        static STORE: RefCell<Option<Retained<WKWebsiteDataStore>>> = const { RefCell::new(None) };
    }

    /// The incognito store while an incognito tab is open.
    pub fn store() -> Option<Retained<WKWebsiteDataStore>> {
        STORE.with(|s| s.borrow().clone())
    }

    /// A configuration for a new incognito tab, on the shared store (made now if none is open,
    /// with Secure DNS as it is now).
    pub fn configuration() -> Option<Retained<WKWebViewConfiguration>> {
        let mtm = MainThreadMarker::new()?;
        let store = STORE.with(|s| {
            s.borrow_mut()
                .get_or_insert_with(|| {
                    let store = unsafe { WKWebsiteDataStore::nonPersistentDataStore(mtm) };
                    crate::secure_dns::macos::configure(&store, crate::secure_dns::USER_INCOGNITO);
                    store
                })
                .clone()
        });
        let config = unsafe { WKWebViewConfiguration::new(mtm) };
        unsafe { config.setWebsiteDataStore(&store) };
        Some(config)
    }

    /// The last incognito tab closed: the store's data goes, and the next incognito tab gets a
    /// new store.
    pub fn release() {
        crate::secure_dns::clear_incognito();
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if let Some(store) = STORE.with(|s| s.borrow_mut().take()) {
            unsafe {
                let all = WKWebsiteDataStore::allWebsiteDataTypes(mtm);
                let done = RcBlock::new(|| {});
                store.removeDataOfTypes_modifiedSince_completionHandler(
                    &all,
                    &NSDate::distantPast(),
                    &done,
                );
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use mac::{configuration, release, store};

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::RefCell;

    use glib::prelude::ObjectExt;

    thread_local! {
        /// The open incognito tabs' views (main thread only, as GTK).
        static VIEWS: RefCell<Vec<glib::WeakRef<webkit2gtk::WebView>>> =
            const { RefCell::new(Vec::new()) };
    }

    /// An open incognito tab's view: a new incognito tab related to it (WebKitWebView
    /// `related-view`) shares its ephemeral context, so one jar for them all.
    pub fn related() -> Option<webkit2gtk::WebView> {
        VIEWS.with(|v| {
            let mut v = v.borrow_mut();
            v.retain(|w| w.upgrade().is_some());
            v.first().and_then(|w| w.upgrade())
        })
    }

    /// A new incognito tab's view, for the next ones to relate to.
    pub fn opened(webview: &tauri::Webview) {
        let _ = webview.with_webview(|p| {
            let view = p.inner();
            VIEWS.with(|v| v.borrow_mut().push(view.downgrade()));
        });
    }

    /// The last incognito tab closed: its context goes with its views, and the next incognito tab
    /// starts a new one.
    pub fn release() {
        VIEWS.with(|v| v.borrow_mut().clear());
        crate::secure_dns::clear_incognito();
    }
}

#[cfg(target_os = "linux")]
pub use linux::{opened, related, release};

/// Windows keeps WebView2's own incognito session (see the module note); the incognito lookups of
/// Secure DNS go.
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn release() {
    crate::secure_dns::clear_incognito();
}
