//! Property-based tests for the cash management service

#[cfg(test)]
mod tests {
    use crate::{
        CashManager, UserManager, CreateUserRequest, CashWithdrawalRequest, CashAdjustmentRequest,
        database::create_test_database,
    };
    use proptest::prelude::*;
    use std::sync::Arc;
    use tokio_test;
    use rust_decimal::Decimal;

    // Reduce test cases for faster execution
    const PROPTEST_CASES: u32 = 10;

    /// Creates a test database and cash manager for testing
    async fn create_test_cash_manager() -> (CashManager, UserManager) {
        let db = create_test_database().await.expect("Failed to create test database");
        let db_arc = Arc::new(db);
        let user_manager = UserManager::new(db_arc.clone());
        let user_manager_arc = Arc::new(user_manager);
        let cash_manager = CashManager::new(db_arc.clone(), user_manager_arc);
        
        let user_manager_for_tests = UserManager::new(cash_manager.db.clone());
        (cash_manager, user_manager_for_tests)
    }

    /// Generate valid user names (1-100 characters, non-empty when trimmed)
    fn valid_name_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9]{1,20}")
            .unwrap()
            .prop_filter("Name must not be empty when trimmed", |s| !s.trim().is_empty())
    }

    /// Generate valid email addresses
    fn valid_email_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9]{1,10}@[a-zA-Z0-9]{1,10}\\.[a-zA-Z]{2,3}")
            .unwrap()
    }

    /// Generate valid passwords (at least 8 characters)
    fn valid_password_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9]{8,20}")
            .unwrap()
    }

    /// Generate positive cash amounts (0.01 to 1000.00)
    fn positive_amount_strategy() -> impl Strategy<Value = Decimal> {
        (1u64..100000u64).prop_map(|cents| Decimal::new(cents as i64, 2))
    }

    /// Generate valid descriptions
    fn valid_description_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9 ]{5,50}")
            .unwrap()
            .prop_filter("Description must not be empty", |s| !s.trim().is_empty())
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
                nfc_identifiers: vec![],
            }
        })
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
            // Get master admin to elevate this user
            let master_admin = user_manager.get_master_admin().await
                .expect("Getting master admin should succeed")
                .expect("Master admin should exist");
            user_manager.elevate_to_admin(admin.id, master_admin.id).await
                .expect("Admin elevation should succeed");
        }
        
        user_manager.get_user_by_id(admin.id).await.expect("Admin retrieval should succeed")
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(PROPTEST_CASES))]
        /// **Feature: bar-tally-system, Property 16: Cash Balance Accuracy**
        /// **Validates: Requirements 12.1, 12.2, 12.3**
        /// 
        /// For any cash transaction (payment or withdrawal), the system should maintain 
        /// an accurate running cash balance and properly record all cash movements with 
        /// admin documentation.
        #[test]
        fn property_cash_balance_accuracy(
            initial_amount in positive_amount_strategy(),
            receipt_amounts in prop::collection::vec(positive_amount_strategy(), 1..3),
            withdrawal_descriptions in prop::collection::vec(valid_description_strategy(), 1..2),
        ) {
            tokio_test::block_on(async {
                let (cash_manager, user_manager) = create_test_cash_manager().await;
                let admin = create_admin_user(&user_manager, "balance_").await;

                // Set initial balance
                let initial_result = cash_manager.set_initial_balance(admin.id, initial_amount).await;
                prop_assert!(initial_result.is_ok(), "Setting initial balance should succeed");
                let initial_movement = initial_result.unwrap();
                
                // Verify initial balance
                prop_assert_eq!(initial_movement.balance_before, Decimal::ZERO, 
                    "Initial balance_before should be zero");
                prop_assert_eq!(initial_movement.balance_after, initial_amount, 
                    "Initial balance_after should equal initial amount");

                let mut expected_balance = initial_amount;

                // Record receipts and verify balance after each
                for (i, amount) in receipt_amounts.iter().enumerate() {
                    let receipt_result = cash_manager.record_receipt(
                        admin.id, 
                        *amount, 
                        format!("Test receipt {}", i)
                    ).await;
                    prop_assert!(receipt_result.is_ok(), "Recording receipt should succeed");
                    let receipt = receipt_result.unwrap();

                    // Verify receipt properties
                    prop_assert_eq!(receipt.balance_before, expected_balance, 
                        "Receipt balance_before should match expected");
                    expected_balance += *amount;
                    prop_assert_eq!(receipt.balance_after, expected_balance, 
                        "Receipt balance_after should match expected");
                    prop_assert_eq!(receipt.amount, *amount, 
                        "Receipt amount should match input");

                    // Verify current balance matches
                    let current_balance = cash_manager.get_current_balance().await;
                    prop_assert!(current_balance.is_ok(), "Getting current balance should succeed");
                    prop_assert_eq!(current_balance.unwrap(), expected_balance, 
                        "Current balance should match expected after receipt");
                }

                // Record withdrawals (only if we have enough balance)
                for description in withdrawal_descriptions.iter() {
                    // Calculate a safe withdrawal amount (10% of current balance)
                    let withdrawal_amount = expected_balance / Decimal::from(10);
                    if withdrawal_amount > Decimal::ZERO {
                        let withdrawal_result = cash_manager.record_withdrawal(
                            admin.id,
                            CashWithdrawalRequest {
                                amount: withdrawal_amount,
                                description: description.clone(),
                            }
                        ).await;
                        prop_assert!(withdrawal_result.is_ok(), "Recording withdrawal should succeed");
                        let withdrawal = withdrawal_result.unwrap();

                        // Verify withdrawal properties
                        prop_assert_eq!(withdrawal.balance_before, expected_balance, 
                            "Withdrawal balance_before should match expected");
                        expected_balance -= withdrawal_amount;
                        prop_assert_eq!(withdrawal.balance_after, expected_balance, 
                            "Withdrawal balance_after should match expected");
                        // Withdrawals are stored as negative amounts
                        prop_assert_eq!(withdrawal.amount, -withdrawal_amount, 
                            "Withdrawal amount should be negative");

                        // Verify current balance matches
                        let current_balance = cash_manager.get_current_balance().await;
                        prop_assert!(current_balance.is_ok(), "Getting current balance should succeed");
                        prop_assert_eq!(current_balance.unwrap(), expected_balance, 
                            "Current balance should match expected after withdrawal");
                    }
                }

                // Final balance verification
                let final_balance = cash_manager.get_current_balance().await;
                prop_assert!(final_balance.is_ok(), "Getting final balance should succeed");
                prop_assert_eq!(final_balance.unwrap(), expected_balance, 
                    "Final balance should match expected");

                Ok(())
            });
        }


        /// Test that non-admin users cannot perform cash operations
        #[test]
        fn property_non_admin_cash_operations_rejected(
            user_request in create_user_request_strategy(),
            amount in positive_amount_strategy(),
            description in valid_description_strategy(),
        ) {
            tokio_test::block_on(async {
                let (cash_manager, user_manager) = create_test_cash_manager().await;

                // Create a non-admin user
                let mut user_req = user_request;
                user_req.name = format!("nonadmin_{}", user_req.name);
                user_req.email = format!("nonadmin_{}", user_req.email);
                let user = user_manager.create_user(user_req).await;
                prop_assert!(user.is_ok(), "User creation should succeed");
                let user = user.unwrap();
                prop_assert!(!user.is_admin, "User should not be admin");

                // Attempt to set initial balance (should fail)
                let initial_result = cash_manager.set_initial_balance(user.id, amount).await;
                prop_assert!(initial_result.is_err(), "Non-admin should not be able to set initial balance");

                // Attempt to record receipt (should fail)
                let receipt_result = cash_manager.record_receipt(user.id, amount, description.clone()).await;
                prop_assert!(receipt_result.is_err(), "Non-admin should not be able to record receipt");

                // Attempt to record withdrawal (should fail)
                let withdrawal_result = cash_manager.record_withdrawal(
                    user.id,
                    CashWithdrawalRequest {
                        amount,
                        description: description.clone(),
                    }
                ).await;
                prop_assert!(withdrawal_result.is_err(), "Non-admin should not be able to record withdrawal");

                // Attempt to record adjustment (should fail)
                let adjustment_result = cash_manager.record_adjustment(
                    user.id,
                    CashAdjustmentRequest {
                        amount,
                        description,
                    }
                ).await;
                prop_assert!(adjustment_result.is_err(), "Non-admin should not be able to record adjustment");

                Ok(())
            });
        }

        /// Test that withdrawals exceeding balance are rejected
        #[test]
        fn property_withdrawal_exceeding_balance_rejected(
            initial_amount in positive_amount_strategy(),
        ) {
            tokio_test::block_on(async {
                let (cash_manager, user_manager) = create_test_cash_manager().await;
                let admin = create_admin_user(&user_manager, "withdraw_").await;

                // Set initial balance
                let initial_result = cash_manager.set_initial_balance(admin.id, initial_amount).await;
                prop_assert!(initial_result.is_ok(), "Setting initial balance should succeed");

                // Attempt to withdraw more than available
                let excess_amount = initial_amount + Decimal::from(100);
                let withdrawal_result = cash_manager.record_withdrawal(
                    admin.id,
                    CashWithdrawalRequest {
                        amount: excess_amount,
                        description: "Excessive withdrawal".to_string(),
                    }
                ).await;
                prop_assert!(withdrawal_result.is_err(), "Withdrawal exceeding balance should fail");

                // Verify balance unchanged
                let current_balance = cash_manager.get_current_balance().await;
                prop_assert!(current_balance.is_ok(), "Getting current balance should succeed");
                prop_assert_eq!(current_balance.unwrap(), initial_amount, 
                    "Balance should remain unchanged after failed withdrawal");

                Ok(())
            });
        }

        /// Test that cash adjustments correctly modify balance
        #[test]
        fn property_cash_adjustment_correctness(
            initial_amount in positive_amount_strategy(),
            adjustment_amount in (-1000i64..1000i64).prop_map(|x| Decimal::new(x, 2)),
            description in valid_description_strategy(),
        ) {
            tokio_test::block_on(async {
                let (cash_manager, user_manager) = create_test_cash_manager().await;
                let admin = create_admin_user(&user_manager, "adjust_").await;

                // Set initial balance
                let initial_result = cash_manager.set_initial_balance(admin.id, initial_amount).await;
                prop_assert!(initial_result.is_ok(), "Setting initial balance should succeed");

                // Record adjustment
                let adjustment_result = cash_manager.record_adjustment(
                    admin.id,
                    CashAdjustmentRequest {
                        amount: adjustment_amount,
                        description,
                    }
                ).await;
                prop_assert!(adjustment_result.is_ok(), "Recording adjustment should succeed");
                let adjustment = adjustment_result.unwrap();

                // Verify adjustment properties
                prop_assert_eq!(adjustment.balance_before, initial_amount, 
                    "Adjustment balance_before should match initial");
                let expected_after = initial_amount + adjustment_amount;
                prop_assert_eq!(adjustment.balance_after, expected_after, 
                    "Adjustment balance_after should be correct");
                prop_assert_eq!(adjustment.amount, adjustment_amount, 
                    "Adjustment amount should match input");

                // Verify current balance
                let current_balance = cash_manager.get_current_balance().await;
                prop_assert!(current_balance.is_ok(), "Getting current balance should succeed");
                prop_assert_eq!(current_balance.unwrap(), expected_after, 
                    "Current balance should reflect adjustment");

                Ok(())
            });
        }

        /// Test reconciliation report generation
        #[test]
        fn property_reconciliation_report_accuracy(
            initial_amount in positive_amount_strategy(),
            receipt_count in 1usize..3usize,
        ) {
            tokio_test::block_on(async {
                let (cash_manager, user_manager) = create_test_cash_manager().await;
                let admin = create_admin_user(&user_manager, "recon_").await;

                // Set initial balance
                let initial_result = cash_manager.set_initial_balance(admin.id, initial_amount).await;
                prop_assert!(initial_result.is_ok(), "Setting initial balance should succeed");

                let period_start = chrono::Utc::now() - chrono::Duration::hours(1);
                let mut total_receipts = Decimal::ZERO;

                // Record some receipts
                for i in 0..receipt_count {
                    let amount = Decimal::from(10 * (i as i64 + 1));
                    let receipt_result = cash_manager.record_receipt(
                        admin.id,
                        amount,
                        format!("Receipt {}", i)
                    ).await;
                    prop_assert!(receipt_result.is_ok(), "Recording receipt should succeed");
                    total_receipts += amount;
                }

                let period_end = chrono::Utc::now() + chrono::Duration::hours(1);

                // Generate reconciliation report
                let report_result = cash_manager.generate_reconciliation_report(
                    admin.id,
                    period_start,
                    period_end
                ).await;
                prop_assert!(report_result.is_ok(), "Generating report should succeed");
                let report = report_result.unwrap();

                // Verify report properties
                prop_assert_eq!(report.generated_by, admin.id, "Report should be generated by admin");
                prop_assert!(report.period_start <= report.period_end, "Period should be valid");
                
                // The closing balance should equal opening + receipts - withdrawals
                let expected_closing = report.opening_balance + report.total_receipts - report.total_withdrawals;
                prop_assert_eq!(report.expected_balance, expected_closing, 
                    "Expected balance calculation should be correct");

                // Verify movements are included
                prop_assert!(!report.movements.is_empty(), "Report should include movements");

                Ok(())
            });
        }

        /// Test that empty descriptions are rejected for withdrawals
        #[test]
        fn property_empty_description_rejected(
            initial_amount in positive_amount_strategy(),
        ) {
            tokio_test::block_on(async {
                let (cash_manager, user_manager) = create_test_cash_manager().await;
                let admin = create_admin_user(&user_manager, "empty_").await;

                // Set initial balance
                let initial_result = cash_manager.set_initial_balance(admin.id, initial_amount).await;
                prop_assert!(initial_result.is_ok(), "Setting initial balance should succeed");

                // Attempt withdrawal with empty description
                let withdrawal_result = cash_manager.record_withdrawal(
                    admin.id,
                    CashWithdrawalRequest {
                        amount: Decimal::from(10),
                        description: "   ".to_string(), // Whitespace only
                    }
                ).await;
                prop_assert!(withdrawal_result.is_err(), "Withdrawal with empty description should fail");

                // Attempt adjustment with empty description
                let adjustment_result = cash_manager.record_adjustment(
                    admin.id,
                    CashAdjustmentRequest {
                        amount: Decimal::from(10),
                        description: "".to_string(),
                    }
                ).await;
                prop_assert!(adjustment_result.is_err(), "Adjustment with empty description should fail");

                Ok(())
            });
        }
    }
}
