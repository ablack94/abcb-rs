use futures::{Stream, StreamExt};
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::client::CoinbaseClient;
use crate::error::CoinbaseError;

use super::COINBASE_USER_WS;

/// Events received from the user/order WebSocket.
#[derive(Debug, Clone)]
pub enum UserEvent {
    /// An order has been updated (placed, partially filled, filled, cancelled, etc.)
    OrderUpdate(Box<OrderUpdateData>),
    /// Heartbeat from the server.
    Heartbeat { counter: u64 },
}

/// Data for an order update event.
#[derive(Debug, Clone)]
pub struct OrderUpdateData {
    pub order_id: String,
    pub client_order_id: String,
    pub product_id: String,
    pub side: String,
    pub status: String,
    pub avg_price: String,
    pub cumulative_quantity: String,
    pub total_fees: String,
    pub creation_time: String,
    pub cancel_reason: String,
}

/// Async stream of user/order events from Coinbase WebSocket.
pub struct UserStream {
    rx: tokio::sync::mpsc::Receiver<Result<UserEvent, CoinbaseError>>,
    _task: tokio::task::JoinHandle<()>,
}

impl UserStream {
    #[tracing::instrument(skip(client))]
    pub(crate) async fn connect(
        client: &CoinbaseClient,
        product_ids: &[&str],
    ) -> Result<Self, CoinbaseError> {
        tracing::info!("connecting to user WebSocket");
        let (ws, _) = connect_async(COINBASE_USER_WS)
            .await
            .map_err(|e| CoinbaseError::WebSocket(e.to_string()))?;
        tracing::info!("user WebSocket connected");

        let (mut write, mut read) = ws.split();

        // Subscribe to user channel
        let jwt = client.ws_jwt()?;
        let product_ids_vec: Vec<String> = product_ids.iter().map(|s| s.to_string()).collect();

        let sub = serde_json::json!({
            "type": "subscribe",
            "product_ids": &product_ids_vec,
            "channel": "user",
            "jwt": jwt
        });
        use futures::SinkExt;
        write
            .send(Message::Text(sub.to_string().into()))
            .await
            .map_err(|e| CoinbaseError::WebSocket(e.to_string()))?;

        // Also subscribe to heartbeats
        let heartbeat_sub = serde_json::json!({
            "type": "subscribe",
            "channel": "heartbeats",
            "product_ids": &product_ids_vec,
            "jwt": jwt
        });
        write
            .send(Message::Text(heartbeat_sub.to_string().into()))
            .await
            .map_err(|e| CoinbaseError::WebSocket(e.to_string()))?;

        let (tx, rx) = tokio::sync::mpsc::channel(256);

        let api_key = client.api_key.clone();
        let api_secret = client.api_secret.clone();
        let product_ids_owned = product_ids_vec;

        let task = tokio::spawn(async move {
            let mut backoff = 1u64;

            loop {
                while let Some(msg) = read.next().await {
                    match msg {
                        Ok(Message::Text(text)) => {
                            backoff = 1;
                            let text = text.to_string();
                            for event in parse_user_message(&text) {
                                if tx.send(Ok(event)).await.is_err() {
                                    return;
                                }
                            }
                        }
                        Ok(Message::Binary(data)) => {
                            if let Ok(text) = String::from_utf8(data.to_vec()) {
                                for event in parse_user_message(&text) {
                                    if tx.send(Ok(event)).await.is_err() {
                                        return;
                                    }
                                }
                            }
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(e) => {
                            tracing::warn!(error = %e, "User WS read error");
                            break;
                        }
                    }
                }

                // Reconnect
                tracing::info!(backoff_secs = backoff, "User WS disconnected, reconnecting...");
                tokio::time::sleep(std::time::Duration::from_secs(backoff)).await;
                backoff = (backoff * 2).min(30);

                match connect_async(COINBASE_USER_WS).await {
                    Ok((ws, _)) => {
                        let (mut new_write, new_read) = ws.split();
                        read = new_read;

                        let jwt = crate::auth::build_ws_jwt(&api_key, &api_secret)
                            .unwrap_or_default();
                        let sub = serde_json::json!({
                            "type": "subscribe",
                            "product_ids": &product_ids_owned,
                            "channel": "user",
                            "jwt": &jwt
                        });
                        use futures::SinkExt;
                        let _ = new_write
                            .send(Message::Text(sub.to_string().into()))
                            .await;
                        let heartbeat_sub = serde_json::json!({
                            "type": "subscribe",
                            "channel": "heartbeats",
                            "product_ids": &product_ids_owned,
                            "jwt": &jwt
                        });
                        let _ = new_write
                            .send(Message::Text(heartbeat_sub.to_string().into()))
                            .await;

                        drop(new_write);
                        tracing::info!("User WS reconnected");
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "User WS reconnect failed");
                        if tx
                            .send(Err(CoinbaseError::ws(format!("reconnect failed: {e}"))))
                            .await
                            .is_err()
                        {
                            return;
                        }
                    }
                }
            }
        });

        Ok(Self { rx, _task: task })
    }
}

impl Stream for UserStream {
    type Item = Result<UserEvent, CoinbaseError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

/// Parse a raw WebSocket text message into UserEvent(s).
pub(crate) fn parse_user_message(text: &str) -> Vec<UserEvent> {
    let mut events = Vec::new();
    let msg: serde_json::Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return events,
    };

    let channel = match msg.get("channel").and_then(|c| c.as_str()) {
        Some(c) => c,
        None => return events,
    };

    match channel {
        "user" => {
            if let Some(ev_array) = msg.get("events").and_then(|e| e.as_array()) {
                for ev in ev_array {
                    if let Some(orders) = ev.get("orders").and_then(|o| o.as_array()) {
                        for order in orders {
                            if let Some(ue) = parse_order_event(order) {
                                events.push(ue);
                            }
                        }
                    }
                }
            }
        }
        "heartbeats" => {
            if let Some(ev_array) = msg.get("events").and_then(|e| e.as_array()) {
                if let Some(ev) = ev_array.first() {
                    let counter = ev
                        .get("heartbeat_counter")
                        .and_then(|c| c.as_str())
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0);
                    events.push(UserEvent::Heartbeat { counter });
                }
            }
        }
        _ => {}
    }

    events
}

fn parse_order_event(order: &serde_json::Value) -> Option<UserEvent> {
    Some(UserEvent::OrderUpdate(Box::new(OrderUpdateData {
        order_id: order
            .get("order_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        client_order_id: order
            .get("client_order_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        product_id: order
            .get("product_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        side: order
            .get("order_side")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        status: order
            .get("status")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        avg_price: order
            .get("avg_price")
            .and_then(|v| v.as_str())
            .unwrap_or("0")
            .to_string(),
        cumulative_quantity: order
            .get("cumulative_quantity")
            .and_then(|v| v.as_str())
            .unwrap_or("0")
            .to_string(),
        total_fees: order
            .get("total_fees")
            .and_then(|v| v.as_str())
            .unwrap_or("0")
            .to_string(),
        creation_time: order
            .get("creation_time")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        cancel_reason: order
            .get("cancel_reason")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
    })))
}
