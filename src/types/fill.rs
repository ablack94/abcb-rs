use serde::{Deserialize, Serialize};

use super::OrderSide;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub entry_id: String,
    pub trade_id: String,
    pub order_id: String,
    #[serde(default)]
    pub product_id: String,
    #[serde(default)]
    pub side: Option<OrderSide>,
    #[serde(default)]
    pub price: String,
    #[serde(default)]
    pub size: String,
    #[serde(default)]
    pub commission: String,
    #[serde(default)]
    pub trade_time: String,
    #[serde(default)]
    pub sequence_timestamp: Option<String>,
    #[serde(default)]
    pub liquidity_indicator: Option<String>,
    #[serde(default)]
    pub size_in_quote: Option<bool>,
    #[serde(default)]
    pub user_id: Option<String>,
}

/// Parameters for listing fills.
#[derive(Debug, Clone, Default)]
pub struct GetFillsParams {
    pub order_id: Option<String>,
    pub product_id: Option<String>,
    pub limit: Option<u32>,
    pub start_sequence_timestamp: Option<String>,
    pub end_sequence_timestamp: Option<String>,
    pub cursor: Option<String>,
}

impl GetFillsParams {
    pub(crate) fn to_query_string(&self) -> String {
        let mut parts = Vec::new();
        if let Some(oid) = &self.order_id {
            parts.push(format!("order_id={oid}"));
        }
        if let Some(pid) = &self.product_id {
            parts.push(format!("product_id={pid}"));
        }
        if let Some(limit) = self.limit {
            parts.push(format!("limit={limit}"));
        }
        if let Some(start) = &self.start_sequence_timestamp {
            parts.push(format!("start_sequence_timestamp={start}"));
        }
        if let Some(end) = &self.end_sequence_timestamp {
            parts.push(format!("end_sequence_timestamp={end}"));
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

/// Wrapper for the fills list response.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub(crate) struct FillsResponse {
    pub fills: Vec<Fill>,
    #[serde(default)]
    pub cursor: Option<String>,
}
