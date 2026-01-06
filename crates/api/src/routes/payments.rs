//! Payment processing routes

use axum::{
    middleware,
    routing::{get, post},
    Router,
};
use bar_tally_core::{PaymentProcessor, UserManager};
use std::sync::Arc;
use crate::handlers::payments::*;
use crate::middleware::auth_middleware;

pub fn payment_routes(payment_processor: Arc<PaymentProcessor>, user_manager: Arc<UserManager>) -> Router {
    Router::new()
        .route("/paypal", post(process_paypal_payment))
        .route("/cash", post(process_cash_payment))
        .route("/prepaid-cards", get(get_prepaid_cards))
        .route("/prepaid-card", post(purchase_prepaid_card))
        .layer(middleware::from_fn_with_state(user_manager, auth_middleware))
        .with_state(payment_processor)
}