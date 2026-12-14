//! Incognito tabs share one cookie jar and site data, kept in memory only and dropped once the
//! last incognito tab closes (docs/09 §5, ADR-23; docs/superpowers/plans/2026-12-08-desktop-daily.md,
//! Task 5). On macOS wry would give every incognito webview a jar of its own, so a sign-in in one
//! incognito tab would not reach the next; here each incognito tab gets a configuration on one
//! shared non-persistent store. WebView2's InPrivate already shares one session per profile.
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

/// Linux and Windows keep their engine's own incognito session (see the module note); the
/// incognito lookups of Secure DNS go.
#[cfg(not(target_os = "macos"))]
pub fn release() {
    crate::secure_dns::clear_incognito();
}
