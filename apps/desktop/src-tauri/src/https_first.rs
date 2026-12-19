//! Always use secure connections (HTTPS-first, docs/09 §11.4; Android TabWebViews `upgrade` and
//! `httpsFailed`): an http address of a public site is tried over https first. The tab remembers
//! the http address as its try; when the try fails, the status page warns before the page loads
//! without encryption.
use std::sync::Mutex;

use tauri::Url;

use crate::problem::Kind;

/// Each tab's try: the http address whose https form the tab is loading.
static TRIES: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
/// The sites the person continued to without https, until the app quits.
static ALLOWED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Names that are never out on the internet (Android `LOCAL_SUFFIXES`).
const LOCAL_SUFFIXES: [&str; 6] = [
    ".local",
    ".localhost",
    ".internal",
    ".lan",
    ".home.arpa",
    ".test",
];

/// e2e: every host and port counts, so the fixture (plain http on a port of this computer) can
/// stand in for a site without https.
#[cfg(feature = "e2e")]
static ANY_HOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "e2e")]
pub fn any_host(on: bool) {
    ANY_HOST.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn every_host() -> bool {
    #[cfg(feature = "e2e")]
    return ANY_HOST.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(feature = "e2e"))]
    false
}

/// A host out on the internet (Android `publicHost`): it has a dot, is no IP address and no
/// local name.
fn public_host(host: &str) -> bool {
    host.contains('.')
        && !host.contains(':')
        && !host.chars().all(|c| c.is_ascii_digit() || c == '.')
        && !LOCAL_SUFFIXES.iter().any(|s| host.ends_with(s))
}

fn host(url: &str) -> Option<String> {
    url.parse::<Url>()
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

/// The https form of an http address on the default port whose host is public and whose site
/// was not let through; else `None`.
pub fn upgrade(url: &str) -> Option<String> {
    let rest = url
        .get(..7)
        .filter(|scheme| scheme.eq_ignore_ascii_case("http://"))
        .map(|_| &url[7..])?;
    let parsed = url.parse::<Url>().ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if !every_host() && (parsed.port().is_some() || !public_host(&host)) {
        return None;
    }
    let site = ct_core::domain::url::registrable_domain(url)?;
    if ALLOWED.lock().unwrap().contains(&site) {
        return None;
    }
    Some(format!("https://{rest}"))
}

/// Whether Settings has Always use secure connections on.
fn on() -> bool {
    ct_core::api::settings::get_settings().is_ok_and(|s| s.https_first)
}

/// Tab `tab` is about to load `url`: with the setting on and an address `upgrade` takes, the
/// tab's try begins and this is the https address to load instead.
pub fn start(tab: u32, url: &str) -> Option<String> {
    if !on() {
        return None;
    }
    let secure = upgrade(url)?;
    begin(tab, url);
    Some(secure)
}

/// Tab `tab` loads the https form of `original`.
pub fn begin(tab: u32, original: &str) {
    let mut tries = TRIES.lock().unwrap();
    tries.retain(|(id, _)| *id != tab);
    tries.push((tab, original.to_string()));
}

/// Tab `tab` finished loading `url`. When that is the https page of its try, the try ended well.
/// (The http load an upgrade dropped finishes too, on Linux: it ends nothing.)
pub fn landed(tab: u32, url: &str) {
    if url.starts_with("https://") {
        TRIES
            .lock()
            .unwrap()
            .retain(|(id, original)| *id != tab || host(original) != host(url));
    }
}

/// Tab `tab` is gone.
pub fn forget(tab: u32) {
    TRIES.lock().unwrap().retain(|(id, _)| *id != tab);
}

/// Tab `tab` failed to load `url`. The http address it tried over https, when `url` is that try
/// (https on the same host): the site has no working https. Being offline or a name that is not
/// found says nothing about the site (Android's `offline`), so the try stays.
pub fn failed(tab: u32, url: &str, kind: Kind) -> Option<String> {
    if matches!(kind, Kind::Offline | Kind::NotFound | Kind::SecureDns)
        || !url.starts_with("https://")
    {
        return None;
    }
    let mut tries = TRIES.lock().unwrap();
    let at = tries
        .iter()
        .position(|(id, original)| *id == tab && host(original) == host(url))?;
    Some(tries.remove(at).1)
}

/// The main frame of tab `tab` moves on to `url` by a link, a script or a redirect. The http
/// address it tried, when the https page sends it back to http on the same host: the site has no
/// working https. A move to another host ends the try.
pub fn sent_back(tab: u32, url: &str) -> Option<String> {
    let mut tries = TRIES.lock().unwrap();
    let at = tries.iter().position(|(id, _)| *id == tab)?;
    if host(&tries[at].1) != host(url) {
        tries.remove(at);
        return None;
    }
    if !url.starts_with("http://") {
        return None;
    }
    Some(tries.remove(at).1)
}

/// Another profile opens: the sites the person let through were the old one's.
pub fn forget_allowed() {
    ALLOWED.lock().unwrap().clear();
}

/// The person continued to `url`'s site without https: http for that site until the app quits.
pub fn allow(url: &str) {
    if let Some(site) = ct_core::domain::url::registrable_domain(url) {
        let mut allowed = ALLOWED.lock().unwrap();
        if !allowed.contains(&site) {
            allowed.push(site);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problem::Kind;

    #[test]
    fn only_public_http_on_the_default_port_is_upgraded() {
        assert_eq!(
            upgrade("http://news.example/a?b#c").as_deref(),
            Some("https://news.example/a?b#c")
        );
        for no in [
            "https://news.example/",
            "http://news.example:8080/",
            "http://192.168.1.1/",
            "http://[::1]/",
            "http://printer/",
            "http://nas.local/",
            "http://app.test/",
            "http://x.home.arpa/",
            "http://dev.localhost/",
            "ftp://news.example/",
            "about:blank",
        ] {
            assert_eq!(upgrade(no), None, "{no}");
        }
    }

    #[test]
    fn a_site_let_through_stays_on_http() {
        assert!(upgrade("http://through.example/").is_some());
        allow("http://m.through.example/");
        assert_eq!(upgrade("http://through.example/"), None);
        assert_eq!(upgrade("http://www.through.example/x"), None);
        assert!(upgrade("http://other.example/").is_some());
    }

    #[test]
    fn a_failed_try_names_the_http_address() {
        begin(7, "http://news.example/a");
        assert_eq!(failed(8, "https://news.example/a", Kind::Refused), None);
        assert_eq!(failed(7, "https://other.example/a", Kind::Refused), None);
        assert_eq!(failed(7, "https://news.example/a", Kind::Offline), None);
        assert_eq!(failed(7, "https://news.example/a", Kind::NotFound), None);
        assert_eq!(failed(7, "http://news.example/a", Kind::Refused), None);
        assert_eq!(
            failed(7, "https://news.example/a", Kind::Refused).as_deref(),
            Some("http://news.example/a")
        );
        assert_eq!(failed(7, "https://news.example/a", Kind::Refused), None);
    }

    #[test]
    fn a_certificate_that_does_not_fit_fails_the_try() {
        begin(17, "http://cert.example/");
        assert_eq!(
            failed(17, "https://cert.example/", Kind::Certificate).as_deref(),
            Some("http://cert.example/")
        );
    }

    #[test]
    fn a_page_that_loaded_ends_the_try() {
        begin(27, "http://news.example/a");
        landed(27, "https://news.example/a");
        assert_eq!(failed(27, "https://news.example/a", Kind::Refused), None);
        // The http load the upgrade dropped ends nothing.
        begin(28, "http://news.example/a");
        landed(28, "http://news.example/a");
        assert!(failed(28, "https://news.example/a", Kind::Refused).is_some());
    }

    #[test]
    fn a_closed_tab_has_no_try() {
        begin(37, "http://news.example/a");
        forget(37);
        assert_eq!(failed(37, "https://news.example/a", Kind::Refused), None);
    }

    #[test]
    fn https_sending_the_tab_back_to_http_fails_the_try() {
        begin(47, "http://back.example/a");
        // Still the https try, and a move to another site, are not the site sending back.
        assert_eq!(sent_back(47, "https://back.example/a"), None);
        assert_eq!(
            sent_back(47, "http://back.example/b").as_deref(),
            Some("http://back.example/a")
        );
        assert_eq!(sent_back(47, "http://back.example/b"), None);
        begin(48, "http://back.example/a");
        assert_eq!(sent_back(48, "https://elsewhere.example/"), None);
        assert_eq!(sent_back(48, "http://back.example/b"), None);
    }
}
