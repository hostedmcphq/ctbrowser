//! macOS: the page webviews' data stores send their traffic through the Secure DNS proxy (WebKit
//! `proxyConfigurations`, macOS 14; Network.framework's HTTP CONNECT proxy with this run's
//! credentials), or straight out while it is off. WebKit tunnels http:// pages with CONNECT too
//! (docs/09 §10.4, as on iOS). Main thread.
use std::ffi::{CString, c_char};

use objc2::msg_send;
use objc2::rc::Retained;
use objc2_foundation::{NSArray, NSObject, NSString};
use objc2_web_kit::WKWebsiteDataStore;

type NwObject = *mut NSObject;

#[link(name = "Network", kind = "framework")]
unsafe extern "C" {
    fn nw_endpoint_create_host(host: *const c_char, port: *const c_char) -> NwObject;
    fn nw_proxy_config_create_http_connect(endpoint: NwObject, tls: NwObject) -> NwObject;
    fn nw_proxy_config_set_username_and_password(
        config: NwObject,
        username: *const c_char,
        password: *const c_char,
    );
    fn nw_proxy_config_add_excluded_domain(config: NwObject, domain: *const c_char);
}

/// The proxy on 127.0.0.1:`port` for `user` (tab or incognito: which lookup cache).
fn config(port: u16, user: &str) -> Option<Retained<NSObject>> {
    let c = |s: &str| CString::new(s).ok();
    let (host, port, user, password) = (
        c("127.0.0.1")?,
        c(&port.to_string())?,
        c(user)?,
        c(super::token())?,
    );
    // The nw_*_create functions return objects the caller owns (+1).
    unsafe {
        let endpoint = Retained::from_raw(nw_endpoint_create_host(host.as_ptr(), port.as_ptr()))?;
        let config = Retained::from_raw(nw_proxy_config_create_http_connect(
            Retained::as_ptr(&endpoint).cast_mut(),
            std::ptr::null_mut(),
        ))?;
        let raw = Retained::as_ptr(&config).cast_mut();
        nw_proxy_config_set_username_and_password(raw, user.as_ptr(), password.as_ptr());
        for domain in ["localhost", "127.0.0.1", "::1"] {
            let domain = c(domain)?;
            nw_proxy_config_add_excluded_domain(raw, domain.as_ptr());
        }
        Some(config)
    }
}

/// `store` goes through the proxy as `user` while Secure DNS is on, else straight out.
pub fn configure(store: &WKWebsiteDataStore, user: &str) {
    let list: Retained<NSArray<NSObject>> = match super::port().and_then(|p| config(p, user)) {
        Some(config) => NSArray::from_retained_slice(&[config]),
        None => NSArray::new(),
    };
    // objc2-web-kit 0.3 has no binding for this property (macOS 14); wry sets it the same way.
    let key = NSString::from_str("proxyConfigurations");
    unsafe {
        let _: () = msg_send![store, setValue: &*list, forKey: &*key];
    }
}
