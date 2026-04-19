use chrono::{DateTime, Utc};
use futures::{SinkExt, Stream};
use serde::Deserialize;
use std::pin::Pin;
use std::task::{Context, Poll};

use crate::error::WsError;
use crate::primitives::{
    Amount, ClientOrderId, OrderId, OrderSide, OrderStatus, OrderType, Price, ProductId, Size,
};

use super::stream::{build_subscribe_message, run, WsSink, WsSubscription};
use super::COINBASE_USER_WS;

/// Transport-level envelope wrapping a single decoded user event.
///
/// Carries `sequence_num` and `timestamp` from the Coinbase message so callers
/// can detect gaps and correlate events across channels.
#[derive(Debug, Clone)]
pub struct UserEventEnvelope {
    pub sequence_num: u64,
    pub timestamp: DateTime<Utc>,
    pub event: UserEvent,
}

/// Events received from the user/order WebSocket.
#[derive(Debug, Clone)]
pub enum UserEvent {
    /// An order has been updated (placed, partially filled, filled, cancelled, etc.)
    OrderUpdate(Box<OrderUpdateData>),
    /// Heartbeat from the server.
    Heartbeat { counter: u64 },
}

/// Data for an order update event.
///
/// Mirrors Coinbase's `user` channel order payload. Optional fields are
/// preserved as `Option<_>` so missing or empty values are distinguishable
/// from zero/default.
#[derive(Debug, Clone)]
pub struct OrderUpdateData {
    pub order_id: OrderId,
    pub client_order_id: ClientOrderId,
    pub product_id: ProductId,
    pub side: Option<OrderSide>,
    pub status: Option<OrderStatus>,
    pub order_type: Option<OrderType>,
    pub time_in_force: Option<String>,
    pub avg_price: Option<Price>,
    pub limit_price: Option<Price>,
    pub stop_price: Option<Price>,
    pub cumulative_quantity: Option<Size>,
    pub leaves_quantity: Option<Size>,
    pub filled_value: Option<Amount>,
    pub total_fees: Option<Amount>,
    pub total_value_after_fees: Option<Amount>,
    pub outstanding_hold_amount: Option<Amount>,
    pub number_of_fills: Option<u64>,
    pub trigger_status: Option<String>,
    pub reject_reason: Option<String>,
    pub cancel_reason: Option<String>,
    pub creation_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
}

/// Async stream of user/order events from Coinbase WebSocket.
pub struct UserStream {
    rx: tokio::sync::mpsc::Receiver<Result<UserEventEnvelope, WsError>>,
}

struct UserSubscription {
    product_ids: Vec<ProductId>,
}

impl WsSubscription for UserSubscription {
    type Event = UserEventEnvelope;
    const URL: &'static str = COINBASE_USER_WS;

    async fn subscribe(&self, sink: &mut WsSink, jwt: &str) -> Result<(), WsError> {
        sink.send(build_subscribe_message("user", &self.product_ids, jwt))
            .await
            .map_err(WsError::connection)?;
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
        parse_user_message(text)
    }
}

impl UserStream {
    #[tracing::instrument(skip(api_key, api_secret))]
    pub async fn connect(
        api_key: &str,
        api_secret: &str,
        product_ids: &[ProductId],
    ) -> Result<Self, WsError> {
        let subscription = UserSubscription {
            product_ids: product_ids.to_vec(),
        };
        let rx = run(subscription, api_key.to_string(), api_secret.to_string()).await?;
        Ok(Self { rx })
    }
}

impl Stream for UserStream {
    type Item = Result<UserEventEnvelope, WsError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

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
pub(crate) fn parse_user_message(text: &str) -> Vec<UserEventEnvelope> {
    let msg: WireEnvelope = match serde_json::from_str(text) {
        Ok(m) => m,
        Err(_) => return Vec::new(),
    };

    let wrap = |event| UserEventEnvelope {
        sequence_num: msg.sequence_num,
        timestamp: msg.timestamp,
        event,
    };

    match msg.channel.as_str() {
        "user" => msg
            .events
            .iter()
            .flat_map(parse_user_event)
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

fn parse_user_event(ev: &serde_json::Value) -> Vec<UserEvent> {
    let Some(orders) = ev.get("orders").and_then(|o| o.as_array()) else {
        return Vec::new();
    };
    orders
        .iter()
        .filter_map(parse_order_wire)
        .map(|data| UserEvent::OrderUpdate(Box::new(data)))
        .collect()
}

#[derive(Deserialize)]
struct OrderWire {
    #[serde(default)]
    order_id: String,
    #[serde(default)]
    client_order_id: String,
    #[serde(default)]
    product_id: String,
    #[serde(default)]
    order_side: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    order_type: Option<String>,
    #[serde(default)]
    time_in_force: Option<String>,
    #[serde(default)]
    avg_price: Option<Price>,
    #[serde(default)]
    limit_price: Option<Price>,
    #[serde(default)]
    stop_price: Option<Price>,
    #[serde(default)]
    cumulative_quantity: Option<Size>,
    #[serde(default)]
    leaves_quantity: Option<Size>,
    #[serde(default)]
    filled_value: Option<Amount>,
    #[serde(default)]
    total_fees: Option<Amount>,
    #[serde(default)]
    total_value_after_fees: Option<Amount>,
    #[serde(default)]
    outstanding_hold_amount: Option<Amount>,
    #[serde(default)]
    number_of_fills: Option<NumOrString>,
    #[serde(default)]
    trigger_status: Option<String>,
    #[serde(default)]
    reject_reason: Option<String>,
    #[serde(default)]
    cancel_reason: Option<String>,
    #[serde(default)]
    creation_time: Option<String>,
    #[serde(default)]
    end_time: Option<String>,
}

/// Coinbase sometimes sends numeric-looking fields as strings.
#[derive(Deserialize)]
#[serde(untagged)]
enum NumOrString {
    Num(u64),
    Str(String),
}

impl NumOrString {
    fn into_u64(self) -> Option<u64> {
        match self {
            NumOrString::Num(n) => Some(n),
            NumOrString::Str(s) => s.parse().ok(),
        }
    }
}

fn parse_order_wire(v: &serde_json::Value) -> Option<OrderUpdateData> {
    let w: OrderWire = serde_json::from_value(v.clone()).ok()?;

    let side = w.order_side.as_deref().and_then(|s| match s {
        "BUY" => Some(OrderSide::Buy),
        "SELL" => Some(OrderSide::Sell),
        _ => None,
    });
    let status = w.status.as_deref().and_then(|s| match s {
        "PENDING" => Some(OrderStatus::Pending),
        "OPEN" => Some(OrderStatus::Open),
        "FILLED" => Some(OrderStatus::Filled),
        "CANCELLED" => Some(OrderStatus::Cancelled),
        "EXPIRED" => Some(OrderStatus::Expired),
        "FAILED" => Some(OrderStatus::Failed),
        _ => None,
    });
    let order_type = w.order_type.as_deref().and_then(|s| match s {
        "LIMIT" => Some(OrderType::Limit),
        "MARKET" => Some(OrderType::Market),
        "STOP_LIMIT" => Some(OrderType::StopLimit),
        _ => None,
    });

    Some(OrderUpdateData {
        order_id: OrderId::new(w.order_id),
        client_order_id: ClientOrderId::new(w.client_order_id),
        product_id: ProductId::new(w.product_id),
        side,
        status,
        order_type,
        time_in_force: blank_to_none(w.time_in_force),
        avg_price: w.avg_price,
        limit_price: w.limit_price,
        stop_price: w.stop_price,
        cumulative_quantity: w.cumulative_quantity,
        leaves_quantity: w.leaves_quantity,
        filled_value: w.filled_value,
        total_fees: w.total_fees,
        total_value_after_fees: w.total_value_after_fees,
        outstanding_hold_amount: w.outstanding_hold_amount,
        number_of_fills: w.number_of_fills.and_then(NumOrString::into_u64),
        trigger_status: blank_to_none(w.trigger_status),
        reject_reason: blank_to_none(w.reject_reason),
        cancel_reason: blank_to_none(w.cancel_reason),
        creation_time: parse_ts(w.creation_time),
        end_time: parse_ts(w.end_time),
    })
}

fn parse_ts(s: Option<String>) -> Option<DateTime<Utc>> {
    s.filter(|s| !s.is_empty())
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

fn blank_to_none(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.is_empty())
}

#[derive(Deserialize)]
struct HeartbeatEventWire {
    #[serde(default)]
    heartbeat_counter: Option<String>,
}

fn parse_heartbeat_event(ev: &serde_json::Value) -> Option<UserEvent> {
    let e: HeartbeatEventWire = serde_json::from_value(ev.clone()).ok()?;
    let counter = e.heartbeat_counter?.parse().ok()?;
    Some(UserEvent::Heartbeat { counter })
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
    fn order_update_parsing() {
        let msg = serde_json::json!({
            "channel": "user",
            "sequence_num": 11,
            "timestamp": "2024-01-01T00:00:00Z",
            "events": [{
                "type": "update",
                "orders": [{
                    "order_id": "cb-123",
                    "client_order_id": "mm_buy_001",
                    "product_id": "BTC-USD",
                    "order_side": "BUY",
                    "status": "OPEN",
                    "order_type": "LIMIT",
                    "time_in_force": "GOOD_UNTIL_CANCELLED",
                    "avg_price": "50000",
                    "limit_price": "50000",
                    "cumulative_quantity": "0.0003",
                    "leaves_quantity": "0.0007",
                    "filled_value": "15",
                    "total_fees": "0.115",
                    "total_value_after_fees": "15.115",
                    "outstanding_hold_amount": "35",
                    "number_of_fills": "2",
                    "creation_time": "2024-01-01T00:00:00Z",
                    "cancel_reason": ""
                }]
            }]
        });

        let envs = parse_user_message(&msg.to_string());
        assert_eq!(envs.len(), 1);
        assert_eq!(envs[0].sequence_num, 11);
        match &envs[0].event {
            UserEvent::OrderUpdate(data) => {
                assert_eq!(data.order_id.as_str(), "cb-123");
                assert_eq!(data.client_order_id.as_str(), "mm_buy_001");
                assert_eq!(data.status, Some(OrderStatus::Open));
                assert_eq!(data.side, Some(OrderSide::Buy));
                assert_eq!(data.order_type, Some(OrderType::Limit));
                assert_eq!(data.time_in_force.as_deref(), Some("GOOD_UNTIL_CANCELLED"));
                assert_eq!(data.avg_price, Some(Price::from(dec("50000"))));
                assert_eq!(data.limit_price, Some(Price::from(dec("50000"))));
                assert_eq!(data.cumulative_quantity, Some(Size::from(dec("0.0003"))));
                assert_eq!(data.leaves_quantity, Some(Size::from(dec("0.0007"))));
                assert_eq!(data.filled_value, Some(Amount::from(dec("15"))));
                assert_eq!(data.total_fees, Some(Amount::from(dec("0.115"))));
                assert_eq!(
                    data.total_value_after_fees,
                    Some(Amount::from(dec("15.115")))
                );
                assert_eq!(
                    data.outstanding_hold_amount,
                    Some(Amount::from(dec("35")))
                );
                assert_eq!(data.number_of_fills, Some(2));
                assert!(data.creation_time.is_some());
                assert!(data.cancel_reason.is_none());
            }
            other => panic!("Expected OrderUpdate, got {:?}", other),
        }
    }

    #[test]
    fn heartbeat_parsing() {
        let msg = serde_json::json!({
            "channel": "heartbeats",
            "sequence_num": 12,
            "events": [{
                "heartbeat_counter": "99"
            }]
        });
        let envs = parse_user_message(&msg.to_string());
        assert_eq!(envs.len(), 1);
        match &envs[0].event {
            UserEvent::Heartbeat { counter } => assert_eq!(*counter, 99),
            other => panic!("Expected Heartbeat, got {:?}", other),
        }
    }

    #[test]
    fn unknown_channel_returns_empty() {
        let msg = serde_json::json!({
            "channel": "unknown_channel",
            "events": [{}]
        });
        assert!(parse_user_message(&msg.to_string()).is_empty());
    }

    #[test]
    fn invalid_json_returns_empty() {
        assert!(parse_user_message("not json").is_empty());
    }
}
