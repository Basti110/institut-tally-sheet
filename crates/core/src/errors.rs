//! Error types for the bar tally system

use thiserror::Error;

#[derive(Error, Debug)]
pub enum BarTallyError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    
    #[error("Authentication error: {message}")]
    Authentication { message: String },
    
    #[error("Authorization error: {message}")]
    Authorization { message: String },
    
    #[error("User error: {message}")]
    User { message: String },
    
    #[error("Stock error: {message}")]
    Stock { message: String },
    
    #[error("Transaction error: {message}")]
    Transaction { message: String },
    
    #[error("Payment error: {message}")]
    Payment { message: String },
    
    #[error("Interest error: {0}")]
    Interest(String),
    
    #[error("Configuration error: {message}")]
    Configuration { message: String },
    
    #[error("NFC error: {message}")]
    Nfc { message: String },
    
    #[error("Email error: {message}")]
    Email { message: String },
}

pub type Result<T> = std::result::Result<T, BarTallyError>;