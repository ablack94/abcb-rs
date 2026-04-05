//! `abcb-rs` — Standalone Rust client for the Coinbase Advanced Trade API.
//!
//! # Example
//!
//! ```no_run
//! use abcb_rs::CoinbaseClient;
//!
//! # async fn example() -> Result<(), abcb_rs::CoinbaseError> {
//! let client = CoinbaseClient::new("api_key", "api_secret");
//!
//! // Fetch accounts
//! let accounts = client.get_accounts().await?;
//!
//! // Fetch products
//! let products = client.get_products().await?;
//!
//! // Get order book
//! let book = client.get_product_book("BTC-USD", Some(25)).await?;
//! # Ok(())
//! # }
//! ```

pub mod auth;
pub mod client;
pub mod error;
pub mod rest;
pub mod types;
pub mod ws;

pub use client::{CoinbaseClient, CoinbaseClientBuilder};
pub use error::CoinbaseError;
pub use types::*;
pub use ws::{Channel, MarketEvent, MarketStream, OrderUpdateData, UserEvent, UserStream};

// Expose stream creation methods on CoinbaseClient
impl CoinbaseClient {
    /// Connect to the market data WebSocket and subscribe to the given channels.
    ///
    /// Returns an async `Stream` that yields `MarketEvent`s.
    /// The stream automatically reconnects with exponential backoff on disconnection.
    pub async fn market_stream(
        &self,
        product_ids: &[&str],
        channels: &[Channel],
    ) -> Result<MarketStream, CoinbaseError> {
        MarketStream::connect(self, product_ids, channels).await
    }

    /// Connect to the user/order WebSocket.
    ///
    /// Returns an async `Stream` that yields `UserEvent`s (order updates, heartbeats).
    /// The stream automatically reconnects with exponential backoff on disconnection.
    pub async fn user_stream(
        &self,
        product_ids: &[&str],
    ) -> Result<UserStream, CoinbaseError> {
        UserStream::connect(self, product_ids).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─────────────── Type serialization/deserialization ───────────────

    #[test]
    fn test_order_side_serde() {
        let buy: OrderSide = serde_json::from_str("\"BUY\"").unwrap();
        assert_eq!(buy, OrderSide::Buy);
        let sell: OrderSide = serde_json::from_str("\"SELL\"").unwrap();
        assert_eq!(sell, OrderSide::Sell);
        let unknown: OrderSide = serde_json::from_str("\"SOMETHING_ELSE\"").unwrap();
        assert_eq!(unknown, OrderSide::Unknown);
    }

    #[test]
    fn test_order_status_serde() {
        let open: OrderStatus = serde_json::from_str("\"OPEN\"").unwrap();
        assert_eq!(open, OrderStatus::Open);
        let filled: OrderStatus = serde_json::from_str("\"FILLED\"").unwrap();
        assert_eq!(filled, OrderStatus::Filled);
        let cancelled: OrderStatus = serde_json::from_str("\"CANCELLED\"").unwrap();
        assert_eq!(cancelled, OrderStatus::Cancelled);
    }

    #[test]
    fn test_account_deserialize() {
        let json = serde_json::json!({
            "uuid": "acc-123",
            "name": "BTC Wallet",
            "currency": "BTC",
            "available_balance": {"value": "1.5", "currency": "BTC"},
            "hold": {"value": "0.1", "currency": "BTC"},
            "default": true,
            "active": true,
            "ready": true
        });
        let account: Account = serde_json::from_value(json).unwrap();
        assert_eq!(account.uuid, "acc-123");
        assert_eq!(account.currency, "BTC");
        assert_eq!(account.available_balance.value, "1.5");
        assert_eq!(account.hold.value, "0.1");
    }

    #[test]
    fn test_product_deserialize() {
        let json = serde_json::json!({
            "product_id": "BTC-USD",
            "price": "50000.00",
            "base_increment": "0.00000001",
            "quote_increment": "0.01",
            "base_min_size": "0.00000001",
            "quote_min_size": "1",
            "base_currency_id": "BTC",
            "quote_currency_id": "USD",
            "is_disabled": false
        });
        let product: Product = serde_json::from_value(json).unwrap();
        assert_eq!(product.product_id, "BTC-USD");
        assert_eq!(product.price.as_deref(), Some("50000.00"));
        assert!(!product.is_disabled);
    }

    #[test]
    fn test_order_deserialize() {
        let json = serde_json::json!({
            "order_id": "ord-123",
            "client_order_id": "mm_buy_001",
            "product_id": "BTC-USD",
            "side": "BUY",
            "status": "OPEN",
            "avg_price": "50000",
            "cumulative_quantity": "0.5",
            "total_fees": "1.0",
            "creation_time": "2024-01-01T00:00:00Z"
        });
        let order: Order = serde_json::from_value(json).unwrap();
        assert_eq!(order.order_id, "ord-123");
        assert_eq!(order.client_order_id, "mm_buy_001");
        assert_eq!(order.side, Some(OrderSide::Buy));
        assert_eq!(order.status, Some(OrderStatus::Open));
    }

    #[test]
    fn test_fill_deserialize() {
        let json = serde_json::json!({
            "entry_id": "entry-1",
            "trade_id": "trade-1",
            "order_id": "ord-123",
            "product_id": "BTC-USD",
            "side": "BUY",
            "price": "50000",
            "size": "0.001",
            "commission": "0.115",
            "trade_time": "2024-01-01T00:00:00Z"
        });
        let fill: Fill = serde_json::from_value(json).unwrap();
        assert_eq!(fill.trade_id, "trade-1");
        assert_eq!(fill.price, "50000");
        assert_eq!(fill.size, "0.001");
        assert_eq!(fill.commission, "0.115");
    }

    #[test]
    fn test_book_level_deserialize() {
        let json = serde_json::json!({"price": "50000.00", "size": "1.5"});
        let level: BookLevel = serde_json::from_value(json).unwrap();
        assert_eq!(level.price, "50000.00");
        assert_eq!(level.size, "1.5");
    }

    #[test]
    fn test_pricebook_deserialize() {
        let json = serde_json::json!({
            "product_id": "BTC-USD",
            "bids": [{"price": "50000", "size": "1.0"}],
            "asks": [{"price": "50001", "size": "0.5"}],
            "time": "2024-01-01T00:00:00Z"
        });
        let pb: PriceBook = serde_json::from_value(json).unwrap();
        assert_eq!(pb.product_id, "BTC-USD");
        assert_eq!(pb.bids.len(), 1);
        assert_eq!(pb.asks.len(), 1);
    }

    // ─────────────── REST response parsing ───────────────

    #[test]
    fn test_accounts_response_parsing() {
        let json = serde_json::json!({
            "accounts": [
                {
                    "uuid": "acc-1",
                    "name": "BTC Wallet",
                    "currency": "BTC",
                    "available_balance": {"value": "1.5", "currency": "BTC"},
                    "hold": {"value": "0.1", "currency": "BTC"}
                },
                {
                    "uuid": "acc-2",
                    "name": "USD Wallet",
                    "currency": "USD",
                    "available_balance": {"value": "10000", "currency": "USD"}
                }
            ],
            "has_next": false,
            "size": 2
        });
        let resp: types::account::AccountsResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.accounts.len(), 2);
        assert_eq!(resp.accounts[0].currency, "BTC");
        assert_eq!(resp.accounts[1].available_balance.value, "10000");
    }

    #[test]
    fn test_products_response_parsing() {
        let json = serde_json::json!({
            "products": [
                {"product_id": "BTC-USD", "price": "50000", "base_currency_id": "BTC", "quote_currency_id": "USD"},
                {"product_id": "ETH-USD", "price": "3000", "base_currency_id": "ETH", "quote_currency_id": "USD"}
            ],
            "num_products": 2
        });
        let resp: types::product::ProductsResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.products.len(), 2);
    }

    #[test]
    fn test_orders_response_parsing() {
        let json = serde_json::json!({
            "orders": [
                {"order_id": "ord-1", "client_order_id": "cl-1", "product_id": "BTC-USD", "side": "BUY", "status": "OPEN"},
                {"order_id": "ord-2", "client_order_id": "cl-2", "product_id": "ETH-USD", "side": "SELL", "status": "FILLED"}
            ],
            "has_next": false
        });
        let resp: types::order::OrdersResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.orders.len(), 2);
        assert_eq!(resp.orders[0].status, Some(OrderStatus::Open));
        assert_eq!(resp.orders[1].status, Some(OrderStatus::Filled));
    }

    #[test]
    fn test_fills_response_parsing() {
        let json = serde_json::json!({
            "fills": [
                {
                    "entry_id": "e-1",
                    "trade_id": "t-1",
                    "order_id": "o-1",
                    "product_id": "BTC-USD",
                    "side": "BUY",
                    "price": "50000",
                    "size": "0.001",
                    "commission": "0.05",
                    "trade_time": "2024-01-01T00:00:00Z"
                }
            ],
            "cursor": "next-page"
        });
        let resp: types::fill::FillsResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.fills.len(), 1);
        assert_eq!(resp.fills[0].price, "50000");
        assert_eq!(resp.cursor.as_deref(), Some("next-page"));
    }

    #[test]
    fn test_best_bid_ask_response_parsing() {
        let json = serde_json::json!({
            "pricebooks": [
                {
                    "product_id": "BTC-USD",
                    "bids": [{"price": "50000", "size": "1.0"}],
                    "asks": [{"price": "50001", "size": "0.5"}]
                }
            ]
        });
        let resp: types::book::BestBidAskResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.pricebooks.len(), 1);
        assert_eq!(resp.pricebooks[0].bids[0].price, "50000");
    }

    #[test]
    fn test_product_book_response_parsing() {
        let json = serde_json::json!({
            "pricebook": {
                "product_id": "BTC-USD",
                "bids": [
                    {"price": "50000", "size": "1.0"},
                    {"price": "49999", "size": "2.0"}
                ],
                "asks": [
                    {"price": "50001", "size": "0.8"}
                ],
                "time": "2024-01-01T00:00:00Z"
            }
        });
        let resp: types::book::ProductBookResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.pricebook.product_id, "BTC-USD");
        assert_eq!(resp.pricebook.bids.len(), 2);
        assert_eq!(resp.pricebook.asks.len(), 1);
    }

    #[test]
    fn test_place_order_success_response() {
        let json = serde_json::json!({
            "success": true,
            "order_id": "ord-new-123",
            "success_response": {
                "order_id": "ord-new-123",
                "product_id": "BTC-USD",
                "side": "BUY",
                "client_order_id": "cl-001"
            }
        });
        let resp: PlaceOrderResponse = serde_json::from_value(json).unwrap();
        assert!(resp.success);
        assert_eq!(resp.order_id.as_deref(), Some("ord-new-123"));
    }

    #[test]
    fn test_place_order_error_response() {
        let json = serde_json::json!({
            "success": false,
            "error_response": {
                "error": "INSUFFICIENT_FUND",
                "message": "Not enough funds",
                "error_details": "Available balance: 0 USD"
            }
        });
        let resp: PlaceOrderResponse = serde_json::from_value(json).unwrap();
        assert!(!resp.success);
        assert_eq!(
            resp.error_response.as_ref().unwrap().error.as_deref(),
            Some("INSUFFICIENT_FUND")
        );
    }

    #[test]
    fn test_cancel_orders_response() {
        let json = serde_json::json!({
            "results": [
                {"success": true, "order_id": "ord-1"},
                {"success": false, "failure_reason": "UNKNOWN_ORDER", "order_id": "ord-2"}
            ]
        });
        let resp: CancelOrdersResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.results.len(), 2);
        assert!(resp.results[0].success);
        assert!(!resp.results[1].success);
    }

    #[test]
    fn test_edit_order_response() {
        let json = serde_json::json!({
            "success": true,
            "errors": []
        });
        let resp: EditOrderResponse = serde_json::from_value(json).unwrap();
        assert!(resp.success);
    }

    // ─────────────── Builder ───────────────

    #[test]
    fn test_client_builder_missing_key() {
        let err = CoinbaseClient::builder()
            .api_secret("secret")
            .build()
            .unwrap_err();
        assert!(matches!(err, CoinbaseError::InvalidConfig(_)));
    }

    #[test]
    fn test_client_builder_missing_secret() {
        let err = CoinbaseClient::builder()
            .api_key("key")
            .build()
            .unwrap_err();
        assert!(matches!(err, CoinbaseError::InvalidConfig(_)));
    }

    #[test]
    fn test_client_builder_success() {
        let client = CoinbaseClient::builder()
            .api_key("key")
            .api_secret("secret")
            .base_url("https://api-sandbox.coinbase.com")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap();
        assert_eq!(client.base_url, "https://api-sandbox.coinbase.com");
    }

    #[test]
    fn test_client_new_defaults() {
        let client = CoinbaseClient::new("key", "secret");
        assert_eq!(client.base_url, "https://api.coinbase.com");
        assert_eq!(client.api_host(), "api.coinbase.com");
    }

    // ─────────────── Query string builders ───────────────

    #[test]
    fn test_get_orders_params_open() {
        let params = GetOrdersParams::open();
        let qs = params.to_query_string();
        assert_eq!(qs, "?order_status=OPEN");
    }

    #[test]
    fn test_get_orders_params_complex() {
        let params = GetOrdersParams {
            order_status: Some(vec!["OPEN".into(), "FILLED".into()]),
            product_id: Some("BTC-USD".into()),
            limit: Some(50),
            ..Default::default()
        };
        let qs = params.to_query_string();
        assert!(qs.contains("order_status=OPEN"));
        assert!(qs.contains("order_status=FILLED"));
        assert!(qs.contains("product_id=BTC-USD"));
        assert!(qs.contains("limit=50"));
    }

    #[test]
    fn test_get_fills_params_empty() {
        let params = GetFillsParams::default();
        assert_eq!(params.to_query_string(), "");
    }

    #[test]
    fn test_get_fills_params_with_values() {
        let params = GetFillsParams {
            product_id: Some("ETH-USD".into()),
            limit: Some(100),
            ..Default::default()
        };
        let qs = params.to_query_string();
        assert!(qs.contains("product_id=ETH-USD"));
        assert!(qs.contains("limit=100"));
    }

    // ─────────────── WS message parsing ───────────────

    #[test]
    fn test_market_l2_snapshot_parsing() {
        let msg = serde_json::json!({
            "channel": "l2_data",
            "events": [{
                "type": "snapshot",
                "product_id": "BTC-USD",
                "updates": [
                    {"side": "bid", "price_level": "50000.00", "new_quantity": "1.5"},
                    {"side": "ask", "price_level": "50001.00", "new_quantity": "0.8"}
                ]
            }]
        });

        let event = ws::market::parse_market_message(&msg.to_string()).unwrap();
        match event {
            MarketEvent::L2Snapshot {
                product_id,
                bids,
                asks,
            } => {
                assert_eq!(product_id, "BTC-USD");
                assert_eq!(bids.len(), 1);
                assert_eq!(asks.len(), 1);
                assert_eq!(bids[0].price, "50000.00");
            }
            other => panic!("Expected L2Snapshot, got {:?}", other),
        }
    }

    #[test]
    fn test_market_l2_update_parsing() {
        let msg = serde_json::json!({
            "channel": "l2_data",
            "events": [{
                "type": "update",
                "product_id": "ETH-USD",
                "updates": [
                    {"side": "bid", "price_level": "3000.00", "new_quantity": "10.0"},
                    {"side": "ask", "price_level": "3001.00", "new_quantity": "0"}
                ]
            }]
        });

        let event = ws::market::parse_market_message(&msg.to_string()).unwrap();
        match event {
            MarketEvent::L2Update {
                product_id,
                updates,
            } => {
                assert_eq!(product_id, "ETH-USD");
                assert_eq!(updates.len(), 2);
                assert_eq!(updates[0].side, "bid");
            }
            other => panic!("Expected L2Update, got {:?}", other),
        }
    }

    #[test]
    fn test_market_heartbeat_parsing() {
        let msg = serde_json::json!({
            "channel": "heartbeats",
            "events": [{
                "heartbeat_counter": "42"
            }]
        });
        let event = ws::market::parse_market_message(&msg.to_string()).unwrap();
        match event {
            MarketEvent::Heartbeat { counter } => assert_eq!(counter, 42),
            other => panic!("Expected Heartbeat, got {:?}", other),
        }
    }

    #[test]
    fn test_user_order_update_parsing() {
        let msg = serde_json::json!({
            "channel": "user",
            "events": [{
                "type": "update",
                "orders": [{
                    "order_id": "cb-123",
                    "client_order_id": "mm_buy_001",
                    "product_id": "BTC-USD",
                    "order_side": "BUY",
                    "status": "FILLED",
                    "avg_price": "50000",
                    "cumulative_quantity": "0.001",
                    "total_fees": "0.115",
                    "creation_time": "2024-01-01T00:00:00Z",
                    "cancel_reason": ""
                }]
            }]
        });

        let events = ws::user::parse_user_message(&msg.to_string());
        assert_eq!(events.len(), 1);
        match &events[0] {
            UserEvent::OrderUpdate(data) => {
                assert_eq!(data.order_id, "cb-123");
                assert_eq!(data.client_order_id, "mm_buy_001");
                assert_eq!(data.status, "FILLED");
            }
            other => panic!("Expected OrderUpdate, got {:?}", other),
        }
    }

    #[test]
    fn test_user_heartbeat_parsing() {
        let msg = serde_json::json!({
            "channel": "heartbeats",
            "events": [{
                "heartbeat_counter": "99"
            }]
        });
        let events = ws::user::parse_user_message(&msg.to_string());
        assert_eq!(events.len(), 1);
        match &events[0] {
            UserEvent::Heartbeat { counter } => assert_eq!(*counter, 99),
            other => panic!("Expected Heartbeat, got {:?}", other),
        }
    }

    #[test]
    fn test_unknown_channel_returns_empty() {
        let msg = serde_json::json!({
            "channel": "unknown_channel",
            "events": [{}]
        });
        assert!(ws::market::parse_market_message(&msg.to_string()).is_none());
        assert!(ws::user::parse_user_message(&msg.to_string()).is_empty());
    }

    #[test]
    fn test_invalid_json_returns_empty() {
        assert!(ws::market::parse_market_message("not json").is_none());
        assert!(ws::user::parse_user_message("not json").is_empty());
    }

    // ─────────────── PlaceOrderRequest serialization ───────────────

    #[test]
    fn test_place_order_request_limit_serialization() {
        let req = PlaceOrderRequest {
            client_order_id: "cl-001".into(),
            product_id: "BTC-USD".into(),
            side: OrderSide::Buy,
            order_configuration: OrderConfiguration::LimitLimitGtc(LimitGtc {
                base_size: "0.001".into(),
                limit_price: "50000".into(),
                post_only: true,
            }),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["client_order_id"], "cl-001");
        assert_eq!(json["side"], "BUY");
        assert!(json["order_configuration"]["limit_limit_gtc"].is_object());
    }

    #[test]
    fn test_place_order_request_market_serialization() {
        let req = PlaceOrderRequest {
            client_order_id: "cl-002".into(),
            product_id: "ETH-USD".into(),
            side: OrderSide::Sell,
            order_configuration: OrderConfiguration::MarketMarketIoc(MarketIoc {
                base_size: Some("1.0".into()),
                quote_size: None,
            }),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["side"], "SELL");
        assert!(json["order_configuration"]["market_market_ioc"].is_object());
    }

    #[test]
    fn test_edit_order_request_serialization() {
        let req = EditOrderRequest {
            order_id: "ord-123".into(),
            price: "51000".into(),
            size: "0.002".into(),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["order_id"], "ord-123");
        assert_eq!(json["price"], "51000");
        assert_eq!(json["size"], "0.002");
    }
}
