//! Beverage management routes

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use bar_tally_core::{StockManager, UserManager};
use std::sync::Arc;
use crate::handlers::beverages::*;
use crate::middleware::auth_middleware;

pub fn beverage_routes(stock_manager: Arc<StockManager>, user_manager: Arc<UserManager>) -> Router {
    Router::new()
        .route("/", get(list_beverages))
        .route("/", post(create_beverage))
        .layer(middleware::from_fn_with_state(user_manager, auth_middleware))
        .with_state(stock_manager)
}