use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::primitives::{
    Amount, EntryId, LiquidityIndicator, OrderId, OrderSide, Price, ProductId, Size, TradeId,
    UserId,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub entry_id: EntryId,
    pub trade_id: TradeId,
    pub order_id: OrderId,
    pub product_id: ProductId,
    pub side: OrderSide,
    pub price: Price,
    pub size: Size,
    pub commission: Amount,
    pub trade_time: DateTime<Utc>,
    pub sequence_timestamp: DateTime<Utc>,
    pub liquidity_indicator: LiquidityIndicator,
    #[serde(default)]
    pub size_in_quote: bool,
    pub user_id: UserId,
}

/// Parameters for listing fills.
#[derive(Debug, Clone, Default)]
pub struct GetFillsParams {
    pub order_id: Option<OrderId>,
    pub product_id: Option<ProductId>,
    pub limit: Option<u32>,
    pub start_sequence_timestamp: Option<DateTime<Utc>>,
    pub end_sequence_timestamp: Option<DateTime<Utc>>,
    pub cursor: Option<String>,
}

#[cfg(feature = "rest")]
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
            parts.push(format!("start_sequence_timestamp={}", start.to_rfc3339()));
        }
        if let Some(end) = &self.end_sequence_timestamp {
            parts.push(format!("end_sequence_timestamp={}", end.to_rfc3339()));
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

/// Wire-level response from `GET /api/v3/brokerage/orders/historical/fills`.
#[derive(Debug, Clone, Deserialize)]
pub struct FillsResponse {
    pub fills: Vec<Fill>,
    #[serde(default)]
    pub cursor: Option<String>,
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
    fn deserialize_fill() {
        let json = serde_json::json!({
            "entry_id": "entry-1",
            "trade_id": "trade-1",
            "order_id": "ord-123",
            "product_id": "BTC-USD",
            "side": "BUY",
            "price": "50000",
            "size": "0.001",
            "commission": "0.115",
            "trade_time": "2024-01-01T00:00:00Z",
            "sequence_timestamp": "2024-01-01T00:00:00.001Z",
            "liquidity_indicator": "MAKER",
            "user_id": "user-1"
        });
        let fill: Fill = serde_json::from_value(json).unwrap();
        assert_eq!(fill.trade_id.as_str(), "trade-1");
        assert_eq!(fill.price, Price::from(dec("50000")));
        assert_eq!(fill.size, Size::from(dec("0.001")));
        assert_eq!(fill.commission, Amount::from(dec("0.115")));
        assert_eq!(fill.liquidity_indicator, LiquidityIndicator::Maker);
    }

    #[test]
    fn deserialize_fills_response() {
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
                    "trade_time": "2024-01-01T00:00:00Z",
                    "sequence_timestamp": "2024-01-01T00:00:00.001Z",
                    "liquidity_indicator": "TAKER",
                    "user_id": "user-1"
                }
            ],
            "cursor": "next-page"
        });
        let resp: FillsResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.fills.len(), 1);
        assert_eq!(resp.fills[0].price, Price::from(dec("50000")));
        assert_eq!(resp.cursor.as_deref(), Some("next-page"));
    }

    #[cfg(feature = "rest")]
    #[test]
    fn query_string_empty() {
        let params = GetFillsParams::default();
        assert_eq!(params.to_query_string(), "");
    }

    #[cfg(feature = "rest")]
    #[test]
    fn query_string_with_values() {
        let params = GetFillsParams {
            product_id: Some(ProductId::from("ETH-USD")),
            limit: Some(100),
            ..Default::default()
        };
        let qs = params.to_query_string();
        assert!(qs.contains("product_id=ETH-USD"));
        assert!(qs.contains("limit=100"));
    }
}
