//! View page source (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 11; Android
//! ViewSource.kt): the page fetched again, as the site sends it, with the cookies, User-Agent and
//! languages of the page it came from.

use std::sync::mpsc;
use std::time::Duration;

use tauri::webview::cookie::Cookie;
use tauri::{Url, Webview};

use crate::fetch::{self, Source};

/// What View page source accepts (Android's).
const ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// The source of `url` as the page in `webview` would get it (blocking: call it off the main
/// thread). Without a webview it goes with no cookies and the OS client's own User-Agent.
pub fn fetch(webview: Option<&Webview>, url: &str) -> Result<Source, String> {
    let (agent, languages) = webview.and_then(identity).unwrap_or_default();
    let jar = webview.and_then(|w| w.cookies().ok()).unwrap_or_default();
    let (agent, languages) = (clean(agent), clean(languages));
    let mut headers = vec![("Accept", ACCEPT)];
    if let Some(a) = agent.as_deref() {
        headers.push(("User-Agent", a));
    }
    if let Some(l) = languages.as_deref() {
        headers.push(("Accept-Language", l));
    }
    fetch::page(url, &headers, |at| fetch::cookie_header(&pairs(&jar, at)))
}

/// The page's User-Agent and languages (`navigator`); None when it does not answer in 2 s.
fn identity(webview: &Webview) -> Option<(String, String)> {
    let (tx, rx) = mpsc::channel();
    webview
        .eval_with_callback(
            "JSON.stringify([String(navigator.userAgent), (navigator.languages || []).join(', ')])",
            move |answer| {
                let _ = tx.send(answer);
            },
        )
        .ok()?;
    let answer = rx.recv_timeout(Duration::from_secs(2)).ok()?;
    let text: String = serde_json::from_str(answer.trim()).ok()?;
    let [agent, languages]: [String; 2] = serde_json::from_str(&text).ok()?;
    Some((agent, languages))
}

/// A header value the page gave, unless it is empty or holds a control character (a line break
/// would add a header of the page's own).
fn clean(value: String) -> Option<String> {
    let value = value.trim().to_string();
    (!value.is_empty() && !value.chars().any(char::is_control)).then_some(value)
}

/// The name and value of each unexpired cookie of `jar` that goes with a request to `url`.
pub fn pairs(jar: &[Cookie<'static>], url: &str) -> Vec<(String, String)> {
    let Ok(url) = Url::parse(url) else {
        return Vec::new();
    };
    let now = tauri::webview::cookie::time::OffsetDateTime::now_utc();
    jar.iter()
        .filter(|c| c.expires_datetime().is_none_or(|e| e > now))
        .filter(|c| goes_with(c, &url))
        .map(|c| (c.name().to_string(), c.value().to_string()))
        .collect()
}

/// Whether cookie `c` goes with a request to `url` (`sends`).
pub fn goes_with(c: &Cookie<'_>, url: &Url) -> bool {
    sends(
        c.domain().unwrap_or_default(),
        c.path().unwrap_or_default(),
        c.secure().unwrap_or(false),
        url,
    )
}

/// Whether a cookie of `domain` and `path`, `secure` or not, goes with a request to `url` (RFC 6265
/// 5.1.3 and 5.1.4). The engines do not say which cookies are host-only, so each goes to its
/// domain's subdomains too.
pub fn sends(domain: &str, path: &str, secure: bool, url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let in_domain = !domain.is_empty() && (host == domain || host.ends_with(&format!(".{domain}")));
    let path = if path.is_empty() { "/" } else { path };
    let at = url.path();
    let in_path = at == path
        || (at.starts_with(path) && (path.ends_with('/') || at[path.len()..].starts_with('/')));
    in_domain && in_path && (!secure || url.scheme() == "https")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::Url;
    use tauri::webview::cookie::Cookie;

    fn url(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn a_cookie_goes_to_its_domain_and_below() {
        let at = url("https://www.example.com/a/b");
        assert!(sends("www.example.com", "/", false, &at));
        assert!(sends("example.com", "/", false, &at));
        assert!(sends(".example.com", "/", false, &at));
        assert!(sends("EXAMPLE.com", "/", false, &at));
        assert!(!sends("other.com", "/", false, &at));
        assert!(!sends("ample.com", "/", false, &at));
        assert!(!sends("shop.example.com", "/", false, &at));
        assert!(!sends("", "/", false, &at));
    }

    #[test]
    fn a_cookie_goes_to_its_path_and_below() {
        let at = url("https://example.com/docs/page");
        assert!(sends("example.com", "/docs", false, &at));
        assert!(sends("example.com", "/docs/", false, &at));
        assert!(sends("example.com", "", false, &at));
        assert!(!sends("example.com", "/doc", false, &at));
        assert!(!sends("example.com", "/other", false, &at));
    }

    #[test]
    fn a_secure_cookie_goes_over_https_only() {
        assert!(sends(
            "example.com",
            "/",
            true,
            &url("https://example.com/")
        ));
        assert!(!sends(
            "example.com",
            "/",
            true,
            &url("http://example.com/")
        ));
    }

    #[test]
    fn pairs_keep_the_cookies_for_the_address() {
        let jar = vec![
            Cookie::build(("a", "1"))
                .domain("example.com")
                .path("/")
                .build(),
            Cookie::build(("b", "2"))
                .domain("other.com")
                .path("/")
                .build(),
            Cookie::build(("c", "3"))
                .domain("example.com")
                .path("/")
                .expires(tauri::webview::cookie::time::OffsetDateTime::UNIX_EPOCH)
                .build(),
        ];
        assert_eq!(
            pairs(&jar, "https://example.com/x"),
            vec![("a".to_string(), "1".to_string())]
        );
        assert!(pairs(&jar, "not an address").is_empty());
    }

    #[test]
    fn header_values_from_a_page_hold_no_line_breaks() {
        assert_eq!(
            clean("Mozilla/5.0 (X)".into()),
            Some("Mozilla/5.0 (X)".into())
        );
        assert_eq!(clean("a\r\nX-Evil: 1".into()), None);
        assert_eq!(clean("  ".into()), None);
    }
}
