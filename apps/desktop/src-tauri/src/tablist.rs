//! The tabs as data, without webviews (docs/superpowers/plans/2026-12-08-desktop-app.md, Task 3;
//! windows: 2026-12-08-desktop-daily.md, Task 2): each window's order and active tab, and what the
//! chrome shows for each tab. Tab ids are global, so a webview label `tab-<id>` names one tab in
//! any window.
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct TabInfo {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub incognito: bool,
    pub can_back: bool,
    pub can_forward: bool,
    /// Ads and trackers blocked on the page, and how many of them were trackers (the shield).
    pub blocked: u32,
    pub trackers: u32,
    /// What the chrome shows instead of the tab's page (the status page): a failed load, a
    /// certificate that failed, a page the filters block (P2 Task 4).
    pub problem: Option<crate::problem::Problem>,
    /// Ad blocking is on for the page's site (the per-site switch, docs/09 §3.7).
    pub site_enabled: bool,
    /// The site's icon as a data URL, or "" (the chrome draws the letter).
    pub favicon: String,
    /// The page plays sound (the tab strip's audio icon).
    pub audible: bool,
    /// The tab's own zoom in percent, 0 while it follows the default (the omnibox's zoom icon).
    pub zoom: u32,
    /// The tab shows an offline copy (Download page): the omnibox's chip, no history. Only the
    /// copies Open showed load as files (offline.rs), so it follows the address.
    pub offline: bool,
    /// The tab is in simplified view (P2 Task 10), and whether its page reads as an article
    /// (Readability's quick check: the omnibox offers the view).
    pub reader: bool,
    pub readerable: bool,
    /// The tab group it is in (tab_groups.rs); groups are per window.
    pub group: Option<u32>,
}

/// One window's tabs in strip order and its active tab.
#[derive(Debug)]
struct Win {
    id: u32,
    tabs: Vec<TabInfo>,
    active: Option<u32>,
}

impl Win {
    fn position(&self, id: u32) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    /// After the tab at `i` left: the right neighbour, else the left one.
    fn next_active(&mut self, i: usize) {
        self.active = self
            .tabs
            .get(i)
            .or_else(|| i.checked_sub(1).and_then(|j| self.tabs.get(j)))
            .map(|t| t.id);
    }
}

/// The windows in the order they opened; window numbers and tab ids are never reused while the
/// app runs.
#[derive(Default)]
pub struct TabList {
    windows: Vec<Win>,
    next_tab: u32,
    next_window: u32,
}

impl TabList {
    pub fn add_window(&mut self) -> u32 {
        self.next_window += 1;
        let id = self.next_window;
        self.windows.push(Win {
            id,
            tabs: Vec::new(),
            active: None,
        });
        id
    }

    pub fn windows(&self) -> Vec<u32> {
        self.windows.iter().map(|w| w.id).collect()
    }

    /// A new tab in `window`, right after its active tab (at the end without one); it becomes
    /// active there. An unknown window is added.
    pub fn open(&mut self, window: u32, url: &str, incognito: bool) -> u32 {
        let w = match self.windows.iter().position(|w| w.id == window) {
            Some(w) => w,
            None => {
                self.next_window = self.next_window.max(window);
                self.windows.push(Win {
                    id: window,
                    tabs: Vec::new(),
                    active: None,
                });
                self.windows.len() - 1
            }
        };
        let after = self.windows[w].active;
        self.insert(w, after, url, incognito)
    }

    /// A tab a page opened, right after `opener` in its window; it becomes active. `None` when the
    /// opener is gone.
    pub fn open_after(&mut self, opener: u32, url: &str, incognito: bool) -> Option<u32> {
        let (w, _) = self.find(opener)?;
        Some(self.insert(w, Some(opener), url, incognito))
    }

    /// `open_after` without making the new tab active (Open in new tab from the page's menu).
    pub fn open_behind(&mut self, opener: u32, url: &str, incognito: bool) -> Option<u32> {
        let (w, _) = self.find(opener)?;
        let active = self.windows[w].active;
        let id = self.insert(w, Some(opener), url, incognito);
        self.windows[w].active = active;
        Some(id)
    }

    fn insert(&mut self, w: usize, after: Option<u32>, url: &str, incognito: bool) -> u32 {
        self.next_tab += 1;
        let id = self.next_tab;
        let win = &mut self.windows[w];
        let at = after
            .and_then(|a| win.position(a))
            .map_or(win.tabs.len(), |i| i + 1);
        win.tabs.insert(
            at,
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
                offline: url.starts_with("file:"),
                reader: false,
                readerable: false,
                group: None,
            },
        );
        win.active = Some(id);
        id
    }

    /// Removes `id`: its window and that window's active tab afterwards (the same one when another
    /// tab closed, else the right neighbour, else the left one; `None` when the window is empty).
    pub fn close(&mut self, id: u32) -> Option<(u32, Option<u32>)> {
        let (w, i) = self.find(id)?;
        let win = &mut self.windows[w];
        win.tabs.remove(i);
        if win.active == Some(id) {
            win.next_active(i);
        }
        Some((win.id, win.active))
    }

    /// Makes `id` its window's active tab; returns the window.
    pub fn activate(&mut self, id: u32) -> Option<u32> {
        let (w, _) = self.find(id)?;
        let win = &mut self.windows[w];
        win.active = Some(id);
        Some(win.id)
    }

    /// Changes tab `id`; returns its window.
    pub fn update(&mut self, id: u32, f: impl FnOnce(&mut TabInfo)) -> Option<u32> {
        let (w, i) = self.find(id)?;
        f(&mut self.windows[w].tabs[i]);
        Some(self.windows[w].id)
    }

    pub fn window_of(&self, id: u32) -> Option<u32> {
        self.find(id).map(|(w, _)| self.windows[w].id)
    }

    pub fn get(&self, id: u32) -> Option<TabInfo> {
        self.find(id).map(|(w, i)| self.windows[w].tabs[i].clone())
    }

    pub fn list(&self, window: u32) -> Vec<TabInfo> {
        self.win(window).map(|w| w.tabs.clone()).unwrap_or_default()
    }

    pub fn active(&self, window: u32) -> Option<u32> {
        self.win(window).and_then(|w| w.active)
    }

    /// Puts `id` at `index` (clamped) of `window`'s strip, in the same window or another; it
    /// becomes active there, and the window it left picks its next active tab as `close` does.
    /// False when the tab or the window is unknown.
    pub fn move_to(&mut self, id: u32, window: u32, index: usize) -> bool {
        let Some(to) = self.windows.iter().position(|w| w.id == window) else {
            return false;
        };
        let Some((from, i)) = self.find(id) else {
            return false;
        };
        let mut tab = self.windows[from].tabs.remove(i);
        if from != to && self.windows[from].active == Some(id) {
            self.windows[from].next_active(i);
        }
        tab.group = crate::tab_groups::after_window_change(
            self.windows[from].id,
            self.windows[to].id,
            tab.group,
        );
        let win = &mut self.windows[to];
        win.tabs.insert(index.min(win.tabs.len()), tab);
        win.active = Some(id);
        true
    }

    /// Removes `window`; returns the ids of the tabs it had.
    /// Puts `id` at `index` (clamped) of its own window's strip; the active tab stays as it is.
    pub fn reorder(&mut self, id: u32, index: usize) -> bool {
        let Some((w, i)) = self.find(id) else {
            return false;
        };
        let win = &mut self.windows[w];
        let tab = win.tabs.remove(i);
        win.tabs.insert(index.min(win.tabs.len()), tab);
        true
    }

    /// The groups the tabs of every window are in (tab_groups.rs: a group without tabs goes).
    pub fn used_groups(&self) -> std::collections::HashSet<u32> {
        self.windows
            .iter()
            .flat_map(|w| w.tabs.iter().filter_map(|t| t.group))
            .collect()
    }

    pub fn remove_window(&mut self, window: u32) -> Vec<u32> {
        match self.windows.iter().position(|w| w.id == window) {
            Some(w) => self.windows.remove(w).tabs.iter().map(|t| t.id).collect(),
            None => Vec::new(),
        }
    }

    fn win(&self, window: u32) -> Option<&Win> {
        self.windows.iter().find(|w| w.id == window)
    }

    /// The window index and strip index of tab `id`.
    fn find(&self, id: u32) -> Option<(usize, usize)> {
        self.windows
            .iter()
            .enumerate()
            .find_map(|(w, win)| win.position(id).map(|i| (w, i)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(l: &TabList, w: u32) -> Vec<u32> {
        l.list(w).iter().map(|t| t.id).collect()
    }

    fn one_window() -> (TabList, u32) {
        let mut l = TabList::default();
        let w = l.add_window();
        (l, w)
    }

    #[test]
    fn reorder_keeps_the_active_tab() {
        let (mut l, w) = one_window();
        let a = l.open(w, "a", false);
        let b = l.open(w, "b", false);
        let c = l.open(w, "c", false);
        assert!(l.reorder(a, 2));
        assert_eq!(ids(&l, w), vec![b, c, a]);
        assert_eq!(l.active(w), Some(c));
    }

    #[test]
    fn open_inserts_after_active_and_activates() {
        let (mut l, w) = one_window();
        let a = l.open(w, "https://a.example/", false);
        let b = l.open(w, "https://b.example/", false);
        assert_eq!((ids(&l, w), l.active(w)), (vec![a, b], Some(b)));
        assert_eq!(l.activate(a), Some(w));
        let c = l.open(w, "https://c.example/", false);
        assert_eq!((ids(&l, w), l.active(w)), (vec![a, c, b], Some(c)));
    }

    #[test]
    fn open_behind_keeps_the_active_tab() {
        let mut l = TabList::default();
        let w = l.add_window();
        let (a, b) = (l.open(w, "", false), l.open(w, "", false));
        l.activate(a);
        let c = l.open_behind(a, "https://c.example/", false).unwrap();
        assert_eq!((ids(&l, w), l.active(w)), (vec![a, c, b], Some(a)));
        assert_eq!(l.open_behind(99, "", false), None, "an opener that is gone");
    }

    #[test]
    fn open_after_stays_in_the_openers_window() {
        let mut l = TabList::default();
        let (w1, w2) = (l.add_window(), l.add_window());
        let (a, b, c) = (
            l.open(w1, "", false),
            l.open(w1, "", false),
            l.open(w1, "", false),
        );
        let x = l.open(w2, "", false);
        l.activate(c);
        let d = l.open_after(a, "https://d.example/", true).unwrap();
        assert_eq!((ids(&l, w1), l.active(w1)), (vec![a, d, b, c], Some(d)));
        assert!(l.get(d).unwrap().incognito);
        assert_eq!((ids(&l, w2), l.active(w2)), (vec![x], Some(x)));
        assert_eq!(l.open_after(99, "", false), None, "an opener that is gone");
    }

    #[test]
    fn close_active_moves_right_then_left() {
        let (mut l, w) = one_window();
        let (a, b, c) = (
            l.open(w, "", false),
            l.open(w, "", false),
            l.open(w, "", false),
        );
        l.activate(b);
        assert_eq!(l.close(b), Some((w, Some(c))));
        assert_eq!(l.close(c), Some((w, Some(a))));
        assert_eq!(ids(&l, w), vec![a]);
    }

    #[test]
    fn closing_another_tab_keeps_the_active_one() {
        let (mut l, w) = one_window();
        let (a, b) = (l.open(w, "", false), l.open(w, "", false));
        assert_eq!(l.close(a), Some((w, Some(b))));
        assert_eq!(l.active(w), Some(b));
    }

    #[test]
    fn close_reports_the_window_and_its_next_active_tab() {
        let mut l = TabList::default();
        let (w1, w2) = (l.add_window(), l.add_window());
        let a = l.open(w1, "", false);
        let b = l.open(w2, "", false);
        assert_eq!(l.close(b), Some((w2, None)), "the window's last tab");
        assert_eq!(l.active(w1), Some(a));
        assert_eq!(l.windows(), vec![w1, w2], "the caller closes the window");
        assert_eq!(l.close(99), None);
    }

    #[test]
    fn activate_unknown_is_none() {
        let (mut l, w) = one_window();
        l.open(w, "", false);
        assert_eq!(l.activate(99), None);
    }

    #[test]
    fn update_changes_only_that_tab() {
        let (mut l, w) = one_window();
        let (a, b) = (
            l.open(w, "https://a.example/", false),
            l.open(w, "https://b.example/", true),
        );
        assert_eq!(l.update(a, |t| t.title = "A".into()), Some(w));
        assert_eq!(l.update(99, |t| t.title = "x".into()), None);
        let list = l.list(w);
        assert_eq!(
            (
                list[0].title.as_str(),
                list[1].title.as_str(),
                list[1].incognito
            ),
            ("A", "", true)
        );
        assert_eq!(list[1].id, b);
    }

    #[test]
    fn windows_keep_their_own_order_and_active_tab() {
        let mut l = TabList::default();
        let (w1, w2) = (l.add_window(), l.add_window());
        let (a, b) = (l.open(w1, "", false), l.open(w1, "", false));
        let (x, y) = (l.open(w2, "", false), l.open(w2, "", false));
        l.activate(a);
        assert_eq!((ids(&l, w1), l.active(w1)), (vec![a, b], Some(a)));
        assert_eq!((ids(&l, w2), l.active(w2)), (vec![x, y], Some(y)));
        assert_eq!((l.window_of(b), l.window_of(x)), (Some(w1), Some(w2)));
        assert_eq!(l.windows(), vec![w1, w2]);
    }

    #[test]
    fn move_to_reorders_within_a_window() {
        let (mut l, w) = one_window();
        let (a, b, c) = (
            l.open(w, "", false),
            l.open(w, "", false),
            l.open(w, "", false),
        );
        assert!(l.move_to(a, w, 2));
        assert_eq!((ids(&l, w), l.active(w)), (vec![b, c, a], Some(a)));
        assert!(l.move_to(a, w, 0));
        assert_eq!(ids(&l, w), vec![a, b, c]);
        assert!(l.move_to(b, w, 99), "an index past the end is the end");
        assert_eq!(ids(&l, w), vec![a, c, b]);
    }

    #[test]
    fn move_to_another_window_activates_it_there_and_fixes_the_source() {
        let mut l = TabList::default();
        let (w1, w2) = (l.add_window(), l.add_window());
        let (a, b, c) = (
            l.open(w1, "", false),
            l.open(w1, "", false),
            l.open(w1, "", false),
        );
        let x = l.open(w2, "", false);
        l.activate(b);
        assert!(l.move_to(b, w2, 0));
        assert_eq!((ids(&l, w1), l.active(w1)), (vec![a, c], Some(c)));
        assert_eq!((ids(&l, w2), l.active(w2)), (vec![b, x], Some(b)));
        assert_eq!(l.window_of(b), Some(w2));
        assert!(!l.move_to(b, 99, 0), "an unknown window");
        assert!(!l.move_to(99, w1, 0), "an unknown tab");
        assert_eq!(ids(&l, w2), vec![b, x]);
    }

    #[test]
    fn remove_window_returns_its_tabs() {
        let mut l = TabList::default();
        let (w1, w2) = (l.add_window(), l.add_window());
        let a = l.open(w1, "", false);
        let (x, y) = (l.open(w2, "", false), l.open(w2, "", false));
        assert_eq!(l.remove_window(w2), vec![x, y]);
        assert_eq!(l.windows(), vec![w1]);
        assert_eq!((l.window_of(x), l.get(a).map(|t| t.id)), (None, Some(a)));
        assert!(l.remove_window(w2).is_empty());
    }

    #[test]
    fn ids_are_global_across_windows() {
        let mut l = TabList::default();
        let (w1, w2) = (l.add_window(), l.add_window());
        let a = l.open(w1, "", false);
        let b = l.open(w2, "", false);
        l.close(a);
        let c = l.open(w1, "", false);
        assert!(a != b && b != c && a != c);
        let w3 = l.add_window();
        l.remove_window(w3);
        assert_ne!(l.add_window(), w3, "window numbers are not reused");
    }
}
