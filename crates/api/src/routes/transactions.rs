//! Transaction management routes

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use bar_tally_core::{TransactionProcessor, UserManager};
use std::sync::Arc;
use crate::handlers::transactions::*;
use crate::middleware::auth_middleware;

pub fn transaction_routes(transaction_processor: Arc<TransactionProcessor>, user_manager: Arc<UserManager>) -> Router {
    Router::new()
        .route("/purchase", post(purchase_beverage))
        .route("/revert/:id", post(revert_transaction))
        .route("/history", get(get_transaction_history))
        .layer(middleware::from_fn_with_state(user_manager, auth_middleware))
        .with_state(transaction_processor)
}