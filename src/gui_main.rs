use anyhow::Result;
use tracing::{info, error};
use tracing_subscriber::{self, EnvFilter};
use bar_tally_gui::SlintApp;

/// Bar Tally System - GUI Entry Point
/// 
/// This binary launches the Slint GUI application for the bar tally system.
/// It provides a local interface for:
/// - User authentication (NFC, password, email confirmation)
/// - Beverage selection and purchase
/// - Balance display and transaction history
/// - Admin functions (stock management, user management)
/// 
/// The GUI is designed for Orange Pi hardware with touchscreen support.
#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging with environment filter
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .init();
    
    info!("Starting Bar Tally System GUI v{}", env!("CARGO_PKG_VERSION"));
    
    // Initialize and run Slint GUI application
    match SlintApp::new().await {
        Ok(app) => {
            info!("GUI application initialized successfully");
            info!("Features available:");
            info!("  - NFC authentication");
            info!("  - Username/password login");
            info!("  - Email confirmation login");
            info!("  - Beverage selection and purchase");
            info!("  - Balance display");
            info!("  - Admin stock management");
            
            if let Err(e) = app.run() {
                error!("GUI application error: {}", e);
                return Err(e);
            }
        }
        Err(e) => {
            error!("Failed to initialize GUI application: {}", e);
            return Err(e);
        }
    }
    
    info!("Bar Tally System GUI stopped");
    Ok(())
}