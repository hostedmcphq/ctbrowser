//! App settings (one JSON value per field, docs/02 §2.2), shared by every profile. Per-site
//! settings, the adblock allowlist included, are `SiteService` (app/sites.rs); the tab session is
//! `SessionService` (app/session.rs).

use std::sync::Arc;

use parking_lot::RwLock;

use crate::app::omnibox::engines::known as engine_ok;
use crate::domain::error::{DomainError, Result};
use crate::domain::model::{Settings, CLEAR_ON_EXIT_TYPES};
use crate::domain::ports::SettingsRepo;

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

    /// A backup's settings over the current ones, field by field: a field this version does not
    /// know, or a value it refuses, leaves the current one.
    pub fn restore(&self, fields: serde_json::Map<String, serde_json::Value>) -> Result<()> {
        let mut settings = self.get();
        for (key, value) in fields {
            // "" is "as the device" from a phone; the desktop's own choice stays.
            if key == "language" && value == "" {
                continue;
            }
            let mut map = serde_json::to_value(&settings)?;
            match map.get_mut(&key) {
                Some(field) => *field = value,
                None => continue,
            }
            if let Ok(next) = serde_json::from_value::<Settings>(map) {
                if validate(&next).is_ok() {
                    settings = next;
                }
            }
        }
        self.save(settings)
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
}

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

/// Data saver: off, on a metered network, always.
pub const DATA_SAVER: [&str; 3] = ["off", "mobile", "always"];

/// Keeps videos from starting by themselves and from loading ahead: the page gets it at document
/// start, in every frame, while the data saver is on. `play()` answers as a browser that wants a
/// tap does (`NotAllowedError`), so players show their button; after a tap the element is the
/// page's again. From `video.js` next to this file, without its comments (`build.rs`).
const VIDEO_SCRIPT: &str = include_str!(concat!(env!("OUT_DIR"), "/video.js"));

/// The script for the pages of every site but those of `through`, which it names at its end.
pub fn video_script(through: &[String]) -> String {
    let code = VIDEO_SCRIPT.trim_end().trim_end_matches("[]);");
    format!("{code}{});\n", serde_json::json!(through))
}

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
    if !engine_ok(&s.search_engine) {
        return bad("search_engine");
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
    if !DATA_SAVER.contains(&s.data_saver.as_str()) {
        return bad("data_saver");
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
    if !engine_ok(&s.search_engine) {
        s.search_engine = d.search_engine.clone();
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
    if !DATA_SAVER.contains(&s.data_saver.as_str()) {
        s.data_saver = d.data_saver.clone();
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
