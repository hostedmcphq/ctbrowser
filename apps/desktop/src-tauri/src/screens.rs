//! Screens (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 2): Settings, Ad blocking,
//! History, Bookmarks, Downloads and About are tabs at `ctbrowser://<screen>[/<sub>]`. The chrome
//! draws them and fills the window while one shows (layout::chrome_fills); the tab's page webview
//! is never pointed at such an address. View page source is one too (P2 Task 11), at
//! `ctbrowser://source/<page address>`. Site settings (P3 Task 3) is `ctbrowser://site-settings`, and
//! one site's settings `ctbrowser://site-settings/<site>`.
use crate::i18n::tr;
use crate::tablist::TabInfo;

pub const SCHEME: &str = "ctbrowser://";

/// The screens, by the first part of their address.
pub const ROOTS: [&str; 11] = [
    "settings",
    "adblock",
    "history",
    "bookmarks",
    "downloads",
    "about",
    "recent",
    "source",
    "site-settings",
    "privacy",
    "welcome",
];

/// The first window's first tab (P4 Task 12): the welcome page until it was done, else the new tab
/// page. Under e2e only the `welcome` mode sees it: every mode starts on a fresh data folder.
pub fn first_page(onboarding_done: bool, e2e_mode: Option<&str>) -> &'static str {
    if !onboarding_done && e2e_mode.is_none_or(|m| m == "welcome") {
        "ctbrowser://welcome"
    } else {
        ""
    }
}

/// The screen at `url` and the rest of its address after `/`; None for anything else, including a
/// `ctbrowser://` address of no screen.
pub fn parse(url: &str) -> Option<(&'static str, String)> {
    let rest = url.strip_prefix(SCHEME)?;
    let (root, sub) = rest.split_once('/').unwrap_or((rest, ""));
    let root = ROOTS.iter().find(|r| **r == root)?;
    Some((root, sub.to_string()))
}

/// The tab's title for a screen.
pub fn title(root: &str) -> String {
    match root {
        "settings" => tr("settings"),
        "adblock" => tr("ad_blocking"),
        "history" => tr("history"),
        "bookmarks" => tr("bookmarks"),
        "downloads" => tr("downloads"),
        "recent" => tr("recent_tabs"),
        "source" => tr("view_page_source"),
        "site-settings" => tr("site_settings"),
        "privacy" => tr("privacy_report"),
        // The brand, in every language (DESIGN.md §7 wordmark).
        "welcome" => "CTBrowser".into(),
        _ => tr("about_ctbrowser"),
    }
}

/// Where a screen opens in a window.
#[derive(Debug, PartialEq, Eq)]
pub enum Place {
    /// The tab already showing this screen.
    Existing(u32),
    /// The active tab, blank and not incognito.
    Reuse(u32),
    New,
}

pub fn place(tabs: &[TabInfo], active: Option<u32>, root: &str) -> Place {
    if let Some(t) = tabs
        .iter()
        .find(|t| parse(&t.url).is_some_and(|(r, _)| r == root))
    {
        return Place::Existing(t.id);
    }
    match tabs.iter().find(|t| Some(t.id) == active) {
        Some(t) if !t.incognito && (t.url == "about:blank" || t.url.is_empty()) => {
            Place::Reuse(t.id)
        }
        _ => Place::New,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tablist::TabInfo;

    #[test]
    fn first_page_only_before_onboarding() {
        assert_eq!(first_page(false, None), "ctbrowser://welcome");
        assert_eq!(first_page(true, None), "");
    }

    #[test]
    fn e2e_shows_welcome_only_in_its_mode() {
        assert_eq!(first_page(false, Some("tabs")), "");
        assert_eq!(first_page(false, Some("welcome")), "ctbrowser://welcome");
    }

    fn tab(id: u32, url: &str, incognito: bool) -> TabInfo {
        TabInfo {
            id,
            url: url.into(),
            title: String::new(),
            loading: false,
            incognito,
            can_back: false,
            can_forward: false,
            blocked: 0,
            trackers: 0,
            problem: None,
            site_enabled: true,
            favicon: String::new(),
            audible: false,
            zoom: 0,
            offline: false,
            reader: false,
            readerable: false,
            group: None,
        }
    }

    #[test]
    fn parse_known_roots() {
        assert_eq!(parse("ctbrowser://recent"), Some(("recent", String::new())));
        assert_eq!(
            parse("ctbrowser://settings/privacy"),
            Some(("settings", "privacy".to_string()))
        );
        assert_eq!(
            parse("ctbrowser://history"),
            Some(("history", String::new()))
        );
        assert_eq!(
            parse("ctbrowser://bookmarks/12"),
            Some(("bookmarks", "12".to_string()))
        );
    }

    #[test]
    fn a_source_screen_carries_the_whole_page_address() {
        assert_eq!(
            parse("ctbrowser://source/https://example.com/a/b?c=d#e"),
            Some(("source", "https://example.com/a/b?c=d#e".to_string()))
        );
        assert_eq!(title("source"), tr("view_page_source"));
    }

    #[test]
    fn a_privacy_report_carries_the_whole_page_address() {
        assert_eq!(
            parse("ctbrowser://privacy/https://example.com/a/b?c=d#e"),
            Some(("privacy", "https://example.com/a/b?c=d#e".to_string()))
        );
        assert_eq!(title("privacy"), tr("privacy_report"));
    }

    #[test]
    fn a_site_screen_keeps_its_site() {
        assert_eq!(
            parse("ctbrowser://site-settings/news.example"),
            Some(("site-settings", "news.example".to_string()))
        );
        assert_eq!(
            parse("ctbrowser://site-settings"),
            Some(("site-settings", String::new()))
        );
        assert_eq!(title("site-settings"), tr("site_settings"));
    }

    #[test]
    fn parse_rejects_unknown_and_other_schemes() {
        assert_eq!(parse("ctbrowser://nope"), None);
        assert_eq!(parse("https://settings"), None);
        assert_eq!(parse("ctbrowser:settings"), None);
        assert_eq!(parse("CTBROWSER://settings"), None);
        assert_eq!(parse("ctbrowser://"), None);
    }

    #[test]
    fn a_screen_reuses_its_own_tab_then_a_blank_one_then_opens_a_new_one() {
        let tabs = [
            tab(1, "https://a.example/", false),
            tab(2, "ctbrowser://settings/privacy", false),
            tab(3, "about:blank", false),
            tab(4, "about:blank", true),
        ];
        assert_eq!(place(&tabs, Some(1), "settings"), Place::Existing(2));
        assert_eq!(place(&tabs, Some(3), "history"), Place::Reuse(3));
        assert_eq!(place(&tabs, Some(4), "history"), Place::New);
        assert_eq!(place(&tabs, Some(1), "history"), Place::New);
        assert_eq!(place(&[], None, "history"), Place::New);
    }
}
