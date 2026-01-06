//! Property-based tests for interest service

use crate::models::{InterestConfig, PfandType};
use crate::services::InterestService;
use chrono::{DateTime, Duration, Utc};
use proptest::prelude::*;
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use std::sync::Arc;
use uuid::Uuid;

/// Create a test database pool
async fn create_test_db() -> SqlitePool {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    
    // Run migrations
    crate::database::migrations::run_migrations(&pool).await.unwrap();
    
    pool
}

/// Property 8: Interest Calculation Accuracy
/// For any user with non-zero tick balance, the system should calculate interest correctly 
/// based on configurable rates and time periods, applying charges for negative balances 
/// and bonuses for positive balances.
/// **Validates: Requirements 7.1, 7.2, 7.5**
#[cfg(test)]
mod interest_calculation_tests {
    use super::*;

    proptest! {
        #[test]
        fn test_interest_calculation_accuracy(
            balance in -1000.0f64..1000.0f64,
            rate in 0.0f64..0.2f64, // 0% to 20% interest rate
            days in 1u32..365u32,
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let pool = create_test_db().await;
                let service = InterestService::new(Arc::new(pool));
                
                let balance_decimal = Decimal::try_from(balance).unwrap();
                let rate_decimal = Decimal::try_from(rate).unwrap();
                let user_id = Uuid::new_v4();
                
                let period_start = Utc::now() - Duration::days(days as i64);
                let period_end = Utc::now();
                
                // Set up interest configuration
                let config_name = if balance >= 0.0 { "positive_balance" } else { "negative_balance" };
                let _ = service.update_interest_config(config_name, rate_decimal).await;
                
                // Calculate interest
                let calculated_interest = service
                    .calculate_interest(user_id, balance_decimal, period_start, period_end)
                    .await
                    .unwrap();
                
                // Expected interest: balance * rate * (days / 365)
                let expected_interest = balance_decimal * rate_decimal * (Decimal::from(days) / Decimal::from(365));
                
                // Allow for small floating point differences
                let difference = (calculated_interest - expected_interest).abs();
                let tolerance = Decimal::try_from(0.001).unwrap(); // 0.1% tolerance
                
                prop_assert!(
                    difference <= tolerance,
                    "Interest calculation mismatch: calculated={}, expected={}, difference={}",
                    calculated_interest,
                    expected_interest,
                    difference
                );
                
                // Verify sign correctness
                if balance_decimal >= Decimal::ZERO {
                    prop_assert!(
                        calculated_interest >= Decimal::ZERO,
                        "Positive balance should generate non-negative interest"
                    );
                } else {
                    prop_assert!(
                        calculated_interest <= Decimal::ZERO,
                        "Negative balance should generate non-positive interest (charges)"
                    );
                }
            });
        }
    }

    proptest! {
        #[test]
        fn test_interest_rate_configuration(
            rate in 0.0f64..0.5f64, // 0% to 50% interest rate
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let pool = create_test_db().await;
                let service = InterestService::new(Arc::new(pool));
                
                let rate_decimal = Decimal::try_from(rate).unwrap();
                
                // Update positive balance rate
                let config = service
                    .update_interest_config("positive_balance", rate_decimal)
                    .await
                    .unwrap();
                
                prop_assert_eq!(config.rate, rate_decimal);
                prop_assert_eq!(config.name, "positive_balance");
                prop_assert!(config.is_active);
                
                // Verify we can retrieve the same configuration
                let retrieved_config = service
                    .get_interest_config("positive_balance")
                    .await
                    .unwrap();
                
                prop_assert_eq!(retrieved_config.rate, rate_decimal);
                prop_assert_eq!(retrieved_config.name, "positive_balance");
            });
        }
    }

    proptest! {
        #[test]
        fn test_zero_balance_interest(
            rate in 0.0f64..0.2f64,
            days in 1u32..365u32,
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let pool = create_test_db().await;
                let service = InterestService::new(Arc::new(pool));
                
                let rate_decimal = Decimal::try_from(rate).unwrap();
                let user_id = Uuid::new_v4();
                
                let period_start = Utc::now() - Duration::days(days as i64);
                let period_end = Utc::now();
                
                // Set up interest configuration
                let _ = service.update_interest_config("positive_balance", rate_decimal).await;
                
                // Calculate interest for zero balance
                let calculated_interest = service
                    .calculate_interest(user_id, Decimal::ZERO, period_start, period_end)
                    .await
                    .unwrap();
                
                prop_assert_eq!(
                    calculated_interest,
                    Decimal::ZERO,
                    "Zero balance should always generate zero interest"
                );
            });
        }
    }
}

/// Property 9: Pfand System Correctness
/// For any Pfand deposit or redemption, the system should accurately track deposits 
/// and allow proper redemption with correct balance adjustments.
/// **Validates: Requirements 7.3, 7.4**
#[cfg(test)]
mod pfand_system_tests {
    use super::*;

    proptest! {
        #[test]
        fn test_pfand_deposit_and_return_balance(
            pfand_amount in 0.1f64..5.0f64, // 0.10 to 5.00 EUR per container
            quantity in 1i32..50i32, // 1 to 50 containers
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let pool = create_test_db().await;
                let service = InterestService::new(Arc::new(pool));
                
                let pfand_decimal = Decimal::try_from(pfand_amount).unwrap();
                let user_id = Uuid::new_v4();
                let beverage_id = Uuid::new_v4();
                
                // Create user and beverage in database (simplified for test)
                sqlx::query!(
                    "INSERT INTO users (id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    user_id.to_string(),
                    "Test User",
                    "test@example.com",
                    "Test",
                    "hash",
                    100.0, // Initial balance
                    false,
                    Utc::now().to_rfc3339(),
                    Utc::now().to_rfc3339()
                ).execute(&pool).await.unwrap();
                
                sqlx::query!(
                    "INSERT INTO beverages (id, name, tick_cost, current_stock, pfand_cost, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    beverage_id.to_string(),
                    "Test Beverage",
                    2.0,
                    100,
                    pfand_amount,
                    Utc::now().to_rfc3339(),
                    Utc::now().to_rfc3339()
                ).execute(&pool).await.unwrap();
                
                // Process Pfand deposit
                let deposit_result = service
                    .process_pfand_deposit(user_id, beverage_id, quantity)
                    .await
                    .unwrap();
                
                prop_assert_eq!(deposit_result.pfand_amount, pfand_decimal);
                prop_assert_eq!(deposit_result.quantity, quantity);
                prop_assert_eq!(deposit_result.pfand_type, PfandType::Deposit);
                prop_assert_eq!(deposit_result.total_pfand, pfand_decimal * Decimal::from(quantity));
                
                // Check Pfand balance
                let balance = service
                    .get_pfand_balance(user_id, beverage_id)
                    .await
                    .unwrap();
                
                prop_assert_eq!(balance, quantity, "Pfand balance should equal deposited quantity");
                
                // Process Pfand return (partial)
                let return_quantity = quantity / 2 + 1; // Return at least half
                let return_quantity = std::cmp::min(return_quantity, quantity); // Don't exceed deposit
                
                let return_result = service
                    .process_pfand_return(user_id, beverage_id, return_quantity)
                    .await
                    .unwrap();
                
                prop_assert_eq!(return_result.pfand_amount, pfand_decimal);
                prop_assert_eq!(return_result.quantity, return_quantity);
                prop_assert_eq!(return_result.pfand_type, PfandType::Return);
                prop_assert_eq!(return_result.total_pfand, pfand_decimal * Decimal::from(return_quantity));
                
                // Check updated Pfand balance
                let updated_balance = service
                    .get_pfand_balance(user_id, beverage_id)
                    .await
                    .unwrap();
                
                let expected_balance = quantity - return_quantity;
                prop_assert_eq!(
                    updated_balance, 
                    expected_balance,
                    "Pfand balance should be reduced by returned quantity"
                );
            });
        }
    }

    proptest! {
        #[test]
        fn test_pfand_insufficient_balance_error(
            pfand_amount in 0.1f64..5.0f64,
            deposit_quantity in 1i32..20i32,
            return_quantity in 21i32..50i32, // Always more than deposit
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let pool = create_test_db().await;
                let service = InterestService::new(Arc::new(pool));
                
                let user_id = Uuid::new_v4();
                let beverage_id = Uuid::new_v4();
                
                // Create user and beverage in database
                sqlx::query!(
                    "INSERT INTO users (id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    user_id.to_string(),
                    "Test User",
                    "test@example.com",
                    "Test",
                    "hash",
                    100.0,
                    false,
                    Utc::now().to_rfc3339(),
                    Utc::now().to_rfc3339()
                ).execute(&pool).await.unwrap();
                
                sqlx::query!(
                    "INSERT INTO beverages (id, name, tick_cost, current_stock, pfand_cost, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    beverage_id.to_string(),
                    "Test Beverage",
                    2.0,
                    100,
                    pfand_amount,
                    Utc::now().to_rfc3339(),
                    Utc::now().to_rfc3339()
                ).execute(&pool).await.unwrap();
                
                // Process smaller Pfand deposit
                let _ = service
                    .process_pfand_deposit(user_id, beverage_id, deposit_quantity)
                    .await
                    .unwrap();
                
                // Attempt to return more than deposited - should fail
                let return_result = service
                    .process_pfand_return(user_id, beverage_id, return_quantity)
                    .await;
                
                prop_assert!(
                    return_result.is_err(),
                    "Should not be able to return more Pfand than deposited"
                );
                
                // Verify the error type
                if let Err(error) = return_result {
                    prop_assert!(
                        matches!(error, crate::services::InterestError::InsufficientPfandBalance),
                        "Should return InsufficientPfandBalance error"
                    );
                }
            });
        }
    }

    proptest! {
        #[test]
        fn test_pfand_round_trip_consistency(
            pfand_amount in 0.1f64..5.0f64,
            quantity in 1i32..30i32,
        ) {
            let rt = tokio::runtime::Runtime::new().unwrap();
            rt.block_on(async {
                let pool = create_test_db().await;
                let service = InterestService::new(Arc::new(pool));
                
                let user_id = Uuid::new_v4();
                let beverage_id = Uuid::new_v4();
                
                // Create user and beverage in database
                sqlx::query!(
                    "INSERT INTO users (id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    user_id.to_string(),
                    "Test User",
                    "test@example.com",
                    "Test",
                    "hash",
                    100.0,
                    false,
                    Utc::now().to_rfc3339(),
                    Utc::now().to_rfc3339()
                ).execute(&pool).await.unwrap();
                
                sqlx::query!(
                    "INSERT INTO beverages (id, name, tick_cost, current_stock, pfand_cost, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    beverage_id.to_string(),
                    "Test Beverage",
                    2.0,
                    100,
                    pfand_amount,
                    Utc::now().to_rfc3339(),
                    Utc::now().to_rfc3339()
                ).execute(&pool).await.unwrap();
                
                // Initial balance should be zero
                let initial_balance = service
                    .get_pfand_balance(user_id, beverage_id)
                    .await
                    .unwrap();
                
                prop_assert_eq!(initial_balance, 0, "Initial Pfand balance should be zero");
                
                // Deposit Pfand
                let _ = service
                    .process_pfand_deposit(user_id, beverage_id, quantity)
                    .await
                    .unwrap();
                
                // Return all Pfand
                let _ = service
                    .process_pfand_return(user_id, beverage_id, quantity)
                    .await
                    .unwrap();
                
                // Final balance should be zero again
                let final_balance = service
                    .get_pfand_balance(user_id, beverage_id)
                    .await
                    .unwrap();
                
                prop_assert_eq!(
                    final_balance, 
                    0, 
                    "Pfand balance should return to zero after full deposit and return cycle"
                );
            });
        }
    }
}