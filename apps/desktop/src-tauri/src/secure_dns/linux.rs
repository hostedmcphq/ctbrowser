//! Linux: each page webview's data manager sends https:// through the Secure DNS proxy, and the
//! webview answers the proxy's 407 with this run's credentials (WebKitGTK's `authenticate` for a
//! proxy request). http:// stays direct: libsoup would send it to an HTTP proxy as a plain
//! request, which the proxy does not take (as Android, docs/09 §10.4). Main thread.
use webkit2gtk::{
    AuthenticationRequestExt, Credential, CredentialPersistence, NetworkProxyMode,
    NetworkProxySettings, WebViewExt, WebsiteDataManagerExt,
};

use super::{REALM, USER_INCOGNITO, USER_NORMAL};

/// The proxy port a data manager was last given (GObject data on it).
const PROXY_KEY: &str = "ct-proxy";

/// Proxy settings for `view` as Secure DNS is now. Only a change is set: WebKitGTK drops the
/// session's connections on every new setting, and with them every load and download of the
/// profile's other tabs.
pub fn configure(view: &webkit2gtk::WebView) {
    use glib::prelude::ObjectExt;
    let Some(manager) = view.website_data_manager() else {
        return;
    };
    let port = super::port();
    // SAFETY: the key holds an Option<u16> only, here.
    let set = unsafe { manager.data::<Option<u16>>(PROXY_KEY) }.map(|p| unsafe { *p.as_ref() });
    if set == Some(port) {
        return;
    }
    unsafe { manager.set_data(PROXY_KEY, port) };
    match port {
        Some(port) => {
            let mut settings = NetworkProxySettings::new(None, &["localhost", "127.0.0.1", "::1"]);
            settings.add_proxy_for_scheme("https", &format!("http://127.0.0.1:{port}"));
            manager.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut settings));
        }
        None => manager.set_network_proxy_settings(NetworkProxyMode::Default, None),
    }
}

/// Once per page webview: the proxy's 407 gets the run's credentials; any other sign-in is left
/// to the page.
pub fn answer_proxy(view: &webkit2gtk::WebView, incognito: bool) {
    view.connect_authenticate(move |_, request| {
        if !request.is_for_proxy() || request.realm().as_deref() != Some(REALM) {
            return false;
        }
        let user = if incognito {
            USER_INCOGNITO
        } else {
            USER_NORMAL
        };
        let credential = Credential::new(user, super::token(), CredentialPersistence::ForSession);
        // webkit2gtk 3.1 has no safe binding for this call.
        use glib::translate::ToGlibPtr;
        let request: *mut webkit2gtk_sys::WebKitAuthenticationRequest = request.to_glib_none().0;
        let credential: *const webkit2gtk_sys::WebKitCredential = credential.to_glib_none().0;
        unsafe {
            webkit2gtk_sys::webkit_authentication_request_authenticate(
                request,
                credential.cast_mut(),
            );
        }
        true
    });
}
