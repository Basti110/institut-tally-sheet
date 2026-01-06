use anyhow::Result;
use tracing::{info, error};
use tracing_subscriber::{self, EnvFilter};
use bar_tally_api::ApiServer;
use std::env;

/// Bar Tally System - API Server Entry Point
/// 
/// This binary launches the Axum web API server for the bar tally system.
/// It provides REST API endpoints for:
/// - User authentication (NFC, password, email confirmation)
/// - Beverage management and purchases
/// - Payment processing (PayPal, cash, prepaid cards)
/// - Admin functions (stock management, user management)
/// 
/// Usage:
///   bar-tally-api [options]
/// 
/// Options:
///   --port <port>  - Server port (default: 3000)
///   --db <path>    - Database path (default: bar_tally.db)
#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging with environment filter
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .init();
    
    info!("Starting Bar Tally System API Server v{}", env!("CARGO_PKG_VERSION"));
    
    // Parse command line arguments
    let args: Vec<String> = env::args().collect();
    let port = parse_port(&args).unwrap_or(3000);
    
    info!("Initializing API server on port {}", port);
    
    // Initialize and run API server
    match ApiServer::new().await {
        Ok(server) => {
            info!("API server initialized successfully");
            info!("Available endpoints:");
            info!("  POST /api/auth/nfc - NFC authentication");
            info!("  POST /api/auth/login - Username/password login");
            info!("  POST /api/auth/email-confirm - Email confirmation");
            info!("  GET  /api/beverages - List beverages");
            info!("  POST /api/transactions/purchase - Purchase beverage");
            info!("  GET  /api/users/profile - Get user profile");
            info!("  GET  /api/admin/users - List all users (admin)");
            info!("  Web interface available at http://localhost:{}/", port);
            
            if let Err(e) = server.run(port).await {
                error!("API server error: {}", e);
                return Err(e);
            }
        }
        Err(e) => {
            error!("Failed to initialize API server: {}", e);
            return Err(e);
        }
    }
    
    info!("Bar Tally System API Server stopped");
    Ok(())
}

fn parse_port(args: &[String]) -> Option<u16> {
    for (i, arg) in args.iter().enumerate() {
        if arg == "--port" {
            return args.get(i + 1).and_then(|p| p.parse().ok());
        }
    }
    None
}