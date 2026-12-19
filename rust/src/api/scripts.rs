//! User scripts (docs/superpowers/specs/2026-12-19-five-features-design.md §5).

use super::dto::{ctx, CtError};
use crate::domain::model::UserScript;

/// Oldest first.
pub fn list() -> Result<Vec<UserScript>, CtError> {
    Ok(ctx()?.scripts.list()?)
}

/// A new script without `id`; InvalidInput when its header names no site. `enabled` sets the
/// switch (Undo after a delete); without it a new script starts on and an edit keeps it.
pub fn save(id: Option<i64>, source: String, enabled: Option<bool>) -> Result<UserScript, CtError> {
    Ok(ctx()?.scripts.save_as(id, &source, enabled)?)
}

pub fn set_enabled(id: i64, enabled: bool) -> Result<(), CtError> {
    Ok(ctx()?.scripts.set_enabled(id, enabled)?)
}

pub fn delete(id: i64) -> Result<(), CtError> {
    Ok(ctx()?.scripts.delete(id)?)
}

/// One document-start source per enabled script that may run on `url`'s origin, oldest first.
/// Normal tabs only: the platforms never ask for incognito tabs.
pub fn for_url(url: String) -> Result<Vec<String>, CtError> {
    Ok(ctx()?.scripts.for_url(&url))
}

/// Every switched-on script, each behind its own address guard (Android, all origins).
pub fn all_enabled() -> Result<Vec<String>, CtError> {
    Ok(ctx()?.scripts.all_enabled())
}
