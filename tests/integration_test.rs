//! Integration tests for the bar tally system workspace
//!
//! These tests validate complete end-to-end workflows including:
//! - User registration and purchase flow
//! - Admin stock management and pricing workflows
//! - Payment processing and cash reconciliation
//!
//! Requirements: All system requirements

use bar_tally_core::*;
use std::sync::Arc;
use std::str::FromStr;
use uuid::Uuid;
use chrono::Utc;
use rust_decimal::Decimal;

// ==================== Helper Functions ====================

/// Create a test database pool with migrations
async fn create_test_db() -> Arc<sqlx::SqlitePool> {
    let db = Arc::new(
        database::create_database_pool(":memory:")
            .await
            .expect("Failed to create test database")
    );
    database::run_migrations(&db)
        .await
        .expect("Failed to run migrations");
    db
}

/// Create a master admin user (first user in system)
async fn create_master_admin(user_manager: &UserManager) -> User {
    let user_data = CreateUserRequest {
        name: "Master Admin".to_string(),
        email: "master@test.com".to_string(),
        fantasy_name: "Master".to_string(),
        password: "master_password123".to_string(),
        nfc_identifiers: vec!["MASTERNFC123".to_string()],  // Alphanumeric only
    };
    
    let mut user = user_manager.create_user(user_data)
        .await
        .expect("Failed to create master admin");
    
    // First user should automatically be admin
    assert!(user.is_admin, "First user should be master admin");
    
    // Set initial balance
    user_manager.update_tick_balance(user.id, Decimal::from_str("100.0").unwrap())
        .await
        .expect("Failed to set admin balance");
    user.tick_balance = Decimal::from_str("100.0").unwrap();
    
    user
}


/// Create a regular test user
async fn create_test_user(user_manager: &UserManager) -> User {
    let user_data = CreateUserRequest {
        name: "Test User".to_string(),
        email: "user@test.com".to_string(),
        fantasy_name: "Tester".to_string(),
        password: "test_password123".to_string(),
        nfc_identifiers: vec!["USERNFC456".to_string()],  // Alphanumeric only
    };
    
    let mut user = user_manager.create_user(user_data)
        .await
        .expect("Failed to create test user");
    
    // Regular user should not be admin
    assert!(!user.is_admin, "Regular user should not be admin");
    
    // Set initial balance
    user_manager.update_tick_balance(user.id, Decimal::from_str("25.0").unwrap())
        .await
        .expect("Failed to set user balance");
    user.tick_balance = Decimal::from_str("25.0").unwrap();
    
    user
}

/// Create test beverages
async fn create_test_beverages(stock_manager: &StockManager, admin_id: Uuid) -> Vec<Beverage> {
    let beverages_data = vec![
        ("Bier", "2.0", Some("0.25"), 48),
        ("Wasser", "0.5", Some("0.15"), 100),
        ("Cola", "1.5", None, 36),
        ("Kaffee", "1.0", None, 50),
        ("Wein", "3.0", Some("0.50"), 24),
    ];
    
    let mut beverages = Vec::new();
    
    for (name, price, pfand, stock) in beverages_data {
        let tick_cost = Decimal::from_str(price).unwrap();
        let pfand_cost = pfand.map(|p| Decimal::from_str(p).unwrap());
        
        let beverage = stock_manager.add_beverage_type(name, tick_cost, pfand_cost, admin_id)
            .await
            .expect(&format!("Failed to create beverage: {}", name));
        
        // Add initial stock
        stock_manager.update_stock(beverage.id, stock, "Initial stock".to_string(), admin_id)
            .await
            .expect(&format!("Failed to add stock for: {}", name));
        
        beverages.push(beverage);
    }
    
    beverages
}

// ==================== Basic Tests ====================

#[test]
fn test_workspace_structure() {
    // Test that error types work
    let error = BarTallyError::Authentication { 
        message: "Test error".to_string() 
    };
    assert!(error.to_string().contains("Test error"));
}

#[test]
fn test_data_models() {
    // Test User model creation
    let user = User {
        id: Uuid::new_v4(),
        name: "Test User".to_string(),
        email: "test@example.com".to_string(),
        fantasy_name: "TestUser".to_string(),
        password_hash: "hash".to_string(),
        tick_balance: Decimal::new(100, 1), // 10.0 ticks
        is_admin: false,
        nfc_identifiers: vec!["testnfcid1".to_string()],
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    
    assert_eq!(user.name, "Test User");
    assert_eq!(user.tick_balance, Decimal::new(100, 1));
    assert!(!user.is_admin);
    assert_eq!(user.nfc_identifiers.len(), 1);
}


// ==================== End-to-End User Registration and Purchase Flow ====================

/// Test complete user registration and purchase flow
/// Requirements: 1.1, 1.2, 1.4, 1.5, 2.1, 4.2, 4.3, 4.4, 4.5
#[tokio::test]
async fn test_user_registration_and_purchase_flow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    let transaction_processor = Arc::new(TransactionProcessor::new(
        db.clone(),
        stock_manager.clone(),
        user_manager.clone(),
    ));
    
    // Step 1: Create master admin (first user)
    let admin = create_master_admin(&user_manager).await;
    assert!(admin.is_admin);
    
    // Step 2: Create test beverages
    let beverages = create_test_beverages(&stock_manager, admin.id).await;
    assert_eq!(beverages.len(), 5);
    
    // Step 3: Create regular user
    let user = create_test_user(&user_manager).await;
    assert!(!user.is_admin);
    assert_eq!(user.tick_balance, Decimal::from_str("25.0").unwrap());
    
    // Step 4: User purchases a beverage (Bier - 2.0 ticks)
    let beer = &beverages[0];
    let transaction = transaction_processor
        .process_beverage_purchase(user.id, beer.id, 1)
        .await
        .expect("Failed to process purchase");
    
    assert_eq!(transaction.user_id, user.id);
    assert_eq!(transaction.beverage_id, Some(beer.id));
    assert_eq!(transaction.tick_amount, Decimal::from_str("-2.0").unwrap());
    assert!(!transaction.is_reverted);
    
    // Step 5: Verify user balance updated
    let updated_user = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(updated_user.tick_balance, Decimal::from_str("23.0").unwrap());
    
    // Step 6: Verify stock decreased
    let current_stock = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(current_stock, 47); // 48 - 1
    
    // Step 7: User purchases multiple beverages
    let water = &beverages[1];
    let transaction2 = transaction_processor
        .process_beverage_purchase(user.id, water.id, 3)
        .await
        .expect("Failed to process second purchase");
    
    assert_eq!(transaction2.tick_amount, Decimal::from_str("-1.5").unwrap()); // 0.5 * 3
    
    // Step 8: Verify final balance
    let final_user = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(final_user.tick_balance, Decimal::from_str("21.5").unwrap()); // 23.0 - 1.5
    
    println!("✅ User registration and purchase flow test passed");
}

/// Test negative balance handling
/// Requirements: 4.4
#[tokio::test]
async fn test_negative_balance_allowed() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    let transaction_processor = Arc::new(TransactionProcessor::new(
        db.clone(),
        stock_manager.clone(),
        user_manager.clone(),
    ));
    
    // Create admin and beverages
    let admin = create_master_admin(&user_manager).await;
    let beverages = create_test_beverages(&stock_manager, admin.id).await;
    
    // Create user with low balance
    let user_data = CreateUserRequest {
        name: "Low Balance User".to_string(),
        email: "lowbalance@test.com".to_string(),
        fantasy_name: "LowBal".to_string(),
        password: "password123".to_string(),
        nfc_identifiers: vec!["LOWNFC123".to_string()],
    };
    let user = user_manager.create_user(user_data).await.expect("Failed to create user");
    
    // Set very low balance (1.0 tick)
    user_manager.update_tick_balance(user.id, Decimal::from_str("1.0").unwrap())
        .await
        .expect("Failed to set balance");
    
    // Purchase expensive item (Wein - 3.0 ticks)
    let wine = &beverages[4];
    let transaction = transaction_processor
        .process_beverage_purchase(user.id, wine.id, 1)
        .await
        .expect("Should allow negative balance");
    
    assert_eq!(transaction.tick_amount, Decimal::from_str("-3.0").unwrap());
    
    // Verify negative balance
    let updated_user = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(updated_user.tick_balance, Decimal::from_str("-2.0").unwrap()); // 1.0 - 3.0
    
    println!("✅ Negative balance test passed");
}


// ==================== Admin Stock Management Workflow ====================

/// Test admin stock management workflow
/// Requirements: 3.1, 3.2, 3.3, 3.4, 3.6, 3.7, 3.8, 3.9, 3.10, 11.4
#[tokio::test]
async fn test_admin_stock_management_workflow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    
    // Create admin
    let admin = create_master_admin(&user_manager).await;
    assert!(admin.is_admin);
    
    // Create initial beverages
    let beverages = create_test_beverages(&stock_manager, admin.id).await;
    let beer = &beverages[0];
    
    // Step 1: Verify initial stock
    let initial_stock = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(initial_stock, 48);
    
    // Step 2: Add stock with delivery
    stock_manager.update_stock(beer.id, 24, "Delivery received".to_string(), admin.id)
        .await
        .expect("Failed to add stock");
    
    let after_delivery = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(after_delivery, 72); // 48 + 24
    
    // Step 3: Remove damaged stock
    stock_manager.update_stock(beer.id, -5, "Damaged bottles".to_string(), admin.id)
        .await
        .expect("Failed to remove stock");
    
    let after_removal = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(after_removal, 67); // 72 - 5
    
    // Step 4: Add stock with pricing information
    let case_price = Decimal::from_str("18.00").unwrap();
    stock_manager.add_stock_with_pricing(beer.id, 20, case_price, 20, admin.id)
        .await
        .expect("Failed to add stock with pricing");
    
    let final_stock = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(final_stock, 87); // 67 + 20
    
    println!("✅ Admin stock management workflow test passed");
}

/// Test admin pricing workflow
/// Requirements: 6.1, 6.2, 6.3, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12
#[tokio::test]
async fn test_admin_pricing_workflow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    
    // Create admin
    let admin = create_master_admin(&user_manager).await;
    
    // Create beverages
    let beverages = create_test_beverages(&stock_manager, admin.id).await;
    let beer = &beverages[0];
    
    // Step 1: Verify initial price
    let initial_beverage = stock_manager.get_beverage_by_id(beer.id)
        .await
        .expect("Failed to get beverage");
    assert_eq!(initial_beverage.tick_cost, Decimal::from_str("2.0").unwrap());
    
    // Step 2: Update beverage price
    let new_price = Decimal::from_str("2.5").unwrap();
    stock_manager.update_beverage_price(beer.id, new_price, admin.id)
        .await
        .expect("Failed to update price");
    
    // Step 3: Verify price updated
    let updated_beverage = stock_manager.get_beverage_by_id(beer.id)
        .await
        .expect("Failed to get beverage");
    assert_eq!(updated_beverage.tick_cost, Decimal::from_str("2.5").unwrap());
    
    println!("✅ Admin pricing workflow test passed");
}


// ==================== Payment Processing ====================

/// Test payment processing workflow
/// Requirements: 5.1, 5.2, 5.3, 5.4, 5.6, 5.7, 5.8
#[tokio::test]
async fn test_payment_processing_workflow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let payment_processor = Arc::new(PaymentProcessor::new(db.clone(), user_manager.clone()));
    
    // Create admin and user
    let admin = create_master_admin(&user_manager).await;
    let user = create_test_user(&user_manager).await;
    
    // Step 1: Process PayPal payment
    let paypal_amount = Decimal::from_str("10.0").unwrap();
    let paypal_payment = payment_processor
        .process_paypal_payment(user.id, paypal_amount)
        .await
        .expect("Failed to process PayPal payment");
    
    assert_eq!(paypal_payment.user_id, user.id);
    assert_eq!(paypal_payment.amount, paypal_amount);
    
    // Step 2: Verify balance increased
    let after_paypal = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(after_paypal.tick_balance, Decimal::from_str("35.0").unwrap()); // 25.0 + 10.0
    
    // Step 3: Process cash payment (admin only)
    let cash_amount = Decimal::from_str("5.0").unwrap();
    let cash_payment = payment_processor
        .process_cash_payment(user.id, cash_amount, admin.id)
        .await
        .expect("Failed to process cash payment");
    
    assert_eq!(cash_payment.user_id, user.id);
    assert_eq!(cash_payment.amount, cash_amount);
    
    // Step 4: Verify final balance
    let final_user = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(final_user.tick_balance, Decimal::from_str("40.0").unwrap()); // 35.0 + 5.0
    
    println!("✅ Payment processing workflow test passed");
}

// ==================== Cash Reconciliation ====================

/// Test cash reconciliation workflow
/// Requirements: 12.1, 12.2, 12.3
#[tokio::test]
async fn test_cash_reconciliation_workflow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let cash_manager = Arc::new(CashManager::new(db.clone(), user_manager.clone()));
    
    // Create admin
    let admin = create_master_admin(&user_manager).await;
    
    // Step 1: Record cash receipt
    let payment_amount = Decimal::from_str("50.0").unwrap();
    cash_manager.record_receipt(admin.id, payment_amount, "Cash payment from customer".to_string())
        .await
        .expect("Failed to record cash receipt");
    
    // Step 2: Get cash balance
    let balance = cash_manager.get_current_balance()
        .await
        .expect("Failed to get cash balance");
    assert_eq!(balance, payment_amount);
    
    // Step 3: Record cash withdrawal
    let withdrawal_amount = Decimal::from_str("20.0").unwrap();
    let withdrawal_request = CashWithdrawalRequest {
        amount: withdrawal_amount,
        description: "Bank deposit".to_string(),
    };
    cash_manager.record_withdrawal(admin.id, withdrawal_request)
        .await
        .expect("Failed to record withdrawal");
    
    // Step 4: Verify final balance
    let final_balance = cash_manager.get_current_balance()
        .await
        .expect("Failed to get cash balance");
    assert_eq!(final_balance, Decimal::from_str("30.0").unwrap()); // 50.0 - 20.0
    
    println!("✅ Cash reconciliation workflow test passed");
}


// ==================== Transaction Reversal ====================

/// Test transaction reversal workflow
/// Requirements: 8.1, 8.2, 8.3, 8.4
#[tokio::test]
async fn test_transaction_reversal_workflow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    let transaction_processor = Arc::new(TransactionProcessor::new(
        db.clone(),
        stock_manager.clone(),
        user_manager.clone(),
    ));
    
    // Create admin and beverages
    let admin = create_master_admin(&user_manager).await;
    let beverages = create_test_beverages(&stock_manager, admin.id).await;
    let beer = &beverages[0];
    
    // Create user
    let user = create_test_user(&user_manager).await;
    let initial_balance = user.tick_balance;
    
    // Step 1: Make a purchase
    let transaction = transaction_processor
        .process_beverage_purchase(user.id, beer.id, 2)
        .await
        .expect("Failed to process purchase");
    
    // Verify balance decreased
    let after_purchase = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(after_purchase.tick_balance, Decimal::from_str("21.0").unwrap()); // 25.0 - 4.0
    
    // Verify stock decreased
    let stock_after_purchase = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(stock_after_purchase, 46); // 48 - 2
    
    // Step 2: Revert the transaction
    transaction_processor
        .revert_transaction(transaction.id, user.id)
        .await
        .expect("Failed to revert transaction");
    
    // Step 3: Verify balance restored
    let after_revert = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(after_revert.tick_balance, initial_balance);
    
    // Step 4: Verify stock restored
    let stock_after_revert = stock_manager.get_current_stock(beer.id).await.expect("Failed to get stock");
    assert_eq!(stock_after_revert, 48); // Original stock
    
    println!("✅ Transaction reversal workflow test passed");
}

// ==================== Admin User Management ====================

/// Test admin user management workflow
/// Requirements: 11.1, 11.2, 11.3, 11.6, 11.7, 11.8
#[tokio::test]
async fn test_admin_user_management_workflow() {
    // Setup
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    
    // Step 1: Create master admin (first user)
    let master_admin = create_master_admin(&user_manager).await;
    assert!(master_admin.is_admin);
    
    // Step 2: Create regular user
    let user = create_test_user(&user_manager).await;
    assert!(!user.is_admin);
    
    // Step 3: Master admin elevates user to admin
    user_manager.elevate_to_admin(user.id, master_admin.id)
        .await
        .expect("Failed to elevate user");
    
    // Step 4: Verify user is now admin
    let elevated_user = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert!(elevated_user.is_admin);
    
    // Step 5: Admin adjusts user balance
    let adjustment = Decimal::from_str("10.0").unwrap();
    user_manager.update_tick_balance(user.id, adjustment)
        .await
        .expect("Failed to adjust balance");
    
    // Step 6: Verify balance adjusted
    let adjusted_user = user_manager.get_user_by_id(user.id).await.expect("Failed to get user");
    assert_eq!(adjusted_user.tick_balance, Decimal::from_str("35.0").unwrap()); // 25.0 + 10.0
    
    // Step 7: List all users
    let all_users = user_manager.get_all_users().await.expect("Failed to get users");
    assert_eq!(all_users.len(), 2);
    
    println!("✅ Admin user management workflow test passed");
}


// ==================== Complete End-to-End Workflow ====================

/// Test complete end-to-end workflow combining all features
/// Requirements: All requirements
#[tokio::test]
async fn test_complete_end_to_end_workflow() {
    // Setup all services
    let db = create_test_db().await;
    let user_manager = Arc::new(UserManager::new(db.clone()));
    let stock_manager = Arc::new(StockManager::new(db.clone()));
    let transaction_processor = Arc::new(TransactionProcessor::new(
        db.clone(),
        stock_manager.clone(),
        user_manager.clone(),
    ));
    let payment_processor = Arc::new(PaymentProcessor::new(db.clone(), user_manager.clone()));
    let cash_manager = Arc::new(CashManager::new(db.clone(), user_manager.clone()));
    
    println!("Phase 1: System Setup");
    
    // Create master admin
    let admin = create_master_admin(&user_manager).await;
    println!("  ✓ Master admin created: {}", admin.name);
    
    // Create beverages
    let beverages = create_test_beverages(&stock_manager, admin.id).await;
    println!("  ✓ {} beverages created", beverages.len());
    
    println!("\nPhase 2: User Registration");
    
    // Create multiple users
    let user1 = create_test_user(&user_manager).await;
    println!("  ✓ User 1 created: {} (balance: {})", user1.name, user1.tick_balance);
    
    let user2_data = CreateUserRequest {
        name: "Second User".to_string(),
        email: "user2@test.com".to_string(),
        fantasy_name: "User2".to_string(),
        password: "password123".to_string(),
        nfc_identifiers: vec!["USER2NFC".to_string()],
    };
    let mut user2 = user_manager.create_user(user2_data).await.expect("Failed to create user2");
    user_manager.update_tick_balance(user2.id, Decimal::from_str("15.0").unwrap())
        .await
        .expect("Failed to set balance");
    user2.tick_balance = Decimal::from_str("15.0").unwrap();
    println!("  ✓ User 2 created: {} (balance: {})", user2.name, user2.tick_balance);
    
    println!("\nPhase 3: Payment Processing");
    
    // User 1 adds funds via PayPal
    payment_processor.process_paypal_payment(user1.id, Decimal::from_str("20.0").unwrap())
        .await
        .expect("Failed PayPal payment");
    let user1_after_paypal = user_manager.get_user_by_id(user1.id).await.unwrap();
    println!("  ✓ User 1 PayPal payment: +20.0 (new balance: {})", user1_after_paypal.tick_balance);
    
    // User 2 adds funds via cash
    payment_processor.process_cash_payment(user2.id, Decimal::from_str("10.0").unwrap(), admin.id)
        .await
        .expect("Failed cash payment");
    let user2_after_cash = user_manager.get_user_by_id(user2.id).await.unwrap();
    println!("  ✓ User 2 cash payment: +10.0 (new balance: {})", user2_after_cash.tick_balance);
    
    // Record cash in register
    cash_manager.record_receipt(admin.id, Decimal::from_str("10.0").unwrap(), "User 2 payment".to_string())
        .await
        .expect("Failed to record cash");
    println!("  ✓ Cash recorded in register");
    
    println!("\nPhase 4: Beverage Purchases");
    
    let beer = &beverages[0];
    let water = &beverages[1];
    let cola = &beverages[2];
    
    // User 1 purchases
    transaction_processor.process_beverage_purchase(user1.id, beer.id, 2).await.unwrap();
    transaction_processor.process_beverage_purchase(user1.id, water.id, 1).await.unwrap();
    let user1_after_purchases = user_manager.get_user_by_id(user1.id).await.unwrap();
    println!("  ✓ User 1 purchases: 2 Bier, 1 Wasser (balance: {})", user1_after_purchases.tick_balance);
    
    // User 2 purchases
    transaction_processor.process_beverage_purchase(user2.id, cola.id, 3).await.unwrap();
    let user2_after_purchases = user_manager.get_user_by_id(user2.id).await.unwrap();
    println!("  ✓ User 2 purchases: 3 Cola (balance: {})", user2_after_purchases.tick_balance);
    
    println!("\nPhase 5: Stock Management");
    
    // Check stock levels
    let beer_stock = stock_manager.get_current_stock(beer.id).await.unwrap();
    let water_stock = stock_manager.get_current_stock(water.id).await.unwrap();
    let cola_stock = stock_manager.get_current_stock(cola.id).await.unwrap();
    println!("  Current stock: Bier={}, Wasser={}, Cola={}", beer_stock, water_stock, cola_stock);
    
    // Admin restocks
    stock_manager.update_stock(beer.id, 24, "Delivery".to_string(), admin.id).await.unwrap();
    let beer_after_restock = stock_manager.get_current_stock(beer.id).await.unwrap();
    println!("  ✓ Bier restocked: +24 (new stock: {})", beer_after_restock);
    
    println!("\nPhase 6: Cash Reconciliation");
    
    let cash_balance = cash_manager.get_current_balance().await.unwrap();
    println!("  ✓ Cash register balance: {}", cash_balance);
    
    println!("\nPhase 7: Final Verification");
    
    // Verify all users
    let all_users = user_manager.get_all_users().await.unwrap();
    println!("  Total users: {}", all_users.len());
    
    // Verify all beverages
    let all_beverages = stock_manager.get_all_beverages().await.unwrap();
    println!("  Total beverages: {}", all_beverages.len());
    
    println!("\n✅ Complete end-to-end workflow test passed!");
}
