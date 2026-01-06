//! Authentication request handlers

use axum::{
    extract::State,
    http::StatusCode,
    Json,
};
use bar_tally_core::{AuthService, BarTallyError};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use crate::middleware::{create_jwt_token, JwtConfig};

#[derive(Debug, Deserialize)]
pub struct NfcAuthRequest {
    pub nfc_id: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct EmailConfirmRequest {
    pub username: String,
}

#[derive(Debug, Deserialize)]
pub struct EmailVerifyRequest {
    pub token: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: String,
    pub username: String,
    pub is_admin: bool,
    pub tick_balance: String, // Using string to avoid precision issues
}

#[derive(Debug, Serialize)]
pub struct EmailConfirmResponse {
    pub message: String,
    pub session_token: String,
}

#[derive(Debug, Serialize)]
pub struct SessionStatusResponse {
    pub status: String,
    pub user_id: Option<String>,
    pub username: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

pub async fn nfc_auth(
    State(auth_service): State<Arc<AuthService>>,
    Json(payload): Json<NfcAuthRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<ErrorResponse>)> {
    let user = auth_service
        .authenticate_nfc(&payload.nfc_id)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Authentication { .. } => StatusCode::UNAUTHORIZED,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    let jwt_config = JwtConfig::default();
    let token = create_jwt_token(&user, &jwt_config)
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: format!("Token creation failed: {}", e) })
        ))?;

    Ok(Json(AuthResponse {
        token,
        user_id: user.id.to_string(),
        username: user.name.clone(),
        is_admin: user.is_admin,
        tick_balance: user.tick_balance.to_string(),
    }))
}

pub async fn login(
    State(auth_service): State<Arc<AuthService>>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<ErrorResponse>)> {
    let user = auth_service
        .authenticate_credentials(&payload.username, &payload.password)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Authentication { .. } => StatusCode::UNAUTHORIZED,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    let jwt_config = JwtConfig::default();
    let token = create_jwt_token(&user, &jwt_config)
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: format!("Token creation failed: {}", e) })
        ))?;

    Ok(Json(AuthResponse {
        token,
        user_id: user.id.to_string(),
        username: user.name.clone(),
        is_admin: user.is_admin,
        tick_balance: user.tick_balance.to_string(),
    }))
}

pub async fn email_confirm(
    State(auth_service): State<Arc<AuthService>>,
    Json(payload): Json<EmailConfirmRequest>,
) -> Result<Json<EmailConfirmResponse>, (StatusCode, Json<ErrorResponse>)> {
    let session_token = auth_service
        .initiate_email_confirmation(&payload.username)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Authentication { .. } => StatusCode::UNAUTHORIZED,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    Ok(Json(EmailConfirmResponse {
        message: "Email confirmation sent. Please check your email.".to_string(),
        session_token,
    }))
}

pub async fn email_verify(
    State(auth_service): State<Arc<AuthService>>,
    Json(payload): Json<EmailVerifyRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<ErrorResponse>)> {
    let user = auth_service
        .confirm_email_token(&payload.token)
        .await
        .map_err(|e| {
            let status = match e {
                BarTallyError::Authentication { .. } => StatusCode::UNAUTHORIZED,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, Json(ErrorResponse { error: e.to_string() }))
        })?;

    let jwt_config = JwtConfig::default();
    let token = create_jwt_token(&user, &jwt_config)
        .map_err(|e| (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: format!("Token creation failed: {}", e) })
        ))?;

    Ok(Json(AuthResponse {
        token,
        user_id: user.id.to_string(),
        username: user.name.clone(),
        is_admin: user.is_admin,
        tick_balance: user.tick_balance.to_string(),
    }))
}

pub async fn session_status(
    State(auth_service): State<Arc<AuthService>>,
    Json(payload): Json<EmailVerifyRequest>,
) -> Result<Json<SessionStatusResponse>, (StatusCode, Json<ErrorResponse>)> {
    match auth_service.get_pending_session(&payload.token).await {
        Ok(session) => Ok(Json(SessionStatusResponse {
            status: "pending".to_string(),
            user_id: Some(session.user_id.to_string()),
            username: None, // We don't store username in pending session
            expires_at: Some(session.expires_at.to_rfc3339()),
        })),
        Err(BarTallyError::Authentication { message }) => {
            if message.contains("invalid") {
                Ok(Json(SessionStatusResponse {
                    status: "invalid".to_string(),
                    user_id: None,
                    username: None,
                    expires_at: None,
                }))
            } else if message.contains("expired") {
                Ok(Json(SessionStatusResponse {
                    status: "expired".to_string(),
                    user_id: None,
                    username: None,
                    expires_at: None,
                }))
            } else {
                Err((
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(ErrorResponse { error: message })
                ))
            }
        }
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: e.to_string() })
        )),
    }
}

pub async fn logout() -> Result<Json<serde_json::Value>, (StatusCode, Json<ErrorResponse>)> {
    // For JWT tokens, logout is handled client-side by discarding the token
    // In a more sophisticated implementation, we might maintain a blacklist
    Ok(Json(serde_json::json!({
        "message": "Logged out successfully"
    })))
}