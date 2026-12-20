//! Per-site settings and permissions (docs/04 §9a, docs/03 §6.9). Rows are few, so all of them
//! live in memory: the typed JNI `site_permission` answers without I/O.

use std::collections::HashMap;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::domain::error::Result;
use crate::domain::model::{PermissionState, Settings, SitePermission, SiteSettings};
use crate::domain::ports::SiteRepo;
use crate::domain::time::now_ms;

pub struct SiteService {
    repo: Arc<dyn SiteRepo>,
    rows: RwLock<HashMap<String, SiteSettings>>,
}

impl SiteService {
    pub fn new(repo: Arc<dyn SiteRepo>) -> Result<Self> {
        let rows = repo
            .sites()?
            .into_iter()
            .map(|s| (s.host.clone(), s))
            .collect();
        Ok(SiteService {
            repo,
            rows: RwLock::new(rows),
        })
    }

    /// The row of registrable domain `site`, or the defaults.
    pub fn get(&self, site: &str) -> SiteSettings {
        self.rows
            .read()
            .get(site)
            .cloned()
            .unwrap_or_else(|| SiteSettings::new(site))
    }

    /// Sites that differ from the defaults, by name.
    pub fn list(&self) -> Vec<SiteSettings> {
        let mut out: Vec<SiteSettings> = self
            .rows
            .read()
            .values()
            .filter(|s| !s.is_default())
            .cloned()
            .collect();
        out.sort_by(|a, b| a.host.cmp(&b.host));
        out
    }

    pub fn set_permission(
        &self,
        site: &str,
        p: SitePermission,
        state: PermissionState,
    ) -> Result<()> {
        self.change(site, |s| s.set(p, state))
    }

    /// `value` per [`crate::domain::user_agent::valid`]; "" puts the browser's own back.
    pub fn set_user_agent(&self, site: &str, value: &str) -> Result<()> {
        if !crate::domain::user_agent::valid(value) {
            return Err(crate::domain::error::DomainError::InvalidInput(format!(
                "user_agent: {value}"
            )));
        }
        self.change(site, |s| s.user_agent = value.to_string())
    }

    /// The whole row, from a backup. Refused when its host is not a site's own domain.
    pub fn put(&self, row: SiteSettings) -> Result<()> {
        if crate::domain::url::registrable_domain(&row.host).as_deref() != Some(row.host.as_str())
            || !crate::domain::user_agent::valid(&row.user_agent)
        {
            return Err(crate::domain::error::DomainError::InvalidInput(format!(
                "site: {}",
                row.host
            )));
        }
        let site = row.host.clone();
        self.change(&site, |s| *s = row.clone())
    }

    pub fn set_adblock(&self, site: &str, enabled: bool) -> Result<()> {
        self.change(site, |s| s.adblock = enabled)
    }

    /// Sites with ad blocking off (the adblock allowlist).
    pub fn disabled(&self) -> Vec<String> {
        self.rows
            .read()
            .values()
            .filter(|s| !s.adblock)
            .map(|s| s.host.clone())
            .collect()
    }

    pub fn reset(&self, site: &str) -> Result<()> {
        self.repo.delete_site(site)?;
        self.rows.write().remove(site);
        Ok(())
    }

    pub fn reset_all(&self) -> Result<()> {
        self.repo.delete_all_sites()?;
        self.rows.write().clear();
        Ok(())
    }

    /// The state that applies: `Default` is settled from `settings` for JavaScript, pop-ups,
    /// third-party cookies and sound; camera, microphone, location and protected content stay
    /// `Default` ("ask"). Images: `never` or the data saver's `always` blocks, `wifi` or its
    /// `mobile` stays `Default` for the platform to settle from the network
    /// (docs/decisions/2026-12-07-setelan-via.md §5.5), and else they are allowed.
    pub fn effective(
        &self,
        site: Option<&str>,
        p: SitePermission,
        settings: &Settings,
    ) -> PermissionState {
        let own = site.map(|s| self.get(s).get(p)).unwrap_or_default();
        if own != PermissionState::Default {
            return own;
        }
        let allow = match p {
            SitePermission::Javascript => settings.javascript,
            SitePermission::Popups => settings.popups,
            SitePermission::ThirdPartyCookies => settings.third_party_cookies,
            SitePermission::Sound => settings.sound,
            SitePermission::Images => {
                match (settings.images.as_str(), settings.data_saver.as_str()) {
                    ("never", _) | (_, "always") => false,
                    ("always", "off") => true,
                    _ => return PermissionState::Default,
                }
            }
            SitePermission::Camera
            | SitePermission::Microphone
            | SitePermission::Location
            | SitePermission::ProtectedMedia => return PermissionState::Default,
        };
        if allow {
            PermissionState::Allow
        } else {
            PermissionState::Block
        }
    }

    /// Stores the changed row; a row back at the defaults is removed.
    fn change(&self, site: &str, f: impl FnOnce(&mut SiteSettings)) -> Result<()> {
        let mut row = self.get(site);
        f(&mut row);
        if row.is_default() {
            self.repo.delete_site(site)?;
            self.rows.write().remove(site);
        } else {
            self.repo.put_site(&row, now_ms())?;
            self.rows.write().insert(site.to_string(), row);
        }
        Ok(())
    }
}
