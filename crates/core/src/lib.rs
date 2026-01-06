//! Bar Tally System Core Library
//! 
//! This crate contains the core business logic for the bar tally system,
//! including data models, services, and database operations.

pub mod models;
pub mod services;
pub mod database;
pub mod errors;

// Re-export commonly used types
pub use models::*;
pub use services::*;
pub use errors::*;