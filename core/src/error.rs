use thiserror::Error;

#[derive(Debug, Error, uniffi::Error)]
pub enum CoreError {
    #[error("Database error: {detail}")]
    Database { detail: String },

    #[error("Invalid input: {detail}")]
    InvalidInput { detail: String },

    #[error("Not found: {detail}")]
    NotFound { detail: String },

    #[error("Serialization error: {detail}")]
    Serialization { detail: String },

    #[error("Date/time error: {detail}")]
    DateTime { detail: String },

    #[error("Rule conflict: {detail}")]
    Conflict { detail: String },

    #[error("Internal error: {detail}")]
    Internal { detail: String },
}

impl From<rusqlite::Error> for CoreError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Database {
            detail: err.to_string(),
        }
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(err: serde_json::Error) -> Self {
        Self::Serialization {
            detail: err.to_string(),
        }
    }
}

impl From<jiff::Error> for CoreError {
    fn from(err: jiff::Error) -> Self {
        Self::DateTime {
            detail: err.to_string(),
        }
    }
}

impl<T> From<std::sync::PoisonError<T>> for CoreError {
    fn from(_: std::sync::PoisonError<T>) -> Self {
        Self::Internal {
            detail: "Database lock poisoned".to_string(),
        }
    }
}

pub type CoreResult<T> = Result<T, CoreError>;
