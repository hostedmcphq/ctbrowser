//! Undo after closing tabs (docs/superpowers/specs/2026-12-14-desktop-p4-design.md, Group 1;
//! Android TabStore.undoClose): what one close took away, so the note's Undo can put it back.
//! Tabs close highest index first, so each keeps the index it had in the full strip; they come
//! back lowest first, each at that index (or the strip's end, when the strip got shorter).
use crate::i18n::{tr, tr_plural};

/// One closed tab: its page, where it was, and its entry in Recent tabs (`seq`), if it got one.
/// `active`: it was the window's active tab, which it is again after Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoTab {
    pub url: String,
    pub title: String,
    pub index: usize,
    pub incognito: bool,
    pub group: Option<u32>,
    pub seq: Option<u32>,
    pub active: bool,
}

/// What one close took from window `window`. `placeholder`: the new tab page Close all left,
/// which Undo closes again while it still shows the new tab page. `groups`: the groups the close
/// emptied, which Undo puts back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoBatch {
    pub window: u32,
    pub tabs: Vec<UndoTab>,
    pub placeholder: Option<u32>,
    pub groups: Vec<crate::tab_groups::Group>,
}

/// How the tabs went: the note says what happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    Tab,
    Tabs,
    All,
    Group(u32),
}

/// The note's text: Tab closed, N tabs closed, or Group closed.
pub fn note_text(kind: &Closing, count: usize) -> String {
    match kind {
        Closing::Group(_) => tr("group_closed"),
        _ if count == 1 => tr("tab_closed"),
        _ => tr_plural("tabs_closed", count as u64),
    }
}

/// A tab with no page (a new tab page is `about:blank` underneath): nothing to bring back.
pub fn blank(url: &str) -> bool {
    url.is_empty() || url == "about:blank"
}

/// The batch's tabs in the order they go back: lowest index first.
pub fn reopen_order(batch: &UndoBatch) -> Vec<&UndoTab> {
    let mut tabs: Vec<&UndoTab> = batch.tabs.iter().collect();
    tabs.sort_by_key(|t| t.index);
    tabs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(tabs: &[(u32, usize)]) -> UndoBatch {
        UndoBatch {
            window: 1,
            tabs: tabs
                .iter()
                .map(|&(id, index)| UndoTab {
                    url: id.to_string(),
                    title: String::new(),
                    index,
                    incognito: false,
                    group: None,
                    seq: None,
                    active: false,
                })
                .collect(),
            placeholder: None,
            groups: Vec::new(),
        }
    }

    fn id_of(t: &UndoTab) -> u32 {
        t.url.parse().unwrap()
    }

    #[test]
    fn reopen_order_restores_the_strip() {
        // Strip [1,2,3,4,5]; 2 and 4 closed, highest first: 4 left index 3, then 2 index 1.
        let b = batch(&[(4, 3), (2, 1)]);
        let mut strip = vec![1, 3, 5];
        for t in reopen_order(&b) {
            strip.insert(t.index.min(strip.len()), id_of(t));
        }
        assert_eq!(strip, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn reopen_clamps_to_the_strip() {
        let b = batch(&[(9, 7)]);
        let mut strip = vec![1];
        for t in reopen_order(&b) {
            strip.insert(t.index.min(strip.len()), id_of(t));
        }
        assert_eq!(strip, vec![1, 9]);
    }

    #[test]
    fn a_new_tab_page_is_blank() {
        assert!(blank("about:blank"));
        assert!(blank(""));
        assert!(!blank("https://a.example/"));
        assert!(!blank("ctbrowser://history"));
    }

    #[test]
    fn note_text_counts_and_names_groups() {
        crate::i18n::english();
        assert_eq!(note_text(&Closing::Tab, 1), "Tab closed");
        assert_eq!(note_text(&Closing::Tabs, 3), "3 tabs closed");
        assert_eq!(note_text(&Closing::All, 1), "Tab closed");
        assert_eq!(note_text(&Closing::Group(1), 4), "Group closed");
    }
}
