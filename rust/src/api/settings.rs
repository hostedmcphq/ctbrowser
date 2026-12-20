use super::dto::{ctx, CtError};
use crate::domain::model::{Settings, TabSession};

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
pub fn saves_data(metered: bool) -> bool {
    ctx().is_ok_and(|c| c.settings.get().saves_data(metered))
}

/// What the page gets at document start, in every frame, while [`saves_data`].
pub fn video_script() -> &'static str {
    crate::app::settings::VIDEO_SCRIPT
}

/// Normal tabs only: open ones, up to 10 recently closed, and groups. Replaces the saved session.
/// `profile`, when given, is the one the tabs belong to; refused once another is active.
pub fn save_session(session: TabSession, profile: Option<String>) -> Result<(), CtError> {
    Ok(ctx()?.save_session(profile.as_deref(), session)?)
}

pub fn load_session() -> Result<TabSession, CtError> {
    Ok(ctx()?.profile().session.load()?)
}
