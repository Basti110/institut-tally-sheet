//! Property-based tests for the payment processing service

#[cfg(test)]
mod tests {
    use crate::{PaymentProcessor, UserManager, CreateUserRequest, PaymentMethod, database::create_test_database};
    use proptest::prelude::*;
    use std::sync::Arc;
    use tokio_test;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    /// Creates a test database and payment processor for testing
    async fn create_test_payment_processor() -> (PaymentProcessor, UserManager) {
        let db = create_test_database().await.expect("Failed to create test database");
        let db_arc = Arc::new(db);
        let user_manager = UserManager::new(db_arc.clone());
        let user_manager_arc = Arc::new(user_manager);
        let payment_processor = PaymentProcessor::new(db_arc, user_manager_arc.clone());
        
        // Create default prepaid cards
        payment_processor.create_default_prepaid_cards().await.expect("Failed to create default prepaid cards");
        
        // Return the payment processor and a new UserManager instance for testing
        let user_manager_for_tests = UserManager::new(payment_processor.db.clone());
        (payment_processor, user_manager_for_tests)
    }

    /// Generate valid user names (1-100 characters, non-empty when trimmed)
    fn valid_name_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9 ]{1,100}")
            .unwrap()
            .prop_filter("Name must not be empty when trimmed", |s| !s.trim().is_empty())
    }

    /// Generate valid email addresses
    fn valid_email_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9]{1,20}@[a-zA-Z0-9]{1,20}\\.[a-zA-Z]{2,5}")
            .unwrap()
    }

    /// Generate valid passwords (at least 8 characters)
    fn valid_password_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9!@#$%^&*]{8,50}")
            .unwrap()
    }

    /// Generate positive payment amounts (0.01 to 1000.00)
    fn positive_amount_strategy() -> impl Strategy<Value = Decimal> {
        (1u64..100000u64).prop_map(|cents| Decimal::new(cents as i64, 2))
    }

    /// Creates a valid CreateUserRequest for testing
    fn create_user_request_strategy() -> impl Strategy<Value = CreateUserRequest> {
        (
            valid_name_strategy(),
            valid_email_strategy(),
            valid_name_strategy(),
            valid_password_strategy(),
        ).prop_map(|(name, email, fantasy_name, password)| {
            CreateUserRequest {
                name,
                email,
                fantasy_name,
                password,
                nfc_identifiers: vec![], // Empty to avoid conflicts
            }
        })
    }

    proptest! {
        /// **Feature: bar-tally-system, Property 6: Payment Processing Correctness**
        /// **Validates: Requirements 5.2, 5.3, 5.4, 5.6, 5.7, 5.8**
        /// 
        /// For any successful payment (cash, PayPal, or prepaid card), the system should 
        /// increase the user's tick balance by the appropriate amount (including bonus ticks 
        /// for prepaid cards) and create a permanent transaction record.
        #[test]
        fn property_payment_processing_correctness(
            user_request in create_user_request_strategy(),
            admin_request in create_user_request_strategy(),
            payment_amount in positive_amount_strategy(),
            payment_method in prop::sample::select(vec![PaymentMethod::PayPal, PaymentMethod::Cash]),
        ) {
            tokio_test::block_on(async {
                let (payment_processor, user_manager) = create_test_payment_processor().await;

                // Create a regular user
                let mut user_req = user_request;
                user_req.name = format!("user_{}", user_req.name);
                user_req.email = format!("user_{}", user_req.email);
                let user = user_manager.create_user(user_req).await;
                prop_assert!(user.is_ok(), "User creation should succeed");
                let user = user.unwrap();

                // Get initial balance
                let initial_balance = user.tick_balance;

                // Create admin user for cash payments
                let mut admin_req = admin_request;
                admin_req.name = format!("admin_{}", admin_req.name);
                admin_req.email = format!("admin_{}", admin_req.email);
                let admin = user_manager.create_user(admin_req).await;
                prop_assert!(admin.is_ok(), "Admin creation should succeed");
                let admin = admin.unwrap();

                // Process payment based on method
                let payment_result = match payment_method {
                    PaymentMethod::PayPal => {
                        payment_processor.process_paypal_payment(user.id, payment_amount).await
                    },
                    PaymentMethod::Cash => {
                        payment_processor.process_cash_payment(user.id, payment_amount, admin.id).await
                    },
                    PaymentMethod::PrepaidCard => {
                        // This case is handled in the prepaid card test
                        return Ok(());
                    }
                };

                prop_assert!(payment_result.is_ok(), "Payment processing should succeed");
                let payment = payment_result.unwrap();

                // Verify payment record properties
                prop_assert_eq!(payment.user_id, user.id, "Payment should be associated with correct user");
                prop_assert_eq!(payment.payment_method, payment_method, "Payment method should match");
                prop_assert_eq!(payment.amount, payment_amount, "Payment amount should match");
                prop_assert_eq!(payment.tick_amount, payment_amount, "Tick amount should equal payment amount (1:1 ratio)");

                // Verify user's balance was updated correctly
                let updated_user = user_manager.get_user_by_id(user.id).await;
                prop_assert!(updated_user.is_ok(), "User retrieval should succeed");
                let updated_user = updated_user.unwrap();
                
                let expected_balance = initial_balance + payment_amount;
                prop_assert_eq!(updated_user.tick_balance, expected_balance, 
                    "User balance should be increased by payment amount");

                // Verify payment method specific properties
                match payment_method {
                    PaymentMethod::PayPal => {
                        prop_assert!(payment.external_transaction_id.is_some(), 
                            "PayPal payments should have external transaction ID");
                    },
                    PaymentMethod::Cash => {
                        // Cash payments don't have external transaction ID but should be processed
                        prop_assert!(payment.external_transaction_id.is_none(), 
                            "Cash payments should not have external transaction ID");
                    },
                    _ => {}
                }

                Ok(())
            });
        }

        /// **Feature: bar-tally-system, Property 23: Prepaid Card Bonus Calculation**
        /// **Validates: Requirements 5.6, 5.7, 5.8, 5.9**
        /// 
        /// For any prepaid card purchase, the system should credit the user with the correct 
        /// bonus amount (e.g., 11 ticks for a 10-tick card) and record the transaction with 
        /// the correct payment and bonus amounts.
        #[test]
        fn property_prepaid_card_bonus_calculation(
            user_request in create_user_request_strategy(),
        ) {
            tokio_test::block_on(async {
                let (payment_processor, user_manager) = create_test_payment_processor().await;

                // Create a user
                let mut user_req = user_request;
                user_req.name = format!("carduser_{}", user_req.name);
                user_req.email = format!("carduser_{}", user_req.email);
                let user = user_manager.create_user(user_req).await;
                prop_assert!(user.is_ok(), "User creation should succeed");
                let user = user.unwrap();

                // Get initial balance
                let initial_balance = user.tick_balance;

                // Get available prepaid cards
                let cards = payment_processor.get_available_prepaid_cards().await;
                prop_assert!(cards.is_ok(), "Getting prepaid cards should succeed");
                let cards = cards.unwrap();
                prop_assert!(!cards.is_empty(), "There should be available prepaid cards");

                // Test each prepaid card
                for card in cards {
                    // Purchase the prepaid card
                    let payment_result = payment_processor.purchase_prepaid_card(
                        user.id, 
                        card.id, 
                        PaymentMethod::PayPal
                    ).await;

                    prop_assert!(payment_result.is_ok(), "Prepaid card purchase should succeed");
                    let payment = payment_result.unwrap();

                    // Verify payment properties
                    prop_assert_eq!(payment.user_id, user.id, "Payment should be for correct user");
                    prop_assert_eq!(payment.payment_method, PaymentMethod::PrepaidCard, "Payment method should be PrepaidCard");
                    prop_assert_eq!(payment.amount, card.cost_ticks, "Payment amount should equal card cost");
                    prop_assert_eq!(payment.tick_amount, card.bonus_ticks, "Tick amount should equal bonus ticks");

                    // Verify user balance was updated with bonus ticks
                    let updated_user = user_manager.get_user_by_id(user.id).await;
                    prop_assert!(updated_user.is_ok(), "User retrieval should succeed");
                    let updated_user = updated_user.unwrap();

                    let expected_balance = initial_balance + card.bonus_ticks;
                    prop_assert_eq!(updated_user.tick_balance, expected_balance,
                        "User balance should be increased by bonus ticks amount");

                    // Verify bonus calculation is correct (bonus should be greater than cost)
                    prop_assert!(card.bonus_ticks > card.cost_ticks, 
                        "Bonus ticks should be greater than cost ticks");

                    // Calculate actual bonus
                    let actual_bonus = card.bonus_ticks - card.cost_ticks;
                    prop_assert!(actual_bonus > Decimal::ZERO, "Actual bonus should be positive");

                    // For the default cards, verify specific bonus amounts
                    match card.name.as_str() {
                        "10er Karte" => {
                            prop_assert_eq!(card.cost_ticks, Decimal::from(10), "10er Karte should cost 10 ticks");
                            prop_assert_eq!(card.bonus_ticks, Decimal::from(11), "10er Karte should give 11 ticks");
                            prop_assert_eq!(actual_bonus, Decimal::from(1), "10er Karte should have 1 tick bonus");
                        },
                        "20er Karte" => {
                            prop_assert_eq!(card.cost_ticks, Decimal::from(20), "20er Karte should cost 20 ticks");
                            prop_assert_eq!(card.bonus_ticks, Decimal::from(22), "20er Karte should give 22 ticks");
                            prop_assert_eq!(actual_bonus, Decimal::from(2), "20er Karte should have 2 tick bonus");
                        },
                        "50er Karte" => {
                            prop_assert_eq!(card.cost_ticks, Decimal::from(50), "50er Karte should cost 50 ticks");
                            prop_assert_eq!(card.bonus_ticks, Decimal::from(55), "50er Karte should give 55 ticks");
                            prop_assert_eq!(actual_bonus, Decimal::from(5), "50er Karte should have 5 tick bonus");
                        },
                        _ => {
                            // For any other cards, just verify bonus is positive
                            prop_assert!(actual_bonus > Decimal::ZERO, "Any prepaid card should have positive bonus");
                        }
                    }

                    // Reset user balance for next card test
                    let balance_reset = user_manager.update_tick_balance(user.id, -card.bonus_ticks).await;
                    prop_assert!(balance_reset.is_ok(), "Balance reset should succeed");
                }

                Ok(())
            });
        }

        /// Test that invalid payment amounts are rejected
        #[test]
        fn property_invalid_payment_amounts_rejected(
            user_request in create_user_request_strategy(),
            admin_request in create_user_request_strategy(),
            invalid_amount in prop::sample::select(vec![Decimal::ZERO, Decimal::from(-1), Decimal::from(-100)]),
        ) {
            tokio_test::block_on(async {
                let (payment_processor, user_manager) = create_test_payment_processor().await;

                // Create users
                let mut user_req = user_request;
                user_req.name = format!("invaliduser_{}", user_req.name);
                user_req.email = format!("invaliduser_{}", user_req.email);
                let user = user_manager.create_user(user_req).await;
                prop_assert!(user.is_ok(), "User creation should succeed");
                let user = user.unwrap();

                let mut admin_req = admin_request;
                admin_req.name = format!("invalidadmin_{}", admin_req.name);
                admin_req.email = format!("invalidadmin_{}", admin_req.email);
                let admin = user_manager.create_user(admin_req).await;
                prop_assert!(admin.is_ok(), "Admin creation should succeed");
                let admin = admin.unwrap();

                // Test PayPal payment with invalid amount
                let paypal_result = payment_processor.process_paypal_payment(user.id, invalid_amount).await;
                prop_assert!(paypal_result.is_err(), "PayPal payment with invalid amount should fail");

                // Test cash payment with invalid amount
                let cash_result = payment_processor.process_cash_payment(user.id, invalid_amount, admin.id).await;
                prop_assert!(cash_result.is_err(), "Cash payment with invalid amount should fail");

                Ok(())
            });
        }

        /// Test that non-admin users cannot process cash payments
        #[test]
        fn property_non_admin_cash_payment_rejected(
            user_request in create_user_request_strategy(),
            non_admin_request in create_user_request_strategy(),
            payment_amount in positive_amount_strategy(),
        ) {
            tokio_test::block_on(async {
                let (payment_processor, user_manager) = create_test_payment_processor().await;

                // Create regular user
                let mut user_req = user_request;
                user_req.name = format!("cashuser_{}", user_req.name);
                user_req.email = format!("cashuser_{}", user_req.email);
                let user = user_manager.create_user(user_req).await;
                prop_assert!(user.is_ok(), "User creation should succeed");
                let user = user.unwrap();

                // Create non-admin user
                let mut non_admin_req = non_admin_request;
                non_admin_req.name = format!("nonadmin_{}", non_admin_req.name);
                non_admin_req.email = format!("nonadmin_{}", non_admin_req.email);
                let non_admin = user_manager.create_user(non_admin_req).await;
                prop_assert!(non_admin.is_ok(), "Non-admin creation should succeed");
                let non_admin = non_admin.unwrap();

                // Verify non-admin user is not admin
                prop_assert!(!non_admin.is_admin, "Non-admin user should not be admin");

                // Attempt cash payment with non-admin user
                let cash_result = payment_processor.process_cash_payment(user.id, payment_amount, non_admin.id).await;
                prop_assert!(cash_result.is_err(), "Cash payment by non-admin should fail");

                Ok(())
            });
        }
    }
}