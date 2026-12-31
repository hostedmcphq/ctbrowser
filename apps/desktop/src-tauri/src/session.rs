//! The tab session (docs/09 §2.6; docs/superpowers/plans/2026-12-08-desktop-daily.md, Task 4):
//! open windows and their normal web tabs go to the core's `tab_session`, and come back at the next
//! start. Incognito and blank tabs are never kept.
use ct_core::domain::model::{TabGroup, TabSession, TabSnapshot, WindowState};

use crate::tablist::TabInfo;

/// An open window as the session keeps it: where it is, its tabs in order, its active tab.
pub struct OpenWindow {
    pub bounds: WindowState,
    pub tabs: Vec<TabInfo>,
    pub active: Option<u32>,
    pub groups: Vec<crate::tab_groups::Group>,
}

/// A window to open again: where it was (none saved: the default place), its tabs' addresses and
/// titles in order, which of them was active, and its groups with the indexes of their tabs.
#[derive(Debug, PartialEq)]
pub struct RestoreWindow {
    pub bounds: Option<WindowState>,
    pub tabs: Vec<(String, String)>,
    pub active: usize,
    pub groups: Vec<(TabGroup, Vec<usize>)>,
}

/// An address the session keeps: a web page or a screen. A privacy report and a site's report are
/// neither kept nor reopened: they are of a page that was open (report.rs, diagnostics.rs).
pub fn kept_url(url: &str) -> bool {
    url.starts_with("http://")
        || url.starts_with("https://")
        || crate::screens::parse(url).is_some_and(|(root, sub)| {
            root != "privacy" && !(root == "about" && sub.starts_with("report/"))
        })
}

/// A tab the session keeps: not incognito, not blank.
pub fn kept(tab: &TabInfo) -> bool {
    !tab.incognito && kept_url(&tab.url)
}

/// The tab of `tabs` that comes back in front: the `active` one, or, when the session does not keep
/// that (a new tab page, an incognito tab), the kept one shown last by `shown` (a time in ms).
pub fn front(tabs: &[TabInfo], active: Option<u32>, shown: impl Fn(u32) -> i64) -> Option<u32> {
    let kept: Vec<u32> = tabs.iter().filter(|t| kept(t)).map(|t| t.id).collect();
    active
        .filter(|id| kept.contains(id))
        .or_else(|| kept.into_iter().max_by_key(|id| shown(*id)))
}

fn tabs_in(tabs: &[&TabInfo], group: u32) -> bool {
    tabs.iter().any(|t| t.group == Some(group))
}

/// Whether `session` has a tab to open again (closed tabs are only for Reopen closed tab).
pub fn has_open_tabs(session: &TabSession) -> bool {
    session.tabs.iter().any(|t| t.closed_at.is_none())
}

/// The session for these windows and the recently `closed` tabs: windows without a tab worth
/// keeping are left out, and windows and positions are numbered from 0.
pub fn to_session(windows: &[OpenWindow], closed: &[TabSnapshot]) -> TabSession {
    let mut session = TabSession::default();
    for w in windows {
        let tabs: Vec<&TabInfo> = w.tabs.iter().filter(|t| kept(t)).collect();
        if tabs.is_empty() {
            continue;
        }
        let n = session.windows.len() as u32;
        for (position, t) in tabs.iter().enumerate() {
            session.tabs.push(TabSnapshot {
                tab_id: t.id.to_string(),
                position: position as u32,
                url: t.url.clone(),
                title: t.title.clone(),
                scroll_y: 0,
                is_active: w.active == Some(t.id),
                group_id: t.group.map(|g| g.to_string()),
                closed_at: None,
                window: n,
            });
        }
        // Only the groups a saved tab is in.
        for g in w.groups.iter().filter(|g| tabs_in(&tabs, g.id)) {
            session.groups.push(TabGroup {
                group_id: g.id.to_string(),
                title: g.title.clone(),
                color: g.color,
                collapsed: g.collapsed,
            });
        }
        session.windows.push(WindowState {
            window: n,
            ..w.bounds.clone()
        });
    }
    session.tabs.extend_from_slice(closed);
    session
}

/// The windows to open from `session`, in order; recently closed tabs and groups are not opened.
pub fn restore_plan(session: &TabSession) -> Vec<RestoreWindow> {
    let mut open: Vec<&TabSnapshot> = session
        .tabs
        .iter()
        .filter(|t| t.closed_at.is_none())
        .collect();
    open.sort_by_key(|t| (t.window, t.position));
    let mut plan: Vec<(u32, RestoreWindow)> = Vec::new();
    for t in open {
        if plan.last().is_none_or(|(n, _)| *n != t.window) {
            let bounds = session
                .windows
                .iter()
                .find(|w| w.window == t.window)
                .cloned();
            plan.push((
                t.window,
                RestoreWindow {
                    bounds,
                    tabs: Vec::new(),
                    active: 0,
                    groups: Vec::new(),
                },
            ));
        }
        let (_, w) = plan.last_mut().expect("a window");
        if t.is_active {
            w.active = w.tabs.len();
        }
        // A tab whose group is not in the session opens without one.
        let saved = t
            .group_id
            .as_ref()
            .and_then(|id| session.groups.iter().find(|g| &g.group_id == id));
        if let Some(g) = saved {
            let at = w.tabs.len();
            match w.groups.iter_mut().find(|(h, _)| h.group_id == g.group_id) {
                Some((_, members)) => members.push(at),
                None => w.groups.push((g.clone(), vec![at])),
            }
        }
        w.tabs.push((t.url.clone(), t.title.clone()));
    }
    plan.into_iter().map(|(_, w)| w).collect()
}

/// Whether a window at `b` can be seen and dragged: 100×40 px of its top on one of the monitors
/// (x, y, width, height, all in logical px).
pub fn on_screen(b: &WindowState, monitors: &[(i32, i32, u32, u32)]) -> bool {
    let (left, top) = (i64::from(b.x), i64::from(b.y));
    let right = left + i64::from(b.width);
    monitors.iter().any(|&(x, y, w, h)| {
        let (mx, my) = (i64::from(x), i64::from(y));
        let wide = right.min(mx + i64::from(w)) - left.max(mx);
        let tall = (top + 40).min(my + i64::from(h)) - top.max(my);
        wide >= 100 && tall >= 40
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: u32, url: &str, incognito: bool) -> TabInfo {
        TabInfo {
            id,
            url: url.into(),
            title: format!("T{id}"),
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

    fn at(window: u32, x: i32, y: i32) -> WindowState {
        WindowState {
            window,
            x,
            y,
            width: 900,
            height: 600,
            maximized: false,
        }
    }

    /// A new tab page or an incognito tab in front is not kept: the kept tab shown last comes back
    /// in front, not the first of the strip.
    #[test]
    fn the_tab_shown_last_stands_in_for_one_that_is_not_kept() {
        let tabs = [
            tab(1, "https://a.example/", false),
            tab(2, "https://b.example/", false),
            tab(3, "https://c.example/", false),
            tab(4, "https://d.example/", true),
            tab(5, "about:blank", false),
        ];
        let shown = |id: u32| {
            [(1, 10), (2, 30), (3, 20), (4, 40), (5, 50)]
                .iter()
                .find(|(i, _)| *i == id)
                .map_or(0, |(_, at)| *at)
        };
        assert_eq!(front(&tabs, Some(5), shown), Some(2));
        assert_eq!(front(&tabs, Some(4), shown), Some(2));
        assert_eq!(front(&tabs, Some(3), shown), Some(3));
        assert_eq!(front(&tabs[3..], Some(4), shown), None);
    }

    #[test]
    fn to_session_skips_incognito_blank_and_empty_windows() {
        let s = to_session(
            &[
                OpenWindow {
                    bounds: at(7, 0, 0),
                    tabs: vec![
                        tab(1, "https://a.example/", false),
                        tab(2, "https://secret.example/", true),
                        tab(3, "about:blank", false),
                    ],
                    active: Some(2),
                    groups: vec![],
                },
                OpenWindow {
                    bounds: at(8, 50, 50),
                    tabs: vec![
                        tab(4, "about:blank", false),
                        tab(5, "https://p.example/", true),
                    ],
                    active: Some(4),
                    groups: vec![],
                },
            ],
            &[],
        );
        let urls: Vec<&str> = s.tabs.iter().map(|t| t.url.as_str()).collect();
        assert_eq!(urls, vec!["https://a.example/"]);
        assert_eq!(
            s.windows.len(),
            1,
            "a window with nothing to keep is left out"
        );
        assert!(!s.tabs[0].is_active, "the active tab was incognito");
    }

    /// A privacy report is a snapshot of a page that was open: it is not kept.
    #[test]
    fn a_privacy_report_is_not_kept() {
        assert!(!kept_url("ctbrowser://privacy/https://a.example/"));
        assert!(!kept_url("ctbrowser://about/report/1"));
        assert!(kept_url("ctbrowser://about/diagnostics"));
        assert!(kept_url("ctbrowser://source/https://a.example/"));
        assert!(kept_url("ctbrowser://settings"));
    }

    #[test]
    fn to_session_keeps_screens() {
        let s = to_session(
            &[OpenWindow {
                bounds: at(7, 0, 0),
                tabs: vec![tab(1, "ctbrowser://settings/privacy", false)],
                active: Some(1),
                groups: vec![],
            }],
            &[],
        );
        assert_eq!(s.tabs.len(), 1);
        assert_eq!(s.tabs[0].url, "ctbrowser://settings/privacy");
    }

    #[test]
    fn to_session_numbers_windows_and_positions_from_zero() {
        let s = to_session(
            &[
                OpenWindow {
                    bounds: at(4, 10, 20),
                    tabs: vec![
                        tab(9, "https://a.example/", false),
                        tab(3, "https://b.example/", false),
                    ],
                    active: Some(3),
                    groups: vec![],
                },
                OpenWindow {
                    bounds: at(6, 30, 40),
                    tabs: vec![tab(5, "http://c.example/", false)],
                    active: Some(5),
                    groups: vec![],
                },
            ],
            &[],
        );
        let shape: Vec<(u32, u32, bool, &str)> = s
            .tabs
            .iter()
            .map(|t| (t.window, t.position, t.is_active, t.title.as_str()))
            .collect();
        assert_eq!(
            shape,
            vec![(0, 0, false, "T9"), (0, 1, true, "T3"), (1, 0, true, "T5")]
        );
        assert_eq!(s.windows, vec![at(0, 10, 20), at(1, 30, 40)]);
        let ids: std::collections::HashSet<&str> =
            s.tabs.iter().map(|t| t.tab_id.as_str()).collect();
        assert_eq!(ids.len(), 3, "tab ids are unique");
    }

    #[test]
    fn to_session_adds_closed_tabs() {
        let closed = crate::closed::tests_closed_snapshot("https://gone.example/", 42);
        let s = to_session(
            &[OpenWindow {
                bounds: at(7, 0, 0),
                tabs: vec![tab(1, "https://a.example/", false)],
                active: Some(1),
                groups: vec![],
            }],
            std::slice::from_ref(&closed),
        );
        assert_eq!(s.tabs.len(), 2);
        assert_eq!(s.tabs[1].closed_at, Some(42));
        assert!(has_open_tabs(&s));
        let only_closed = to_session(&[], std::slice::from_ref(&closed));
        assert_eq!(only_closed.tabs.len(), 1);
        assert!(
            !has_open_tabs(&only_closed),
            "closed tabs alone are no session to restore"
        );
    }

    #[test]
    fn restore_plan_ignores_closed_tabs_and_keeps_the_active_one() {
        let snap = |window: u32, position: u32, url: &str, active: bool, closed: Option<i64>| {
            TabSnapshot {
                tab_id: format!("{window}-{position}-{url}"),
                position,
                url: url.into(),
                title: url.to_uppercase(),
                scroll_y: 0,
                is_active: active,
                group_id: None,
                closed_at: closed,
                window,
            }
        };
        let session = TabSession {
            tabs: vec![
                snap(0, 0, "a", false, None),
                snap(0, 1, "b", true, None),
                snap(1, 0, "c", false, None),
                snap(1, 1, "d", false, None),
                snap(0, 2, "old", false, Some(5)),
            ],
            groups: vec![],
            windows: vec![at(1, 300, 200)],
        };
        let plan = restore_plan(&session);
        assert_eq!(
            plan,
            vec![
                RestoreWindow {
                    bounds: None,
                    tabs: vec![("a".into(), "A".into()), ("b".into(), "B".into())],
                    active: 1,
                    groups: vec![],
                },
                RestoreWindow {
                    bounds: Some(at(1, 300, 200)),
                    tabs: vec![("c".into(), "C".into()), ("d".into(), "D".into())],
                    active: 0,
                    groups: vec![],
                },
            ]
        );
        assert!(restore_plan(&TabSession::default()).is_empty());
    }

    /// Groups go with the session: only those with a saved tab, and back under new ids.
    #[test]
    fn groups_round_trip_through_the_session() {
        let mut a = tab(1, "https://a.example/", false);
        let mut b = tab(2, "https://b.example/", false);
        let mut lone = tab(3, "about:blank", false);
        a.group = Some(7);
        b.group = Some(7);
        lone.group = Some(8);
        let group = |id: u32, title: &str| crate::tab_groups::Group {
            id,
            window: 1,
            title: title.into(),
            color: 3,
            collapsed: true,
        };
        let s = to_session(
            &[OpenWindow {
                bounds: at(1, 0, 0),
                tabs: vec![a, b, lone],
                active: Some(1),
                groups: vec![group(7, "Work"), group(8, "Empty")],
            }],
            &[],
        );
        assert_eq!(
            s.groups.len(),
            1,
            "a group with no saved tab is not written"
        );
        assert_eq!(s.tabs[0].group_id.as_deref(), Some("7"));
        let plan = restore_plan(&s);
        assert_eq!(plan[0].groups.len(), 1);
        let (g, members) = &plan[0].groups[0];
        assert_eq!((g.title.as_str(), g.color, g.collapsed), ("Work", 3, true));
        assert_eq!(members, &vec![0, 1]);
    }

    #[test]
    fn on_screen_accepts_a_window_on_any_monitor() {
        let monitors = [(0, 0, 1440, 900), (1440, -200, 1920, 1080)];
        assert!(on_screen(&at(0, 100, 100), &monitors));
        assert!(
            on_screen(&at(0, 2000, -100), &monitors),
            "the second monitor"
        );
        assert!(
            on_screen(&at(0, -800, 50), &monitors),
            "partly off the left edge, 100 px still on"
        );
    }

    #[test]
    fn on_screen_rejects_a_window_on_a_missing_monitor() {
        let monitors = [(0, 0, 1440, 900)];
        assert!(
            !on_screen(&at(0, 2000, 100), &monitors),
            "unplugged monitor"
        );
        assert!(
            !on_screen(&at(0, -850, 100), &monitors),
            "only 50 px left on"
        );
        assert!(
            !on_screen(&at(0, 100, 880), &monitors),
            "title bar below the edge"
        );
        assert!(!on_screen(&at(0, 100, 100), &[]), "no monitor known");
    }
}
