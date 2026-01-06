//! Axum web API for the bar tally system
//! 
//! This crate provides the REST API endpoints for the bar tally system,
//! including authentication, user management, beverage management,
//! transaction processing, payment handling, and admin functions.

pub mod routes;
pub mod handlers;
pub mod middleware;

#[cfg(test)]
mod web_interface_tests;

use anyhow::Result;
use axum::{Router, serve};
use bar_tally_core::*;
use std::sync::Arc;
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;
use tracing::{info, error, warn};
use crate::routes::{auth_routes, user_routes, beverage_routes, transaction_routes, payment_routes, admin_routes};

/// API Server for the Bar Tally System
/// 
/// This struct holds all the services needed to run the API server.
/// It provides a unified interface for initializing and running the server.
pub struct ApiServer {
    auth_service: Arc<AuthService>,
    user_manager: Arc<UserManager>,
    stock_manager: Arc<StockManager>,
    transaction_processor: Arc<TransactionProcessor>,
    payment_processor: Arc<PaymentProcessor>,
    cash_manager: Arc<CashManager>,
    pricing_manager: Arc<PricingManager>,
    admin_service: Arc<AdminService>,
    db: Arc<sqlx::SqlitePool>,
}

impl ApiServer {
    /// Create a new API server instance
    /// 
    /// This initializes the database connection, runs migrations,
    /// and creates all the necessary services.
    pub async fn new() -> Result<Self> {
        Self::with_database("sqlite:bar_tally.db").await
    }
    
    /// Create a new API server instance with a custom database URL
    /// 
    /// This is useful for testing with in-memory databases.
    pub async fn with_database(database_url: &str) -> Result<Self> {
        info!("Initializing API server with database: {}", database_url);
        
        // Initialize database connection
        let db = Arc::new(
            database::create_database_pool(database_url)
                .await
                .map_err(|e| {
                    error!("Failed to connect to database: {}", e);
                    e
                })?
        );
        
        // Run database migrations
        info!("Running database migrations...");
        database::run_migrations(&db).await.map_err(|e| {
            error!("Failed to run database migrations: {}", e);
            e
        })?;
        info!("Database migrations completed successfully");

        // Initialize services
        info!("Initializing services...");
        let user_manager = Arc::new(UserManager::new(db.clone()));
        let stock_manager = Arc::new(StockManager::new(db.clone()));
        let admin_service = Arc::new(AdminService::new(db.clone(), user_manager.clone(), stock_manager.clone()));
        let transaction_processor = Arc::new(TransactionProcessor::new(
            db.clone(),
            stock_manager.clone(),
            user_manager.clone(),
        ));
        let payment_processor = Arc::new(PaymentProcessor::new(db.clone(), user_manager.clone()));
        let cash_manager = Arc::new(CashManager::new(db.clone(), user_manager.clone()));
        let pricing_manager = Arc::new(PricingManager::new(db.clone(), stock_manager.clone(), admin_service.clone()));
        
        // Initialize NFC reader (simulated for development)
        let nfc_reader = Arc::new(NfcReader::new_default());
        
        // Initialize email service (disabled for development)
        let email_service = Arc::new(EmailService::new_disabled());
        
        // Base URL for email confirmation links
        let base_url = std::env::var("BASE_URL")
            .unwrap_or_else(|_| "http://localhost:3000".to_string());
        
        let auth_service = Arc::new(AuthService::new(
            nfc_reader,
            user_manager.clone(),
            email_service,
            base_url,
        ));
        
        info!("All services initialized successfully");
        
        Ok(Self {
            auth_service,
            user_manager,
            stock_manager,
            transaction_processor,
            payment_processor,
            cash_manager,
            pricing_manager,
            admin_service,
            db,
        })
    }

    /// Run the API server on the specified port
    pub async fn run(&self, port: u16) -> Result<()> {
        let app = self.create_router();
        
        let addr = format!("0.0.0.0:{}", port);
        let listener = TcpListener::bind(&addr).await.map_err(|e| {
            error!("Failed to bind to {}: {}", addr, e);
            e
        })?;
        
        info!("API server listening on http://{}", addr);
        
        serve(listener, app).await.map_err(|e| {
            error!("Server error: {}", e);
            anyhow::anyhow!("Server error: {}", e)
        })?;
        
        Ok(())
    }

    /// Create the Axum router with all routes and middleware
    fn create_router(&self) -> Router {
        Router::new()
            // API routes
            .nest("/api/auth", auth_routes().with_state(self.auth_service.clone()))
            .nest("/api/users", user_routes(self.user_manager.clone()))
            .nest("/api/beverages", beverage_routes(self.stock_manager.clone(), self.user_manager.clone()))
            .nest("/api/transactions", transaction_routes(self.transaction_processor.clone(), self.user_manager.clone()))
            .nest("/api/payments", payment_routes(self.payment_processor.clone(), self.user_manager.clone()))
            .nest("/api/admin", admin_routes(self.user_manager.clone(), self.stock_manager.clone()))
            // Static files
            .nest_service("/static", tower_http::services::ServeDir::new("crates/api/static"))
            // HTML pages
            .route("/", axum::routing::get(|| async { 
                axum::response::Html(include_str!("../static/index.html"))
            }))
            .route("/login", axum::routing::get(|| async { 
                axum::response::Html(include_str!("../static/login.html"))
            }))
            .route("/admin", axum::routing::get(|| async { 
                axum::response::Html(include_str!("../static/admin.html"))
            }))
            // Health check endpoint
            .route("/health", axum::routing::get(|| async {
                axum::Json(serde_json::json!({
                    "status": "healthy",
                    "version": env!("CARGO_PKG_VERSION")
                }))
            }))
            // Middleware
            .layer(TraceLayer::new_for_http())
            .layer(CorsLayer::permissive())
    }
    
    /// Get a reference to the database pool
    pub fn database(&self) -> &Arc<sqlx::SqlitePool> {
        &self.db
    }
    
    /// Get a reference to the user manager
    pub fn user_manager(&self) -> &Arc<UserManager> {
        &self.user_manager
    }
    
    /// Get a reference to the stock manager
    pub fn stock_manager(&self) -> &Arc<StockManager> {
        &self.stock_manager
    }
    
    /// Get a reference to the transaction processor
    pub fn transaction_processor(&self) -> &Arc<TransactionProcessor> {
        &self.transaction_processor
    }
    
    /// Get a reference to the payment processor
    pub fn payment_processor(&self) -> &Arc<PaymentProcessor> {
        &self.payment_processor
    }
    
    /// Get a reference to the cash manager
    pub fn cash_manager(&self) -> &Arc<CashManager> {
        &self.cash_manager
    }
    
    /// Get a reference to the pricing manager
    pub fn pricing_manager(&self) -> &Arc<PricingManager> {
        &self.pricing_manager
    }
    
    /// Get a reference to the admin service
    pub fn admin_service(&self) -> &Arc<AdminService> {
        &self.admin_service
    }
}