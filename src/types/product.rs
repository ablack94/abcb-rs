use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::primitives::{Amount, Currency, Price, ProductId, ProductType, Size};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub product_id: ProductId,
    pub product_type: ProductType,
    pub base_currency_id: Currency,
    pub quote_currency_id: Currency,
    pub base_name: String,
    pub quote_name: String,
    #[serde(default)]
    pub price: Option<Price>,
    #[serde(default)]
    pub price_percentage_change_24h: Option<Decimal>,
    #[serde(default)]
    pub volume_24h: Option<Size>,
    #[serde(default)]
    pub volume_percentage_change_24h: Option<Decimal>,
    #[serde(default)]
    pub base_increment: Option<Size>,
    #[serde(default)]
    pub quote_increment: Option<Amount>,
    #[serde(default)]
    pub quote_min_size: Option<Amount>,
    #[serde(default)]
    pub quote_max_size: Option<Amount>,
    #[serde(default)]
    pub base_min_size: Option<Size>,
    #[serde(default)]
    pub base_max_size: Option<Size>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub is_disabled: bool,
    #[serde(default)]
    pub new: bool,
    #[serde(default)]
    pub cancel_only: bool,
    #[serde(default)]
    pub limit_only: bool,
    #[serde(default)]
    pub post_only: bool,
    #[serde(default)]
    pub trading_disabled: bool,
    #[serde(default)]
    pub auction_mode: bool,
}

/// Wire-level response from `GET /api/v3/brokerage/products`.
#[derive(Debug, Clone, Deserialize)]
pub struct ProductsResponse {
    pub products: Vec<Product>,
    #[serde(default)]
    pub num_products: Option<i64>,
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
    fn deserialize_product() {
        let json = serde_json::json!({
            "product_id": "BTC-USD",
            "product_type": "SPOT",
            "base_currency_id": "BTC",
            "quote_currency_id": "USD",
            "base_name": "Bitcoin",
            "quote_name": "US Dollar",
            "price": "50000.00",
            "base_increment": "0.00000001",
            "quote_increment": "0.01",
            "base_min_size": "0.00000001",
            "quote_min_size": "1",
            "is_disabled": false
        });
        let product: Product = serde_json::from_value(json).unwrap();
        assert_eq!(product.product_id.as_str(), "BTC-USD");
        assert_eq!(product.product_type, ProductType::Spot);
        assert_eq!(product.price, Some(Price::from(dec("50000.00"))));
        assert_eq!(product.base_currency_id.as_str(), "BTC");
        assert!(!product.is_disabled);
    }

    #[test]
    fn deserialize_products_response() {
        let json = serde_json::json!({
            "products": [
                {
                    "product_id": "BTC-USD", "product_type": "SPOT",
                    "base_currency_id": "BTC", "quote_currency_id": "USD",
                    "base_name": "Bitcoin", "quote_name": "US Dollar", "price": "50000"
                },
                {
                    "product_id": "ETH-USD", "product_type": "SPOT",
                    "base_currency_id": "ETH", "quote_currency_id": "USD",
                    "base_name": "Ether", "quote_name": "US Dollar", "price": "3000"
                }
            ],
            "num_products": 2
        });
        let resp: ProductsResponse = serde_json::from_value(json).unwrap();
        assert_eq!(resp.products.len(), 2);
    }
}
