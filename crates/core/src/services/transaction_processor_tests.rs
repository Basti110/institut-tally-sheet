//! Property-based tests for transaction processing service

use crate::{
    TransactionType, CreateUserRequest, CreateBeverageRequest,
    BarTallyError,
    services::{TransactionProcessor, UserManager, StockManager},
    database::create_test_database,
};
use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use std::sync::Arc;
use tokio_test;

/// Creates a test transaction processor for testing
async fn create_test_transaction_processor() -> (TransactionProcessor, Arc<UserManager>, Arc<StockManager>) {
    let db = Arc::new(create_test_database().await.expect("Failed to create test database"));
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    let transaction_processor = TransactionProcessor::new(db.clone(), stock_manager.clone(), user_manager.clone());
    
    (transaction_processor, user_manager, stock_manager)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]
    
    /// **Feature: bar-tally-system, Property 5: Transaction Processing Consistency**
    /// **Validates: Requirements 4.2, 4.3, 4.4, 4.5**
    /// 
    /// For any beverage purchase transaction, the system should deduct the correct tick amount 
    /// from the user's balance, support fractional costs, allow negative balances, and update 
    /// the balance immediately.
    #[test]
    fn property_transaction_processing_consistency(
        user_name in "[a-zA-Z]{3,20}",
        user_email in prop::sample::select(vec![
            "test@example.com".to_string(),
            "user@domain.org".to_string(),
            "admin@company.net".to_string(),
            "person@site.edu".to_string(),
            "contact@business.info".to_string(),
        ]),
        beverage_name in "[a-zA-Z ]{3,30}",
        tick_cost in 0.1f64..10.0f64,
        initial_stock in 1i32..100i32,
        purchase_quantity in 1i32..10i32,
        initial_balance in -50.0f64..100.0f64,
    ) {
        tokio_test::block_on(async {
            let (transaction_processor, user_manager, stock_manager) = create_test_transaction_processor().await;

            // Create test user
            let user_request = CreateUserRequest {
                name: user_name.clone(),
                email: user_email.clone(),
                fantasy_name: format!("Fantasy {}", user_name),
                password: "test_password".to_string(),
                nfc_identifiers: vec![],
            };
            let user = user_manager.create_user(user_request).await.unwrap();
            
            // Set initial balance
            user_manager.update_tick_balance(user.id, Decimal::from_f64(initial_balance).unwrap()).await.unwrap();
            let user_before = user_manager.get_user_by_id(user.id).await.unwrap();

            // Create test beverage
            let beverage_request = CreateBeverageRequest {
                name: beverage_name.clone(),
                tick_cost: Decimal::from_f64(tick_cost).unwrap(),
                initial_stock,
                pfand_cost: None,
            };
            let beverage = stock_manager.add_beverage_type(beverage_request).await.unwrap();

            // Only proceed if we have sufficient stock
            if beverage.current_stock >= purchase_quantity {
                // Process beverage purchase
                let result = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
                
                prop_assert!(result.is_ok(), "Valid beverage purchase should succeed");
                let transaction = result.unwrap();

                // Verify transaction properties
                prop_assert_eq!(transaction.user_id, user.id, "Transaction should be associated with correct user");
                prop_assert_eq!(transaction.beverage_id, Some(beverage.id), "Transaction should be associated with correct beverage");
                prop_assert_eq!(transaction.transaction_type, TransactionType::BeveragePurchase, "Transaction type should be BeveragePurchase");
                
                // Verify tick amount calculation
                let expected_tick_cost = Decimal::from_f64(tick_cost).unwrap() * Decimal::from(purchase_quantity);
                prop_assert_eq!(transaction.tick_amount, -expected_tick_cost, "Tick amount should be negative total cost");
                
                // Verify beverage price was recorded
                prop_assert_eq!(transaction.beverage_price_at_time, Some(Decimal::from_f64(tick_cost).unwrap()), "Beverage price should be recorded");
                
                // Verify user balance was updated correctly
                let user_after = user_manager.get_user_by_id(user.id).await.unwrap();
                let expected_balance = user_before.tick_balance - expected_tick_cost;
                prop_assert_eq!(user_after.tick_balance, expected_balance, "User balance should be updated correctly");
                
                // Verify stock was reduced
                let updated_stock = stock_manager.get_current_stock(beverage.id).await.unwrap();
                prop_assert_eq!(updated_stock, initial_stock - purchase_quantity, "Stock should be reduced by purchase quantity");
                
                // Verify transaction is not reverted initially
                prop_assert!(!transaction.is_reverted, "New transaction should not be reverted");
            }
            
            Ok(())
        });
    }

    /// Test that insufficient stock prevents purchase
    #[test]
    fn property_insufficient_stock_prevention(
        user_name in "[a-zA-Z]{3,20}",
        user_email in prop::sample::select(vec![
            "test@example.com".to_string(),
            "user@domain.org".to_string(),
            "admin@company.net".to_string(),
            "person@site.edu".to_string(),
            "contact@business.info".to_string(),
        ]),
        beverage_name in "[a-zA-Z ]{3,30}",
        tick_cost in 0.1f64..10.0f64,
        initial_stock in 1i32..10i32,
        purchase_quantity in 11i32..50i32, // Always more than initial_stock
    ) {
        tokio_test::block_on(async {
            let (transaction_processor, user_manager, stock_manager) = create_test_transaction_processor().await;

            // Create test user
            let user_request = CreateUserRequest {
                name: user_name.clone(),
                email: user_email.clone(),
                fantasy_name: format!("Fantasy {}", user_name),
                password: "test_password".to_string(),
                nfc_identifiers: vec![],
            };
            let user = user_manager.create_user(user_request).await.unwrap();

            // Create test beverage with limited stock
            let beverage_request = CreateBeverageRequest {
                name: beverage_name.clone(),
                tick_cost: Decimal::from_f64(tick_cost).unwrap(),
                initial_stock,
                pfand_cost: None,
            };
            let beverage = stock_manager.add_beverage_type(beverage_request).await.unwrap();

            // Attempt to purchase more than available stock
            let result = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
            
            prop_assert!(result.is_err(), "Purchase with insufficient stock should fail");
            
            // Verify error message contains stock information
            if let Err(BarTallyError::Transaction { message }) = result {
                prop_assert!(message.contains("Insufficient stock"), "Error should mention insufficient stock");
            }
            
            Ok(())
        });
    }

    /// Test that negative balances are allowed
    #[test]
    fn property_negative_balance_allowed(
        user_name in "[a-zA-Z]{3,20}",
        user_email in prop::sample::select(vec![
            "test@example.com".to_string(),
            "user@domain.org".to_string(),
            "admin@company.net".to_string(),
            "person@site.edu".to_string(),
            "contact@business.info".to_string(),
        ]),
        beverage_name in "[a-zA-Z ]{3,30}",
        tick_cost in 1.0f64..10.0f64,
        initial_stock in 10i32..100i32,
        purchase_quantity in 1i32..5i32,
        initial_balance in -10.0f64..1.0f64, // Start with low/negative balance
    ) {
        tokio_test::block_on(async {
            let (transaction_processor, user_manager, stock_manager) = create_test_transaction_processor().await;

            // Create test user with low balance
            let user_request = CreateUserRequest {
                name: user_name.clone(),
                email: user_email.clone(),
                fantasy_name: format!("Fantasy {}", user_name),
                password: "test_password".to_string(),
                nfc_identifiers: vec![],
            };
            let user = user_manager.create_user(user_request).await.unwrap();
            user_manager.update_tick_balance(user.id, Decimal::from_f64(initial_balance).unwrap()).await.unwrap();

            // Create test beverage
            let beverage_request = CreateBeverageRequest {
                name: beverage_name.clone(),
                tick_cost: Decimal::from_f64(tick_cost).unwrap(),
                initial_stock,
                pfand_cost: None,
            };
            let beverage = stock_manager.add_beverage_type(beverage_request).await.unwrap();

            // Purchase should succeed even with negative balance
            let result = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
            
            prop_assert!(result.is_ok(), "Purchase should succeed even with negative balance");
            
            // Verify balance went more negative
            let user_after = user_manager.get_user_by_id(user.id).await.unwrap();
            let expected_cost = Decimal::from_f64(tick_cost).unwrap() * Decimal::from(purchase_quantity);
            let expected_balance = Decimal::from_f64(initial_balance).unwrap() - expected_cost;
            prop_assert_eq!(user_after.tick_balance, expected_balance, "Balance should be updated correctly even when negative");
            
            Ok(())
        });
    }

    /// Test fractional tick costs
    #[test]
    fn property_fractional_tick_costs(
        user_name in "[a-zA-Z]{3,20}",
        user_email in prop::sample::select(vec![
            "test@example.com".to_string(),
            "user@domain.org".to_string(),
            "admin@company.net".to_string(),
            "person@site.edu".to_string(),
            "contact@business.info".to_string(),
        ]),
        beverage_name in "[a-zA-Z ]{3,30}",
        tick_cost in prop::sample::select(vec![0.5, 1.0, 1.5, 2.0, 2.5]), // Common fractional costs
        initial_stock in 10i32..100i32,
        purchase_quantity in 1i32..5i32,
    ) {
        tokio_test::block_on(async {
            let (transaction_processor, user_manager, stock_manager) = create_test_transaction_processor().await;

            // Create test user
            let user_request = CreateUserRequest {
                name: user_name.clone(),
                email: user_email.clone(),
                fantasy_name: format!("Fantasy {}", user_name),
                password: "test_password".to_string(),
                nfc_identifiers: vec![],
            };
            let user = user_manager.create_user(user_request).await.unwrap();

            // Create test beverage with fractional cost
            let beverage_request = CreateBeverageRequest {
                name: beverage_name.clone(),
                tick_cost: Decimal::from_f64(tick_cost).unwrap(),
                initial_stock,
                pfand_cost: None,
            };
            let beverage = stock_manager.add_beverage_type(beverage_request).await.unwrap();

            // Process purchase
            let result = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
            
            prop_assert!(result.is_ok(), "Purchase with fractional costs should succeed");
            let transaction = result.unwrap();
            
            // Verify fractional calculation
            let expected_cost = Decimal::from_f64(tick_cost).unwrap() * Decimal::from(purchase_quantity);
            prop_assert_eq!(transaction.tick_amount, -expected_cost, "Fractional costs should be calculated correctly");
            
            Ok(())
        });
    }

    /// **Feature: bar-tally-system, Property 10: Transaction Reversal Correctness**
    /// **Validates: Requirements 8.1, 8.2, 8.3, 8.4**
    /// 
    /// For any transaction reversal, the system should restore user balance, restore stock levels,
    /// enforce time limits (30 minutes), and maintain audit trail with reversal flag.
    #[test]
    fn property_transaction_reversal_correctness(
        user_name in "[a-zA-Z]{3,20}",
        user_email in prop::sample::select(vec![
            "test@example.com".to_string(),
            "user@domain.org".to_string(),
            "admin@company.net".to_string(),
            "person@site.edu".to_string(),
            "contact@business.info".to_string(),
        ]),
        beverage_name in "[a-zA-Z ]{3,30}",
        tick_cost in 0.5f64..5.0f64,
        initial_stock in 10i32..100i32,
        purchase_quantity in 1i32..5i32,
        initial_balance in -10.0f64..50.0f64,
    ) {
        tokio_test::block_on(async {
            let (transaction_processor, user_manager, stock_manager) = create_test_transaction_processor().await;

            // Create test user
            let user_request = CreateUserRequest {
                name: user_name.clone(),
                email: user_email.clone(),
                fantasy_name: format!("Fantasy {}", user_name),
                password: "test_password".to_string(),
                nfc_identifiers: vec![],
            };
            let user = user_manager.create_user(user_request).await.unwrap();
            user_manager.update_tick_balance(user.id, Decimal::from_f64(initial_balance).unwrap()).await.unwrap();

            // Create test beverage
            let beverage_request = CreateBeverageRequest {
                name: beverage_name.clone(),
                tick_cost: Decimal::from_f64(tick_cost).unwrap(),
                initial_stock,
                pfand_cost: None,
            };
            let beverage = stock_manager.add_beverage_type(beverage_request).await.unwrap();

            // Get initial state
            let user_before = user_manager.get_user_by_id(user.id).await.unwrap();
            let stock_before = stock_manager.get_current_stock(beverage.id).await.unwrap();

            // Process purchase
            let purchase_result = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
            prop_assert!(purchase_result.is_ok(), "Purchase should succeed");
            let transaction = purchase_result.unwrap();

            // Verify purchase effects
            let user_after_purchase = user_manager.get_user_by_id(user.id).await.unwrap();
            let stock_after_purchase = stock_manager.get_current_stock(beverage.id).await.unwrap();
            let expected_cost = Decimal::from_f64(tick_cost).unwrap() * Decimal::from(purchase_quantity);
            
            prop_assert_eq!(user_after_purchase.tick_balance, user_before.tick_balance - expected_cost, "Balance should be reduced after purchase");
            prop_assert_eq!(stock_after_purchase, stock_before - purchase_quantity, "Stock should be reduced after purchase");

            // Revert transaction (should succeed within time limit)
            let revert_result = transaction_processor.revert_transaction(transaction.id, user.id).await;
            prop_assert!(revert_result.is_ok(), "Transaction reversal should succeed within time limit");

            // Verify reversal effects
            let user_after_revert = user_manager.get_user_by_id(user.id).await.unwrap();
            let stock_after_revert = stock_manager.get_current_stock(beverage.id).await.unwrap();
            
            prop_assert_eq!(user_after_revert.tick_balance, user_before.tick_balance, "Balance should be restored after reversal");
            prop_assert_eq!(stock_after_revert, stock_before, "Stock should be restored after reversal");

            // Verify transaction is marked as reverted
            let reverted_transaction = transaction_processor.get_transaction_by_id(transaction.id).await.unwrap();
            prop_assert!(reverted_transaction.is_reverted, "Transaction should be marked as reverted");

            // Verify cannot revert again
            let second_revert_result = transaction_processor.revert_transaction(transaction.id, user.id).await;
            prop_assert!(second_revert_result.is_err(), "Already reverted transaction should not be revertible again");
            
            Ok(())
        });
    }

    /// **Feature: bar-tally-system, Property 24: Historical Price Accuracy**
    /// **Validates: Requirements 6.10, 6.11, 6.12**
    /// 
    /// For any transaction, the system should record the exact beverage price at the time of purchase,
    /// maintain price history for profit calculations, and ensure price changes don't affect past transactions.
    #[test]
    fn property_historical_price_accuracy(
        user_name in "[a-zA-Z]{3,20}",
        user_email in prop::sample::select(vec![
            "test@example.com".to_string(),
            "user@domain.org".to_string(),
            "admin@company.net".to_string(),
            "person@site.edu".to_string(),
            "contact@business.info".to_string(),
        ]),
        beverage_name in "[a-zA-Z ]{3,30}",
        initial_price in 1.0f64..5.0f64,
        new_price in 1.0f64..5.0f64,
        initial_stock in 10i32..100i32,
        purchase_quantity in 1i32..3i32,
    ) {
        tokio_test::block_on(async {
            let (transaction_processor, user_manager, stock_manager) = create_test_transaction_processor().await;

            // Create test user
            let user_request = CreateUserRequest {
                name: user_name.clone(),
                email: user_email.clone(),
                fantasy_name: format!("Fantasy {}", user_name),
                password: "test_password".to_string(),
                nfc_identifiers: vec![],
            };
            let user = user_manager.create_user(user_request).await.unwrap();

            // Create admin user for price updates
            let admin_request = CreateUserRequest {
                name: "Admin".to_string(),
                email: "admin@test.com".to_string(),
                fantasy_name: "Admin User".to_string(),
                password: "admin_password".to_string(),
                nfc_identifiers: vec![],
            };
            let admin = user_manager.create_user(admin_request).await.unwrap();

            // Create test beverage with initial price
            let beverage_request = CreateBeverageRequest {
                name: beverage_name.clone(),
                tick_cost: Decimal::from_f64(initial_price).unwrap(),
                initial_stock,
                pfand_cost: None,
            };
            let beverage = stock_manager.add_beverage_type(beverage_request).await.unwrap();

            // Process first purchase at initial price
            let first_purchase = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
            prop_assert!(first_purchase.is_ok(), "First purchase should succeed");
            let first_transaction = first_purchase.unwrap();

            // Verify first transaction recorded initial price
            prop_assert_eq!(
                first_transaction.beverage_price_at_time, 
                Some(Decimal::from_f64(initial_price).unwrap()),
                "First transaction should record initial price"
            );

            // Change beverage price (only if different from initial price)
            if (initial_price - new_price).abs() > 0.01 {
                let update_result = stock_manager.update_beverage_price(beverage.id, Decimal::from_f64(new_price).unwrap(), admin.id).await;
                prop_assert!(update_result.is_ok(), "Price update should succeed");

                // Process second purchase at new price
                let second_purchase = transaction_processor.process_beverage_purchase(user.id, beverage.id, purchase_quantity).await;
                prop_assert!(second_purchase.is_ok(), "Second purchase should succeed");
                let second_transaction = second_purchase.unwrap();

                // Verify second transaction recorded new price
                prop_assert_eq!(
                    second_transaction.beverage_price_at_time, 
                    Some(Decimal::from_f64(new_price).unwrap()),
                    "Second transaction should record new price"
                );

                // Verify first transaction still has original price (historical accuracy)
                let first_transaction_check = transaction_processor.get_transaction_by_id(first_transaction.id).await.unwrap();
                prop_assert_eq!(
                    first_transaction_check.beverage_price_at_time, 
                    Some(Decimal::from_f64(initial_price).unwrap()),
                    "First transaction should maintain original price after price change"
                );

                // Verify transactions have different prices when prices are different
                prop_assert_ne!(
                    first_transaction.beverage_price_at_time,
                    second_transaction.beverage_price_at_time,
                    "Transactions at different times should record different prices when price changed"
                );
            }
            
            Ok(())
        });
    }
}