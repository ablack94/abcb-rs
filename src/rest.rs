use serde_json::json;

use crate::api::{
    CancelOrders, EditOrder, GetAccounts, GetBestBidAsk, GetFills, GetOrders, GetProduct,
    GetProductBook, GetProducts, PlaceOrder,
};
use crate::client::CoinbaseClient;
use crate::error::RestError;
use crate::primitives::{OrderId, ProductId};
use crate::types::*;

impl GetAccounts for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self))]
    async fn get_accounts(&self) -> Result<AccountsResponse, RestError> {
        let data = self.get("/api/v3/brokerage/accounts?limit=250").await?;
        let resp: AccountsResponse = serde_json::from_value(data)?;
        tracing::debug!(
            count = resp.accounts.len(),
            has_next = resp.has_next,
            "fetched accounts"
        );
        Ok(resp)
    }
}

impl GetProducts for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self))]
    async fn get_products(&self) -> Result<ProductsResponse, RestError> {
        let data = self
            .get("/api/v3/brokerage/products?product_type=SPOT&limit=250")
            .await?;
        let resp: ProductsResponse = serde_json::from_value(data)?;
        tracing::debug!(count = resp.products.len(), "fetched products");
        Ok(resp)
    }
}

impl GetProduct for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self))]
    async fn get_product(&self, product_id: &ProductId) -> Result<Product, RestError> {
        let path = format!("/api/v3/brokerage/products/{}", product_id);
        let data = self.get(&path).await?;
        let product: Product = serde_json::from_value(data)?;
        Ok(product)
    }
}

impl GetBestBidAsk for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self))]
    async fn get_best_bid_ask(
        &self,
        product_ids: &[ProductId],
    ) -> Result<BestBidAskResponse, RestError> {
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
        Ok(resp)
    }
}

impl GetProductBook for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self))]
    async fn get_product_book(
        &self,
        product_id: &ProductId,
        limit: Option<u32>,
    ) -> Result<ProductBookResponse, RestError> {
        let limit = limit.unwrap_or(25);
        let path = format!(
            "/api/v3/brokerage/market/product_book?product_id={}&limit={}",
            product_id, limit
        );

        let data = self.get(&path).await?;
        let resp: ProductBookResponse = serde_json::from_value(data)?;
        Ok(resp)
    }
}

impl PlaceOrder for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self), fields(
        product_id = %req.product_id,
        side = ?req.side,
        client_order_id = %req.client_order_id,
    ))]
    async fn place_order(
        &self,
        req: &PlaceOrderRequest,
    ) -> Result<PlaceOrderResponse, RestError> {
        let body = serde_json::to_value(req)?;
        let data = self.post("/api/v3/brokerage/orders", &body).await?;
        let resp: PlaceOrderResponse = serde_json::from_value(data)?;
        if resp.success {
            if let Some(s) = &resp.success_response {
                tracing::info!(order_id = %s.order_id, "place_order accepted");
            } else {
                tracing::info!("place_order success=true (no success_response)");
            }
        } else if let Some(e) = &resp.error_response {
            tracing::warn!(error = %e.error, message = %e.message, "place_order rejected");
        } else {
            tracing::warn!("place_order success=false (no error_response)");
        }
        Ok(resp)
    }
}

impl EditOrder for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self), fields(order_id = %req.order_id))]
    async fn edit_order(
        &self,
        req: &EditOrderRequest,
    ) -> Result<EditOrderResponse, RestError> {
        let body = serde_json::to_value(req)?;
        let data = self.post("/api/v3/brokerage/orders/edit", &body).await?;
        let resp: EditOrderResponse = serde_json::from_value(data)?;
        if resp.success {
            tracing::info!("edit_order accepted");
        } else {
            tracing::warn!(error_count = resp.errors.len(), "edit_order rejected");
        }
        Ok(resp)
    }
}

impl CancelOrders for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self))]
    async fn cancel_orders(
        &self,
        order_ids: &[OrderId],
    ) -> Result<CancelOrdersResponse, RestError> {
        let body = json!({ "order_ids": order_ids });
        let data = self
            .post("/api/v3/brokerage/orders/batch_cancel", &body)
            .await?;
        let resp: CancelOrdersResponse = serde_json::from_value(data)?;
        let succeeded = resp.results.iter().filter(|r| r.success).count();
        tracing::info!(
            total = resp.results.len(),
            succeeded,
            "cancel_orders response"
        );
        Ok(resp)
    }
}

impl GetOrders for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self, params))]
    async fn get_orders(&self, params: GetOrdersParams) -> Result<OrdersResponse, RestError> {
        let qs = params.to_query_string();
        let path = format!("/api/v3/brokerage/orders/historical/batch{qs}");
        let data = self.get(&path).await?;
        let resp: OrdersResponse = serde_json::from_value(data)?;
        tracing::debug!(
            count = resp.orders.len(),
            has_next = resp.has_next,
            "fetched orders"
        );
        Ok(resp)
    }
}

impl GetFills for CoinbaseClient {
    type Error = RestError;

    #[tracing::instrument(skip(self, params))]
    async fn get_fills(&self, params: GetFillsParams) -> Result<FillsResponse, RestError> {
        let qs = params.to_query_string();
        let path = format!("/api/v3/brokerage/orders/historical/fills{qs}");
        let data = self.get(&path).await?;
        let resp: FillsResponse = serde_json::from_value(data)?;
        tracing::debug!(count = resp.fills.len(), "fetched fills");
        Ok(resp)
    }
}
