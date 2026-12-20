use super::dto::{ctx, CtError};
use crate::domain::model::{ApplyOutcome, EngineStatus, FetchPlan, FilterListInfo, FilterPreset};

pub fn list_filters() -> Result<Vec<FilterListInfo>, CtError> {
    Ok(ctx()?.filters.list()?)
}

/// Lists that are due for a check (all enabled lists with `force`). `metered`: the network costs
/// money; with the data saver on, only lists never fetched are due.
pub fn plan_update(force: bool, metered: bool) -> Result<Vec<FetchPlan>, CtError> {
    let c = ctx()?;
    let hold = c.settings.get().saves_data(metered);
    Ok(c.filters.plan_update(force, hold)?)
}

/// Response of a planned GET. `NeedsIncludes` asks for `apply_include` per URL.
pub fn apply_list(
    id: String,
    status: u16,
    body: Vec<u8>,
    etag: Option<String>,
    last_modified: Option<String>,
) -> Result<ApplyOutcome, CtError> {
    Ok(ctx()?.filters.apply(
        &id,
        status,
        &body,
        etag.as_deref(),
        last_modified.as_deref(),
    )?)
}

/// One `!#include` sub-file of list `id`; `Updated` once every sub-file is in.
pub fn apply_include(id: String, url: String, body: Vec<u8>) -> Result<ApplyOutcome, CtError> {
    Ok(ctx()?.filters.apply_include(&id, &url, &body)?)
}

/// Call once after a round of `apply_*` returned at least one `Updated`.
pub fn rebuild_engine() -> Result<EngineStatus, CtError> {
    Ok(ctx()?.filters.rebuild()?)
}

pub fn set_preset(preset: FilterPreset) -> Result<(), CtError> {
    let c = ctx()?;
    c.filters.set_preset(preset)?;
    let mut s = c.settings.get();
    s.filter_preset = preset.key().into();
    Ok(c.settings.save(s)?)
}

/// Switching one list by hand moves the preset to "kustom".
pub fn set_list_enabled(id: String, enabled: bool) -> Result<(), CtError> {
    let c = ctx()?;
    c.filters.set_enabled(&id, enabled)?;
    let mut s = c.settings.get();
    s.filter_preset = "kustom".into();
    Ok(c.settings.save(s)?)
}

/// https only. Downloaded on the next `plan_update`.
pub fn add_custom_list(url: String) -> Result<FilterListInfo, CtError> {
    Ok(ctx()?.filters.add_custom(&url)?)
}
