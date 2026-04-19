//! Exchange-agnostic primitive types (prices, sizes, IDs, timestamps).
//!
//! This module is intentionally self-contained — it depends only on external
//! crates (`serde`, `rust_decimal`, `chrono`) — so it can be lifted into a
//! standalone crate (e.g. `exchange-primitives`) and shared across multiple
//! exchange clients with no source changes.

mod decimal;
mod ids;
mod sides;

pub use decimal::{Amount, Price, Size};
pub use ids::{AccountId, ClientOrderId, Currency, EntryId, OrderId, ProductId, TradeId, UserId};
pub use sides::{
    LiquidityIndicator, OrderSide, OrderStatus, OrderType, ProductType, StopDirection,
};
