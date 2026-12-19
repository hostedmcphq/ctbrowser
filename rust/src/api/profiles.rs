//! Profiles (docs/03 §6.12): which exist, which is active, and the change from one to another.

use super::dto::{ctx, CtError};
use crate::domain::model::{Profile, Profiles};

pub fn list() -> Result<Profiles, CtError> {
    Ok(ctx()?.profiles()?)
}

/// `id` is a new lower-case UUID from the app.
pub fn create(id: String, name: String, color: u8) -> Result<Profile, CtError> {
    Ok(ctx()?.create_profile(&id, &name, color)?)
}

pub fn update(id: String, name: String, color: u8) -> Result<Profile, CtError> {
    Ok(ctx()?.update_profile(&id, &name, color)?)
}

/// Save the old profile's session first, load the new one's after.
pub fn switch(id: String) -> Result<(), CtError> {
    Ok(ctx()?.switch_profile(&id)?)
}

/// Never Main or the active profile.
pub fn delete(id: String) -> Result<(), CtError> {
    Ok(ctx()?.delete_profile(&id)?)
}

/// Clear data on exit for the inactive profiles; `types` as in `clear_on_exit_types`.
pub fn clear_others(types: Vec<String>) -> Result<(), CtError> {
    Ok(ctx()?.clear_other_profiles(&types)?)
}
