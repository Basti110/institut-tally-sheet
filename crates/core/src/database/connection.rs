//! Database connection management

use crate::Result;
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use std::str::FromStr;

pub async fn create_database_pool(database_url: &str) -> Result<SqlitePool> {
    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .foreign_keys(true); // Enable foreign key constraints
    
    let pool = SqlitePool::connect_with(options).await?;
    
    Ok(pool)
}