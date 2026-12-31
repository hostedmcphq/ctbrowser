use super::dto::{ctx, CtError};
use crate::domain::model::{PermissionState, Settings, SitePermission, TabSession};
use crate::domain::url::registrable_domain;

pub fn get_settings() -> Result<Settings, CtError> {
    Ok(ctx()?.settings.get())
}

/// Also applies the adblock and cosmetic switches immediately.
pub fn save_settings(settings: Settings) -> Result<(), CtError> {
    let c = ctx()?;
    c.adblock.set_enabled(settings.adblock, settings.cosmetic);
    Ok(c.settings.save(settings)?)
}

/// Whether the data saver holds things back now; `metered` is the platform's word on the network.
/// With the address of a page, false when its site is let through: Images › Allow for that site,
/// which "Show everything on this site" sets.
pub fn saves_data(metered: bool, url: Option<String>) -> bool {
    ctx().is_ok_and(|c| {
        c.settings.get().saves_data(metered)
            && !url
                .as_deref()
                .and_then(registrable_domain)
                .is_some_and(|site| {
                    c.profile().sites.get(&site).get(SitePermission::Images)
                        == PermissionState::Allow
                })
    })
}

/// What every page gets at document start, in every frame, while the data saver holds (`saves_data`
/// without an address). On the pages of the sites let through it does nothing, so it can stay in
/// from page to page; it changes with those sites.
pub fn video_script() -> String {
    let mut sites = ctx().map_or(Vec::new(), |c| c.profile().sites.list());
    sites.retain(|s| s.images == PermissionState::Allow);
    let through: Vec<String> = sites.into_iter().map(|s| s.host).collect();
    crate::app::settings::video_script(&through)
}

/// Normal tabs only: open ones, up to 10 recently closed, and groups. Replaces the saved session.
/// `profile`, when given, is the one the tabs belong to; refused once another is active.
pub fn save_session(session: TabSession, profile: Option<String>) -> Result<(), CtError> {
    Ok(ctx()?.save_session(profile.as_deref(), session)?)
}

pub fn load_session() -> Result<TabSession, CtError> {
    Ok(ctx()?.profile().session.load()?)
}
