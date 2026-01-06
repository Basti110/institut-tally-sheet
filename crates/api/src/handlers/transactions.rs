//! Transaction management request handlers

use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use bar_tally_core::{User, TransactionProcessor, Transaction, BarTallyError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;
use crate::handlers::auth::ErrorResponse;

#[derive(Debug, Serialize)]
pub struct TransactionResponse {
    pub id: String,
    pub user_id: String,
    pub beverage_id: Option<String>,
    pub transaction_type: String,
    pub amount: String,
    pub tick_amount: String,
    pub tick_price_at_time: Option<String>,
    pub beverage_price_at_time: Option<String>,
    pub description: String,
    pub is_reverted: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct TransactionListResponse {
    pub transactions: Vec<TransactionResponse>,
    pub total_count: usize,
}

#[derive(Debug, Deserialize)]
pub struct PurchaseBeverageRequest {
    pub beverage_id: String,
    pub quantity: i32,
}

#[derive(Debug, Serialize)]
pub struct PurchaseResponse {
    pub transaction: TransactionResponse,
    pub new_balance: String,
    pub message: String,
}

impl From<&Transaction> for TransactionResponse {
    fn from(transaction: &Transaction) -> Self {
        Self {
            id: transaction.id.to_string(),
            user_id: transaction.user_id.to_string(),
            beverage_id: transaction.beverage_id.map(|id| id.to_string()),
            transaction_type: format!("{:?}", transaction.transaction_type),
            amount: transaction.amount.to_string(),
            tick_amount: transaction.tick_amount.to_string(),
            tick_price_at_time: transaction.tick_price_at_time.map(|p| p.to_string()),
            beverage_price_at_time: transaction.beverage_price_at_time.map(|p| p.to_string()),
            description: transaction.description.clone(),
            is_reverted: transaction.is_reverted,
            created_at: transaction.created_at.to_rfc3339(),
        }
    }
}

pub async fn purchase_beverage(
    Extension(user): Extension<User>,
    State(transaction_processor): State<Arc<TransactionProcessor>>,
    Json(payload): Json<PurchaseBeverageRequest>,
) -> Result<Json<PurchaseResponse>, (StatusCode, Json<ErrorResponse>)> {
    let beverage_id = Uuid::parse_str(&payload.beverage_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid beverage ID format".to_string() })
        ))?;

    if payload.quantity <= 0 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Quantity must be positive".to_string() })
        ));
    }

    let transaction = transaction_processor
        .process_beverage_purchase(user.id, beverage_id, payload.quantity)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Stock { .. } => StatusCode::BAD_REQUEST,
                BarTallyError::Transaction { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    // Get updated user balance
    let updated_user = transaction_processor
        .get_user_manager()
        .get_user_by_id(user.id)
        .await
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: e.to_string() })
        ))?;

    Ok(Json(PurchaseResponse {
        transaction: TransactionResponse::from(&transaction),
        new_balance: updated_user.tick_balance.to_string(),
        message: format!("Successfully purchased {} item(s)", payload.quantity),
    }))
}

pub async fn revert_transaction(
    Extension(user): Extension<User>,
    State(transaction_processor): State<Arc<TransactionProcessor>>,
    Path(transaction_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorResponse>)> {
    let transaction_id = Uuid::parse_str(&transaction_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid transaction ID format".to_string() })
        ))?;

    transaction_processor
        .revert_transaction(transaction_id, user.id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Transaction { .. } => StatusCode::BAD_REQUEST,
                BarTallyError::Authorization { .. } => StatusCode::FORBIDDEN,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(serde_json::json!({
        "message": "Transaction reverted successfully"
    })))
}

pub async fn get_transaction_history(
    Extension(user): Extension<User>,
    State(transaction_processor): State<Arc<TransactionProcessor>>,
) -> Result<Json<TransactionListResponse>, (StatusCode, Json<ErrorResponse>)> {
    let transactions = transaction_processor
        .get_user_transactions(user.id, Some(50)) // Limit to last 50 transactions
        .await
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: e.to_string() })
        ))?;

    let transaction_responses: Vec<TransactionResponse> = transactions
        .iter()
        .map(TransactionResponse::from)
        .collect();

    Ok(Json(TransactionListResponse {
        total_count: transaction_responses.len(),
        transactions: transaction_responses,
    }))
}