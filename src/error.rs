use std::fmt;

/// Errors returned by the Coinbase client.
#[derive(Debug, thiserror::Error)]
pub enum CoinbaseError {
    /// Authentication failure (bad key, secret too short, etc.)
    #[error("auth error: {0}")]
    Auth(String),

    /// HTTP error from the Coinbase API.
    #[error("HTTP {status}: {body}")]
    Http {
        status: u16,
        body: String,
    },

    /// JSON serialization/deserialization error.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// HTTP transport error (network, timeout, etc.)
    #[error("request error: {0}")]
    Request(#[from] reqwest::Error),

    /// WebSocket error.
    #[error("websocket error: {0}")]
    WebSocket(String),

    /// Invalid client configuration.
    #[error("invalid config: {0}")]
    InvalidConfig(String),
}

impl CoinbaseError {
    pub fn http(status: u16, body: impl Into<String>) -> Self {
        Self::Http { status, body: body.into() }
    }

    pub fn ws(msg: impl fmt::Display) -> Self {
        Self::WebSocket(msg.to_string())
    }
}
