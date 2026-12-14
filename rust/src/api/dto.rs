//! Bridge error type. Data types crossing the bridge live in `domain::model` (docs/03 §8).

use crate::app::AppContext;
use crate::domain::error::DomainError;

#[derive(Debug, thiserror::Error)]
pub enum CtError {
    #[error("core not initialized")]
    NotInitialized,
    #[error("storage: {0}")]
    Storage(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("filter list rejected: {0}")]
    FilterRejected(String),
    #[error("engine: {0}")]
    Engine(String),
}

impl From<DomainError> for CtError {
    fn from(e: DomainError) -> Self {
        match e {
            DomainError::Storage(m) => CtError::Storage(m),
            DomainError::InvalidInput(m) => CtError::InvalidInput(m),
            DomainError::FilterRejected(m) => CtError::FilterRejected(m),
            DomainError::Engine(m) => CtError::Engine(m),
        }
    }
}

pub(crate) fn ctx() -> Result<&'static AppContext, CtError> {
    crate::app::ctx().map_err(|_| CtError::NotInitialized)
}
