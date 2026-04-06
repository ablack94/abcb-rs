use std::time::Duration;

use crate::auth::{build_jwt, build_ws_jwt};
use crate::error::CoinbaseError;

const DEFAULT_BASE_URL: &str = "https://api.coinbase.com";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Client for the Coinbase Advanced Trade API.
#[derive(Debug)]
pub struct CoinbaseClient {
    pub(crate) api_key: String,
    pub(crate) api_secret: String,
    pub(crate) base_url: String,
    pub(crate) http: reqwest::Client,
}

impl CoinbaseClient {
    /// Create a new client with default settings.
    pub fn new(api_key: impl Into<String>, api_secret: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            api_secret: api_secret.into(),
            base_url: DEFAULT_BASE_URL.into(),
            http: reqwest::Client::builder()
                .timeout(DEFAULT_TIMEOUT)
                .build()
                .expect("failed to build HTTP client"),
        }
    }

    /// Create a builder for more configuration options.
    pub fn builder() -> CoinbaseClientBuilder {
        CoinbaseClientBuilder::default()
    }

    /// Extract the host from the base URL for JWT signing.
    pub(crate) fn api_host(&self) -> &str {
        self.base_url
            .strip_prefix("https://")
            .or_else(|| self.base_url.strip_prefix("http://"))
            .unwrap_or(&self.base_url)
            .trim_end_matches('/')
    }

    /// Make an authenticated GET request and return the parsed JSON body.
    #[tracing::instrument(skip(self), fields(method = "GET"))]
    pub(crate) async fn get(&self, path: &str) -> Result<serde_json::Value, CoinbaseError> {
        let host = self.api_host();
        let jwt = build_jwt(&self.api_key, &self.api_secret, "GET", host, path)?;

        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .get(&url)
            .header("Authorization", format!("Bearer {}", jwt))
            .header("Content-Type", "application/json")
            .send()
            .await?;

        self.handle_response(resp).await
    }

    /// Make an authenticated POST request and return the parsed JSON body.
    #[tracing::instrument(skip(self, body), fields(method = "POST"))]
    pub(crate) async fn post(
        &self,
        path: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, CoinbaseError> {
        let body_str = serde_json::to_string(body)?;
        let host = self.api_host();
        let jwt = build_jwt(&self.api_key, &self.api_secret, "POST", host, path)?;

        let url = format!("{}{}", self.base_url, path);
        let resp = self
            .http
            .post(&url)
            .header("Authorization", format!("Bearer {}", jwt))
            .header("Content-Type", "application/json")
            .body(body_str)
            .send()
            .await?;

        self.handle_response(resp).await
    }

    /// Make an authenticated DELETE request and return the parsed JSON body.
    #[allow(dead_code)]
    #[tracing::instrument(skip(self, body), fields(method = "DELETE"))]
    pub(crate) async fn delete(
        &self,
        path: &str,
        body: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, CoinbaseError> {
        let host = self.api_host();
        let jwt = build_jwt(&self.api_key, &self.api_secret, "DELETE", host, path)?;

        let url = format!("{}{}", self.base_url, path);
        let mut req = self
            .http
            .delete(&url)
            .header("Authorization", format!("Bearer {}", jwt))
            .header("Content-Type", "application/json");

        if let Some(b) = body {
            req = req.body(serde_json::to_string(b)?);
        }

        let resp = req.send().await?;
        self.handle_response(resp).await
    }

    /// Handle a response: check status, parse body.
    async fn handle_response(
        &self,
        resp: reqwest::Response,
    ) -> Result<serde_json::Value, CoinbaseError> {
        let status = resp.status();
        let body = resp.text().await?;

        if !status.is_success() {
            tracing::error!(
                %status,
                body = &body[..body.len().min(500)],
                "Coinbase API error"
            );
            return Err(CoinbaseError::http(
                status.as_u16(),
                body[..body.len().min(500)].to_string(),
            ));
        }

        let data: serde_json::Value = serde_json::from_str(&body)?;
        Ok(data)
    }

    /// Build a JWT for WebSocket authentication.
    pub(crate) fn ws_jwt(&self) -> Result<String, CoinbaseError> {
        build_ws_jwt(&self.api_key, &self.api_secret)
    }
}

/// Builder for [`CoinbaseClient`].
#[derive(Default)]
pub struct CoinbaseClientBuilder {
    api_key: Option<String>,
    api_secret: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
}

impl CoinbaseClientBuilder {
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());
        self
    }

    pub fn api_secret(mut self, secret: impl Into<String>) -> Self {
        self.api_secret = Some(secret.into());
        self
    }

    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    pub fn build(self) -> Result<CoinbaseClient, CoinbaseError> {
        let api_key = self
            .api_key
            .ok_or_else(|| CoinbaseError::InvalidConfig("api_key is required".into()))?;
        let api_secret = self
            .api_secret
            .ok_or_else(|| CoinbaseError::InvalidConfig("api_secret is required".into()))?;

        let base_url = self.base_url.unwrap_or_else(|| DEFAULT_BASE_URL.into());
        let timeout = self.timeout.unwrap_or(DEFAULT_TIMEOUT);

        let http = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| CoinbaseError::InvalidConfig(format!("HTTP client build failed: {e}")))?;

        Ok(CoinbaseClient {
            api_key,
            api_secret,
            base_url,
            http,
        })
    }
}
