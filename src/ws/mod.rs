pub mod market;
pub mod user;

use serde::{Deserialize, Serialize};

pub use market::{MarketEvent, MarketStream};
pub use user::{OrderUpdateData, UserEvent, UserStream};

/// WebSocket channels available for subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Channel {
    Level2,
    Ticker,
    Heartbeats,
}

impl Channel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Channel::Level2 => "level2",
            Channel::Ticker => "ticker",
            Channel::Heartbeats => "heartbeats",
        }
    }
}

pub(crate) const COINBASE_MARKET_WS: &str = "wss://advanced-trade-ws.coinbase.com";
pub(crate) const COINBASE_USER_WS: &str = "wss://advanced-trade-ws-user.coinbase.com";
