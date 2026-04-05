use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderSide {
    Buy,
    Sell,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderStatus {
    Pending,
    Open,
    Filled,
    Cancelled,
    Expired,
    Failed,
    #[serde(other)]
    Unknown,
}

/// An order returned from the Coinbase API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: String,
    #[serde(default)]
    pub client_order_id: String,
    #[serde(default)]
    pub product_id: String,
    #[serde(default)]
    pub side: Option<OrderSide>,
    #[serde(default)]
    pub status: Option<OrderStatus>,
    #[serde(default)]
    pub order_configuration: Option<serde_json::Value>,
    #[serde(default)]
    pub avg_price: Option<String>,
    #[serde(default)]
    pub cumulative_quantity: Option<String>,
    #[serde(default)]
    pub total_fees: Option<String>,
    #[serde(default)]
    pub creation_time: Option<String>,
    #[serde(default)]
    pub completion_time: Option<String>,
    #[serde(default)]
    pub cancel_reason: Option<String>,
    #[serde(default)]
    pub order_type: Option<String>,
    #[serde(default)]
    pub settled: Option<bool>,
    #[serde(default)]
    pub total_value_after_fees: Option<String>,
}

/// Order configuration variants for placing orders.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderConfiguration {
    LimitLimitGtc(LimitGtc),
    LimitLimitGtd(LimitGtd),
    MarketMarketIoc(MarketIoc),
    StopLimitStopLimitGtc(StopLimitGtc),
    StopLimitStopLimitGtd(StopLimitGtd),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitGtc {
    pub base_size: String,
    pub limit_price: String,
    #[serde(default)]
    pub post_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LimitGtd {
    pub base_size: String,
    pub limit_price: String,
    pub end_time: String,
    #[serde(default)]
    pub post_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketIoc {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote_size: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopLimitGtc {
    pub base_size: String,
    pub limit_price: String,
    pub stop_price: String,
    pub stop_direction: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StopLimitGtd {
    pub base_size: String,
    pub limit_price: String,
    pub stop_price: String,
    pub stop_direction: String,
    pub end_time: String,
}

/// Request to place an order.
#[derive(Debug, Clone, Serialize)]
pub struct PlaceOrderRequest {
    pub client_order_id: String,
    pub product_id: String,
    pub side: OrderSide,
    pub order_configuration: OrderConfiguration,
}

/// Response from placing an order.
#[derive(Debug, Clone, Deserialize)]
pub struct PlaceOrderResponse {
    pub success: bool,
    #[serde(default)]
    pub order_id: Option<String>,
    #[serde(default)]
    pub success_response: Option<PlaceOrderSuccessResponse>,
    #[serde(default)]
    pub error_response: Option<PlaceOrderErrorResponse>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaceOrderSuccessResponse {
    #[serde(default)]
    pub order_id: Option<String>,
    #[serde(default)]
    pub product_id: Option<String>,
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub client_order_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaceOrderErrorResponse {
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub error_details: Option<String>,
    #[serde(default)]
    pub preview_failure_reason: Option<String>,
}

/// Request to edit an order.
#[derive(Debug, Clone, Serialize)]
pub struct EditOrderRequest {
    pub order_id: String,
    pub price: String,
    pub size: String,
}

/// Response from editing an order.
#[derive(Debug, Clone, Deserialize)]
pub struct EditOrderResponse {
    pub success: bool,
    #[serde(default)]
    pub errors: Option<Vec<EditOrderError>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EditOrderError {
    #[serde(default)]
    pub edit_failure_reason: Option<String>,
    #[serde(default)]
    pub preview_failure_reason: Option<String>,
}

/// Response from cancelling orders.
#[derive(Debug, Clone, Deserialize)]
pub struct CancelOrdersResponse {
    pub results: Vec<CancelResult>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CancelResult {
    pub success: bool,
    #[serde(default)]
    pub failure_reason: Option<String>,
    #[serde(default)]
    pub order_id: Option<String>,
}

/// Parameters for listing orders.
#[derive(Debug, Clone, Default)]
pub struct GetOrdersParams {
    pub order_status: Option<Vec<String>>,
    pub product_id: Option<String>,
    pub limit: Option<u32>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub order_side: Option<OrderSide>,
    pub cursor: Option<String>,
}

impl GetOrdersParams {
    /// Params for fetching open orders.
    pub fn open() -> Self {
        Self {
            order_status: Some(vec!["OPEN".into()]),
            ..Default::default()
        }
    }

    /// Build query string from params.
    pub(crate) fn to_query_string(&self) -> String {
        let mut parts = Vec::new();
        if let Some(statuses) = &self.order_status {
            for s in statuses {
                parts.push(format!("order_status={s}"));
            }
        }
        if let Some(pid) = &self.product_id {
            parts.push(format!("product_id={pid}"));
        }
        if let Some(limit) = self.limit {
            parts.push(format!("limit={limit}"));
        }
        if let Some(start) = &self.start_date {
            parts.push(format!("start_date={start}"));
        }
        if let Some(end) = &self.end_date {
            parts.push(format!("end_date={end}"));
        }
        if let Some(side) = &self.order_side {
            let s = match side {
                OrderSide::Buy => "BUY",
                OrderSide::Sell => "SELL",
                OrderSide::Unknown => "UNKNOWN",
            };
            parts.push(format!("order_side={s}"));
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

/// Wrapper for the orders list response.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub(crate) struct OrdersResponse {
    pub orders: Vec<Order>,
    #[serde(default)]
    pub has_next: bool,
    #[serde(default)]
    pub cursor: Option<String>,
    #[serde(default)]
    pub sequence: Option<i64>,
}
