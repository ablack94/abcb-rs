//! `abcb-rs` — Standalone Rust client for the Coinbase Advanced Trade API.
//!
//! Two independently-selectable cargo features:
//! - `rest` — HTTP client (`CoinbaseClient`, capability traits)
//! - `ws`   — WebSocket streams (`MarketStream`, `UserStream`)
//!
//! Both are enabled by default.

#[cfg(any(feature = "rest", feature = "ws"))]
pub mod auth;

#[cfg(feature = "rest")]
pub mod api;
#[cfg(feature = "rest")]
pub mod client;
#[cfg(feature = "rest")]
pub mod rest;

pub mod error;
pub mod primitives;
pub mod types;

#[cfg(feature = "ws")]
pub mod ws;

#[cfg(feature = "rest")]
pub use api::{
    CancelOrders, EditOrder, GetAccounts, GetBestBidAsk, GetFills, GetOrders, GetProduct,
    GetProductBook, GetProducts, PlaceOrder,
};
#[cfg(feature = "rest")]
pub use client::{CoinbaseClient, CoinbaseClientBuilder};
#[cfg(any(feature = "rest", feature = "ws"))]
pub use error::AuthError;
#[cfg(feature = "rest")]
pub use error::{ConfigError, RestError};
#[cfg(feature = "ws")]
pub use error::WsError;
pub use primitives::*;
pub use types::*;
#[cfg(feature = "ws")]
pub use ws::{
    Channel, L2Side, L2Update, MarketEvent, MarketEventEnvelope, MarketStream, OrderUpdateData,
    UserEvent, UserEventEnvelope, UserStream,
};
