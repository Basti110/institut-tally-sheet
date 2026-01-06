//! Payment processing request handlers

use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use bar_tally_core::{User, PaymentProcessor, Payment, PrepaidCard, BarTallyError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;
use crate::handlers::auth::ErrorResponse;

#[derive(Debug, Serialize)]
pub struct PaymentResponse {
    pub id: String,
    pub user_id: String,
    pub amount: String,
    pub payment_method: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct PrepaidCardResponse {
    pub id: String,
    pub name: String,
    pub cost_ticks: String,
    pub bonus_ticks: String,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct PrepaidCardsListResponse {
    pub cards: Vec<PrepaidCardResponse>,
}

#[derive(Debug, Deserialize)]
pub struct PayPalPaymentRequest {
    pub amount: String, // Amount in ticks
}

#[derive(Debug, Deserialize)]
pub struct CashPaymentRequest {
    pub amount: String, // Amount in ticks
}

#[derive(Debug, Deserialize)]
pub struct PrepaidCardPurchaseRequest {
    pub card_id: String,
    pub payment_method: String, // "paypal" or "cash"
}

impl From<&Payment> for PaymentResponse {
    fn from(payment: &Payment) -> Self {
        Self {
            id: payment.id.to_string(),
            user_id: payment.user_id.to_string(),
            amount: payment.amount.to_string(),
            payment_method: format!("{:?}", payment.payment_method),
            status: format!("{:?}", payment.status),
            created_at: payment.created_at.to_rfc3339(),
        }
    }
}

impl From<&PrepaidCard> for PrepaidCardResponse {
    fn from(card: &PrepaidCard) -> Self {
        Self {
            id: card.id.to_string(),
            name: card.name.clone(),
            cost_ticks: card.cost_ticks.to_string(),
            bonus_ticks: card.bonus_ticks.to_string(),
            is_active: card.is_active,
            created_at: card.created_at.to_rfc3339(),
        }
    }
}

pub async fn process_paypal_payment(
    Extension(user): Extension<User>,
    State(payment_processor): State<Arc<PaymentProcessor>>,
    Json(payload): Json<PayPalPaymentRequest>,
) -> Result<Json<PaymentResponse>, (StatusCode, Json<ErrorResponse>)> {
    let amount = payload.amount.parse()
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid amount format".to_string() })
        ))?;

    let payment = payment_processor
        .process_paypal_payment(user.id, amount)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Payment { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(PaymentResponse::from(&payment)))
}

pub async fn process_cash_payment(
    Extension(user): Extension<User>,
    State(payment_processor): State<Arc<PaymentProcessor>>,
    Json(payload): Json<CashPaymentRequest>,
) -> Result<Json<PaymentResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Note: In a real implementation, this would require admin verification
    // For now, we'll allow it but it should be restricted to admin users
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Cash payments require admin verification".to_string() })
        ));
    }

    let amount = payload.amount.parse()
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid amount format".to_string() })
        ))?;

    let payment = payment_processor
        .process_cash_payment(user.id, amount, user.id) // Admin verifying their own payment
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Payment { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(PaymentResponse::from(&payment)))
}

pub async fn get_prepaid_cards(
    State(payment_processor): State<Arc<PaymentProcessor>>,
) -> Result<Json<PrepaidCardsListResponse>, (StatusCode, Json<ErrorResponse>)> {
    let cards = payment_processor
        .get_available_prepaid_cards()
        .await
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: e.to_string() })
        ))?;

    let card_responses: Vec<PrepaidCardResponse> = cards
        .iter()
        .map(PrepaidCardResponse::from)
        .collect();

    Ok(Json(PrepaidCardsListResponse {
        cards: card_responses,
    }))
}

pub async fn purchase_prepaid_card(
    Extension(user): Extension<User>,
    State(payment_processor): State<Arc<PaymentProcessor>>,
    Json(payload): Json<PrepaidCardPurchaseRequest>,
) -> Result<Json<PaymentResponse>, (StatusCode, Json<ErrorResponse>)> {
    let card_id = Uuid::parse_str(&payload.card_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid card ID format".to_string() })
        ))?;

    let payment_method = match payload.payment_method.as_str() {
        "paypal" => bar_tally_core::PaymentMethod::PayPal,
        "cash" => {
            if !user.is_admin {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(ErrorResponse { error: "Cash payments require admin verification".to_string() })
                ));
            }
            bar_tally_core::PaymentMethod::Cash
        }
        _ => return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid payment method".to_string() })
        ))
    };

    let payment = payment_processor
        .purchase_prepaid_card(user.id, card_id, payment_method)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Payment { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(PaymentResponse::from(&payment)))
}