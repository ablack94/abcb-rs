//! Shared WebSocket runner used by both market and user streams.
//!
//! A `WsSubscription` describes which URL to connect to, how to subscribe,
//! and how to parse incoming text frames. `run` handles the transport —
//! connect, initial subscribe, read loop, and reconnection with backoff.

use futures::stream::{SplitSink, SplitStream};
use futures::StreamExt;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::error::WsError;
use crate::primitives::ProductId;

pub(crate) type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
pub(crate) type WsSink = SplitSink<Ws, Message>;
pub(crate) type WsSource = SplitStream<Ws>;

/// Describes a Coinbase WebSocket subscription: where to connect, how to
/// subscribe once connected, and how to parse received text frames.
#[trait_variant::make(Send)]
pub(crate) trait WsSubscription: Send + Sync + 'static {
    type Event: Send + 'static;

    const URL: &'static str;

    async fn subscribe(&self, sink: &mut WsSink, jwt: &str) -> Result<(), WsError>;

    fn parse(text: &str) -> Vec<Self::Event>;
}

/// Build a `subscribe` message for one channel + product list + jwt.
pub(crate) fn build_subscribe_message(
    channel: &str,
    product_ids: &[ProductId],
    jwt: &str,
) -> Message {
    let sub = serde_json::json!({
        "type": "subscribe",
        "product_ids": product_ids,
        "channel": channel,
        "jwt": jwt,
    });
    Message::Text(sub.to_string().into())
}

struct Backoff {
    secs: u64,
}

impl Backoff {
    fn new() -> Self {
        Self { secs: 1 }
    }

    fn reset(&mut self) {
        self.secs = 1;
    }

    fn advance(&mut self) -> std::time::Duration {
        let d = std::time::Duration::from_secs(self.secs);
        self.secs = (self.secs * 2).min(30);
        d
    }
}

enum Frame {
    Payload(String),
    Skip,
    Disconnect,
}

fn classify(msg: Result<Message, tokio_tungstenite::tungstenite::Error>) -> Frame {
    match msg {
        Ok(Message::Text(t)) => Frame::Payload(t.to_string()),
        Ok(Message::Binary(b)) => match String::from_utf8(b.to_vec()) {
            Ok(s) => Frame::Payload(s),
            Err(_) => Frame::Skip,
        },
        Ok(Message::Close(_)) => Frame::Disconnect,
        Ok(_) => Frame::Skip,
        Err(e) => {
            tracing::warn!(error = %e, "WS read error");
            Frame::Disconnect
        }
    }
}

/// Connect to `S::URL`, perform the initial subscribe, then spawn a task that
/// forwards parsed events to the returned channel. On disconnect, the task
/// reconnects with exponential backoff (capped at 30s) and re-subscribes.
pub(crate) async fn run<S: WsSubscription>(
    subscription: S,
    api_key: String,
    api_secret: String,
) -> Result<tokio::sync::mpsc::Receiver<Result<S::Event, WsError>>, WsError> {
    let mut read = connect_and_subscribe::<S>(&subscription, &api_key, &api_secret).await?;

    let (tx, rx) = tokio::sync::mpsc::channel(256);

    tokio::spawn(async move {
        let mut backoff = Backoff::new();

        loop {
            if !forward_events::<S>(&mut read, &tx, &mut backoff).await {
                return;
            }

            let delay = backoff.advance();
            tracing::info!(
                url = S::URL,
                backoff_secs = delay.as_secs(),
                "WS disconnected, reconnecting",
            );
            tokio::time::sleep(delay).await;

            match connect_and_subscribe::<S>(&subscription, &api_key, &api_secret).await {
                Ok(new_read) => {
                    read = new_read;
                    tracing::info!(url = S::URL, "WS reconnected");
                }
                Err(e) => {
                    tracing::error!(url = S::URL, error = ?e, "WS reconnect failed");
                    if tx.send(Err(e)).await.is_err() {
                        return;
                    }
                }
            }
        }
    });

    Ok(rx)
}

/// Open a connection and run the subscription's subscribe step. Returns the
/// read half; the write half is dropped after subscribing.
async fn connect_and_subscribe<S: WsSubscription>(
    subscription: &S,
    api_key: &str,
    api_secret: &str,
) -> Result<WsSource, WsError> {
    tracing::info!(url = S::URL, "connecting to WebSocket");
    let (ws, _) = connect_async(S::URL).await.map_err(WsError::connection)?;
    let (mut write, read) = ws.split();

    let jwt = crate::auth::build_ws_jwt(api_key, api_secret)?;
    subscription.subscribe(&mut write, &jwt).await?;
    drop(write);

    Ok(read)
}

/// Drive the read loop. Returns `true` if the connection ended and we should
/// reconnect; `false` if the receiver was dropped and the task should exit.
async fn forward_events<S: WsSubscription>(
    read: &mut WsSource,
    tx: &tokio::sync::mpsc::Sender<Result<S::Event, WsError>>,
    backoff: &mut Backoff,
) -> bool {
    while let Some(msg) = read.next().await {
        match classify(msg) {
            Frame::Payload(text) => {
                backoff.reset();
                for event in S::parse(&text) {
                    if tx.send(Ok(event)).await.is_err() {
                        return false;
                    }
                }
            }
            Frame::Skip => {}
            Frame::Disconnect => return true,
        }
    }
    true
}
