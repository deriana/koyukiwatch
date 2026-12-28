/// Unified error type exposed across Rust and UniFFI boundaries.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("Network request failed: {msg}")]
    Network { msg: String },
    #[error("Database error: {msg}")]
    Database { msg: String },
    #[error("HTML/JSON parse error: {msg}")]
    Parse { msg: String },
    #[error("File I/O error: {msg}")]
    Io { msg: String },
    #[error("Resource not found: {msg}")]
    NotFound { msg: String },
    #[error("Invalid configuration or missing API key: {msg}")]
    Config { msg: String },
}

impl From<rusqlite::Error> for CoreError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Database {
            msg: err.to_string(),
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(err: std::io::Error) -> Self {
        Self::Io {
            msg: err.to_string(),
        }
    }
}

impl From<reqwest::Error> for CoreError {
    fn from(err: reqwest::Error) -> Self {
        Self::Network {
            msg: err.to_string(),
        }
    }
}

impl From<serde_json::Error> for CoreError {
    fn from(err: serde_json::Error) -> Self {
        Self::Parse {
            msg: err.to_string(),
        }
    }
}

impl From<url::ParseError> for CoreError {
    fn from(err: url::ParseError) -> Self {
        Self::Config {
            msg: format!("Invalid URL: {err}"),
        }
    }
}
