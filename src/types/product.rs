use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub product_id: String,
    #[serde(default)]
    pub price: Option<String>,
    #[serde(default)]
    pub price_percentage_change_24h: Option<String>,
    #[serde(default)]
    pub volume_24h: Option<String>,
    #[serde(default)]
    pub volume_percentage_change_24h: Option<String>,
    #[serde(default)]
    pub base_increment: Option<String>,
    #[serde(default)]
    pub quote_increment: Option<String>,
    #[serde(default)]
    pub quote_min_size: Option<String>,
    #[serde(default)]
    pub quote_max_size: Option<String>,
    #[serde(default)]
    pub base_min_size: Option<String>,
    #[serde(default)]
    pub base_max_size: Option<String>,
    #[serde(default)]
    pub base_name: Option<String>,
    #[serde(default)]
    pub quote_name: Option<String>,
    #[serde(default)]
    pub product_type: Option<String>,
    #[serde(default)]
    pub base_currency_id: Option<String>,
    #[serde(default)]
    pub quote_currency_id: Option<String>,
    #[serde(default)]
    pub is_disabled: bool,
    #[serde(default)]
    pub new: bool,
    #[serde(default)]
    pub status: Option<String>,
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

/// Wrapper for the products list response.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub(crate) struct ProductsResponse {
    pub products: Vec<Product>,
    #[serde(default)]
    pub num_products: Option<i64>,
}
