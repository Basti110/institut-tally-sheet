//! Authentication routes

use axum::{
    routing::post,
    Router,
};
use bar_tally_core::AuthService;
use std::sync::Arc;
use crate::handlers::auth::*;

pub fn auth_routes() -> Router<Arc<AuthService>> {
    Router::new()
        .route("/nfc", post(nfc_auth))
        .route("/login", post(login))
        .route("/email-confirm", post(email_confirm))
        .route("/email-verify", post(email_verify))
        .route("/session-status", post(session_status))
        .route("/logout", post(logout))
}