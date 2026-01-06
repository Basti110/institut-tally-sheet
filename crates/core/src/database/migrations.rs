//! Database migration utilities

use crate::Result;
use sqlx::SqlitePool;

/// Run all pending migrations
pub async fn run_migrations(pool: &SqlitePool) -> Result<()> {
    // Create migrations table if it doesn't exist
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS _migrations (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE,
            applied_at TEXT NOT NULL
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Check which migrations have been applied
    let applied_migrations: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM _migrations ORDER BY id"
    )
    .fetch_all(pool)
    .await?;

    // List of all migrations in order
    let all_migrations = vec![
        ("001_initial_schema", include_str!("../../migrations/001_initial_schema.sql")),
        ("002_interest_and_pfand", include_str!("../../migrations/002_interest_and_pfand.sql")),
        ("003_system_config", include_str!("../../migrations/003_system_config.sql")),
        ("004_delivery_costs", include_str!("../../migrations/004_delivery_costs.sql")),
    ];

    // Apply pending migrations
    for (name, sql) in all_migrations {
        let name_string = name.to_string();
        if !applied_migrations.contains(&name_string) {
            tracing::info!("Applying migration: {}", name);
            
            // Execute the migration SQL
            sqlx::query(sql).execute(pool).await?;
            
            // Record that this migration was applied
            sqlx::query(
                "INSERT INTO _migrations (name, applied_at) VALUES (?, datetime('now'))"
            )
            .bind(name)
            .execute(pool)
            .await?;
            
            tracing::info!("Migration {} applied successfully", name);
        }
    }

    Ok(())
}

/// Rollback the last migration (for development only)
pub async fn rollback_last_migration(pool: &SqlitePool) -> Result<()> {
    // Get the last applied migration
    let last_migration: Option<String> = sqlx::query_scalar(
        "SELECT name FROM _migrations ORDER BY id DESC LIMIT 1"
    )
    .fetch_optional(pool)
    .await?;

    if let Some(migration_name) = last_migration {
        tracing::warn!("Rolling back migration: {}", migration_name);
        
        // For SQLite, we need to drop all tables and recreate from scratch
        // This is a simple approach for development
        match migration_name.as_str() {
            "004_delivery_costs" => {
                // Drop tables created by delivery costs migration
                let drop_tables = vec![
                    "DROP TABLE IF EXISTS delivery_costs",
                ];
                
                for drop_sql in drop_tables {
                    sqlx::query(drop_sql).execute(pool).await?;
                }
            }
            "003_system_config" => {
                // Drop tables created by system config migration
                let drop_tables = vec![
                    "DROP TABLE IF EXISTS system_config",
                ];
                
                for drop_sql in drop_tables {
                    sqlx::query(drop_sql).execute(pool).await?;
                }
            }
            "002_interest_and_pfand" => {
                // Drop tables created by interest and pfand migration
                let drop_tables = vec![
                    "DROP TABLE IF EXISTS pfand_tracking",
                    "DROP TABLE IF EXISTS interest_applications", 
                    "DROP TABLE IF EXISTS interest_config",
                ];
                
                for drop_sql in drop_tables {
                    sqlx::query(drop_sql).execute(pool).await?;
                }
            }
            "001_initial_schema" => {
                // Drop all tables created by initial schema
                let drop_tables = vec![
                    "DROP TABLE IF EXISTS admin_action_logs",
                    "DROP TABLE IF EXISTS cash_movements", 
                    "DROP TABLE IF EXISTS email_confirmation_sessions",
                    "DROP TABLE IF EXISTS prepaid_cards",
                    "DROP TABLE IF EXISTS payments",
                    "DROP TABLE IF EXISTS stock_logs",
                    "DROP TABLE IF EXISTS transactions",
                    "DROP TABLE IF EXISTS beverage_price_history",
                    "DROP TABLE IF EXISTS beverage_cost_history",
                    "DROP TABLE IF EXISTS beverages",
                    "DROP TABLE IF EXISTS nfc_identifiers",
                    "DROP TABLE IF EXISTS users",
                ];
                
                for drop_sql in drop_tables {
                    sqlx::query(drop_sql).execute(pool).await?;
                }
            }
            _ => {
                return Err(crate::BarTallyError::Configuration { 
                    message: format!("Unknown migration: {}", migration_name) 
                });
            }
        }
        
        // Remove migration record
        sqlx::query("DELETE FROM _migrations WHERE name = ?")
            .bind(&migration_name)
            .execute(pool)
            .await?;
            
        tracing::warn!("Migration {} rolled back successfully", migration_name);
    } else {
        tracing::info!("No migrations to rollback");
    }

    Ok(())
}

/// Get list of applied migrations
pub async fn get_applied_migrations(pool: &SqlitePool) -> Result<Vec<String>> {
    let migrations: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM _migrations ORDER BY id"
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    
    Ok(migrations)
}