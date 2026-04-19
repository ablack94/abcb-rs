//! Order types.
//!
//! Response types here mirror Coinbase's wire envelopes exactly — no
//! collapsing into Rust-idiomatic `Result`/enum shapes. Callers inspect
//! fields directly. Opinionated outcome types (e.g. `Placed | Rejected`
//! enums) belong in higher-level crates built on top of this one.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::wire::deserialize_optional;
use crate::primitives::{
    Amount, ClientOrderId, OrderId, OrderSide, OrderStatus, OrderType, Price, ProductId, Size,
    StopDirection,
};

/// An order returned from the Coinbase API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: OrderId,
    pub client_order_id: ClientOrderId,
    pub product_id: ProductId,
    pub side: OrderSide,
    pub status: OrderStatus,
    pub order_configuration: OrderConfiguration,
    #[serde(default)]
    pub avg_price: Price,
    #[serde(default)]
    pub cumulative_quantity: Size,
    #[serde(default)]
    pub total_fees: Amount,
    pub creation_time: DateTime<Utc>,
    #[serde(default, deserialize_with = "deserialize_optional")]
    pub completion_time: Option<DateTime<Utc>>,
    #[serde(default)]
    pub cancel_reason: Option<String>,
    pub order_type: OrderType,
    #[serde(default)]
    pub settled: bool,
    #[serde(default)]
    pub total_value_after_fees: Option<Amount>,
}

/// Order configuration variants for placing orders.
///
/// Mirrors Coinbase's union-tagged wire shape (`limit_limit_gtc`,
/// `market_market_ioc`, etc.) directly. The tag names are intentionally
/// preserved — higher layers can expose more ergonomic constructors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OrderConfiguration {
    #[serde(rename = "limit_limit_gtc")]
    LimitGtc(LimitGtc),
    #[serde(rename = "limit_limit_gtd")]
    LimitGtd(LimitGtd),
    #[serde(rename = "market_market_ioc")]
    MarketIoc(MarketIoc),
    #[serde(rename = "stop_limit_stop_limit_gtc")]
    StopLimitGtc(StopLimitGtc),
    #[serde(rename = "stop_limit_stop_limit_gtd")]
    StopLimitGtd(StopLimitGtd),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitGtc {
    pub base_size: Size,
    pub limit_price: Price,
    #[serde(default)]
    pub post_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitGtd {
    pub base_size: Size,
    pub limit_price: Price,
    pub end_time: DateTime<Utc>,
    #[serde(default)]
    pub post_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketIoc {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_size: Option<Size>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote_size: Option<Amount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopLimitGtc {
    pub base_size: Size,
    pub limit_price: Price,
    pub stop_price: Price,
    pub stop_direction: StopDirection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopLimitGtd {
    pub base_size: Size,
    pub limit_price: Price,
    pub stop_price: Price,
    pub stop_direction: StopDirection,
    pub end_time: DateTime<Utc>,
}

/// Request to place an order.
#[derive(Debug, Clone, Serialize)]
pub struct PlaceOrderRequest {
    pub client_order_id: ClientOrderId,
    pub product_id: ProductId,
    pub side: OrderSide,
    pub order_configuration: OrderConfiguration,
}

/// Wire-level response from `POST /api/v3/brokerage/orders`.
///
/// The envelope is preserved verbatim: callers read `success` and then
/// the matching `success_response` or `error_response`. No success/error
/// collapsing happens at this layer — the raw rejection detail remains
/// reachable for logging, retries, and diagnostics.
#[derive(Debug, Clone, Deserialize)]
pub struct PlaceOrderResponse {
    pub success: bool,
    #[serde(default)]
    pub success_response: Option<PlaceOrderSuccess>,
    #[serde(default)]
    pub error_response: Option<PlaceOrderError>,
    #[serde(default)]
    pub order_configuration: Option<OrderConfiguration>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaceOrderSuccess {
    pub order_id: OrderId,
    pub product_id: ProductId,
    pub side: OrderSide,
    pub client_order_id: ClientOrderId,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PlaceOrderError {
    pub error: String,
    pub message: String,
    pub error_details: String,
    pub preview_failure_reason: String,
    pub new_order_failure_reason: String,
}

/// Request to edit an order.
#[derive(Debug, Clone, Serialize)]
pub struct EditOrderRequest {
    pub order_id: OrderId,
    pub price: Price,
    pub size: Size,
}

/// Wire-level response from `POST /api/v3/brokerage/orders/edit`.
#[derive(Debug, Clone, Deserialize)]
pub struct EditOrderResponse {
    pub success: bool,
    #[serde(default)]
    pub errors: Vec<EditOrderError>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EditOrderError {
    pub edit_failure_reason: String,
    pub preview_failure_reason: String,
}

/// Per-order result inside a batch cancel response.
#[derive(Debug, Clone, Deserialize)]
pub struct CancelResult {
    pub success: bool,
    pub order_id: OrderId,
    #[serde(default)]
    pub failure_reason: String,
}

/// Parameters for listing orders.
#[derive(Debug, Clone, Default)]
pub struct GetOrdersParams {
    pub order_status: Option<Vec<OrderStatus>>,
    pub product_id: Option<ProductId>,
    pub limit: Option<u32>,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
    pub order_side: Option<OrderSide>,
    pub cursor: Option<String>,
}

impl GetOrdersParams {
    /// Params for fetching open orders.
    pub fn open() -> Self {
        Self {
            order_status: Some(vec![OrderStatus::Open]),
            ..Default::default()
        }
    }

    /// Build query string from params.
    #[cfg(feature = "rest")]
    pub(crate) fn to_query_string(&self) -> String {
        let mut parts = Vec::new();
        if let Some(statuses) = &self.order_status {
            for s in statuses {
                parts.push(format!("order_status={}", s.as_str()));
            }
        }
        if let Some(pid) = &self.product_id {
            parts.push(format!("product_id={pid}"));
        }
        if let Some(limit) = self.limit {
            parts.push(format!("limit={limit}"));
        }
        if let Some(start) = &self.start_date {
            parts.push(format!("start_date={}", start.to_rfc3339()));
        }
        if let Some(end) = &self.end_date {
            parts.push(format!("end_date={}", end.to_rfc3339()));
        }
        if let Some(side) = &self.order_side {
            parts.push(format!("order_side={}", side.as_str()));
        }
        if let Some(cursor) = &self.cursor {
            parts.push(format!("cursor={cursor}"));
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!("?{}", parts.join("&"))
        }
    }
}

/// Wire-level response from `GET /api/v3/brokerage/orders/historical/batch`.
#[derive(Debug, Clone, Deserialize)]
pub struct OrdersResponse {
    pub orders: Vec<Order>,
    #[serde(default)]
    pub has_next: bool,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub sequence: Option<i64>,
}

/// Wire-level response from `POST /api/v3/brokerage/orders/batch_cancel`.
#[derive(Debug, Clone, Deserialize)]
pub struct CancelOrdersResponse {
    pub results: Vec<CancelResult>,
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
    fn deserialize_order() {
        let json = serde_json::json!({
            "order_id": "ord-123",
            "client_order_id": "mm_buy_001",
            "product_id": "BTC-USD",
            "side": "BUY",
            "status": "OPEN",
            "order_type": "LIMIT",
            "order_configuration": {
                "limit_limit_gtc": {
                    "base_size": "0.5",
                    "limit_price": "50000",
                    "post_only": false
                }
            },
            "avg_price": "50000",
            "cumulative_quantity": "0.5",
            "total_fees": "1.0",
            "creation_time": "2024-01-01T00:00:00Z"
        });
        let order: Order = serde_json::from_value(json).unwrap();
        assert_eq!(order.order_id.as_str(), "ord-123");
        assert_eq!(order.client_order_id.as_str(), "mm_buy_001");
        assert_eq!(order.side, OrderSide::Buy);
        assert_eq!(order.status, OrderStatus::Open);
        assert_eq!(order.order_type, OrderType::Limit);
        assert!(matches!(
            order.order_configuration,
            OrderConfiguration::LimitGtc(_)
        ));
        assert_eq!(order.avg_price, Price::from(dec("50000")));
        assert_eq!(order.cumulative_quantity, Size::from(dec("0.5")));
        assert_eq!(order.creation_time.to_rfc3339(), "2024-01-01T00:00:00+00:00");
    }

    #[test]
    fn deserialize_orders_response() {
        let cfg = serde_json::json!({
            "limit_limit_gtc": {"base_size": "1", "limit_price": "50000", "post_only": false}
        });
        let json = serde_json::json!({
            "orders": [
                {
                    "order_id": "ord-1", "client_order_id": "cl-1", "product_id": "BTC-USD",
                    "side": "BUY", "status": "OPEN", "order_type": "LIMIT",
                    "order_configuration": cfg, "creation_time": "2024-01-01T00:00:00Z"
                },
                {
                    "order_id": "ord-2", "client_order_id": "cl-2", "product_id": "ETH-USD",
                    "side": "SELL", "status": "FILLED", "order_type": "LIMIT",
                    "order_configuration": cfg, "creation_time": "2024-01-01T00:00:00Z"
                }
            ],
            "has_next": false
        });
        let resp: OrdersResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.orders.len(), 2);
        assert_eq!(resp.orders[0].status, OrderStatus::Open);
        assert_eq!(resp.orders[1].status, OrderStatus::Filled);
    }

    #[test]
    fn place_order_success_response() {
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
        let s = resp.success_response.expect("success_response present");
        assert_eq!(s.order_id.as_str(), "ord-new-123");
        assert_eq!(s.side, OrderSide::Buy);
        assert!(resp.error_response.is_none());
    }

    #[test]
    fn place_order_error_response() {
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
        let e = resp.error_response.expect("error_response present");
        assert_eq!(e.error, "INSUFFICIENT_FUND");
        assert_eq!(e.message, "Not enough funds");
        assert!(resp.success_response.is_none());
    }

    #[test]
    fn cancel_orders_response() {
        let json = serde_json::json!({
            "results": [
                {"success": true, "order_id": "ord-1"},
                {"success": false, "failure_reason": "UNKNOWN_ORDER", "order_id": "ord-2"}
            ]
        });
        let resp: CancelOrdersResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.results.len(), 2);
        assert!(resp.results[0].success);
        assert_eq!(resp.results[0].order_id.as_str(), "ord-1");
        assert_eq!(resp.results[0].failure_reason, "");
        assert!(!resp.results[1].success);
        assert_eq!(resp.results[1].failure_reason, "UNKNOWN_ORDER");
    }

    #[test]
    fn edit_order_response_accepted() {
        let json = serde_json::json!({"success": true, "errors": []});
        let resp: EditOrderResponse = serde_json::from_value(json).unwrap();
        assert!(resp.success);
        assert!(resp.errors.is_empty());
    }

    #[test]
    fn edit_order_response_rejected() {
        let json = serde_json::json!({
            "success": false,
            "errors": [
                {"edit_failure_reason": "INVALID_PRICE_PRECISION", "preview_failure_reason": ""}
            ]
        });
        let resp: EditOrderResponse = serde_json::from_value(json).unwrap();
        assert!(!resp.success);
        assert_eq!(resp.errors.len(), 1);
        assert_eq!(resp.errors[0].edit_failure_reason, "INVALID_PRICE_PRECISION");
    }

    #[test]
    fn place_order_request_limit_serialization() {
        let req = PlaceOrderRequest {
            client_order_id: "cl-001".into(),
            product_id: "BTC-USD".into(),
            side: OrderSide::Buy,
            order_configuration: OrderConfiguration::LimitGtc(LimitGtc {
                base_size: "0.001".parse().unwrap(),
                limit_price: "50000".parse().unwrap(),
                post_only: true,
            }),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["client_order_id"], "cl-001");
        assert_eq!(json["side"], "BUY");
        assert!(json["order_configuration"]["limit_limit_gtc"].is_object());
    }

    #[test]
    fn place_order_request_market_serialization() {
        let req = PlaceOrderRequest {
            client_order_id: "cl-002".into(),
            product_id: "ETH-USD".into(),
            side: OrderSide::Sell,
            order_configuration: OrderConfiguration::MarketIoc(MarketIoc {
                base_size: Some("1.0".parse().unwrap()),
                quote_size: None,
            }),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["side"], "SELL");
        assert!(json["order_configuration"]["market_market_ioc"].is_object());
    }

    #[test]
    fn edit_order_request_serialization() {
        let req = EditOrderRequest {
            order_id: "ord-123".into(),
            price: "51000".parse().unwrap(),
            size: "0.002".parse().unwrap(),
        };
        let json = serde_json::to_value(&req).unwrap();
        assert_eq!(json["order_id"], "ord-123");
        assert_eq!(json["price"], "51000");
        assert_eq!(json["size"], "0.002");
    }

    #[cfg(feature = "rest")]
    #[test]
    fn query_string_open() {
        let params = GetOrdersParams::open();
        let qs = params.to_query_string();
        assert_eq!(qs, "?order_status=OPEN");
    }

    #[cfg(feature = "rest")]
    #[test]
    fn query_string_complex() {
        let params = GetOrdersParams {
            order_status: Some(vec![OrderStatus::Open, OrderStatus::Filled]),
            product_id: Some(ProductId::from("BTC-USD")),
            limit: Some(50),
            ..Default::default()
        };
        let qs = params.to_query_string();
        assert!(qs.contains("order_status=OPEN"));
        assert!(qs.contains("order_status=FILLED"));
        assert!(qs.contains("product_id=BTC-USD"));
        assert!(qs.contains("limit=50"));
    }
}
