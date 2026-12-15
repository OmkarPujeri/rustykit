use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum KitError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),

    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Cryptography error: {0}")]
    CryptoError(String),

    #[error("Execution failed: {0}")]
    ExecutionFailed(String),

    #[error("External tool unavailable: {0}")]
    ExternalToolMissing(String),
}

#[derive(Debug, Clone, Serialize)]
pub struct SerializedError {
    pub code: String,
    pub message: String,
}

impl From<KitError> for SerializedError {
    fn from(err: KitError) -> Self {
        let code = match &err {
            KitError::InvalidInput(_) => "INVALID_INPUT",
            KitError::Io(_) => "IO_ERROR",
            KitError::UnsupportedFormat(_) => "UNSUPPORTED_FORMAT",
            KitError::ParseError(_) => "PARSE_ERROR",
            KitError::CryptoError(_) => "CRYPTO_ERROR",
            KitError::ExecutionFailed(_) => "EXECUTION_FAILED",
            KitError::ExternalToolMissing(_) => "EXTERNAL_TOOL_MISSING",
        };
        Self {
            code: code.to_string(),
            message: err.to_string(),
        }
    }
}

pub type KitResult<T> = Result<T, KitError>;
