//! Integration test demonstrating database usage

#[cfg(test)]
mod integration_tests {
    use crate::database::{create_database_pool, run_migrations};
    use uuid::Uuid;
    use chrono::Utc;

    #[tokio::test]
    async fn test_complete_database_workflow() {
        // Create and migrate database
        let pool = create_database_pool(":memory:").await.unwrap();
        run_migrations(&pool).await.unwrap();
        
        // Create a user
        let user_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        
        sqlx::query(
            r#"
            INSERT INTO users (id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&user_id)
        .bind("testuser")
        .bind("test@example.com")
        .bind("Test User")
        .bind("password_hash")
        .bind(10.0)
        .bind(false)
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();
        
        // Create a beverage
        let beverage_id = Uuid::new_v4().to_string();
        
        sqlx::query(
            r#"
            INSERT INTO beverages (id, name, tick_cost, current_stock, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&beverage_id)
        .bind("Test Beer")
        .bind(2.0)
        .bind(24)
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();
        
        // Create a transaction
        let transaction_id = Uuid::new_v4().to_string();
        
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
        .bind(2.0)
        .bind(2.0)
        .bind("Test purchase")
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();
        
        // Verify the data can be queried with joins
        let result: (String, String, String, f64, f64) = sqlx::query_as(
            r#"
            SELECT u.name, b.name, t.description, t.amount, t.tick_amount
            FROM transactions t
            JOIN users u ON t.user_id = u.id
            JOIN beverages b ON t.beverage_id = b.id
            WHERE t.id = ?
            "#
        )
        .bind(&transaction_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        
        assert_eq!(result.0, "testuser");
        assert_eq!(result.1, "Test Beer");
        assert_eq!(result.2, "Test purchase");
        assert_eq!(result.3, 2.0);
        assert_eq!(result.4, 2.0);
        
        // Test stock log creation
        let stock_log_id = Uuid::new_v4().to_string();
        
        sqlx::query(
            r#"
            INSERT INTO stock_logs (id, beverage_id, admin_id, quantity_before, quantity_after, quantity_change, reason, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(&stock_log_id)
        .bind(&beverage_id)
        .bind(&user_id)
        .bind(24)
        .bind(23)
        .bind(-1)
        .bind("Beverage sold")
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();
        
        // Verify stock log was created
        let stock_log_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM stock_logs WHERE beverage_id = ?"
        )
        .bind(&beverage_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        
        assert_eq!(stock_log_count, 1);
        
        println!("✅ Complete database workflow test passed!");
    }
}