//! Where the chrome ends and the page begins (docs/superpowers/plans/2026-12-08-desktop-app.md,
//! desktop layout: tab strip 36 px, toolbar 52 px; the bookmarks bar 28 px more while it shows on
//! pages, docs/superpowers/plans/2026-12-09-desktop-p1-ui.md Task 10).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::tablist::TabInfo;

/// Tab strip (36) and toolbar (52), in logical px.
pub const CHROME_H: f64 = 88.0;
/// With the bookmarks bar (28) under the toolbar.
pub const CHROME_H_BAR: f64 = 116.0;

/// Whether the bookmarks bar shows on pages (the `bookmarks_bar` setting, as applied).
static BAR: AtomicBool = AtomicBool::new(false);

pub fn bar() -> bool {
    BAR.load(Ordering::Relaxed)
}

/// Sets the bar; true when that changed it.
pub fn set_bar(on: bool) -> bool {
    BAR.swap(on, Ordering::Relaxed) != on
}

/// The chrome's height over a page: with or without the bookmarks bar.
pub fn top() -> f64 {
    if bar() { CHROME_H_BAR } else { CHROME_H }
}
/// The tab strip, which on macOS is also the title bar.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const STRIP_H: f64 = 36.0;

/// The chrome's height in a window `h` tall: all of it while the active tab shows the blocked page
/// (the chrome draws it, docs/09 §3.7), else the tab strip and toolbar.
pub fn chrome_height(h: f64, full: bool) -> f64 {
    if full { h } else { top() }
}

/// Whether the chrome takes the whole window for `tab`: it draws the blocked page (docs/09 §3.7),
/// the blank incognito tab's explanation (docs/09 §5) and the screens (`ctbrowser://`).
pub fn chrome_fills(tab: &TabInfo) -> bool {
    tab.problem.is_some()
        // A blank tab: the incognito explanation, or the new tab page (P1 Task 4).
        || tab.url == "about:blank"
        || tab.url.is_empty()
        || crate::screens::parse(&tab.url).is_some()
}

/// The page area of a window `w`×`h` (logical px): x, y, width, height.
pub fn page_bounds(w: f64, h: f64) -> (f64, f64, f64, f64) {
    page_bounds_with(w, h, bar())
}

/// The page area with the bookmarks bar shown (`bar`) or not.
pub fn page_bounds_with(w: f64, h: f64, bar: bool) -> (f64, f64, f64, f64) {
    let top = if bar { CHROME_H_BAR } else { CHROME_H };
    (0.0, top, w, (h - top).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_height_is_88() {
        assert_eq!(CHROME_H, 88.0);
        assert_eq!(page_bounds(1280.0, 800.0), (0.0, 88.0, 1280.0, 712.0));
    }

    #[test]
    fn chrome_fills_the_window_for_a_blocked_tab() {
        assert_eq!(chrome_height(800.0, true), 800.0);
        assert_eq!(chrome_height(800.0, false), 88.0);
    }

    #[test]
    fn chrome_fills_the_window_for_a_blank_incognito_tab() {
        let tab = |url: &str, incognito: bool, blocked: Option<&str>| TabInfo {
            id: 1,
            url: url.into(),
            title: String::new(),
            loading: false,
            incognito,
            can_back: false,
            can_forward: false,
            blocked: 0,
            trackers: 0,
            problem: blocked
                .map(|u| crate::problem::Problem::new(crate::problem::Kind::Blocked, u, None)),
            site_enabled: true,
            favicon: String::new(),
            audible: false,
            zoom: 0,
            offline: false,
            reader: false,
            readerable: false,
            group: None,
        };
        assert!(chrome_fills(&tab("about:blank", true, None)));
        assert!(chrome_fills(&tab(
            "https://x.example/",
            false,
            Some("https://x.example/")
        )));
        assert!(!chrome_fills(&tab("https://x.example/", true, None)));
        assert!(
            chrome_fills(&tab("about:blank", false, None)),
            "the new tab page (P1 Task 4)"
        );
    }

    #[test]
    fn chrome_fills_the_window_for_a_screen() {
        let tab = TabInfo {
            id: 1,
            url: "ctbrowser://settings".into(),
            title: String::new(),
            loading: false,
            incognito: false,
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
        };
        assert!(chrome_fills(&tab));
    }

    #[test]
    fn page_bounds_with_bar() {
        assert_eq!(CHROME_H_BAR, 116.0);
        assert_eq!(
            page_bounds_with(1280.0, 800.0, true),
            (0.0, 116.0, 1280.0, 684.0)
        );
        assert_eq!(
            page_bounds_with(1280.0, 800.0, false),
            page_bounds(1280.0, 800.0)
        );
    }

    #[test]
    fn page_never_gets_a_negative_height() {
        assert_eq!(page_bounds(640.0, 50.0), (0.0, 88.0, 640.0, 0.0));
    }
}
