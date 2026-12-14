//! The site panel's facts (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 8; Android
//! `showSiteSheet`): the page's certificate where the OS gives it, and the site's cookies in the
//! tab's own jar (count, delete).
use serde::Serialize;

/// What the panel shows of the page's certificate.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Certificate {
    pub issued_to: String,
    pub issued_by: String,
    pub valid_until_ms: Option<i64>,
}

/// Whether a cookie of `domain` (".example.com" or "a.example.com") belongs to `host`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // WebKitGTK and WebView2 filter and parse themselves.
pub fn cookie_matches(domain: &str, host: &str) -> bool {
    let d = domain.trim_start_matches('.').to_ascii_lowercase();
    let h = host.to_ascii_lowercase();
    !d.is_empty() && (h == d || h.ends_with(&format!(".{d}")))
}

/// The common name of a distinguished name ("CN=a.example,O=X" → "a.example"), else the name.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))] // GTK gives the full name.
pub fn common_name(dn: &str) -> String {
    dn.split(',')
        .find_map(|part| part.trim().strip_prefix("CN="))
        .unwrap_or(dn)
        .trim()
        .to_string()
}

/// Core Foundation's absolute time (seconds since 2001) as unix ms.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // WebKitGTK and WebView2 filter and parse themselves.
pub fn cf_time_to_unix_ms(abs: f64) -> i64 {
    ((abs + 978_307_200.0) * 1000.0).round() as i64
}

/// Calls `f` once, from a callback the OS may call through an `Fn`.
type Callback<T> = Box<dyn FnOnce(T) + Send>;
struct Once<T>(std::sync::Mutex<Option<Callback<T>>>);

impl<T> Once<T> {
    fn new(f: impl FnOnce(T) + Send + 'static) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Once(std::sync::Mutex::new(Some(Box::new(f)))))
    }
    fn call(&self, value: T) {
        if let Some(f) = self.0.lock().unwrap().take() {
            f(value);
        }
    }
}

/// The certificate of the page in `webview`, or None (Windows, http, an OS that does not say).
pub fn certificate(
    webview: &tauri::Webview,
    done: impl FnOnce(Option<Certificate>) + Send + 'static,
) {
    let done = Once::new(done);
    let again = done.clone();
    let asked = webview.with_webview(move |p| {
        #[cfg(target_os = "macos")]
        done.call(unsafe { mac::certificate(p.inner() as *mut objc2::runtime::AnyObject) });
        #[cfg(target_os = "linux")]
        done.call(linux::certificate(&p.inner()));
        #[cfg(windows)]
        {
            let _ = p;
            done.call(None);
        }
    });
    if asked.is_err() {
        again.call(None);
    }
}

/// How many cookies of `host` the tab's jar holds.
pub fn cookie_count(
    webview: &tauri::Webview,
    url: String,
    done: impl FnOnce(u32) + Send + 'static,
) {
    let done = Once::new(done);
    let again = done.clone();
    let asked = webview.with_webview(move |p| {
        #[cfg(target_os = "macos")]
        unsafe {
            mac::cookies(
                p.inner() as *mut objc2::runtime::AnyObject,
                &url,
                false,
                done,
            )
        };
        #[cfg(target_os = "linux")]
        linux::cookies(&p.inner(), &url, false, done);
        #[cfg(windows)]
        windows::cookies(&p, &url, false, done);
    });
    if asked.is_err() {
        again.call(0);
    }
}

/// Deletes the cookies of `host` from the tab's jar; `done` gets how many went.
pub fn delete_cookies(
    webview: &tauri::Webview,
    url: String,
    done: impl FnOnce(u32) + Send + 'static,
) {
    let done = Once::new(done);
    let again = done.clone();
    let asked = webview.with_webview(move |p| {
        #[cfg(target_os = "macos")]
        unsafe {
            mac::cookies(
                p.inner() as *mut objc2::runtime::AnyObject,
                &url,
                true,
                done,
            )
        };
        #[cfg(target_os = "linux")]
        linux::cookies(&p.inner(), &url, true, done);
        #[cfg(windows)]
        windows::cookies(&p, &url, true, done);
    });
    if asked.is_err() {
        again.call(0);
    }
}

/// The page clears its own storage (as Android's SiteData.delete): local and session storage,
/// IndexedDB, Cache Storage, service workers.
pub const CLEAR_STORAGE: &str = "(async () => { try { localStorage.clear(); sessionStorage.clear(); } catch (e) {} try { if (indexedDB.databases) for (const d of await indexedDB.databases()) if (d.name) indexedDB.deleteDatabase(d.name); } catch (e) {} try { for (const k of await caches.keys()) await caches.delete(k); } catch (e) {} try { for (const r of await navigator.serviceWorker.getRegistrations()) await r.unregister(); } catch (e) {} })()";

#[cfg(target_os = "macos")]
fn host_of(url: &str) -> String {
    url.parse::<tauri::Url>()
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::sync::Arc;

    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSHTTPCookie, NSString};

    use super::{Certificate, Once, cf_time_to_unix_ms, cookie_matches, host_of};

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecTrustCopyCertificateChain(trust: *const c_void) -> *const c_void;
        fn SecCertificateCopySubjectSummary(cert: *const c_void) -> *const c_void;
        fn SecCertificateCopyValues(
            cert: *const c_void,
            keys: *const c_void,
            error: *mut *const c_void,
        ) -> *const c_void;
        static kSecOIDX509V1ValidityNotAfter: *const c_void;
        static kSecPropertyKeyValue: *const c_void;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, index: isize) -> *const c_void;
        fn CFArrayCreate(
            alloc: *const c_void,
            values: *const *const c_void,
            count: isize,
            callbacks: *const c_void,
        ) -> *const c_void;
        fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFNumberGetValue(number: *const c_void, kind: isize, out: *mut c_void) -> bool;
        static kCFTypeArrayCallBacks: c_void;
    }

    /// A CFString (toll-free bridged to NSString) as text; `owned` ones are released.
    unsafe fn text(cf: *const c_void, owned: bool) -> String {
        if cf.is_null() {
            return String::new();
        }
        let s = unsafe { (*(cf as *const NSString)).to_string() };
        if owned {
            unsafe { CFRelease(cf) };
        }
        s
    }

    /// The leaf certificate's name, its issuer's, and its end of validity, from the WKWebView's
    /// `serverTrust` (public Security API).
    pub unsafe fn certificate(web: *mut AnyObject) -> Option<Certificate> {
        unsafe {
            let trust: *const c_void = msg_send![web, serverTrust];
            if trust.is_null() {
                return None;
            }
            let chain = SecTrustCopyCertificateChain(trust);
            if chain.is_null() {
                return None;
            }
            let count = CFArrayGetCount(chain);
            let issuer = (count > 1).then(|| CFArrayGetValueAtIndex(chain, 1));
            let cert = (count > 0).then(|| from_chain(CFArrayGetValueAtIndex(chain, 0), issuer));
            CFRelease(chain);
            cert
        }
    }

    /// The certificate block from a chain's `leaf` and its `issuer` (SecCertificate refs).
    pub(super) unsafe fn from_chain(
        leaf: *const c_void,
        issuer: Option<*const c_void>,
    ) -> Certificate {
        unsafe {
            let issued_to = text(SecCertificateCopySubjectSummary(leaf), true);
            let issued_by = issuer
                .map(|i| text(SecCertificateCopySubjectSummary(i), true))
                .unwrap_or_default();
            let keys = [kSecOIDX509V1ValidityNotAfter];
            let wanted = CFArrayCreate(
                std::ptr::null(),
                keys.as_ptr(),
                1,
                &kCFTypeArrayCallBacks as *const c_void,
            );
            let values = SecCertificateCopyValues(leaf, wanted, std::ptr::null_mut());
            let mut until = None;
            if !values.is_null() {
                let entry = CFDictionaryGetValue(values, kSecOIDX509V1ValidityNotAfter);
                let number = if entry.is_null() {
                    std::ptr::null()
                } else {
                    CFDictionaryGetValue(entry, kSecPropertyKeyValue)
                };
                let mut abs = 0f64;
                // kCFNumberDoubleType.
                if !number.is_null() && CFNumberGetValue(number, 13, (&mut abs as *mut f64).cast())
                {
                    until = Some(cf_time_to_unix_ms(abs));
                }
                CFRelease(values);
            }
            if !wanted.is_null() {
                CFRelease(wanted);
            }
            Certificate {
                issued_to,
                issued_by,
                valid_until_ms: until,
            }
        }
    }

    /// Counts (and with `delete`, deletes) the cookies of the page's host in the WKWebView's
    /// own data store; `done` gets the count.
    pub unsafe fn cookies(web: *mut AnyObject, url: &str, delete: bool, done: Arc<Once<u32>>) {
        let host = host_of(url);
        unsafe {
            let config: *mut AnyObject = msg_send![web, configuration];
            let store: *mut AnyObject = msg_send![config, websiteDataStore];
            let jar: *mut AnyObject = msg_send![store, httpCookieStore];
            if jar.is_null() {
                done.call(0);
                return;
            }
            let jar = Retained::retain(jar).expect("cookie store");
            let inner = jar.clone();
            let got = RcBlock::new(move |all: *mut NSArray<NSHTTPCookie>| {
                let jar = &inner;
                let Some(all) = all.as_ref() else {
                    done.call(0);
                    return;
                };
                let mine: Vec<Retained<NSHTTPCookie>> = all
                    .iter()
                    .filter(|c| cookie_matches(&c.domain().to_string(), &host))
                    .collect();
                let n = mine.len() as u32;
                if !delete || mine.is_empty() {
                    done.call(n);
                    return;
                }
                let left = Arc::new(std::sync::atomic::AtomicU32::new(n));
                for c in mine {
                    let (left, done) = (left.clone(), done.clone());
                    let gone = RcBlock::new(move || {
                        if left.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                            done.call(n);
                        }
                    });
                    let _: () = msg_send![&**jar, deleteCookie: &*c, completionHandler: &*gone];
                }
            });
            let _: () = msg_send![&*jar, getAllCookies: &*got];
        }
    }

    #[cfg(test)]
    mod tests {
        use std::ffi::c_void;

        #[link(name = "Security", kind = "framework")]
        unsafe extern "C" {
            fn SecCertificateCreateWithData(
                alloc: *const c_void,
                data: *const c_void,
            ) -> *const c_void;
        }
        #[link(name = "CoreFoundation", kind = "framework")]
        unsafe extern "C" {
            fn CFDataCreate(alloc: *const c_void, bytes: *const u8, len: isize) -> *const c_void;
        }

        unsafe fn der(bytes: &[u8]) -> *const c_void {
            unsafe {
                let data = CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len() as isize);
                let cert = SecCertificateCreateWithData(std::ptr::null(), data);
                super::CFRelease(data);
                assert!(!cert.is_null(), "a DER certificate");
                cert
            }
        }

        /// The site panel's certificate block from a chain (testdata: a leaf for ct-e2e.example
        /// issued by "CT Test Issuer", valid until 6 Dec 2036 05:44:37 UTC).
        #[test]
        fn certificate_from_a_chain() {
            unsafe {
                let leaf = der(include_bytes!("testdata/site_info_leaf.der"));
                let issuer = der(include_bytes!("testdata/site_info_issuer.der"));
                let c = super::from_chain(leaf, Some(issuer));
                assert_eq!(c.issued_to, "ct-e2e.example");
                assert_eq!(c.issued_by, "CT Test Issuer");
                assert_eq!(c.valid_until_ms, Some(2_112_155_077_000));
                let alone = super::from_chain(leaf, None);
                assert_eq!(alone.issued_by, "");
                super::CFRelease(leaf);
                super::CFRelease(issuer);
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::Arc;

    use glib::prelude::*;
    use webkit2gtk::{CookieManagerExt, WebViewExt, WebsiteDataManagerExt};

    use super::{Certificate, Once, common_name};

    pub fn certificate(view: &webkit2gtk::WebView) -> Option<Certificate> {
        let (cert, _) = view.tls_info()?;
        let has = |name: &str| cert.find_property(name).is_some();
        let text = |name: &str| {
            has(name)
                .then(|| cert.property::<Option<glib::GString>>(name))
                .flatten()
                .map(|s| common_name(&s))
                .unwrap_or_default()
        };
        let until = has("not-valid-after")
            .then(|| cert.property::<Option<glib::DateTime>>("not-valid-after"))
            .flatten()
            .map(|d| d.to_unix() * 1000);
        Some(Certificate {
            issued_to: text("subject-name"),
            issued_by: text("issuer-name"),
            valid_until_ms: until,
        })
    }

    pub fn cookies(view: &webkit2gtk::WebView, url: &str, delete: bool, done: Arc<Once<u32>>) {
        let Some(manager) = view.website_data_manager().and_then(|m| m.cookie_manager()) else {
            done.call(0);
            return;
        };
        let keep = manager.clone();
        manager.cookies(url, None::<&soup::gio::Cancellable>, move |found| {
            let mut list = found.unwrap_or_default();
            let n = list.len() as u32;
            if delete {
                for c in list.iter_mut() {
                    keep.delete_cookie(c, None::<&soup::gio::Cancellable>, |_| {});
                }
            }
            done.call(n);
        });
    }
}

#[cfg(windows)]
mod windows {
    use std::sync::Arc;

    use webview2_com::GetCookiesCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
    use windows_core::{HSTRING, Interface};

    use super::Once;

    pub fn cookies(
        p: &tauri::webview::PlatformWebview,
        url: &str,
        delete: bool,
        done: Arc<Once<u32>>,
    ) {
        let manager = unsafe {
            p.controller()
                .CoreWebView2()
                .ok()
                .and_then(|c| c.cast::<ICoreWebView2_2>().ok())
                .and_then(|c| c.CookieManager().ok())
        };
        let Some(manager) = manager else {
            done.call(0);
            return;
        };
        let keep = manager.clone();
        let fallback = done.clone();
        let handler = GetCookiesCompletedHandler::create(Box::new(move |_, list| {
            let mut n = 0u32;
            if let Some(list) = list {
                unsafe {
                    let _ = list.Count(&mut n);
                    if delete {
                        for i in 0..n {
                            if let Ok(c) = list.GetValueAtIndex(i) {
                                let _ = keep.DeleteCookie(&c);
                            }
                        }
                    }
                }
            }
            done.call(n);
            Ok(())
        }));
        if unsafe { manager.GetCookies(&HSTRING::from(url), &handler) }.is_err() {
            fallback.call(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_of_the_host_and_its_parents() {
        assert!(cookie_matches(".example.com", "a.example.com"));
        assert!(cookie_matches("example.com", "example.com"));
        assert!(cookie_matches("a.example.com", "A.Example.com"));
        assert!(!cookie_matches("example.com", "badexample.com"));
        assert!(!cookie_matches("b.example.com", "a.example.com"));
        assert!(!cookie_matches("", "a.example.com"));
    }

    #[test]
    fn common_name_comes_out_of_the_dn() {
        assert_eq!(common_name("CN=a.example,O=Example Inc,C=US"), "a.example");
        assert_eq!(common_name("O=X, CN=b.example"), "b.example");
        assert_eq!(common_name("a.example"), "a.example");
    }

    #[test]
    fn cf_time_is_counted_from_2001() {
        assert_eq!(cf_time_to_unix_ms(0.0), 978_307_200_000);
        assert_eq!(cf_time_to_unix_ms(1.5), 978_307_201_500);
    }
}
