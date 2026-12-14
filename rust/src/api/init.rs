use super::dto::CtError;
use crate::domain::model::{CoreConfig, InitResult};

/// Opens the database and wires services; < 15 ms without migrations. Does not load the
/// adblock engine (call `load_engine` after the first frame).
pub fn init_core(config: CoreConfig) -> Result<InitResult, CtError> {
    Ok(crate::app::init(config)?)
}

/// Writes queued history visits and statistics; call when the app goes to the background.
pub fn flush() -> Result<(), CtError> {
    Ok(super::dto::ctx()?.flush()?)
}
