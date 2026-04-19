//! Single-operation capability traits for exchange clients.
//!
//! Each trait covers exactly one operation. Callers depend only on what they
//! actually use, and compose multiple capabilities with `+`:
//!
//! ```ignore
//! async fn rebalance<C: GetProductBook + PlaceOrder>(client: &C) { /* ... */ }
//! ```

use std::future::Future;

use crate::primitives::{OrderId, ProductId};
use crate::types::*;

pub trait GetAccounts {
    type Error;

    fn get_accounts(&self) -> impl Future<Output = Result<AccountsResponse, Self::Error>> + Send;
}

pub trait GetProducts {
    type Error;

    fn get_products(&self) -> impl Future<Output = Result<ProductsResponse, Self::Error>> + Send;
}

pub trait GetProduct {
    type Error;

    fn get_product(
        &self,
        product_id: &ProductId,
    ) -> impl Future<Output = Result<Product, Self::Error>> + Send;
}

pub trait GetBestBidAsk {
    type Error;

    fn get_best_bid_ask(
        &self,
        product_ids: &[ProductId],
    ) -> impl Future<Output = Result<BestBidAskResponse, Self::Error>> + Send;
}

pub trait GetProductBook {
    type Error;

    fn get_product_book(
        &self,
        product_id: &ProductId,
        limit: Option<u32>,
    ) -> impl Future<Output = Result<ProductBookResponse, Self::Error>> + Send;
}

pub trait PlaceOrder {
    type Error;

    fn place_order(
        &self,
        req: &PlaceOrderRequest,
    ) -> impl Future<Output = Result<PlaceOrderResponse, Self::Error>> + Send;
}

pub trait EditOrder {
    type Error;

    fn edit_order(
        &self,
        req: &EditOrderRequest,
    ) -> impl Future<Output = Result<EditOrderResponse, Self::Error>> + Send;
}

pub trait CancelOrders {
    type Error;

    fn cancel_orders(
        &self,
        order_ids: &[OrderId],
    ) -> impl Future<Output = Result<CancelOrdersResponse, Self::Error>> + Send;
}

pub trait GetOrders {
    type Error;

    fn get_orders(
        &self,
        params: GetOrdersParams,
    ) -> impl Future<Output = Result<OrdersResponse, Self::Error>> + Send;
}

pub trait GetFills {
    type Error;

    fn get_fills(
        &self,
        params: GetFillsParams,
    ) -> impl Future<Output = Result<FillsResponse, Self::Error>> + Send;
}
