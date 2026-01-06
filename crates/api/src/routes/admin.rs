//! Admin management routes

use axum::{
    middleware,
    routing::{get, post, put},
    Router,
};
use bar_tally_core::{UserManager, StockManager};
use std::sync::Arc;
use crate::handlers::admin::*;
use crate::middleware::{auth_middleware, admin_middleware};

pub fn admin_routes(user_manager: Arc<UserManager>, stock_manager: Arc<StockManager>) -> Router {
    // Create separate routers for different state types
    let stock_routes = Router::new()
        .route("/stock/:beverage_id", put(update_stock))
        .route("/stock/:beverage_id/add-with-pricing", post(add_stock_with_pricing))
        .route("/beverages/:beverage_id/price", put(update_beverage_price))
        .with_state(stock_manager);
        
    let user_routes = Router::new()
        .route("/users", get(list_all_users))
        .route("/users/elevate", post(elevate_user))
        .route("/users/adjust-balance", post(adjust_user_balance))
        .with_state(user_manager.clone());

    Router::new()
        .merge(stock_routes)
        .merge(user_routes)
        // Apply admin middleware (requires both auth and admin privileges)
        .layer(middleware::from_fn(admin_middleware))
        .layer(middleware::from_fn_with_state(user_manager, auth_middleware))
}