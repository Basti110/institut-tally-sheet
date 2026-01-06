//! Property-based tests for the pricing manager service
//!
//! Tests for:
//! - Property 7: Pricing Configuration Consistency (Requirements 6.1, 6.2, 6.3, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12)

#[cfg(test)]
mod tests {
    use crate::{
        AdminService, UserManager, StockManager, PricingManager, CreateUserRequest,
        database::create_test_database,
    };
    use proptest::prelude::*;
    use std::sync::Arc;
    use tokio_test;
    use rust_decimal::Decimal;

    // Reduce test cases for faster execution
    const PROPTEST_CASES: u32 = 10;

    /// Creates a test database and pricing manager for testing
    async fn create_test_pricing_manager() -> (PricingManager, AdminService, UserManager, StockManager) {
        let db = create_test_database().await.expect("Failed to create test database");
        let db_arc = Arc::new(db);
        
        let user_manager = UserManager::new(db_arc.clone());
        let user_manager_arc = Arc::new(user_manager);
        
        let stock_manager = StockManager::new(db_arc.clone());
        let stock_manager_arc = Arc::new(stock_manager);
        
        let admin_service = AdminService::new(
            db_arc.clone(), 
            user_manager_arc.clone(), 
            stock_manager_arc.clone()
        );
        let admin_service_arc = Arc::new(admin_service);
        
        let pricing_manager = PricingManager::new(
            db_arc.clone(),
            stock_manager_arc.clone(),
            admin_service_arc.clone(),
        );
        
        let user_manager_for_tests = UserManager::new(db_arc.clone());
        let stock_manager_for_tests = StockManager::new(db_arc.clone());
        let admin_service_for_tests = AdminService::new(
            db_arc.clone(),
            Arc::new(UserManager::new(db_arc.clone())),
            Arc::new(StockManager::new(db_arc.clone())),
        );
        
        (pricing_manager, admin_service_for_tests, user_manager_for_tests, stock_manager_for_tests)
    }

    /// Creates an admin user for testing
    async fn create_admin_user(user_manager: &UserManager, prefix: &str) -> crate::User {
        let admin_req = CreateUserRequest {
            name: format!("{}admin_{}", prefix, uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>()),
            email: format!("{}admin_{}@test.com", prefix, uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>()),
            fantasy_name: "Test Admin".to_string(),
            password: "testpassword123".to_string(),
            nfc_identifiers: vec![],
        };
        let admin = user_manager.create_user(admin_req).await.expect("Admin creation should succeed");
        
        // First user is automatically admin, otherwise elevate using master admin
        if !admin.is_admin {
            let master_admin = user_manager.get_master_admin().await
                .expect("Getting master admin should succeed")
                .expect("Master admin should exist");
            user_manager.elevate_to_admin(admin.id, master_admin.id).await
                .expect("Admin elevation should succeed");
        }
        
        user_manager.get_user_by_id(admin.id).await.expect("Admin retrieval should succeed")
    }

    /// Generate valid tick costs (positive decimals between 0.1 and 10.0)
    fn valid_tick_cost_strategy() -> impl Strategy<Value = Decimal> {
        (10i64..1000i64).prop_map(|x| Decimal::new(x, 2)) // 0.10 to 10.00
    }

    /// Generate valid beverage prices in ticks (positive decimals between 0.5 and 20.0)
    fn valid_beverage_price_strategy() -> impl Strategy<Value = Decimal> {
        (50i64..2000i64).prop_map(|x| Decimal::new(x, 2)) // 0.50 to 20.00
    }

    /// Generate valid case prices (positive decimals between 5.0 and 50.0)
    fn valid_case_price_strategy() -> impl Strategy<Value = Decimal> {
        (500i64..5000i64).prop_map(|x| Decimal::new(x, 2)) // 5.00 to 50.00
    }

    /// Generate valid bottles per case (between 6 and 24)
    fn valid_bottles_per_case_strategy() -> impl Strategy<Value = i32> {
        6i32..24i32
    }

    /// Generate valid delivery cost amounts (positive decimals between 1.0 and 100.0)
    fn valid_delivery_cost_strategy() -> impl Strategy<Value = Decimal> {
        (100i64..10000i64).prop_map(|x| Decimal::new(x, 2)) // 1.00 to 100.00
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(PROPTEST_CASES))]
        
        /// **Feature: bar-tally-system, Property 7: Pricing Configuration Consistency**
        /// **Validates: Requirements 6.1, 6.2, 6.3, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 6.12**
        /// 
        /// For any tick cost change by admin users, the system should apply new pricing to 
        /// future transactions while maintaining historical pricing for existing balances.
        /// For any case price entry, the system should correctly calculate bottle cost and 
        /// apply it to profit calculations. For any beverage price change, the system should 
        /// create a price history entry and store the exact price at transaction time.
        #[test]
        fn property_pricing_configuration_consistency(
            tick_cost_eur in valid_tick_cost_strategy(),
            beverage_price_ticks in valid_beverage_price_strategy(),
            case_price in valid_case_price_strategy(),
            bottles_per_case in valid_bottles_per_case_strategy(),
            new_beverage_price_ticks in valid_beverage_price_strategy(),
        ) {
            tokio_test::block_on(async {
                let (pricing_manager, _admin_service, user_manager, stock_manager) = 
                    create_test_pricing_manager().await;
                let admin = create_admin_user(&user_manager, "pricing_").await;

                // Test 6.1: Set configurable cost per tick in real currency
                let set_tick_cost_result = pricing_manager.set_tick_cost_eur(admin.id, tick_cost_eur).await;
                prop_assert!(set_tick_cost_result.is_ok(), 
                    "Setting tick cost should succeed: {:?}", set_tick_cost_result.err());

                // Verify tick cost was set correctly
                let retrieved_tick_cost = pricing_manager.get_tick_cost_eur().await;
                prop_assert!(retrieved_tick_cost.is_ok(), 
                    "Getting tick cost should succeed: {:?}", retrieved_tick_cost.err());
                prop_assert_eq!(retrieved_tick_cost.unwrap(), tick_cost_eur, 
                    "Retrieved tick cost should match set value");

                // Create a beverage for testing
                let beverage_name = format!("PricingBev_{}", uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>());
                let beverage = stock_manager.add_beverage_type(
                    &beverage_name,
                    beverage_price_ticks,
                    None,
                    admin.id,
                ).await.expect("Beverage creation should succeed");

                // Test 6.6, 6.7, 6.8: Add stock with case pricing
                let add_stock_result = stock_manager.add_stock_with_pricing(
                    beverage.id,
                    bottles_per_case, // Add one case worth of bottles
                    case_price,
                    bottles_per_case,
                    admin.id,
                ).await;
                prop_assert!(add_stock_result.is_ok(), 
                    "Adding stock with pricing should succeed: {:?}", add_stock_result.err());

                // Verify bottle cost calculation (6.7)
                let expected_bottle_cost = case_price / Decimal::from(bottles_per_case);
                let updated_beverage = stock_manager.get_beverage_by_id(beverage.id).await
                    .expect("Getting beverage should succeed");
                prop_assert!(updated_beverage.current_bottle_cost.is_some(), 
                    "Beverage should have bottle cost after stock addition");
                
                let actual_bottle_cost = updated_beverage.current_bottle_cost.unwrap();
                let cost_diff = (actual_bottle_cost - expected_bottle_cost).abs();
                prop_assert!(cost_diff < Decimal::new(1, 4), 
                    "Bottle cost should be correctly calculated: expected {}, got {}", 
                    expected_bottle_cost, actual_bottle_cost);

                // Test 6.9, 6.10: Update beverage price with history tracking
                let price_change_result = pricing_manager.update_beverage_price(
                    admin.id,
                    beverage.id,
                    new_beverage_price_ticks,
                ).await;
                prop_assert!(price_change_result.is_ok(), 
                    "Updating beverage price should succeed: {:?}", price_change_result.err());
                
                let price_change = price_change_result.unwrap();
                prop_assert_eq!(price_change.old_price_ticks, Some(beverage_price_ticks), 
                    "Price change should record old price");
                prop_assert_eq!(price_change.new_price_ticks, new_beverage_price_ticks, 
                    "Price change should record new price");

                // Verify price history was created (6.9)
                let price_history = pricing_manager.get_price_history(beverage.id).await;
                prop_assert!(price_history.is_ok(), 
                    "Getting price history should succeed: {:?}", price_history.err());
                let price_history = price_history.unwrap();
                prop_assert!(!price_history.is_empty(), 
                    "Price history should not be empty after price change");

                // Verify cost history was created (6.9)
                let cost_history = pricing_manager.get_cost_history(beverage.id).await;
                prop_assert!(cost_history.is_ok(), 
                    "Getting cost history should succeed: {:?}", cost_history.err());
                let cost_history = cost_history.unwrap();
                prop_assert!(!cost_history.is_empty(), 
                    "Cost history should not be empty after stock addition");

                // Test 6.5: Calculate profit margin
                let profit_analysis = pricing_manager.calculate_beverage_profit(beverage.id).await;
                prop_assert!(profit_analysis.is_ok(), 
                    "Calculating profit should succeed: {:?}", profit_analysis.err());
                let profit_analysis = profit_analysis.unwrap();
                
                // Verify profit margin calculation
                prop_assert!(profit_analysis.cost_per_bottle_eur.is_some(), 
                    "Profit analysis should include cost per bottle");
                prop_assert!(profit_analysis.profit_margin_eur.is_some(), 
                    "Profit analysis should include profit margin");
                
                // Verify selling price in EUR is correctly calculated
                let expected_selling_price_eur = new_beverage_price_ticks * tick_cost_eur;
                let price_diff = (profit_analysis.selling_price_eur - expected_selling_price_eur).abs();
                prop_assert!(price_diff < Decimal::new(1, 4), 
                    "Selling price EUR should be correctly calculated: expected {}, got {}", 
                    expected_selling_price_eur, profit_analysis.selling_price_eur);

                // Test 6.3: Get historical price at a specific time
                let now = chrono::Utc::now();
                let historical_price = pricing_manager.get_historical_price(beverage.id, now).await;
                prop_assert!(historical_price.is_ok(), 
                    "Getting historical price should succeed: {:?}", historical_price.err());
                let (tick_price, eur_price) = historical_price.unwrap();
                prop_assert_eq!(tick_price, new_beverage_price_ticks, 
                    "Historical tick price should match current price");
                
                let expected_eur_price = new_beverage_price_ticks * tick_cost_eur;
                let eur_diff = (eur_price - expected_eur_price).abs();
                prop_assert!(eur_diff < Decimal::new(1, 4), 
                    "Historical EUR price should be correctly calculated");

                // Test pricing config retrieval
                let pricing_config = pricing_manager.get_pricing_config().await;
                prop_assert!(pricing_config.is_ok(), 
                    "Getting pricing config should succeed: {:?}", pricing_config.err());
                let pricing_config = pricing_config.unwrap();
                prop_assert_eq!(pricing_config.tick_cost_eur, tick_cost_eur, 
                    "Pricing config should have correct tick cost");

                Ok(())
            });
        }

        /// Test delivery cost tracking (Requirement 6.4)
        #[test]
        fn property_delivery_cost_tracking(
            delivery_amount in valid_delivery_cost_strategy(),
        ) {
            tokio_test::block_on(async {
                let (pricing_manager, _admin_service, user_manager, stock_manager) = 
                    create_test_pricing_manager().await;
                let admin = create_admin_user(&user_manager, "delivery_").await;

                // Create a beverage for testing
                let beverage_name = format!("DeliveryBev_{}", uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>());
                let beverage = stock_manager.add_beverage_type(
                    &beverage_name,
                    Decimal::from(2),
                    None,
                    admin.id,
                ).await.expect("Beverage creation should succeed");

                // Record delivery cost for specific beverage
                let description = format!("Delivery for {}", beverage_name);
                let delivery_result = pricing_manager.record_delivery_cost(
                    admin.id,
                    Some(beverage.id),
                    &description,
                    delivery_amount,
                ).await;
                prop_assert!(delivery_result.is_ok(), 
                    "Recording delivery cost should succeed: {:?}", delivery_result.err());
                let delivery_cost = delivery_result.unwrap();
                prop_assert_eq!(delivery_cost.amount_eur, delivery_amount, 
                    "Delivery cost amount should match");
                prop_assert_eq!(delivery_cost.beverage_id, Some(beverage.id), 
                    "Delivery cost should be linked to beverage");

                // Record general delivery cost (not tied to specific beverage)
                let general_delivery_result = pricing_manager.record_delivery_cost(
                    admin.id,
                    None,
                    "General delivery expense",
                    delivery_amount,
                ).await;
                prop_assert!(general_delivery_result.is_ok(), 
                    "Recording general delivery cost should succeed: {:?}", general_delivery_result.err());

                // Get delivery costs for specific beverage
                let beverage_costs = pricing_manager.get_delivery_costs(
                    Some(beverage.id),
                    None,
                    None,
                ).await;
                prop_assert!(beverage_costs.is_ok(), 
                    "Getting beverage delivery costs should succeed: {:?}", beverage_costs.err());
                let beverage_costs = beverage_costs.unwrap();
                prop_assert!(!beverage_costs.is_empty(), 
                    "Should have delivery costs for beverage");
                prop_assert!(beverage_costs.iter().all(|c| c.beverage_id == Some(beverage.id)), 
                    "All costs should be for the specified beverage");

                // Get all delivery costs
                let all_costs = pricing_manager.get_delivery_costs(None, None, None).await;
                prop_assert!(all_costs.is_ok(), 
                    "Getting all delivery costs should succeed: {:?}", all_costs.err());
                let all_costs = all_costs.unwrap();
                prop_assert!(all_costs.len() >= 2, 
                    "Should have at least 2 delivery costs");

                // Get total delivery costs
                let total_costs = pricing_manager.get_total_delivery_costs(None, None).await;
                prop_assert!(total_costs.is_ok(), 
                    "Getting total delivery costs should succeed: {:?}", total_costs.err());
                let total_costs = total_costs.unwrap();
                prop_assert!(total_costs >= delivery_amount * Decimal::from(2), 
                    "Total costs should be at least sum of recorded costs");

                Ok(())
            });
        }

        /// Test that all beverages profit calculation works
        #[test]
        fn property_all_beverages_profit_calculation(
            tick_cost_eur in valid_tick_cost_strategy(),
            case_price in valid_case_price_strategy(),
            bottles_per_case in valid_bottles_per_case_strategy(),
        ) {
            tokio_test::block_on(async {
                let (pricing_manager, _admin_service, user_manager, stock_manager) = 
                    create_test_pricing_manager().await;
                let admin = create_admin_user(&user_manager, "allprofit_").await;

                // Set tick cost
                pricing_manager.set_tick_cost_eur(admin.id, tick_cost_eur).await
                    .expect("Setting tick cost should succeed");

                // Create multiple beverages with different prices
                for i in 0..3 {
                    let beverage_name = format!("ProfitBev{}_{}", i, uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>());
                    let price = Decimal::from(i + 1) * Decimal::new(50, 2); // 0.50, 1.00, 1.50
                    let beverage = stock_manager.add_beverage_type(
                        &beverage_name,
                        price,
                        None,
                        admin.id,
                    ).await.expect("Beverage creation should succeed");

                    // Add stock with pricing
                    stock_manager.add_stock_with_pricing(
                        beverage.id,
                        bottles_per_case,
                        case_price,
                        bottles_per_case,
                        admin.id,
                    ).await.expect("Adding stock should succeed");
                }

                // Calculate profit for all beverages
                let all_profits = pricing_manager.calculate_all_beverage_profits().await;
                prop_assert!(all_profits.is_ok(), 
                    "Calculating all profits should succeed: {:?}", all_profits.err());
                let all_profits = all_profits.unwrap();
                prop_assert!(all_profits.len() >= 3, 
                    "Should have profit analysis for at least 3 beverages");

                // Verify each profit analysis has required fields
                for profit in &all_profits {
                    prop_assert!(!profit.beverage_name.is_empty(), 
                        "Profit analysis should have beverage name");
                    prop_assert!(profit.selling_price_ticks > Decimal::ZERO, 
                        "Selling price should be positive");
                    prop_assert!(profit.selling_price_eur > Decimal::ZERO, 
                        "Selling price EUR should be positive");
                }

                Ok(())
            });
        }

        /// Test price change history retrieval
        #[test]
        fn property_price_change_history(
            initial_price in valid_beverage_price_strategy(),
            new_price in valid_beverage_price_strategy(),
        ) {
            tokio_test::block_on(async {
                let (pricing_manager, _admin_service, user_manager, stock_manager) = 
                    create_test_pricing_manager().await;
                let admin = create_admin_user(&user_manager, "history_").await;

                // Create a beverage
                let beverage_name = format!("HistoryBev_{}", uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>());
                let beverage = stock_manager.add_beverage_type(
                    &beverage_name,
                    initial_price,
                    None,
                    admin.id,
                ).await.expect("Beverage creation should succeed");

                // Change price
                pricing_manager.update_beverage_price(admin.id, beverage.id, new_price).await
                    .expect("Price update should succeed");

                // Get all price changes
                let all_changes = pricing_manager.get_all_price_changes(None, None).await;
                prop_assert!(all_changes.is_ok(), 
                    "Getting all price changes should succeed: {:?}", all_changes.err());
                let all_changes = all_changes.unwrap();
                
                // Should have at least one price change for our beverage
                let our_changes: Vec<_> = all_changes.iter()
                    .filter(|c| c.beverage_id == beverage.id)
                    .collect();
                prop_assert!(!our_changes.is_empty(), 
                    "Should have price changes for our beverage");

                Ok(())
            });
        }
    }
}
