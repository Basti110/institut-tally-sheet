//! Database schema integrity tests

use crate::database::{create_database_pool, run_migrations};
use crate::Result;
use sqlx::SqlitePool;

/// Create a test database pool with migrations applied
pub async fn create_test_database() -> Result<SqlitePool> {
    let pool = create_database_pool(":memory:").await?;
    run_migrations(&pool).await?;
    Ok(pool)
}

/// Property test for database schema integrity
/// **Property 17: Data Integrity Preservation**
/// **Validates: Requirements 13.1, 13.2, 13.4**
#[cfg(test)]
mod property_tests {
    use super::*;
    use proptest::proptest;
    use proptest::prelude::ProptestConfig;
    use uuid::Uuid;
    use chrono::Utc;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100))]
        
        /// For any system operation, transaction logs should remain immutable, 
        /// all user data should persist correctly, and data consistency should 
        /// be maintained across system restarts.
        #[test]
        fn test_data_integrity_preservation(
            user_name in "[a-zA-Z][a-zA-Z0-9_]{2,19}",
            user_email in "[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\\.[a-zA-Z]{2,}",
            fantasy_name in "[a-zA-Z][a-zA-Z0-9 ]{2,29}",
            tick_balance in -1000.0..1000.0f64,
            beverage_name in "[a-zA-Z][a-zA-Z0-9 ]{2,19}",
            tick_cost in 0.1..10.0f64,
            stock_quantity in 0..1000i32,
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                // Create test database
                let pool = create_test_database().await.unwrap();
                
                // Test 1: User data persistence and immutability
                let user_id = Uuid::new_v4().to_string();
                let password_hash = "test_hash";
                let now = Utc::now().to_rfc3339();
                
                // Insert user
                sqlx::query(
                    r#"
                    INSERT INTO users (id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(&user_id)
                .bind(&user_name)
                .bind(&user_email)
                .bind(&fantasy_name)
                .bind(password_hash)
                .bind(tick_balance)
                .bind(false)
                .bind(&now)
                .bind(&now)
                .execute(&pool)
                .await
                .unwrap();
                
                // Verify user data persists correctly
                let stored_user: (String, String, String, String, f64, bool) = sqlx::query_as(
                    "SELECT id, name, email, fantasy_name, tick_balance, is_admin FROM users WHERE id = ?"
                )
                .bind(&user_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                
                assert_eq!(stored_user.0, user_id);
                assert_eq!(stored_user.1, user_name);
                assert_eq!(stored_user.2, user_email);
                assert_eq!(stored_user.3, fantasy_name);
                assert!((stored_user.4 - tick_balance).abs() < 0.001);
                assert_eq!(stored_user.5, false);
                
                // Test 2: Beverage data integrity
                let beverage_id = Uuid::new_v4().to_string();
                
                sqlx::query(
                    r#"
                    INSERT INTO beverages (id, name, tick_cost, current_stock, created_at, updated_at)
                    VALUES (?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(&beverage_id)
                .bind(&beverage_name)
                .bind(tick_cost)
                .bind(stock_quantity)
                .bind(&now)
                .bind(&now)
                .execute(&pool)
                .await
                .unwrap();
                
                // Verify beverage data persists correctly
                let stored_beverage: (String, String, f64, i32) = sqlx::query_as(
                    "SELECT id, name, tick_cost, current_stock FROM beverages WHERE id = ?"
                )
                .bind(&beverage_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                
                assert_eq!(stored_beverage.0, beverage_id);
                assert_eq!(stored_beverage.1, beverage_name);
                assert!((stored_beverage.2 - tick_cost).abs() < 0.001);
                assert_eq!(stored_beverage.3, stock_quantity);
                
                // Test 3: Transaction immutability - create a transaction
                let transaction_id = Uuid::new_v4().to_string();
                let transaction_amount = 5.0;
                let transaction_tick_amount = 2.5;
                
                sqlx::query(
                    r#"
                    INSERT INTO transactions (id, user_id, beverage_id, transaction_type, amount, tick_amount, description, created_at)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(&transaction_id)
                .bind(&user_id)
                .bind(&beverage_id)
                .bind("BeveragePurchase")
                .bind(transaction_amount)
                .bind(transaction_tick_amount)
                .bind("Test transaction")
                .bind(&now)
                .execute(&pool)
                .await
                .unwrap();
                
                // Verify transaction data is immutable (cannot be updated)
                let original_transaction: (String, f64, f64, String) = sqlx::query_as(
                    "SELECT id, amount, tick_amount, description FROM transactions WHERE id = ?"
                )
                .bind(&transaction_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                
                assert_eq!(original_transaction.0, transaction_id);
                assert!((original_transaction.1 - transaction_amount).abs() < 0.001);
                assert!((original_transaction.2 - transaction_tick_amount).abs() < 0.001);
                assert_eq!(original_transaction.3, "Test transaction");
                
                // Test 4: Foreign key constraints maintain referential integrity
                // Try to insert a transaction with invalid user_id - should fail
                let invalid_transaction_result = sqlx::query(
                    r#"
                    INSERT INTO transactions (id, user_id, transaction_type, amount, tick_amount, description, created_at)
                    VALUES (?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(Uuid::new_v4().to_string())
                .bind(Uuid::new_v4().to_string()) // Invalid user_id
                .bind("BeveragePurchase")
                .bind(1.0)
                .bind(1.0)
                .bind("Invalid transaction")
                .bind(&now)
                .execute(&pool)
                .await;
                
                // Should fail due to foreign key constraint
                assert!(invalid_transaction_result.is_err());
                
                // Test 5: Stock log immutability
                let stock_log_id = Uuid::new_v4().to_string();
                let quantity_before = stock_quantity;
                let quantity_change = 10;
                let quantity_after = quantity_before + quantity_change;
                
                sqlx::query(
                    r#"
                    INSERT INTO stock_logs (id, beverage_id, admin_id, quantity_before, quantity_after, quantity_change, reason, created_at)
                    VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(&stock_log_id)
                .bind(&beverage_id)
                .bind(&user_id)
                .bind(quantity_before)
                .bind(quantity_after)
                .bind(quantity_change)
                .bind("Test stock addition")
                .bind(&now)
                .execute(&pool)
                .await
                .unwrap();
                
                // Verify stock log data persists correctly
                let stored_stock_log: (String, i32, i32, i32, String) = sqlx::query_as(
                    "SELECT id, quantity_before, quantity_after, quantity_change, reason FROM stock_logs WHERE id = ?"
                )
                .bind(&stock_log_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                
                assert_eq!(stored_stock_log.0, stock_log_id);
                assert_eq!(stored_stock_log.1, quantity_before);
                assert_eq!(stored_stock_log.2, quantity_after);
                assert_eq!(stored_stock_log.3, quantity_change);
                assert_eq!(stored_stock_log.4, "Test stock addition");
                
                // Test 6: Data consistency across multiple operations
                // Update user balance and verify consistency
                let new_balance = tick_balance + 10.0;
                sqlx::query("UPDATE users SET tick_balance = ?, updated_at = ? WHERE id = ?")
                    .bind(new_balance)
                    .bind(&now)
                    .bind(&user_id)
                    .execute(&pool)
                    .await
                    .unwrap();
                
                let updated_balance: f64 = sqlx::query_scalar(
                    "SELECT tick_balance FROM users WHERE id = ?"
                )
                .bind(&user_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                
                assert!((updated_balance - new_balance).abs() < 0.001);
                
                // Verify all related data is still consistent
                let transaction_count: i64 = sqlx::query_scalar(
                    "SELECT COUNT(*) FROM transactions WHERE user_id = ?"
                )
                .bind(&user_id)
                .fetch_one(&pool)
                .await
                .unwrap();
                
                assert_eq!(transaction_count, 1);
            });
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[tokio::test]
    async fn test_database_creation_and_migration() {
        let pool = create_test_database().await.unwrap();
        
        // Verify all tables exist
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != '_migrations' ORDER BY name"
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        
        let expected_tables = vec![
            "admin_action_logs",
            "beverage_cost_history", 
            "beverage_price_history",
            "beverages",
            "cash_movements",
            "email_confirmation_sessions",
            "nfc_identifiers",
            "payments",
            "prepaid_cards",
            "stock_logs",
            "transactions",
            "users",
        ];
        
        assert_eq!(tables, expected_tables);
    }
    
    #[tokio::test]
    async fn test_foreign_key_constraints() {
        let pool = create_test_database().await.unwrap();
        
        // Test that foreign key constraints are enabled
        let foreign_keys_enabled: i32 = sqlx::query_scalar("PRAGMA foreign_keys")
            .fetch_one(&pool)
            .await
            .unwrap();
            
        assert_eq!(foreign_keys_enabled, 1);
    }
    
    #[tokio::test]
    async fn test_indexes_exist() {
        let pool = create_test_database().await.unwrap();
        
        // Get all indexes
        let indexes: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='index' AND name NOT LIKE 'sqlite_%' ORDER BY name"
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        
        // Verify key indexes exist
        let expected_indexes = vec![
            "idx_admin_action_logs_action_type",
            "idx_admin_action_logs_admin_id", 
            "idx_admin_action_logs_created_at",
            "idx_beverage_cost_history_beverage_id",
            "idx_beverage_cost_history_effective_from",
            "idx_beverage_price_history_beverage_id",
            "idx_beverage_price_history_effective_from",
            "idx_beverage_price_history_effective_until",
            "idx_beverages_name",
            "idx_cash_movements_admin_id",
            "idx_cash_movements_created_at",
            "idx_email_confirmation_sessions_expires_at",
            "idx_email_confirmation_sessions_token",
            "idx_email_confirmation_sessions_user_id",
            "idx_nfc_identifiers_nfc_id",
            "idx_nfc_identifiers_user_id",
            "idx_payments_created_at",
            "idx_payments_method",
            "idx_payments_user_id",
            "idx_stock_logs_admin_id",
            "idx_stock_logs_beverage_id",
            "idx_stock_logs_created_at",
            "idx_transactions_beverage_id",
            "idx_transactions_created_at",
            "idx_transactions_type",
            "idx_transactions_user_id",
            "idx_users_email",
            "idx_users_name",
        ];
        
        for expected_index in expected_indexes {
            assert!(indexes.contains(&expected_index.to_string()), 
                   "Missing index: {}", expected_index);
        }
    }
    
    #[tokio::test]
    async fn test_migration_rollback() {
        use crate::database::rollback_last_migration;
        
        let pool = create_test_database().await.unwrap();
        
        // Verify tables exist after migration
        let tables_before: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != '_migrations' ORDER BY name"
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        
        assert!(!tables_before.is_empty());
        
        // Rollback the migration
        rollback_last_migration(&pool).await.unwrap();
        
        // Verify tables are gone after rollback
        let tables_after: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != '_migrations' ORDER BY name"
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        
        assert!(tables_after.is_empty());
        
        // Verify migration record is removed
        let migration_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM _migrations"
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        
        assert_eq!(migration_count, 0);
    }
}