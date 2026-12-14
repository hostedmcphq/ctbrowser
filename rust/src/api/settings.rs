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

/// Normal tabs only: open ones, up to 10 recently closed, and groups. Replaces the saved session.
pub fn save_session(session: TabSession) -> Result<(), CtError> {
    Ok(ctx()?.settings.save_session(session)?)
}

pub fn load_session() -> Result<TabSession, CtError> {
    Ok(ctx()?.settings.load_session()?)
}
