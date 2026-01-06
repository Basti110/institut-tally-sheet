//! Admin management request handlers

use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use bar_tally_core::{User, UserManager, StockManager, BarTallyError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use uuid::Uuid;
use crate::handlers::auth::ErrorResponse;

#[derive(Debug, Deserialize)]
pub struct UpdateStockRequest {
    pub quantity_change: i32,
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct AddStockWithPricingRequest {
    pub quantity: i32,
    pub case_price: String, // Decimal as string
    pub bottles_per_case: i32,
}

#[derive(Debug, Deserialize)]
pub struct UpdateBeveragePriceRequest {
    pub new_tick_cost: String, // Decimal as string
}

#[derive(Debug, Deserialize)]
pub struct ElevateUserRequest {
    pub user_id: String,
}

#[derive(Debug, Deserialize)]
pub struct AdjustUserBalanceRequest {
    pub user_id: String,
    pub amount: String, // Decimal as string
    pub reason: String,
}

#[derive(Debug, Serialize)]
pub struct AdminActionResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct UserListResponse {
    pub users: Vec<AdminUserResponse>,
    pub total_count: usize,
}

#[derive(Debug, Serialize)]
pub struct AdminUserResponse {
    pub id: String,
    pub name: String,
    pub email: String,
    pub fantasy_name: String,
    pub tick_balance: String,
    pub is_admin: bool,
    pub created_at: String,
}

impl From<&User> for AdminUserResponse {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.to_string(),
            name: user.name.clone(),
            email: user.email.clone(),
            fantasy_name: user.fantasy_name.clone(),
            tick_balance: user.tick_balance.to_string(),
            is_admin: user.is_admin,
            created_at: user.created_at.to_rfc3339(),
        }
    }
}

pub async fn update_stock(
    Extension(user): Extension<User>,
    State(stock_manager): State<Arc<StockManager>>,
    Path(beverage_id): Path<String>,
    Json(payload): Json<UpdateStockRequest>,
) -> Result<Json<AdminActionResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    let beverage_id = Uuid::parse_str(&beverage_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid beverage ID format".to_string() })
        ))?;

    stock_manager
        .update_stock(beverage_id, payload.quantity_change, payload.reason, user.id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Stock { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(AdminActionResponse {
        success: true,
        message: format!("Stock updated by {} units", payload.quantity_change),
    }))
}

pub async fn add_stock_with_pricing(
    Extension(user): Extension<User>,
    State(stock_manager): State<Arc<StockManager>>,
    Path(beverage_id): Path<String>,
    Json(payload): Json<AddStockWithPricingRequest>,
) -> Result<Json<AdminActionResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    let beverage_id = Uuid::parse_str(&beverage_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid beverage ID format".to_string() })
        ))?;

    let case_price = payload.case_price.parse()
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid case_price format".to_string() })
        ))?;

    stock_manager
        .add_stock_with_pricing(beverage_id, payload.quantity, case_price, payload.bottles_per_case, user.id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Stock { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(AdminActionResponse {
        success: true,
        message: format!("Added {} units with case pricing", payload.quantity),
    }))
}

pub async fn update_beverage_price(
    Extension(user): Extension<User>,
    State(stock_manager): State<Arc<StockManager>>,
    Path(beverage_id): Path<String>,
    Json(payload): Json<UpdateBeveragePriceRequest>,
) -> Result<Json<AdminActionResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    let beverage_id = Uuid::parse_str(&beverage_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid beverage ID format".to_string() })
        ))?;

    let new_tick_cost = payload.new_tick_cost.parse()
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid tick_cost format".to_string() })
        ))?;

    stock_manager
        .update_beverage_price(beverage_id, new_tick_cost, user.id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Stock { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(AdminActionResponse {
        success: true,
        message: "Beverage price updated successfully".to_string(),
    }))
}

pub async fn elevate_user(
    Extension(user): Extension<User>,
    State(user_manager): State<Arc<UserManager>>,
    Json(payload): Json<ElevateUserRequest>,
) -> Result<Json<AdminActionResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    let target_user_id = Uuid::parse_str(&payload.user_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid user ID format".to_string() })
        ))?;

    user_manager
        .elevate_to_admin(target_user_id, user.id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::User { .. } => StatusCode::BAD_REQUEST,
                BarTallyError::Authorization { .. } => StatusCode::FORBIDDEN,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(AdminActionResponse {
        success: true,
        message: "User elevated to admin successfully".to_string(),
    }))
}

pub async fn adjust_user_balance(
    Extension(user): Extension<User>,
    State(user_manager): State<Arc<UserManager>>,
    Json(payload): Json<AdjustUserBalanceRequest>,
) -> Result<Json<AdminActionResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    let target_user_id = Uuid::parse_str(&payload.user_id)
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid user ID format".to_string() })
        ))?;

    let amount = payload.amount.parse()
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid amount format".to_string() })
        ))?;

    user_manager
        .update_tick_balance(target_user_id, amount)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::User { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(AdminActionResponse {
        success: true,
        message: format!("User balance adjusted by {} ticks. Reason: {}", amount, payload.reason),
    }))
}

pub async fn list_all_users(
    Extension(user): Extension<User>,
    State(user_manager): State<Arc<UserManager>>,
) -> Result<Json<UserListResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    let users = user_manager
        .get_all_users()
        .await
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: e.to_string() })
        ))?;

    let user_responses: Vec<AdminUserResponse> = users
        .iter()
        .map(AdminUserResponse::from)
        .collect();

    Ok(Json(UserListResponse {
        total_count: user_responses.len(),
        users: user_responses,
    }))
}