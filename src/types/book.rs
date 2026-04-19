use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::primitives::{Price, ProductId, Size};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookLevel {
    pub price: Price,
    pub size: Size,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBook {
    pub product_id: ProductId,
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    pub time: DateTime<Utc>,
}

/// Wire-level response from `GET /api/v3/brokerage/best_bid_ask`.
#[derive(Debug, Clone, Deserialize)]
pub struct BestBidAskResponse {
    pub pricebooks: Vec<OrderBook>,
}

/// Wire-level response from `GET /api/v3/brokerage/market/product_book`.
#[derive(Debug, Clone, Deserialize)]
pub struct ProductBookResponse {
    pub pricebook: OrderBook,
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
    fn deserialize_book_level() {
        let json = serde_json::json!({"price": "50000.00", "size": "1.5"});
        let level: BookLevel = serde_json::from_value(json).unwrap();
        assert_eq!(level.price, Price::from(dec("50000.00")));
        assert_eq!(level.size, Size::from(dec("1.5")));
    }

    #[test]
    fn deserialize_order_book() {
        let json = serde_json::json!({
            "product_id": "BTC-USD",
            "bids": [{"price": "50000", "size": "1.0"}],
            "asks": [{"price": "50001", "size": "0.5"}],
            "time": "2024-01-01T00:00:00Z"
        });
        let ob: OrderBook = serde_json::from_value(json).unwrap();
        assert_eq!(ob.product_id.as_str(), "BTC-USD");
        assert_eq!(ob.bids.len(), 1);
        assert_eq!(ob.asks.len(), 1);
    }

    #[test]
    fn deserialize_best_bid_ask_response() {
        let json = serde_json::json!({
            "pricebooks": [
                {
                    "product_id": "BTC-USD",
                    "bids": [{"price": "50000", "size": "1.0"}],
                    "asks": [{"price": "50001", "size": "0.5"}],
                    "time": "2024-01-01T00:00:00Z"
                }
            ]
        });
        let resp: BestBidAskResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.pricebooks.len(), 1);
        assert_eq!(resp.pricebooks[0].bids[0].price, Price::from(dec("50000")));
    }

    #[test]
    fn deserialize_product_book_response() {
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
        let resp: ProductBookResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.pricebook.product_id.as_str(), "BTC-USD");
        assert_eq!(resp.pricebook.bids.len(), 2);
        assert_eq!(resp.pricebook.asks.len(), 1);
    }
}
