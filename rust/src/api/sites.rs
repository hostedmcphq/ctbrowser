//! Site settings (docs/03 §6.9), keyed by registrable domain (`m.news.example` → `news.example`).

use super::dto::{ctx, CtError};
use crate::domain::model::{PermissionState, SitePermission, SiteSettings};
use crate::domain::url::registrable_domain;

fn site_of(url_or_host: &str) -> Result<String, CtError> {
    registrable_domain(url_or_host)
        .ok_or_else(|| CtError::InvalidInput(format!("no host in {url_or_host}")))
}

/// The defaults when the site has no row.
pub fn get_site_settings(url_or_host: String) -> Result<SiteSettings, CtError> {
    let c = ctx()?;
    Ok(c.profile().sites.get(&site_of(&url_or_host)?))
}

pub fn set_site_permission(
    url_or_host: String,
    permission: SitePermission,
    state: PermissionState,
) -> Result<(), CtError> {
    let c = ctx()?;
    Ok(c.profile()
        .sites
        .set_permission(&site_of(&url_or_host)?, permission, state)?)
}

/// The site's user agent (docs/decisions/2026-12-07-setelan-via.md §5.2): "" (the browser's),
/// desktop, iphone, android or custom:<text>. Anything else is `InvalidInput`.
pub fn set_site_user_agent(url_or_host: String, value: String) -> Result<(), CtError> {
    let c = ctx()?;
    Ok(c.profile()
        .sites
        .set_user_agent(&site_of(&url_or_host)?, &value)?)
}

/// The preset strings for the other platform's browser, `{iphone, android}`.
pub fn user_agent_presets() -> serde_json::Value {
    serde_json::json!({
        "iphone": crate::domain::user_agent::IPHONE,
        "android": crate::domain::user_agent::ANDROID,
    })
}

/// Only sites that differ from the defaults.
pub fn list_site_settings() -> Result<Vec<SiteSettings>, CtError> {
    Ok(ctx()?.profile().sites.list())
}

/// Removes the row: ads are blocked there again and every permission follows the default.
pub fn reset_site_settings(url_or_host: String) -> Result<(), CtError> {
    let c = ctx()?;
    let site = site_of(&url_or_host)?;
    c.profile().sites.reset(&site)?;
    c.adblock.allow_site(&site, false);
    Ok(())
}

pub fn reset_all_site_settings() -> Result<(), CtError> {
    let c = ctx()?;
    c.profile().sites.reset_all()?;
    c.adblock.set_allowlist(Default::default());
    Ok(())
}

/// HOT PATH (typed JNI `CtCore.sitePermission`): the state that applies to `url`, with
/// `Default` settled from Settings except for camera, microphone and location ("ask").
pub fn site_permission(url: String, permission: SitePermission) -> PermissionState {
    match ctx() {
        Ok(c) => {
            let site = registrable_domain(&url);
            c.profile()
                .sites
                .effective(site.as_deref(), permission, &c.settings.get())
        }
        Err(_) => PermissionState::Default,
    }
}
