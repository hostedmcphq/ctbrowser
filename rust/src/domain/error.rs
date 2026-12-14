#[derive(Debug, thiserror::Error)]
pub enum DomainError {
    #[error("storage: {0}")]
    Storage(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("filter list rejected: {0}")]
    FilterRejected(String),
    #[error("engine: {0}")]
    Engine(String),
}

pub type Result<T> = std::result::Result<T, DomainError>;

impl From<std::io::Error> for DomainError {
    fn from(e: std::io::Error) -> Self {
        DomainError::Storage(e.to_string())
    }
}

impl From<serde_json::Error> for DomainError {
    fn from(e: serde_json::Error) -> Self {
        DomainError::Storage(e.to_string())
    }
}
