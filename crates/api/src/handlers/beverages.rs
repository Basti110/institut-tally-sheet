//! Beverage management request handlers

use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use bar_tally_core::{User, StockManager, Beverage, BarTallyError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::handlers::auth::ErrorResponse;

#[derive(Debug, Serialize)]
pub struct BeverageResponse {
    pub id: String,
    pub name: String,
    pub tick_cost: String,
    pub current_stock: i32,
    pub current_bottle_cost: Option<String>,
    pub pfand_cost: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct BeverageListResponse {
    pub beverages: Vec<BeverageResponse>,
    pub total_count: usize,
}

#[derive(Debug, Deserialize)]
pub struct CreateBeverageRequest {
    pub name: String,
    pub tick_cost: String, // Decimal as string
    pub pfand_cost: Option<String>, // Decimal as string
}

impl From<&Beverage> for BeverageResponse {
    fn from(beverage: &Beverage) -> Self {
        Self {
            id: beverage.id.to_string(),
            name: beverage.name.clone(),
            tick_cost: beverage.tick_cost.to_string(),
            current_stock: beverage.current_stock,
            current_bottle_cost: beverage.current_bottle_cost.map(|c| c.to_string()),
            pfand_cost: beverage.pfand_cost.map(|c| c.to_string()),
            created_at: beverage.created_at.to_rfc3339(),
            updated_at: beverage.updated_at.to_rfc3339(),
        }
    }
}

pub async fn list_beverages(
    State(stock_manager): State<Arc<StockManager>>,
) -> Result<Json<BeverageListResponse>, (StatusCode, Json<ErrorResponse>)> {
    let beverages = stock_manager
        .get_all_beverages()
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse { error: e.to_string() })
            )
        })?;

    let beverage_responses: Vec<BeverageResponse> = beverages
        .iter()
        .map(BeverageResponse::from)
        .collect();

    Ok(Json(BeverageListResponse {
        total_count: beverage_responses.len(),
        beverages: beverage_responses,
    }))
}

pub async fn create_beverage(
    Extension(user): Extension<User>,
    State(stock_manager): State<Arc<StockManager>>,
    Json(payload): Json<CreateBeverageRequest>,
) -> Result<Json<BeverageResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Check if user is admin
    if !user.is_admin {
        return Err((
            StatusCode::FORBIDDEN,
            Json(ErrorResponse { error: "Admin access required".to_string() })
        ));
    }

    // Parse decimal values
    let tick_cost = payload.tick_cost.parse()
        .map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid tick_cost format".to_string() })
        ))?;

    let pfand_cost = if let Some(pfand_str) = payload.pfand_cost {
        Some(pfand_str.parse().map_err(|_| (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: "Invalid pfand_cost format".to_string() })
        ))?)
    } else {
        None
    };

    let beverage = stock_manager
        .add_beverage_type(&payload.name, tick_cost, pfand_cost, user.id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Stock { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(BeverageResponse::from(&beverage)))
}