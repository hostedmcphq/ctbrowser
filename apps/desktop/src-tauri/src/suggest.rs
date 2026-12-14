//! Omnibox suggestions (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 6; Android
//! Suggestions.kt, Trending.kt): history and bookmarks from the core, the search engine's
//! suggestions, trending searches of the person's country, and a web address on the clipboard.
//! Nothing reaches the network for an incognito tab or with its switch off; what does goes through
//! Secure DNS while it is on (fetch.rs).

/// The search engine's suggestion address for `text`, or None for incognito (the core already
/// says None when Search suggestions is off or the text is too short).
pub fn remote_url(core_url: Option<String>, incognito: bool) -> Option<String> {
    core_url.filter(|_| !incognito)
}

/// Trending terms from `/api/trending`'s answer (Android `Trending.parse`): trimmed, none empty,
/// repeated, longer than 100 or with control characters; at most 6.
pub fn parse_trending(json: &str) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for term in v["terms"].as_array().into_iter().flatten() {
        let Some(t) = term.as_str().map(str::trim) else {
            continue;
        };
        if t.is_empty() || t.chars().count() > 100 || t.chars().any(char::is_control) {
            continue;
        }
        if !out.iter().any(|o| o == t) {
            out.push(t.to_string());
        }
        if out.len() >= 6 {
            break;
        }
    }
    out
}

/// Whether a list asked for `cached_geo` at `fetched_ms` must be asked again for `geo` at `now_ms`
/// (Android `Trending.stale`): older than 6 h, another country, or it was empty.
pub fn trending_stale(
    fetched_ms: i64,
    now_ms: i64,
    cached_geo: &str,
    geo: &str,
    empty: bool,
) -> bool {
    empty || cached_geo != geo || now_ms - fetched_ms > 6 * 3_600_000
}

/// A web address alone on the clipboard, for "Link you copied"; None for anything else.
pub fn web_link(text: &str) -> Option<String> {
    let t = text.trim();
    if t.len() > 2048 || t.chars().any(char::is_whitespace) {
        return None;
    }
    let u = url::Url::parse(t).ok()?;
    (matches!(u.scheme(), "http" | "https") && u.host_str().is_some_and(|h| !h.is_empty()))
        .then(|| t.to_string())
}

/// e2e: the engine's and ctbrowser.com's addresses are the fixture server's.
fn mapped(url: &str) -> String {
    #[cfg(feature = "e2e")]
    if let Some(base) = crate::e2e::fixture_base() {
        for origin in ["https://duckduckgo.com/", "https://ctbrowser.com/"] {
            if let Some(rest) = url.strip_prefix(origin) {
                return format!("{base}/{rest}");
            }
        }
    }
    url.to_string()
}

/// The search engine's suggestions for `text` (empty for incognito, with Search suggestions off,
/// or on any failure). Blocking.
pub fn remote(text: &str, incognito: bool) -> Vec<String> {
    let Some(url) = remote_url(
        ct_core::api::omnibox::suggest_request_url(text.into()),
        incognito,
    ) else {
        return Vec::new();
    };
    match crate::fetch::get_within(&mapped(&url), &[], std::time::Duration::from_secs(3)) {
        Ok(r) if r.status == 200 && r.body.len() <= 64 * 1024 => {
            ct_core::api::omnibox::parse_remote_suggestions(String::from_utf8_lossy(&r.body).into())
        }
        _ => Vec::new(),
    }
}

/// Trending searches for country `geo` (two letters, or "" for the server to guess), cached 6 h;
/// empty with Trending searches off. Blocking.
pub fn trending(geo: &str) -> Vec<String> {
    use std::sync::Mutex;
    static CACHE: Mutex<Option<(i64, String, Vec<String>)>> = Mutex::new(None);
    if !ct_core::api::settings::get_settings().is_ok_and(|s| s.trending) {
        return Vec::new();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    if let Some((at, cached_geo, terms)) = CACHE.lock().unwrap().as_ref()
        && !trending_stale(*at, now, cached_geo, geo, terms.is_empty())
    {
        return terms.clone();
    }
    let url = if geo.is_empty() {
        "https://ctbrowser.com/api/trending".to_string()
    } else {
        format!("https://ctbrowser.com/api/trending?geo={geo}")
    };
    let terms =
        match crate::fetch::get_within(&mapped(&url), &[], std::time::Duration::from_secs(4)) {
            Ok(r) if r.status == 200 && r.body.len() <= 16 * 1024 => {
                parse_trending(&String::from_utf8_lossy(&r.body))
            }
            _ => Vec::new(),
        };
    *CACHE.lock().unwrap() = Some((now, geo.to_string(), terms.clone()));
    terms
}

/// The clipboard's text, through the OS (main thread).
pub fn clipboard_text() -> Option<String> {
    os_clipboard()
}

#[cfg(target_os = "macos")]
fn os_clipboard() -> Option<String> {
    use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
    let board = NSPasteboard::generalPasteboard();
    unsafe { board.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string())
}

#[cfg(target_os = "linux")]
fn os_clipboard() -> Option<String> {
    let board = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
    board.wait_for_text().map(|s| s.to_string())
}

#[cfg(windows)]
fn os_clipboard() -> Option<String> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        OpenClipboard(None).ok()?;
        let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|h: HANDLE| {
            let global = HGLOBAL(h.0);
            let p = GlobalLock(global) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0;
            while *p.add(len) != 0 && len < 4096 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(global);
            Some(s)
        });
        let _ = CloseClipboard();
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_off_when_incognito_or_switch_off() {
        let url = Some("https://duckduckgo.com/ac/?q=ab".to_string());
        assert_eq!(remote_url(url.clone(), false), url);
        assert_eq!(remote_url(url, true), None);
        assert_eq!(remote_url(None, false), None, "the core says off");
    }

    #[test]
    fn trending_parse_and_cache_expiry() {
        let json =
            r#"{"terms":[" one ","one","","two","x\u0007y","three","four","five","six","seven"]}"#;
        assert_eq!(
            parse_trending(json),
            ["one", "two", "three", "four", "five", "six"]
        );
        assert!(parse_trending("[]").is_empty());
        assert!(parse_trending(&format!(r#"{{"terms":["{}"]}}"#, "a".repeat(101))).is_empty());
        let h = 3_600_000;
        assert!(!trending_stale(0, 5 * h, "id", "id", false));
        assert!(trending_stale(0, 6 * h + 1, "id", "id", false));
        assert!(trending_stale(0, h, "id", "us", false));
        assert!(trending_stale(0, 1, "id", "id", true));
    }

    #[test]
    fn clipboard_link_only_takes_web_addresses() {
        assert_eq!(
            web_link("  https://a.example/x \n"),
            Some("https://a.example/x".into())
        );
        assert_eq!(
            web_link("http://b.example"),
            Some("http://b.example".into())
        );
        assert_eq!(web_link("hello world"), None);
        assert_eq!(web_link("https://a.example/x and more"), None);
        assert_eq!(web_link("javascript:alert(1)"), None);
        assert_eq!(web_link("https://"), None);
        assert_eq!(
            web_link(&format!("https://a.example/{}", "x".repeat(3000))),
            None
        );
    }
}
