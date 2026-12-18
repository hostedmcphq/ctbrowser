//! App settings (one JSON value per field, docs/02 §2.2) and the tab session. Per-site settings,
//! the adblock allowlist included, are `SiteService` (app/sites.rs).

use std::sync::Arc;

use parking_lot::RwLock;

use crate::domain::error::{DomainError, Result};
use crate::domain::model::{Settings, TabSession, TabSnapshot, CLEAR_ON_EXIT_TYPES};
use crate::domain::ports::SettingsRepo;
use crate::domain::time::now_ms;

pub struct SettingsService {
    repo: Arc<dyn SettingsRepo>,
    current: RwLock<Settings>,
}

impl SettingsService {
    /// Loads stored values over the defaults; `defaults` covers first-run choices such as the
    /// filter preset from RAM.
    pub fn new(repo: Arc<dyn SettingsRepo>, defaults: Settings) -> Result<Self> {
        let mut value = serde_json::to_value(&defaults)?;
        let stored = repo.get_all()?;
        if let serde_json::Value::Object(map) = &mut value {
            for (k, v) in stored {
                if map.contains_key(&k) {
                    if let Ok(v) = serde_json::from_str(&v) {
                        map.insert(k, v);
                    }
                }
            }
        }
        let mut current: Settings =
            serde_json::from_value(value).unwrap_or_else(|_| defaults.clone());
        // A value an older build stored that no longer passes: back to its default.
        repair(&mut current, &defaults);
        let service = SettingsService {
            repo,
            current: RwLock::new(current.clone()),
        };
        service.save(current)?; // persists first-run defaults
        Ok(service)
    }

    pub fn get(&self) -> Settings {
        self.current.read().clone()
    }

    pub fn save(&self, settings: Settings) -> Result<()> {
        validate(&settings)?;
        let entries: Vec<(String, String)> = match serde_json::to_value(&settings)? {
            serde_json::Value::Object(map) => {
                map.into_iter().map(|(k, v)| (k, v.to_string())).collect()
            }
            _ => vec![],
        };
        self.repo.set_many(&entries)?;
        *self.current.write() = settings;
        Ok(())
    }

    /// Replaces the saved session (docs/03 §6.8): open tabs as given, of the closed ones the
    /// [`MAX_CLOSED_TABS`] newest, groups that still hold a tab. Rows without an id or address
    /// and repeated ids are dropped.
    pub fn save_session(&self, mut session: TabSession) -> Result<()> {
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
        self.repo.save_session(&session, now_ms())
    }

    /// Open tabs by position, then closed tabs newest first.
    pub fn load_session(&self) -> Result<TabSession> {
        self.repo.load_session()
    }
}

/// Recently closed tabs kept across restarts (docs/09 §11.1); the app keeps 25 in memory.
pub const MAX_CLOSED_TABS: usize = 10;

/// Resolvers the app knows by name (docs/09 §10.4); anything else must be an https:// address.
pub const SECURE_DNS_RESOLVERS: [&str; 4] = ["cloudflare", "quad9", "adguard", "google"];

/// Buttons the toolbar can show beside the address (docs/09 §11.5).
pub const TOOLBAR_SHORTCUTS: [&str; 5] = ["new_tab", "share", "bookmark", "voice", "none"];

/// Page text size bounds in percent (Settings → Accessibility).
pub const TEXT_ZOOM: std::ops::RangeInclusive<u32> = 50..=300;

fn secure_dns_ok(dns: &str) -> bool {
    let named = dns == "off" || SECURE_DNS_RESOLVERS.contains(&dns);
    let address = dns.strip_prefix("https://").is_some_and(|rest| {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        !host.is_empty()
            && dns.len() <= 2048
            && !dns.chars().any(|c| c.is_whitespace() || c.is_control())
    });
    named || address
}

/// Images: always, only on an unmetered network, never.
pub const IMAGES: [&str; 3] = ["always", "wifi", "never"];

/// A comma list of [`CLEAR_ON_EXIT_TYPES`]; empty is allowed.
fn clear_types_ok(types: &str) -> bool {
    types.is_empty() || types.split(',').all(|t| CLEAR_ON_EXIT_TYPES.contains(&t))
}

/// Empty (the new tab page) or an http(s) address as history stores it.
fn homepage_ok(home: &str) -> bool {
    home.is_empty()
        || (home.len() <= 2048 && crate::domain::url::normalize(home).as_deref() == Some(home))
}

/// Empty (the device's language) or a language tag's shape: 2–16 ASCII letters, digits and `-`.
fn language_ok(tag: &str) -> bool {
    tag.is_empty()
        || ((2..=16).contains(&tag.len())
            && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
}

/// Rules `save_settings` enforces (docs/04 §9).
fn validate(s: &Settings) -> Result<()> {
    let bad = |field: &str| Err(DomainError::InvalidInput(field.into()));
    if !secure_dns_ok(&s.secure_dns) {
        return Err(DomainError::InvalidInput(format!(
            "secure_dns: {}",
            s.secure_dns
        )));
    }
    if s.download_wifi_only_mb > 100_000 {
        return bad("download_wifi_only_mb");
    }
    if !TEXT_ZOOM.contains(&s.text_zoom) {
        return bad("text_zoom");
    }
    if !homepage_ok(&s.homepage) {
        return bad("homepage");
    }
    if !home_shortcuts_ok(&s.home_shortcuts) {
        return bad("home_shortcuts");
    }
    if !TOOLBAR_SHORTCUTS.contains(&s.toolbar_shortcut.as_str()) {
        return bad("toolbar_shortcut");
    }
    if !IMAGES.contains(&s.images.as_str()) {
        return bad("images");
    }
    if !clear_types_ok(&s.clear_on_exit_types) {
        return bad("clear_on_exit_types");
    }
    if !language_ok(&s.language) {
        return bad("language");
    }
    Ok(())
}

fn home_shortcuts_ok(shortcuts: &[crate::domain::model::HomeShortcut]) -> bool {
    shortcuts.len() <= 32
        && shortcuts.iter().all(|shortcut| {
            !shortcut.title.trim().is_empty()
                && shortcut.title.chars().count() <= 64
                && shortcut.url.len() <= 2048
                && crate::domain::url::normalize(&shortcut.url).is_some()
        })
}

/// Each field that fails [`validate`] goes back to its default.
fn repair(s: &mut Settings, d: &Settings) {
    if !secure_dns_ok(&s.secure_dns) {
        s.secure_dns = d.secure_dns.clone();
    }
    if s.download_wifi_only_mb > 100_000 {
        s.download_wifi_only_mb = d.download_wifi_only_mb;
    }
    if !TEXT_ZOOM.contains(&s.text_zoom) {
        s.text_zoom = d.text_zoom;
    }
    if !homepage_ok(&s.homepage) {
        s.homepage = d.homepage.clone();
    }
    if !home_shortcuts_ok(&s.home_shortcuts) {
        s.home_shortcuts = d.home_shortcuts.clone();
    }
    if !TOOLBAR_SHORTCUTS.contains(&s.toolbar_shortcut.as_str()) {
        s.toolbar_shortcut = d.toolbar_shortcut.clone();
    }
    if !IMAGES.contains(&s.images.as_str()) {
        s.images = d.images.clone();
    }
    if !clear_types_ok(&s.clear_on_exit_types) {
        s.clear_on_exit_types = d.clear_on_exit_types.clone();
    }
    if !language_ok(&s.language) {
        s.language = d.language.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_language_defaults_to_device() {
        assert_eq!(Settings::default().language, "");
    }

    #[test]
    fn bad_language_is_repaired() {
        let d = Settings::default();
        let mut s = d.clone();
        s.language = "x y".into();
        assert!(validate(&s).is_err());
        repair(&mut s, &d);
        assert_eq!(s.language, "");
        s.language = "pt-BR".into();
        assert!(validate(&s).is_ok());
    }

    #[test]
    fn old_settings_without_language_still_load() {
        let s: Settings = serde_json::from_str(r#"{"search_engine":"bing"}"#).unwrap();
        assert_eq!(s.language, "");
        assert!(s.home_shortcuts.is_empty());
    }

    #[test]
    fn home_shortcuts_only_accept_bounded_http_sites() {
        let mut s = Settings::default();
        s.home_shortcuts.push(crate::domain::model::HomeShortcut {
            title: "Example".into(),
            url: "https://example.com/".into(),
        });
        assert!(validate(&s).is_ok());
        s.home_shortcuts[0].url = "javascript:alert(1)".into();
        assert!(validate(&s).is_err());
    }
}
