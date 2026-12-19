//! The tab session of one profile (docs/02 §2.1, docs/03 §6.8).

use std::sync::Arc;

use crate::domain::error::Result;
use crate::domain::model::{TabSession, TabSnapshot};
use crate::domain::ports::SettingsRepo;
use crate::domain::time::now_ms;

/// Recently closed tabs kept across restarts (docs/09 §11.1); the app keeps 25 in memory.
pub const MAX_CLOSED_TABS: usize = 10;

pub struct SessionService {
    repo: Arc<dyn SettingsRepo>,
}

impl SessionService {
    pub fn new(repo: Arc<dyn SettingsRepo>) -> Self {
        SessionService { repo }
    }

    /// Replaces the saved session (docs/03 §6.8): open tabs as given, of the closed ones the
    /// [`MAX_CLOSED_TABS`] newest, groups that still hold a tab. Rows without an id or address
    /// and repeated ids are dropped. Answers how many open tabs it kept.
    pub fn save(&self, mut session: TabSession) -> Result<u32> {
        let mut seen = std::collections::HashSet::new();
        session
            .tabs
            .retain(|t| !t.tab_id.is_empty() && !t.url.is_empty() && seen.insert(t.tab_id.clone()));
        let mut closed: Vec<TabSnapshot> = session
            .tabs
            .iter()
            .filter(|t| t.closed_at.is_some())
            .cloned()
            .collect();
        closed.sort_by_key(|t| std::cmp::Reverse(t.closed_at));
        closed.truncate(MAX_CLOSED_TABS);
        session.tabs.retain(|t| t.closed_at.is_none());
        session.tabs.extend(closed);
        // A group without tabs goes too (docs/02 §2.3).
        let used: std::collections::HashSet<&str> = session
            .tabs
            .iter()
            .filter_map(|t| t.group_id.as_deref())
            .collect();
        session
            .groups
            .retain(|g| used.contains(g.group_id.as_str()));
        for g in &mut session.groups {
            g.color = g.color.min(5);
        }
        // And a desktop window without open tabs.
        let windows: std::collections::HashSet<u32> = session
            .tabs
            .iter()
            .filter(|t| t.closed_at.is_none())
            .map(|t| t.window)
            .collect();
        let mut kept = std::collections::HashSet::new();
        session
            .windows
            .retain(|w| windows.contains(&w.window) && kept.insert(w.window));
        let open = session
            .tabs
            .iter()
            .filter(|t| t.closed_at.is_none())
            .count();
        self.repo.save_session(&session, now_ms())?;
        Ok(open as u32)
    }

    /// Open tabs by position, then closed tabs newest first.
    pub fn load(&self) -> Result<TabSession> {
        self.repo.load_session()
    }
}
