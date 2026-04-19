#[cfg(any(feature = "rest", feature = "ws"))]
use std::fmt;

/// Failure to sign a request — usually a malformed API secret.
///
/// Used by both REST and WebSocket flows, since both authenticate with a JWT.
#[cfg(any(feature = "rest", feature = "ws"))]
#[derive(Debug, thiserror::Error)]
#[error("auth error: {0}")]
pub struct AuthError(String);

#[cfg(any(feature = "rest", feature = "ws"))]
impl AuthError {
    pub(crate) fn new(msg: impl fmt::Display) -> Self {
        Self(msg.to_string())
    }
}

/// Errors returned from REST API calls.
#[cfg(feature = "rest")]
#[derive(Debug, thiserror::Error)]
pub enum RestError {
    #[error(transparent)]
    Auth(#[from] AuthError),

    #[error("HTTP {status}: {body}")]
    Http { status: u16, body: String },

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("request error: {0}")]
    Request(#[from] reqwest::Error),
}

#[cfg(feature = "rest")]
impl RestError {
    pub fn http(status: u16, body: impl Into<String>) -> Self {
        Self::Http {
            status,
            body: body.into(),
        }
    }
}

/// Errors returned from WebSocket connections.
#[cfg(feature = "ws")]
#[derive(Debug, thiserror::Error)]
pub enum WsError {
    #[error(transparent)]
    Auth(#[from] AuthError),

    #[error("websocket error: {0}")]
    Connection(String),
}

#[cfg(feature = "ws")]
impl WsError {
    pub fn connection(msg: impl fmt::Display) -> Self {
        Self::Connection(msg.to_string())
    }
}

/// Errors from constructing a [`crate::CoinbaseClient`] via its builder.
#[cfg(feature = "rest")]
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required field: {0}")]
    MissingField(&'static str),

    #[error("HTTP client build failed: {0}")]
    HttpClient(#[from] reqwest::Error),
}
