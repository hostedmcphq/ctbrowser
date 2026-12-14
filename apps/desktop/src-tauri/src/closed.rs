//! Recently closed tabs (docs/09 §11.1; docs/superpowers/plans/2026-12-09-desktop-features.md,
//! Task 2): the newest 25 in memory, the newest 10 in the session, for Reopen closed tab and the
//! Recent tabs screen. Incognito and blank tabs are never kept; screens are, like in the session.
use std::collections::VecDeque;

use ct_core::app::settings::MAX_CLOSED_TABS;
use ct_core::domain::model::{TabSession, TabSnapshot};

/// Closed tabs kept while the app runs (Android keeps 25).
pub const MAX_IN_MEMORY: usize = 25;

/// A closed tab: where it was, so it can come back there.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Closed {
    pub seq: u32,
    pub url: String,
    pub title: String,
    /// Its window; None for one closed in an earlier run.
    #[serde(skip)]
    pub window: Option<u32>,
    #[serde(skip)]
    pub index: usize,
    #[serde(skip)]
    pub closed_at: i64,
    /// Its tab group in that window, while the window is open.
    #[serde(skip)]
    pub group: Option<u32>,
}

/// Closed tabs, newest first.
#[derive(Debug, Default)]
pub struct ClosedList {
    items: VecDeque<Closed>,
    next: u32,
}

impl ClosedList {
    /// Keeps a closed tab and answers its seq; None (nothing kept) for incognito, blank and
    /// other unkept addresses.
    #[allow(clippy::too_many_arguments)]
    pub fn push(
        &mut self,
        url: &str,
        title: &str,
        window: Option<u32>,
        index: usize,
        incognito: bool,
        group: Option<u32>,
        now_ms: i64,
    ) -> Option<u32> {
        if incognito || !crate::session::kept_url(url) {
            return None;
        }
        self.next += 1;
        self.items.push_front(Closed {
            seq: self.next,
            url: url.to_string(),
            title: title.to_string(),
            window,
            index,
            closed_at: now_ms,
            group,
        });
        self.items.truncate(MAX_IN_MEMORY);
        Some(self.next)
    }

    /// Takes the newest one out.
    pub fn newest(&mut self) -> Option<Closed> {
        self.items.pop_front()
    }

    /// Takes entry `seq` out.
    pub fn take(&mut self, seq: u32) -> Option<Closed> {
        let at = self.items.iter().position(|c| c.seq == seq)?;
        self.items.remove(at)
    }

    /// All of them, newest first.
    pub fn list(&self) -> Vec<Closed> {
        self.items.iter().cloned().collect()
    }

    /// Clear browsing data: the ones closed at or after `ms` go.
    pub fn forget_since(&mut self, ms: i64) {
        self.items.retain(|c| c.closed_at < ms);
    }

    /// The newest ten, as the session keeps them.
    pub fn snapshots(&self) -> Vec<TabSnapshot> {
        self.items
            .iter()
            .take(MAX_CLOSED_TABS)
            .enumerate()
            .map(|(i, c)| TabSnapshot {
                tab_id: format!("closed-{}", c.seq),
                position: i as u32,
                url: c.url.clone(),
                title: c.title.clone(),
                scroll_y: 0,
                is_active: false,
                group_id: None,
                closed_at: Some(c.closed_at),
                window: 0,
            })
            .collect()
    }

    /// The closed tabs of a saved session, after the ones already here.
    pub fn load(&mut self, session: &TabSession) {
        let mut closed: Vec<&TabSnapshot> = session
            .tabs
            .iter()
            .filter(|t| t.closed_at.is_some())
            .collect();
        closed.sort_by_key(|t| std::cmp::Reverse(t.closed_at));
        for t in closed {
            if self.items.len() >= MAX_IN_MEMORY || !crate::session::kept_url(&t.url) {
                continue;
            }
            self.next += 1;
            self.items.push_back(Closed {
                seq: self.next,
                url: t.url.clone(),
                title: t.title.clone(),
                window: None,
                index: usize::MAX,
                closed_at: t.closed_at.unwrap_or_default(),
                group: None,
            });
        }
    }
}

/// A closed tab's snapshot, for session.rs's tests.
#[cfg(test)]
pub fn tests_closed_snapshot(url: &str, closed_at: i64) -> ct_core::domain::model::TabSnapshot {
    let mut l = ClosedList::default();
    l.push(url, "T", Some(1), 0, false, None, closed_at);
    l.snapshots().remove(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ct_core::domain::model::{TabSession, TabSnapshot};

    fn list(n: u32) -> ClosedList {
        let mut l = ClosedList::default();
        for i in 0..n {
            assert!(
                l.push(
                    &format!("https://e.example/{i}"),
                    "T",
                    Some(1),
                    0,
                    false,
                    None,
                    i64::from(i)
                )
                .is_some()
            );
        }
        l
    }

    #[test]
    fn keeps_web_pages_and_screens_only() {
        let mut l = ClosedList::default();
        assert!(
            l.push("about:blank", "", Some(1), 0, false, None, 1)
                .is_none()
        );
        assert!(l.push("", "", Some(1), 0, false, None, 1).is_none());
        assert!(
            l.push("https://a.example/", "A", Some(1), 0, true, None, 1)
                .is_none()
        );
        assert!(
            l.push("ctbrowser://nope", "", Some(1), 0, false, None, 1)
                .is_none()
        );
        assert!(
            l.push(
                "ctbrowser://settings",
                "Settings",
                Some(1),
                0,
                false,
                None,
                1
            )
            .is_some()
        );
        assert!(
            l.push("http://a.example/", "A", Some(1), 2, false, None, 2)
                .is_some()
        );
        assert_eq!(l.list().len(), 2);
    }

    #[test]
    fn newest_first_and_capped_at_25() {
        let mut l = list(30);
        let all = l.list();
        assert_eq!(all.len(), MAX_IN_MEMORY);
        assert_eq!(all[0].url, "https://e.example/29");
        assert_eq!(all[24].url, "https://e.example/5");
        assert_eq!(
            l.newest().map(|c| c.url),
            Some("https://e.example/29".into())
        );
        assert_eq!(l.list().len(), 24);
    }

    #[test]
    fn take_removes_by_seq() {
        let mut l = list(3);
        let middle = l.list()[1].seq;
        assert_eq!(
            l.take(middle).map(|c| c.url),
            Some("https://e.example/1".into())
        );
        assert_eq!(l.take(middle), None);
        assert_eq!(l.list().len(), 2);
    }

    #[test]
    fn forget_since_drops_newer() {
        let mut l = list(5);
        l.forget_since(3);
        let urls: Vec<String> = l.list().into_iter().map(|c| c.url).collect();
        assert_eq!(
            urls,
            [
                "https://e.example/2",
                "https://e.example/1",
                "https://e.example/0"
            ]
        );
    }

    #[test]
    fn snapshots_keep_ten_with_closed_at() {
        let l = list(12);
        let s = l.snapshots();
        assert_eq!(s.len(), 10);
        assert_eq!(s[0].url, "https://e.example/11");
        assert_eq!(s[0].closed_at, Some(11));
        assert!(s.iter().all(|t| !t.is_active && t.window == 0));
        let ids: std::collections::HashSet<&str> = s.iter().map(|t| t.tab_id.as_str()).collect();
        assert_eq!(ids.len(), 10);
    }

    #[test]
    fn load_reads_closed_snapshots_only() {
        let snap = |url: &str, closed_at: Option<i64>| TabSnapshot {
            tab_id: url.into(),
            position: 0,
            url: url.into(),
            title: "T".into(),
            scroll_y: 0,
            is_active: false,
            group_id: None,
            closed_at,
            window: 0,
        };
        let session = TabSession {
            tabs: vec![
                snap("https://open.example/", None),
                snap("https://old.example/", Some(1)),
                snap("https://new.example/", Some(5)),
            ],
            ..TabSession::default()
        };
        let mut l = ClosedList::default();
        l.load(&session);
        let all = l.list();
        let urls: Vec<&str> = all.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(urls, ["https://new.example/", "https://old.example/"]);
        assert!(all.iter().all(|c| c.window.is_none()));
        assert!(
            l.push("https://later.example/", "", Some(1), 0, false, None, 9)
                .is_some()
        );
        assert!(l.list()[0].seq > all[0].seq);
    }
}
