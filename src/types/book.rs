use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookLevel {
    pub price: String,
    pub size: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBook {
    pub product_id: String,
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    pub time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceBook {
    pub product_id: String,
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    #[serde(default)]
    pub time: Option<String>,
}

/// Wrapper for the best bid/ask response.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct BestBidAskResponse {
    pub pricebooks: Vec<PriceBook>,
}

/// Wrapper for the product book response.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ProductBookResponse {
    pub pricebook: ProductBookInner,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct ProductBookInner {
    pub product_id: String,
    pub bids: Vec<BookLevel>,
    pub asks: Vec<BookLevel>,
    #[serde(default)]
    pub time: Option<String>,
}
