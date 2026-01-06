//! User management routes

use axum::{
    middleware,
    routing::{get, put},
    Router,
};
use bar_tally_core::UserManager;
use std::sync::Arc;
use crate::handlers::users::*;
use crate::middleware::auth_middleware;

pub fn user_routes(user_manager: Arc<UserManager>) -> Router {
    Router::new()
        .route("/profile", get(get_profile))
        .route("/profile", put(update_profile))
        .route("/balance", get(get_balance))
        .layer(middleware::from_fn_with_state(user_manager.clone(), auth_middleware))
        .with_state(user_manager)
}