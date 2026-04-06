use serde_json::json;

use crate::client::CoinbaseClient;
use crate::error::CoinbaseError;
use crate::types::*;

impl CoinbaseClient {
    // ───────────────────────── Accounts ─────────────────────────

    /// List all accounts (wallets) for the authenticated user.
    #[tracing::instrument(skip(self))]
    pub async fn get_accounts(&self) -> Result<Vec<Account>, CoinbaseError> {
        let data = self.get("/api/v3/brokerage/accounts?limit=250").await?;
        let resp: AccountsResponse = serde_json::from_value(data)?;
        tracing::debug!(count = resp.accounts.len(), "fetched accounts");
        Ok(resp.accounts)
    }

    // ───────────────────────── Products ─────────────────────────

    /// List available products (trading pairs).
    #[tracing::instrument(skip(self))]
    pub async fn get_products(&self) -> Result<Vec<Product>, CoinbaseError> {
        let data = self
            .get("/api/v3/brokerage/products?product_type=SPOT&limit=250")
            .await?;
        let resp: ProductsResponse = serde_json::from_value(data)?;
        tracing::debug!(count = resp.products.len(), "fetched products");
        Ok(resp.products)
    }

    /// Get a single product by its ID (e.g., "BTC-USD").
    #[tracing::instrument(skip(self))]
    pub async fn get_product(&self, product_id: &str) -> Result<Product, CoinbaseError> {
        let path = format!("/api/v3/brokerage/products/{}", product_id);
        let data = self.get(&path).await?;
        let product: Product = serde_json::from_value(data)?;
        Ok(product)
    }

    // ───────────────────────── Market Data ─────────────────────────

    /// Get best bid/ask for one or more products.
    #[tracing::instrument(skip(self))]
    pub async fn get_best_bid_ask(
        &self,
        product_ids: &[&str],
    ) -> Result<Vec<PriceBook>, CoinbaseError> {
        let path = if product_ids.is_empty() {
            "/api/v3/brokerage/best_bid_ask".to_string()
        } else {
            let ids: String = product_ids
                .iter()
                .map(|id| format!("product_ids={id}"))
                .collect::<Vec<_>>()
                .join("&");
            format!("/api/v3/brokerage/best_bid_ask?{ids}")
        };

        let data = self.get(&path).await?;
        let resp: BestBidAskResponse = serde_json::from_value(data)?;
        Ok(resp.pricebooks)
    }

    /// Get the order book for a product.
    #[tracing::instrument(skip(self))]
    pub async fn get_product_book(
        &self,
        product_id: &str,
        limit: Option<u32>,
    ) -> Result<OrderBook, CoinbaseError> {
        let limit = limit.unwrap_or(25);
        let path = format!(
            "/api/v3/brokerage/market/product_book?product_id={}&limit={}",
            product_id, limit
        );

        let data = self.get(&path).await?;
        let resp: ProductBookResponse = serde_json::from_value(data)?;

        Ok(OrderBook {
            product_id: resp.pricebook.product_id,
            bids: resp.pricebook.bids,
            asks: resp.pricebook.asks,
            time: resp.pricebook.time.unwrap_or_default(),
        })
    }

    // ───────────────────────── Orders ─────────────────────────

    /// Place a new order.
    #[tracing::instrument(skip(self), fields(
        product_id = %req.product_id,
        side = ?req.side,
        client_order_id = %req.client_order_id,
    ))]
    pub async fn place_order(
        &self,
        req: &PlaceOrderRequest,
    ) -> Result<PlaceOrderResponse, CoinbaseError> {
        let body = serde_json::to_value(req)?;
        let data = self.post("/api/v3/brokerage/orders", &body).await?;
        let resp: PlaceOrderResponse = serde_json::from_value(data)?;
        tracing::info!(
            success = resp.success,
            order_id = resp.order_id.as_deref().unwrap_or(""),
            "place_order response"
        );
        Ok(resp)
    }

    /// Edit an existing order (price and/or size).
    #[tracing::instrument(skip(self), fields(order_id = %req.order_id))]
    pub async fn edit_order(
        &self,
        req: &EditOrderRequest,
    ) -> Result<EditOrderResponse, CoinbaseError> {
        let body = serde_json::to_value(req)?;
        let data = self.post("/api/v3/brokerage/orders/edit", &body).await?;
        let resp: EditOrderResponse = serde_json::from_value(data)?;
        tracing::info!(success = resp.success, "edit_order response");
        Ok(resp)
    }

    /// Cancel one or more orders by their exchange order IDs.
    #[tracing::instrument(skip(self))]
    pub async fn cancel_orders(
        &self,
        order_ids: &[&str],
    ) -> Result<CancelOrdersResponse, CoinbaseError> {
        let body = json!({ "order_ids": order_ids });
        let data = self
            .post("/api/v3/brokerage/orders/batch_cancel", &body)
            .await?;
        let resp: CancelOrdersResponse = serde_json::from_value(data)?;
        let succeeded = resp.results.iter().filter(|r| r.success).count();
        tracing::info!(total = resp.results.len(), succeeded, "cancel_orders response");
        Ok(resp)
    }

    // ───────────────────────── Order History & Fills ─────────────────────────

    /// List orders matching the given parameters.
    #[tracing::instrument(skip(self, params))]
    pub async fn get_orders(
        &self,
        params: GetOrdersParams,
    ) -> Result<Vec<Order>, CoinbaseError> {
        let qs = params.to_query_string();
        let path = format!("/api/v3/brokerage/orders/historical/batch{qs}");
        let data = self.get(&path).await?;
        let resp: OrdersResponse = serde_json::from_value(data)?;
        tracing::debug!(count = resp.orders.len(), "fetched orders");
        Ok(resp.orders)
    }

    /// List fills (trade executions) matching the given parameters.
    #[tracing::instrument(skip(self, params))]
    pub async fn get_fills(
        &self,
        params: GetFillsParams,
    ) -> Result<Vec<Fill>, CoinbaseError> {
        let qs = params.to_query_string();
        let path = format!("/api/v3/brokerage/orders/historical/fills{qs}");
        let data = self.get(&path).await?;
        let resp: FillsResponse = serde_json::from_value(data)?;
        tracing::debug!(count = resp.fills.len(), "fetched fills");
        Ok(resp.fills)
    }
}
