use anyhow::Result;
use tracing::{info, error, warn};
use tracing_subscriber::{self, EnvFilter};
use std::env;

/// Bar Tally System - Main Entry Point
/// 
/// This is the unified entry point for the bar tally system.
/// It supports multiple modes of operation:
/// - `gui`: Launch the Slint GUI application
/// - `api`: Launch the Axum web API server
/// - `both`: Launch both GUI and API (default)
/// 
/// Usage:
///   bar-tally-system [mode] [options]
/// 
/// Modes:
///   gui   - Launch GUI only
///   api   - Launch API server only
///   both  - Launch both (default)
/// 
/// Options:
///   --port <port>  - API server port (default: 3000)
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
    
    info!("Starting Bar Tally System v{}", env!("CARGO_PKG_VERSION"));
    
    // Parse command line arguments
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    
    match mode {
        "gui" => {
            info!("Launching GUI mode");
            launch_gui().await?;
        }
        "api" => {
            let port = parse_port(&args).unwrap_or(3000);
            info!("Launching API server on port {}", port);
            launch_api(port).await?;
        }
        "both" => {
            let port = parse_port(&args).unwrap_or(3000);
            info!("Launching both GUI and API server on port {}", port);
            launch_both(port).await?;
        }
        "help" | "--help" | "-h" => {
            print_help();
        }
        _ => {
            error!("Unknown mode: {}", mode);
            print_help();
            std::process::exit(1);
        }
    }
    
    info!("Bar Tally System stopped");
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

fn print_help() {
    println!("Bar Tally System - Comprehensive Bar Management");
    println!();
    println!("Usage: bar-tally-system <mode> [options]");
    println!();
    println!("Modes:");
    println!("  gui   - Launch GUI application only");
    println!("  api   - Launch API server only");
    println!("  both  - Launch both GUI and API server");
    println!("  help  - Show this help message");
    println!();
    println!("Options:");
    println!("  --port <port>  - API server port (default: 3000)");
    println!();
    println!("Examples:");
    println!("  bar-tally-system gui");
    println!("  bar-tally-system api --port 8080");
    println!("  bar-tally-system both --port 3000");
    println!();
    println!("For GUI-only mode, use: bar-tally-gui");
    println!("For API-only mode, use: bar-tally-api");
}

async fn launch_gui() -> Result<()> {
    use bar_tally_gui::SlintApp;
    
    match SlintApp::new().await {
        Ok(app) => {
            info!("GUI application initialized successfully");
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
    
    Ok(())
}

async fn launch_api(port: u16) -> Result<()> {
    use bar_tally_api::ApiServer;
    
    match ApiServer::new().await {
        Ok(server) => {
            info!("API server initialized successfully");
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
    
    Ok(())
}

async fn launch_both(port: u16) -> Result<()> {
    use bar_tally_api::ApiServer;
    use bar_tally_gui::SlintApp;
    
    // Initialize API server
    let api_server = ApiServer::new().await?;
    
    // Spawn API server in background
    let api_handle = tokio::spawn(async move {
        if let Err(e) = api_server.run(port).await {
            error!("API server error: {}", e);
        }
    });
    
    // Run GUI in main thread (Slint requires main thread)
    match SlintApp::new().await {
        Ok(app) => {
            info!("GUI application initialized successfully");
            if let Err(e) = app.run() {
                warn!("GUI application stopped: {}", e);
            }
        }
        Err(e) => {
            error!("Failed to initialize GUI application: {}", e);
        }
    }
    
    // Abort API server when GUI exits
    api_handle.abort();
    
    Ok(())
}