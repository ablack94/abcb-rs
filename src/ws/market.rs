use futures::{Stream, StreamExt};
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::client::CoinbaseClient;
use crate::error::CoinbaseError;
use crate::types::BookLevel;

use super::{Channel, COINBASE_MARKET_WS};

/// Events received from the market data WebSocket.
#[derive(Debug, Clone)]
pub enum MarketEvent {
    /// Full snapshot of the order book.
    L2Snapshot {
        product_id: String,
        bids: Vec<BookLevel>,
        asks: Vec<BookLevel>,
    },
    /// Incremental update to the order book.
    L2Update {
        product_id: String,
        updates: Vec<L2Update>,
    },
    /// Ticker update.
    Ticker {
        product_id: String,
        price: String,
        volume_24h: String,
        best_bid: String,
        best_ask: String,
    },
    /// Heartbeat from the server.
    Heartbeat {
        counter: u64,
    },
}

/// A single level2 update entry.
#[derive(Debug, Clone)]
pub struct L2Update {
    pub side: String,
    pub price: String,
    pub size: String,
}

/// Async stream of market data events from Coinbase WebSocket.
pub struct MarketStream {
    rx: tokio::sync::mpsc::Receiver<Result<MarketEvent, CoinbaseError>>,
    _task: tokio::task::JoinHandle<()>,
}

impl MarketStream {
    /// Connect to the market data WebSocket and subscribe to the given channels.
    #[tracing::instrument(skip(client))]
    pub(crate) async fn connect(
        client: &CoinbaseClient,
        product_ids: &[&str],
        channels: &[Channel],
    ) -> Result<Self, CoinbaseError> {
        tracing::info!("connecting to market WebSocket");
        let (ws, _) = connect_async(COINBASE_MARKET_WS)
            .await
            .map_err(|e| CoinbaseError::WebSocket(e.to_string()))?;
        tracing::info!("market WebSocket connected");

        let (mut write, mut read) = ws.split();

        // Subscribe to requested channels
        let jwt = client.ws_jwt()?;
        for channel in channels {
            let sub = serde_json::json!({
                "type": "subscribe",
                "product_ids": product_ids,
                "channel": channel.as_str(),
                "jwt": jwt
            });
            use futures::SinkExt;
            write
                .send(Message::Text(sub.to_string().into()))
                .await
                .map_err(|e| CoinbaseError::WebSocket(e.to_string()))?;
        }

        // Also subscribe to heartbeats
        let heartbeat_sub = serde_json::json!({
            "type": "subscribe",
            "channel": "heartbeats",
            "product_ids": product_ids,
            "jwt": jwt
        });
        use futures::SinkExt;
        write
            .send(Message::Text(heartbeat_sub.to_string().into()))
            .await
            .map_err(|e| CoinbaseError::WebSocket(e.to_string()))?;

        let (tx, rx) = tokio::sync::mpsc::channel(256);

        let product_ids_owned: Vec<String> = product_ids.iter().map(|s| s.to_string()).collect();
        let channels_owned: Vec<Channel> = channels.to_vec();
        let api_key = client.api_key.clone();
        let api_secret = client.api_secret.clone();

        let task = tokio::spawn(async move {
            let mut backoff = 1u64;

            loop {
                while let Some(msg) = read.next().await {
                    match msg {
                        Ok(Message::Text(text)) => {
                            backoff = 1; // reset on successful message
                            let text = text.to_string();
                            if let Some(event) = parse_market_message(&text) {
                                if tx.send(Ok(event)).await.is_err() {
                                    return; // receiver dropped
                                }
                            }
                        }
                        Ok(Message::Binary(data)) => {
                            if let Ok(text) = String::from_utf8(data.to_vec()) {
                                if let Some(event) = parse_market_message(&text) {
                                    if tx.send(Ok(event)).await.is_err() {
                                        return;
                                    }
                                }
                            }
                        }
                        Ok(Message::Close(_)) => break,
                        Ok(_) => {}
                        Err(e) => {
                            tracing::warn!(error = %e, "Market WS read error");
                            break;
                        }
                    }
                }

                // Reconnect with exponential backoff
                tracing::info!(backoff_secs = backoff, "Market WS disconnected, reconnecting...");
                tokio::time::sleep(std::time::Duration::from_secs(backoff)).await;
                backoff = (backoff * 2).min(30);

                match connect_async(COINBASE_MARKET_WS).await {
                    Ok((ws, _)) => {
                        let (mut new_write, new_read) = ws.split();
                        read = new_read;

                        // Re-subscribe
                        let jwt = crate::auth::build_ws_jwt(&api_key, &api_secret)
                            .unwrap_or_default();
                        for channel in &channels_owned {
                            let sub = serde_json::json!({
                                "type": "subscribe",
                                "product_ids": &product_ids_owned,
                                "channel": channel.as_str(),
                                "jwt": &jwt
                            });
                            use futures::SinkExt;
                            let _ = new_write
                                .send(Message::Text(sub.to_string().into()))
                                .await;
                        }
                        let heartbeat_sub = serde_json::json!({
                            "type": "subscribe",
                            "channel": "heartbeats",
                            "product_ids": &product_ids_owned,
                            "jwt": &jwt
                        });
                        use futures::SinkExt;
                        let _ = new_write
                            .send(Message::Text(heartbeat_sub.to_string().into()))
                            .await;

                        // Keep write half alive
                        drop(new_write);
                        tracing::info!("Market WS reconnected");
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "Market WS reconnect failed");
                        if tx
                            .send(Err(CoinbaseError::ws(format!(
                                "reconnect failed: {e}"
                            ))))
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

impl Stream for MarketStream {
    type Item = Result<MarketEvent, CoinbaseError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx)
    }
}

/// Parse a raw WebSocket text message into a MarketEvent.
pub(crate) fn parse_market_message(text: &str) -> Option<MarketEvent> {
    let msg: serde_json::Value = serde_json::from_str(text).ok()?;
    let channel = msg.get("channel")?.as_str()?;

    match channel {
        "l2_data" => parse_l2_data(&msg),
        "ticker" => parse_ticker(&msg),
        "heartbeats" => parse_heartbeat(&msg),
        _ => None,
    }
}

fn parse_l2_data(msg: &serde_json::Value) -> Option<MarketEvent> {
    let events = msg.get("events")?.as_array()?;
    let event = events.first()?;
    let event_type = event.get("type")?.as_str()?;
    let product_id = event.get("product_id")?.as_str()?.to_string();
    let updates_arr = event.get("updates")?.as_array()?;

    match event_type {
        "snapshot" => {
            let mut bids = Vec::new();
            let mut asks = Vec::new();
            for u in updates_arr {
                let side = u.get("side")?.as_str()?;
                let price = u.get("price_level")?.as_str()?.to_string();
                let size = u.get("new_quantity")?.as_str()?.to_string();
                let level = BookLevel { price, size };
                match side {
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
            let mut updates = Vec::new();
            for u in updates_arr {
                if let (Some(side), Some(price), Some(size)) = (
                    u.get("side").and_then(|s| s.as_str()),
                    u.get("price_level").and_then(|p| p.as_str()),
                    u.get("new_quantity").and_then(|q| q.as_str()),
                ) {
                    updates.push(L2Update {
                        side: side.to_string(),
                        price: price.to_string(),
                        size: size.to_string(),
                    });
                }
            }
            Some(MarketEvent::L2Update {
                product_id,
                updates,
            })
        }
        _ => None,
    }
}

fn parse_ticker(msg: &serde_json::Value) -> Option<MarketEvent> {
    let events = msg.get("events")?.as_array()?;
    let event = events.first()?;
    let tickers = event.get("tickers")?.as_array()?;
    let ticker = tickers.first()?;

    Some(MarketEvent::Ticker {
        product_id: ticker.get("product_id")?.as_str()?.to_string(),
        price: ticker
            .get("price")
            .and_then(|p| p.as_str())
            .unwrap_or("")
            .to_string(),
        volume_24h: ticker
            .get("volume_24_h")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        best_bid: ticker
            .get("best_bid")
            .and_then(|b| b.as_str())
            .unwrap_or("")
            .to_string(),
        best_ask: ticker
            .get("best_ask")
            .and_then(|a| a.as_str())
            .unwrap_or("")
            .to_string(),
    })
}

fn parse_heartbeat(msg: &serde_json::Value) -> Option<MarketEvent> {
    let events = msg.get("events")?.as_array()?;
    let event = events.first()?;
    let counter = event
        .get("heartbeat_counter")
        .and_then(|c| c.as_str())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Some(MarketEvent::Heartbeat { counter })
}
