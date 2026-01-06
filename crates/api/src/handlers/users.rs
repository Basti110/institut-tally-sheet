//! User management request handlers

use axum::{
    extract::{Extension, State},
    http::StatusCode,
    Json,
};
use bar_tally_core::{User, UserManager, BarTallyError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::handlers::auth::ErrorResponse;

#[derive(Debug, Serialize)]
pub struct UserProfileResponse {
    pub id: String,
    pub name: String,
    pub email: String,
    pub fantasy_name: String,
    pub tick_balance: String,
    pub is_admin: bool,
    pub nfc_identifiers: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct UserBalanceResponse {
    pub user_id: String,
    pub tick_balance: String,
    pub balance_updated_at: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProfileRequest {
    pub name: Option<String>,
    pub email: Option<String>,
    pub fantasy_name: Option<String>,
}

impl From<&User> for UserProfileResponse {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.to_string(),
            name: user.name.clone(),
            email: user.email.clone(),
            fantasy_name: user.fantasy_name.clone(),
            tick_balance: user.tick_balance.to_string(),
            is_admin: user.is_admin,
            nfc_identifiers: user.nfc_identifiers.clone(),
            created_at: user.created_at.to_rfc3339(),
        }
    }
}

pub async fn get_profile(
    Extension(user): Extension<User>,
) -> Result<Json<UserProfileResponse>, (StatusCode, Json<ErrorResponse>)> {
    Ok(Json(UserProfileResponse::from(&user)))
}

pub async fn update_profile(
    Extension(user): Extension<User>,
    State(user_manager): State<Arc<UserManager>>,
    Json(payload): Json<UpdateProfileRequest>,
) -> Result<Json<UserProfileResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Update user profile fields if provided
    let mut updated_user = user.clone();
    
    if let Some(name) = payload.name {
        updated_user.name = name;
    }
    
    if let Some(email) = payload.email {
        updated_user.email = email;
    }
    
    if let Some(fantasy_name) = payload.fantasy_name {
        updated_user.fantasy_name = fantasy_name;
    }

    // Save updated user
    user_manager
        .update_user(updated_user.id, &updated_user)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::User { .. } => StatusCode::BAD_REQUEST,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(UserProfileResponse::from(&updated_user)))
}

pub async fn get_balance(
    Extension(user): Extension<User>,
) -> Result<Json<UserBalanceResponse>, (StatusCode, Json<ErrorResponse>)> {
    Ok(Json(UserBalanceResponse {
        user_id: user.id.to_string(),
        tick_balance: user.tick_balance.to_string(),
        balance_updated_at: chrono::Utc::now().to_rfc3339(),
    }))
}