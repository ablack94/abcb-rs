use chrono::{DateTime, Utc};
use futures::{SinkExt, Stream};
use serde::Deserialize;
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::error::WsError;
use crate::primitives::{Price, ProductId, Size};
use crate::types::BookLevel;

use super::stream::{build_subscribe_message, run, WsSink, WsSubscription};
use super::{Channel, COINBASE_MARKET_WS};

/// Transport-level envelope wrapping a single decoded market event.
///
/// Every event carries the message's `sequence_num` and `timestamp` so callers
/// can detect gaps and correlate events across channels.
#[derive(Debug, Clone)]
pub struct MarketEventEnvelope {
    pub sequence_num: u64,
    pub timestamp: DateTime<Utc>,
    pub event: MarketEvent,
}

/// Events received from the market data WebSocket.
#[derive(Debug, Clone)]
pub enum MarketEvent {
    /// Full snapshot of the order book.
    L2Snapshot {
        product_id: ProductId,
        bids: Vec<BookLevel>,
        asks: Vec<BookLevel>,
    },
    /// Incremental update to the order book.
    L2Update {
        product_id: ProductId,
        updates: Vec<L2Update>,
    },
    /// Ticker update.
    Ticker {
        product_id: ProductId,
        price: Option<Price>,
        volume_24h: Option<Size>,
        best_bid: Option<Price>,
        best_ask: Option<Price>,
        best_bid_quantity: Option<Size>,
        best_ask_quantity: Option<Size>,
    },
    /// Heartbeat from the server.
    Heartbeat { counter: u64 },
}

/// Side of a level2 book update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum L2Side {
    Bid,
    Ask,
}

/// A single level2 update entry.
#[derive(Debug, Clone)]
pub struct L2Update {
    pub side: L2Side,
    pub price: Price,
    pub size: Size,
    pub event_time: Option<DateTime<Utc>>,
}

/// Async stream of market data events from Coinbase WebSocket.
pub struct MarketStream {
    rx: tokio::sync::mpsc::Receiver<Result<MarketEventEnvelope, WsError>>,
}

struct MarketSubscription {
    product_ids: Vec<ProductId>,
    channels: Vec<Channel>,
}

impl WsSubscription for MarketSubscription {
    type Event = MarketEventEnvelope;
    const URL: &'static str = COINBASE_MARKET_WS;

    async fn subscribe(&self, sink: &mut WsSink, jwt: &str) -> Result<(), WsError> {
        for channel in &self.channels {
            sink.send(build_subscribe_message(
                channel.as_str(),
                &self.product_ids,
                jwt,
            ))
            .await
            .map_err(WsError::connection)?;
        }
        sink.send(build_subscribe_message(
            "heartbeats",
            &self.product_ids,
            jwt,
        ))
        .await
        .map_err(WsError::connection)?;
        Ok(())
    }

    fn parse(text: &str) -> Vec<Self::Event> {
        parse_market_message(text)
    }
}

impl MarketStream {
    /// Connect to the market data WebSocket and subscribe to the given channels.
    #[tracing::instrument(skip(api_key, api_secret))]
    pub async fn connect(
        api_key: &str,
        api_secret: &str,
        product_ids: &[ProductId],
        channels: &[Channel],
    ) -> Result<Self, WsError> {
        let subscription = MarketSubscription {
            product_ids: product_ids.to_vec(),
            channels: channels.to_vec(),
        };
        let rx = run(subscription, api_key.to_string(), api_secret.to_string()).await?;
        Ok(Self { rx })
    }
}

impl Stream for MarketStream {
    type Item = Result<MarketEventEnvelope, WsError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

/// Wire envelope shared across all market-channel messages.
#[derive(Deserialize)]
struct WireEnvelope {
    channel: String,
    #[serde(default = "default_timestamp")]
    timestamp: DateTime<Utc>,
    #[serde(default)]
    sequence_num: u64,
    #[serde(default)]
    events: Vec<serde_json::Value>,
}

fn default_timestamp() -> DateTime<Utc> {
    DateTime::<Utc>::MIN_UTC
}

/// Parse a raw WebSocket text message into a list of envelopes.
///
/// Returns an empty vec on malformed JSON or unknown channels.
pub(crate) fn parse_market_message(text: &str) -> Vec<MarketEventEnvelope> {
    let msg: WireEnvelope = match serde_json::from_str(text) {
        Ok(m) => m,
        Err(_) => return Vec::new(),
    };

    let wrap = |event| MarketEventEnvelope {
        sequence_num: msg.sequence_num,
        timestamp: msg.timestamp,
        event,
    };

    match msg.channel.as_str() {
        "l2_data" => msg.events.iter().filter_map(parse_l2_event).map(wrap).collect(),
        "ticker" | "ticker_batch" => msg
            .events
            .iter()
            .flat_map(parse_ticker_events)
            .map(wrap)
            .collect(),
        "heartbeats" => msg
            .events
            .iter()
            .filter_map(parse_heartbeat_event)
            .map(wrap)
            .collect(),
        _ => Vec::new(),
    }
}

#[derive(Deserialize)]
struct L2EventWire {
    r#type: String,
    product_id: String,
    #[serde(default)]
    updates: Vec<L2UpdateWire>,
}

#[derive(Deserialize)]
struct L2UpdateWire {
    side: String,
    price_level: Price,
    new_quantity: Size,
    #[serde(default)]
    event_time: Option<DateTime<Utc>>,
}

fn parse_l2_event(ev: &serde_json::Value) -> Option<MarketEvent> {
    let e: L2EventWire = serde_json::from_value(ev.clone()).ok()?;
    let product_id = ProductId::from(e.product_id.as_str());

    match e.r#type.as_str() {
        "snapshot" => {
            let mut bids = Vec::with_capacity(e.updates.len());
            let mut asks = Vec::with_capacity(e.updates.len());
            for u in e.updates {
                let level = BookLevel {
                    price: u.price_level,
                    size: u.new_quantity,
                };
                match u.side.as_str() {
                    "bid" => bids.push(level),
                    "ask" | "offer" => asks.push(level),
                    _ => {}
                }
            }
            Some(MarketEvent::L2Snapshot {
                product_id,
                bids,
                asks,
            })
        }
        "update" => {
            let updates = e
                .updates
                .into_iter()
                .filter_map(|u| {
                    let side = match u.side.as_str() {
                        "bid" => L2Side::Bid,
                        "ask" | "offer" => L2Side::Ask,
                        _ => return None,
                    };
                    Some(L2Update {
                        side,
                        price: u.price_level,
                        size: u.new_quantity,
                        event_time: u.event_time,
                    })
                })
                .collect();
            Some(MarketEvent::L2Update {
                product_id,
                updates,
            })
        }
        _ => None,
    }
}

#[derive(Deserialize)]
struct TickerEventWire {
    #[serde(default)]
    tickers: Vec<TickerWire>,
}

#[derive(Deserialize)]
struct TickerWire {
    product_id: String,
    #[serde(default)]
    price: Option<Price>,
    #[serde(default, rename = "volume_24_h")]
    volume_24h: Option<Size>,
    #[serde(default)]
    best_bid: Option<Price>,
    #[serde(default)]
    best_ask: Option<Price>,
    #[serde(default)]
    best_bid_quantity: Option<Size>,
    #[serde(default)]
    best_ask_quantity: Option<Size>,
}

fn parse_ticker_events(ev: &serde_json::Value) -> Vec<MarketEvent> {
    let e: TickerEventWire = match serde_json::from_value(ev.clone()) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    e.tickers
        .into_iter()
        .map(|t| MarketEvent::Ticker {
            product_id: ProductId::from(t.product_id.as_str()),
            price: t.price,
            volume_24h: t.volume_24h,
            best_bid: t.best_bid,
            best_ask: t.best_ask,
            best_bid_quantity: t.best_bid_quantity,
            best_ask_quantity: t.best_ask_quantity,
        })
        .collect()
}

#[derive(Deserialize)]
struct HeartbeatEventWire {
    #[serde(default)]
    heartbeat_counter: Option<String>,
}

fn parse_heartbeat_event(ev: &serde_json::Value) -> Option<MarketEvent> {
    let e: HeartbeatEventWire = serde_json::from_value(ev.clone()).ok()?;
    let counter = e.heartbeat_counter?.parse().ok()?;
    Some(MarketEvent::Heartbeat { counter })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn dec(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn l2_snapshot_parsing() {
        let msg = serde_json::json!({
            "channel": "l2_data",
            "sequence_num": 7,
            "timestamp": "2024-01-01T00:00:00Z",
            "events": [{
                "type": "snapshot",
                "product_id": "BTC-USD",
                "updates": [
                    {"side": "bid", "price_level": "50000.00", "new_quantity": "1.5"},
                    {"side": "ask", "price_level": "50001.00", "new_quantity": "0.8"}
                ]
            }]
        });

        let envs = parse_market_message(&msg.to_string());
        assert_eq!(envs.len(), 1);
        assert_eq!(envs[0].sequence_num, 7);
        match &envs[0].event {
            MarketEvent::L2Snapshot {
                product_id,
                bids,
                asks,
            } => {
                assert_eq!(product_id.as_str(), "BTC-USD");
                assert_eq!(bids.len(), 1);
                assert_eq!(asks.len(), 1);
                assert_eq!(bids[0].price, Price::from(dec("50000.00")));
            }
            other => panic!("Expected L2Snapshot, got {:?}", other),
        }
    }

    #[test]
    fn l2_update_parsing() {
        let msg = serde_json::json!({
            "channel": "l2_data",
            "sequence_num": 8,
            "events": [{
                "type": "update",
                "product_id": "ETH-USD",
                "updates": [
                    {"side": "bid", "price_level": "3000.00", "new_quantity": "10.0", "event_time": "2024-01-01T00:00:01Z"},
                    {"side": "ask", "price_level": "3001.00", "new_quantity": "0"}
                ]
            }]
        });

        let envs = parse_market_message(&msg.to_string());
        assert_eq!(envs.len(), 1);
        match &envs[0].event {
            MarketEvent::L2Update {
                product_id,
                updates,
            } => {
                assert_eq!(product_id.as_str(), "ETH-USD");
                assert_eq!(updates.len(), 2);
                assert_eq!(updates[0].side, L2Side::Bid);
                assert!(updates[0].event_time.is_some());
                assert_eq!(updates[1].side, L2Side::Ask);
            }
            other => panic!("Expected L2Update, got {:?}", other),
        }
    }

    #[test]
    fn ticker_parsing() {
        let msg = serde_json::json!({
            "channel": "ticker",
            "sequence_num": 9,
            "events": [{
                "type": "update",
                "tickers": [{
                    "product_id": "BTC-USD",
                    "price": "50000",
                    "volume_24_h": "12345.6",
                    "best_bid": "49999",
                    "best_ask": "50001",
                    "best_bid_quantity": "1.0",
                    "best_ask_quantity": "0.5"
                }]
            }]
        });
        let envs = parse_market_message(&msg.to_string());
        assert_eq!(envs.len(), 1);
        match &envs[0].event {
            MarketEvent::Ticker {
                product_id,
                price,
                best_bid,
                best_ask,
                best_bid_quantity,
                best_ask_quantity,
                ..
            } => {
                assert_eq!(product_id.as_str(), "BTC-USD");
                assert_eq!(*price, Some(Price::from(dec("50000"))));
                assert_eq!(*best_bid, Some(Price::from(dec("49999"))));
                assert_eq!(*best_ask, Some(Price::from(dec("50001"))));
                assert_eq!(*best_bid_quantity, Some(Size::from(dec("1.0"))));
                assert_eq!(*best_ask_quantity, Some(Size::from(dec("0.5"))));
            }
            other => panic!("Expected Ticker, got {:?}", other),
        }
    }

    #[test]
    fn heartbeat_parsing() {
        let msg = serde_json::json!({
            "channel": "heartbeats",
            "sequence_num": 10,
            "events": [{
                "heartbeat_counter": "42"
            }]
        });
        let envs = parse_market_message(&msg.to_string());
        assert_eq!(envs.len(), 1);
        match &envs[0].event {
            MarketEvent::Heartbeat { counter } => assert_eq!(*counter, 42),
            other => panic!("Expected Heartbeat, got {:?}", other),
        }
    }

    #[test]
    fn unknown_channel_returns_empty() {
        let msg = serde_json::json!({
            "channel": "unknown_channel",
            "events": [{}]
        });
        assert!(parse_market_message(&msg.to_string()).is_empty());
    }

    #[test]
    fn invalid_json_returns_empty() {
        assert!(parse_market_message("not json").is_empty());
    }
}
