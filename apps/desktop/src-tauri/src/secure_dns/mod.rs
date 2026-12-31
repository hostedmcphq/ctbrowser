//! Secure DNS (ADR-22 stage 1, docs/09 §10.4; docs/superpowers/plans/2026-12-09-desktop-features.md,
//! Tasks 5 and 6): pages look sites up over DNS over HTTPS through a CONNECT proxy on 127.0.0.1,
//! as on Android and iOS. One proxy and one token for the app's life; the resolver and Only use
//! Secure DNS are swapped when Settings change. Off, the proxy (if it ever started) passes names to
//! the system's DNS.
pub mod dns;
pub mod doh;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod proxy;
#[cfg(windows)]
pub mod windows;

use std::net::{IpAddr, ToSocketAddrs};
use std::sync::{Arc, OnceLock, RwLock};

use doh::Doh;
use proxy::Proxy;

/// The proxy's 407 realm (Android `SecureDnsProxy.REALM`).
pub const REALM: &str = "CTBrowser Secure DNS";
/// Proxy users: which cache a lookup uses.
pub const USER_NORMAL: &str = "tab";
pub const USER_INCOGNITO: &str = "incognito";

/// Resolvers offered in Settings (Android `DOH_RESOLVERS`): id, name, addresses. By IP, so no
/// plain DNS is needed first; Google by name.
pub const RESOLVERS: [(&str, &str, &[&str]); 4] = [
    (
        "cloudflare",
        "Cloudflare",
        &["https://1.1.1.1/dns-query", "https://1.0.0.1/dns-query"],
    ),
    (
        "quad9",
        "Quad9",
        &[
            "https://9.9.9.9/dns-query",
            "https://149.112.112.112/dns-query",
        ],
    ),
    (
        "adguard",
        "AdGuard",
        &[
            "https://94.140.14.14/dns-query",
            "https://94.140.15.15/dns-query",
        ],
    ),
    ("google", "Google", &["https://dns.google/dns-query"]),
];

/// The addresses of a Settings choice (a resolver id or an https:// address); None for off.
pub fn urls_for(choice: &str) -> Option<Vec<String>> {
    if let Some((_, _, urls)) = RESOLVERS.iter().find(|(id, _, _)| *id == choice) {
        return Some(urls.iter().map(|u| u.to_string()).collect());
    }
    choice
        .starts_with("https://")
        .then(|| vec![choice.to_string()])
}

#[derive(Default)]
struct State {
    doh: Option<Arc<Doh>>,
    strict: bool,
}

static STATE: RwLock<State> = RwLock::new(State {
    doh: None,
    strict: false,
});
static PROXY: OnceLock<Option<Proxy>> = OnceLock::new();

/// 18 random bytes for this run, base64url: the proxy's password.
pub fn token() -> &'static str {
    static TOKEN: OnceLock<String> = OnceLock::new();
    TOKEN.get_or_init(|| {
        use base64::Engine;
        let mut bytes = [0u8; 18];
        getrandom::fill(&mut bytes).expect("the OS's random numbers");
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    })
}

fn proxy() -> Option<&'static Proxy> {
    PROXY
        .get_or_init(
            || match Proxy::start(token().to_string(), Arc::new(resolve)) {
                Ok(p) => Some(p),
                Err(e) => {
                    eprintln!("Secure DNS proxy did not start: {e}");
                    None
                }
            },
        )
        .as_ref()
}

/// Settings' choice: off, a resolver id or an https:// address, and Only use Secure DNS. Returns
/// the proxy's port while Secure DNS is on.
pub fn apply(choice: &str, strict: bool) -> Option<u16> {
    let urls = urls_for(choice);
    {
        let mut state = STATE.write().unwrap();
        state.doh = urls.map(|u| Arc::new(Doh::new(u, doh::https)));
        state.strict = strict;
    }
    if !active() {
        return None;
    }
    proxy().map(Proxy::port)
}

/// Why the proxy had no address for a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfound {
    /// Neither the resolver nor the system's DNS knows it: the site does not exist.
    Missing,
    /// Only use Secure DNS is on and the resolver gave no address: the resolver may be what failed.
    Unanswered,
}

/// Names the proxy could not look up, why, and when (the status page's kind).
static FAILED: std::sync::Mutex<Vec<(String, Unfound, std::time::Instant)>> =
    std::sync::Mutex::new(Vec::new());
const FAILED_FOR: std::time::Duration = std::time::Duration::from_secs(30);

fn note_unfound_at(host: &str, why: Unfound, at: std::time::Instant) {
    let host = host.to_ascii_lowercase();
    let mut failed = FAILED.lock().unwrap();
    failed.retain(|(h, _, t)| *h != host && at.saturating_duration_since(*t) < FAILED_FOR);
    failed.push((host, why, at));
}

fn unfound_within(host: &str, now: std::time::Instant) -> Option<Unfound> {
    let host = host.to_ascii_lowercase();
    FAILED
        .lock()
        .unwrap()
        .iter()
        .find(|(h, _, t)| *h == host && now.saturating_duration_since(*t) < FAILED_FOR)
        .map(|(_, why, _)| *why)
}

/// The proxy found no address for `host`.
pub fn note_unfound(host: &str) {
    let why = if STATE.read().unwrap().strict {
        Unfound::Unanswered
    } else {
        Unfound::Missing
    };
    note_unfound_at(host, why, std::time::Instant::now());
}

/// Why the proxy's lookup for `host` failed in the last 30 s.
pub fn unfound(host: &str) -> Option<Unfound> {
    unfound_within(host, std::time::Instant::now())
}

/// Whether pages are looked up over DNS over HTTPS now.
pub fn active() -> bool {
    STATE.read().unwrap().doh.is_some()
}

/// The proxy's port while Secure DNS is on.
pub fn port() -> Option<u16> {
    if active() {
        PROXY.get()?.as_ref().map(Proxy::port)
    } else {
        None
    }
}

/// Tunnels opened so far (e2e).
#[cfg_attr(not(feature = "e2e"), allow(dead_code))]
pub fn connections() -> u64 {
    PROXY
        .get()
        .and_then(Option::as_ref)
        .map_or(0, Proxy::connections)
}

/// The last incognito tab closed: the incognito lookups go too.
pub fn clear_incognito() {
    FAILED.lock().unwrap().clear();
    if let Some(doh) = &STATE.read().unwrap().doh {
        doh.clear_incognito();
    }
}

/// The app starts or Settings changed (main thread): Secure DNS as the settings say, and the
/// webviews follow. Before the first page, so no name leaks to the network's DNS at start.
pub fn apply_settings(app: &tauri::AppHandle) {
    let Ok(s) = ct_core::api::settings::get_settings() else {
        return;
    };
    apply(&s.secure_dns, s.secure_dns_strict);
    #[cfg(target_os = "macos")]
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        let store = unsafe { objc2_web_kit::WKWebsiteDataStore::defaultDataStore(mtm) };
        macos::configure(&store, USER_NORMAL);
        // The active profile's store; another profile's gets the setting when it opens.
        macos::configure(&crate::profiles::web_store(mtm), USER_NORMAL);
        if let Some(store) = crate::incognito::store() {
            macos::configure(&store, USER_INCOGNITO);
        }
    }
    #[cfg(target_os = "linux")]
    {
        use tauri::Manager;
        for webview in app.state::<crate::tabs::Tabs>().page_webviews(app) {
            let _ = webview.with_webview(|p| linux::configure(&p.inner()));
        }
    }
    #[cfg(windows)]
    if let Ok(data) = crate::core::folder(app) {
        windows::remember(&data, &s.secure_dns, s.secure_dns_strict);
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    let _ = app;
}

/// `builder` with the arguments every webview of the run starts with. Windows only: WebView2 makes
/// no webview on a data folder that is already open with other arguments (secure_dns/windows.rs).
pub fn with_arguments(
    app: &tauri::AppHandle,
    builder: tauri::webview::WebviewBuilder<tauri::Wry>,
) -> tauri::webview::WebviewBuilder<tauri::Wry> {
    #[cfg(windows)]
    if let Ok(data) = crate::core::folder(app) {
        return builder.additional_browser_args(&windows::browser_args(&data));
    }
    let _ = app;
    builder
}

/// A new page webview: on Linux its proxy and its answer to the proxy's 407, on Windows that
/// answer (macOS sets both on the data store).
pub fn configure_page(webview: &tauri::Webview, incognito: bool) {
    #[cfg(target_os = "linux")]
    let _ = webview.with_webview(move |p| {
        let view = p.inner();
        linux::configure(&view);
        linux::answer_proxy(&view, incognito);
    });
    #[cfg(windows)]
    let _ = webview.with_webview(move |p| unsafe {
        if let Ok(core) = p.controller().CoreWebView2() {
            windows::answer_proxy(&core, incognito);
        }
    });
    #[cfg(target_os = "macos")]
    let _ = (webview, incognito);
}

/// Whether a saved change waits for the next start (Windows only).
pub fn needs_restart() -> bool {
    #[cfg(windows)]
    return windows::needs_restart();
    #[cfg(not(windows))]
    false
}

fn resolve(host: &str, incognito: bool) -> Vec<IpAddr> {
    let (doh, strict) = {
        let state = STATE.read().unwrap();
        (state.doh.clone(), state.strict)
    };
    resolve_with(host, incognito, doh.as_deref(), strict, system)
}

fn system(host: &str) -> Vec<IpAddr> {
    (host.trim_end_matches('.'), 0)
        .to_socket_addrs()
        .map(|a| a.map(|s| s.ip()).collect())
        .unwrap_or_default()
}

/// An address is itself; else DoH; when every resolver failed, the system's DNS unless Only use
/// Secure DNS is on (docs/09 §10.2). With Secure DNS off, the system's DNS.
pub fn resolve_with(
    host: &str,
    incognito: bool,
    doh: Option<&Doh>,
    strict: bool,
    system: impl Fn(&str) -> Vec<IpAddr>,
) -> Vec<IpAddr> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return vec![ip];
    }
    let Some(doh) = doh else {
        return system(host);
    };
    let found = doh.lookup(host, incognito);
    if !found.is_empty() || strict {
        return found;
    }
    system(host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::IpAddr;

    #[test]
    fn lookup_failures_are_remembered_for_30_seconds() {
        let now = std::time::Instant::now();
        let later = |s| now + std::time::Duration::from_secs(s);
        note_unfound_at("failed.example", Unfound::Unanswered, now);
        assert_eq!(
            unfound_within("failed.example", later(29)),
            Some(Unfound::Unanswered)
        );
        assert_eq!(unfound_within("failed.example", later(31)), None);
        assert_eq!(unfound_within("other.example", now), None);
        assert_eq!(
            unfound("FAILED.example"),
            Some(Unfound::Unanswered),
            "names are compared without case"
        );
        note_unfound_at("failed.example", Unfound::Missing, later(1));
        assert_eq!(
            unfound_within("failed.example", later(2)),
            Some(Unfound::Missing),
            "the last reason counts"
        );
    }

    #[test]
    fn urls_follow_android_resolvers() {
        assert_eq!(
            urls_for("cloudflare").unwrap(),
            ["https://1.1.1.1/dns-query", "https://1.0.0.1/dns-query"]
        );
        assert_eq!(
            urls_for("google").unwrap(),
            ["https://dns.google/dns-query"]
        );
        assert_eq!(
            urls_for("https://dns.example/q").unwrap(),
            ["https://dns.example/q"]
        );
        assert_eq!(urls_for("off"), None);
        assert_eq!(urls_for("http://dns.example/q"), None);
    }

    #[test]
    fn resolve_falls_back_only_when_not_strict() {
        let doh = doh::Doh::new(vec!["https://down.example/q".into()], |_, _| {
            Err("offline".into())
        });
        let system = |_: &str| vec!["198.51.100.1".parse::<IpAddr>().unwrap()];
        assert_eq!(
            resolve_with("a.example", false, Some(&doh), true, system),
            Vec::<IpAddr>::new()
        );
        assert_eq!(
            resolve_with("a.example", false, Some(&doh), false, system).len(),
            1
        );
        assert_eq!(
            resolve_with("a.example", false, None, true, system).len(),
            1,
            "off: the system's DNS"
        );
        assert_eq!(
            resolve_with("[::1]", false, Some(&doh), true, system),
            ["::1".parse::<IpAddr>().unwrap()]
        );
    }
}
