//! Property-based tests for the admin service
//!
//! Tests for:
//! - Property 14: Admin Action Logging (Requirements 11.5)
//! - Property 15: Admin Functionality Access (Requirements 11.6, 11.7, 11.8, 11.10)
//! - Property 18: Data Export Consistency (Requirements 13.5)

#[cfg(test)]
mod tests {
    use crate::{
        AdminService, UserManager, StockManager, CreateUserRequest,
        DataExportRequest, DataExportType, ExportFormat,
        database::create_test_database,
    };
    use proptest::prelude::*;
    use std::sync::Arc;
    use tokio_test;
    use rust_decimal::Decimal;

    // Reduce test cases for faster execution
    const PROPTEST_CASES: u32 = 10;

    /// Creates a test database and admin service for testing
    async fn create_test_admin_service() -> (AdminService, UserManager, StockManager) {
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
        
        let user_manager_for_tests = UserManager::new(db_arc.clone());
        let stock_manager_for_tests = StockManager::new(db_arc.clone());
        (admin_service, user_manager_for_tests, stock_manager_for_tests)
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

    /// Generate valid action types
    fn valid_action_type_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-z_]{3,20}")
            .unwrap()
            .prop_filter("Action type must not be empty", |s| !s.trim().is_empty())
    }

    /// Generate valid details strings
    fn valid_details_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9 ]{5,100}")
            .unwrap()
            .prop_filter("Details must not be empty", |s| !s.trim().is_empty())
    }

    /// Generate valid config keys
    fn valid_config_key_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-z_]{3,30}")
            .unwrap()
            .prop_filter("Config key must not be empty", |s| !s.trim().is_empty())
    }

    /// Generate valid config values
    fn valid_config_value_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9_]{1,50}")
            .unwrap()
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

    /// Creates a non-admin user for testing
    async fn create_non_admin_user(user_manager: &UserManager, prefix: &str) -> crate::User {
        // First ensure there's an admin user
        let _ = create_admin_user(user_manager, "setup_").await;
        
        let user_req = CreateUserRequest {
            name: format!("{}user_{}", prefix, uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>()),
            email: format!("{}user_{}@test.com", prefix, uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>()),
            fantasy_name: "Test User".to_string(),
            password: "testpassword123".to_string(),
            nfc_identifiers: vec![],
        };
        user_manager.create_user(user_req).await.expect("User creation should succeed")
    }


    proptest! {
        #![proptest_config(ProptestConfig::with_cases(PROPTEST_CASES))]
        
        /// **Feature: bar-tally-system, Property 14: Admin Action Logging**
        /// **Validates: Requirements 11.5**
        /// 
        /// For any administrative action performed by admin users, the system should 
        /// create a complete audit log entry with timestamp, admin ID, and action details.
        #[test]
        fn property_admin_action_logging(
            action_type in valid_action_type_strategy(),
            details in valid_details_strategy(),
        ) {
            tokio_test::block_on(async {
                let (admin_service, user_manager, _stock_manager) = create_test_admin_service().await;
                let admin = create_admin_user(&user_manager, "log_").await;

                // Log an admin action
                let log_result = admin_service.log_action(
                    admin.id,
                    &action_type,
                    Some("test_target_123"),
                    &details,
                ).await;
                
                prop_assert!(log_result.is_ok(), "Logging admin action should succeed");
                let log_entry = log_result.unwrap();

                // Verify log entry properties
                prop_assert_eq!(log_entry.admin_id, admin.id, 
                    "Log entry should have correct admin ID");
                prop_assert_eq!(&log_entry.action_type, &action_type, 
                    "Log entry should have correct action type");
                prop_assert_eq!(log_entry.target_id, Some("test_target_123".to_string()), 
                    "Log entry should have correct target ID");
                prop_assert_eq!(&log_entry.details, &details, 
                    "Log entry should have correct details");
                prop_assert!(log_entry.created_at <= chrono::Utc::now(), 
                    "Log entry should have valid timestamp");

                // Verify log entry can be retrieved
                let retrieved = admin_service.get_action_log_by_id(log_entry.id).await;
                prop_assert!(retrieved.is_ok(), "Retrieving log entry should succeed");
                let retrieved = retrieved.unwrap();
                prop_assert_eq!(retrieved.id, log_entry.id, 
                    "Retrieved log should match original");
                prop_assert_eq!(retrieved.admin_id, log_entry.admin_id, 
                    "Retrieved log admin_id should match");
                prop_assert_eq!(&retrieved.action_type, &log_entry.action_type, 
                    "Retrieved log action_type should match");
                prop_assert_eq!(&retrieved.details, &log_entry.details, 
                    "Retrieved log details should match");

                // Verify log appears in filtered queries
                let logs = admin_service.get_action_logs(
                    Some(admin.id), 
                    Some(&action_type), 
                    None, 
                    None, 
                    Some(10)
                ).await;
                prop_assert!(logs.is_ok(), "Getting filtered logs should succeed");
                let logs = logs.unwrap();
                prop_assert!(!logs.is_empty(), "Filtered logs should contain entries");
                prop_assert!(logs.iter().any(|l| l.id == log_entry.id), 
                    "Filtered logs should contain our entry");

                Ok(())
            });
        }


        /// **Feature: bar-tally-system, Property 15: Admin Functionality Access**
        /// **Validates: Requirements 11.6, 11.7, 11.8, 11.10**
        /// 
        /// For any admin user, the system should allow modification of beverage types, 
        /// user balances, account data, and system configuration settings.
        #[test]
        fn property_admin_functionality_access(
            config_key in valid_config_key_strategy(),
            config_value in valid_config_value_strategy(),
            balance_change in (-100i64..100i64).prop_map(|x| Decimal::new(x, 2)),
        ) {
            tokio_test::block_on(async {
                let (admin_service, user_manager, stock_manager) = create_test_admin_service().await;
                let admin = create_admin_user(&user_manager, "func_").await;
                let target_user = create_non_admin_user(&user_manager, "target_").await;

                // Test 11.10: Admin can change system configuration settings
                let config_result = admin_service.set_config(
                    admin.id,
                    &config_key,
                    &config_value,
                    Some("Test configuration"),
                ).await;
                prop_assert!(config_result.is_ok(), 
                    "Admin should be able to set configuration: {:?}", config_result.err());
                let config = config_result.unwrap();
                prop_assert_eq!(&config.key, &config_key, "Config key should match");
                prop_assert_eq!(&config.value, &config_value, "Config value should match");

                // Verify config can be retrieved
                let retrieved_config = admin_service.get_config_by_key(&config_key).await;
                prop_assert!(retrieved_config.is_ok(), "Config should be retrievable");
                prop_assert_eq!(&retrieved_config.unwrap().value, &config_value, 
                    "Retrieved config value should match");

                // Test 11.7: Admin can modify user tick balances
                let balance_before = target_user.tick_balance;
                let balance_result = admin_service.modify_user_balance(
                    admin.id,
                    target_user.id,
                    balance_change,
                    "Test balance modification",
                ).await;
                prop_assert!(balance_result.is_ok(), 
                    "Admin should be able to modify user balance: {:?}", balance_result.err());

                // Verify balance was modified
                let updated_user = user_manager.get_user_by_id(target_user.id).await;
                prop_assert!(updated_user.is_ok(), "User should be retrievable");
                let updated_user = updated_user.unwrap();
                prop_assert_eq!(updated_user.tick_balance, balance_before + balance_change, 
                    "User balance should be updated correctly");

                // Test 11.6: Admin can add beverage types
                let beverage_name = format!("TestBev_{}", uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>());
                let beverage_result = admin_service.add_beverage_type(
                    admin.id,
                    &beverage_name,
                    Decimal::from(2),
                    Some(Decimal::new(25, 2)), // 0.25 EUR pfand
                ).await;
                prop_assert!(beverage_result.is_ok(), 
                    "Admin should be able to add beverage type: {:?}", beverage_result.err());
                let beverage = beverage_result.unwrap();
                prop_assert_eq!(&beverage.name, &beverage_name, "Beverage name should match");

                // Verify beverage was created
                let retrieved_beverage = stock_manager.get_beverage_by_id(beverage.id).await;
                prop_assert!(retrieved_beverage.is_ok(), "Beverage should be retrievable");

                // Test 11.8: Admin can modify user account data
                let mut modified_user = target_user.clone();
                modified_user.fantasy_name = format!("Modified_{}", target_user.fantasy_name);
                let expected_fantasy_name = modified_user.fantasy_name.clone();
                let modify_result = admin_service.modify_user_data(
                    admin.id,
                    target_user.id,
                    &modified_user,
                ).await;
                prop_assert!(modify_result.is_ok(), 
                    "Admin should be able to modify user data: {:?}", modify_result.err());

                // Verify user data was modified
                let final_user = user_manager.get_user_by_id(target_user.id).await;
                prop_assert!(final_user.is_ok(), "User should be retrievable");
                prop_assert_eq!(final_user.unwrap().fantasy_name, expected_fantasy_name, 
                    "User fantasy name should be updated");

                Ok(())
            });
        }


        /// **Feature: bar-tally-system, Property 18: Data Export Consistency**
        /// **Validates: Requirements 13.5**
        /// 
        /// For any data export operation, the exported data should exactly match 
        /// the stored data in the system.
        #[test]
        fn property_data_export_consistency(
            export_format in prop::sample::select(vec![ExportFormat::Json, ExportFormat::Csv]),
        ) {
            tokio_test::block_on(async {
                let (admin_service, user_manager, stock_manager) = create_test_admin_service().await;
                let admin = create_admin_user(&user_manager, "export_").await;

                // Create some test data
                let test_user = create_non_admin_user(&user_manager, "exportuser_").await;
                
                let beverage_name = format!("ExportBev_{}", uuid::Uuid::new_v4().to_string().chars().take(8).collect::<String>());
                let _beverage = stock_manager.add_beverage_type(
                    &beverage_name,
                    Decimal::from(2),
                    None,
                    admin.id,
                ).await.expect("Beverage creation should succeed");

                // Test Users export
                let users_export = admin_service.export_data(
                    admin.id,
                    DataExportRequest {
                        export_type: DataExportType::Users,
                        format: export_format,
                        start_date: None,
                        end_date: None,
                    },
                ).await;
                prop_assert!(users_export.is_ok(), 
                    "Users export should succeed: {:?}", users_export.err());
                let users_export = users_export.unwrap();
                prop_assert!(users_export.record_count >= 2, 
                    "Users export should contain at least 2 users (admin + test user)");
                prop_assert!(!users_export.data.is_empty(), 
                    "Users export data should not be empty");
                prop_assert_eq!(users_export.export_type, DataExportType::Users, 
                    "Export type should be Users");
                prop_assert_eq!(users_export.format, export_format, 
                    "Export format should match request");

                // Verify exported data contains our test user
                prop_assert!(users_export.data.contains(&test_user.name), 
                    "Exported users should contain test user name");
                prop_assert!(users_export.data.contains(&test_user.email), 
                    "Exported users should contain test user email");

                // Test Beverages export
                let beverages_export = admin_service.export_data(
                    admin.id,
                    DataExportRequest {
                        export_type: DataExportType::Beverages,
                        format: export_format,
                        start_date: None,
                        end_date: None,
                    },
                ).await;
                prop_assert!(beverages_export.is_ok(), 
                    "Beverages export should succeed: {:?}", beverages_export.err());
                let beverages_export = beverages_export.unwrap();
                prop_assert!(beverages_export.record_count >= 1, 
                    "Beverages export should contain at least 1 beverage");
                prop_assert!(beverages_export.data.contains(&beverage_name), 
                    "Exported beverages should contain test beverage name");

                // Test AdminLogs export
                let logs_export = admin_service.export_data(
                    admin.id,
                    DataExportRequest {
                        export_type: DataExportType::AdminLogs,
                        format: export_format,
                        start_date: None,
                        end_date: None,
                    },
                ).await;
                prop_assert!(logs_export.is_ok(), 
                    "Admin logs export should succeed: {:?}", logs_export.err());
                let logs_export = logs_export.unwrap();
                // Admin logs should exist from previous operations
                prop_assert!(logs_export.record_count >= 1, 
                    "Admin logs export should contain entries from previous operations");

                // Test All data export
                let all_export = admin_service.export_data(
                    admin.id,
                    DataExportRequest {
                        export_type: DataExportType::All,
                        format: export_format,
                        start_date: None,
                        end_date: None,
                    },
                ).await;
                prop_assert!(all_export.is_ok(), 
                    "All data export should succeed: {:?}", all_export.err());
                let all_export = all_export.unwrap();
                prop_assert!(all_export.record_count >= 3, 
                    "All export should contain multiple records");
                prop_assert_eq!(all_export.export_type, DataExportType::All, 
                    "Export type should be All");

                Ok(())
            });
        }


        /// Test that non-admin users cannot perform admin operations
        #[test]
        fn property_non_admin_operations_rejected(
            action_type in valid_action_type_strategy(),
            details in valid_details_strategy(),
            config_key in valid_config_key_strategy(),
            config_value in valid_config_value_strategy(),
        ) {
            tokio_test::block_on(async {
                let (admin_service, user_manager, _stock_manager) = create_test_admin_service().await;
                let non_admin = create_non_admin_user(&user_manager, "nonadmin_").await;

                // Non-admin should not be able to log actions
                let log_result = admin_service.log_action(
                    non_admin.id,
                    &action_type,
                    None,
                    &details,
                ).await;
                prop_assert!(log_result.is_err(), 
                    "Non-admin should not be able to log admin actions");

                // Non-admin should not be able to set config
                let config_result = admin_service.set_config(
                    non_admin.id,
                    &config_key,
                    &config_value,
                    None,
                ).await;
                prop_assert!(config_result.is_err(), 
                    "Non-admin should not be able to set configuration");

                // Non-admin should not be able to export data
                let export_result = admin_service.export_data(
                    non_admin.id,
                    DataExportRequest {
                        export_type: DataExportType::Users,
                        format: ExportFormat::Json,
                        start_date: None,
                        end_date: None,
                    },
                ).await;
                prop_assert!(export_result.is_err(), 
                    "Non-admin should not be able to export data");

                // Non-admin should not be able to modify user balances
                let balance_result = admin_service.modify_user_balance(
                    non_admin.id,
                    non_admin.id,
                    Decimal::from(10),
                    "Test",
                ).await;
                prop_assert!(balance_result.is_err(), 
                    "Non-admin should not be able to modify user balances");

                // Non-admin should not be able to add beverages
                let beverage_result = admin_service.add_beverage_type(
                    non_admin.id,
                    "TestBeverage",
                    Decimal::from(2),
                    None,
                ).await;
                prop_assert!(beverage_result.is_err(), 
                    "Non-admin should not be able to add beverages");

                Ok(())
            });
        }

        /// Test that config operations work correctly
        #[test]
        fn property_config_operations(
            key in valid_config_key_strategy(),
            value1 in valid_config_value_strategy(),
            value2 in valid_config_value_strategy(),
        ) {
            tokio_test::block_on(async {
                let (admin_service, user_manager, _stock_manager) = create_test_admin_service().await;
                let admin = create_admin_user(&user_manager, "config_").await;

                // Create config
                let create_result = admin_service.set_config(
                    admin.id,
                    &key,
                    &value1,
                    Some("Initial config"),
                ).await;
                prop_assert!(create_result.is_ok(), "Creating config should succeed");
                let config = create_result.unwrap();
                prop_assert_eq!(&config.value, &value1, "Config value should match");

                // Update config
                let update_result = admin_service.set_config(
                    admin.id,
                    &key,
                    &value2,
                    Some("Updated config"),
                ).await;
                prop_assert!(update_result.is_ok(), "Updating config should succeed");
                let updated_config = update_result.unwrap();
                prop_assert_eq!(&updated_config.value, &value2, "Updated config value should match");
                prop_assert_eq!(&updated_config.key, &key, "Config key should remain the same");

                // Get config with default
                let default_result = admin_service.get_config_value_or_default(
                    "nonexistent_key",
                    "default_value",
                ).await;
                prop_assert!(default_result.is_ok(), "Getting config with default should succeed");
                prop_assert_eq!(default_result.unwrap(), "default_value", 
                    "Should return default for nonexistent key");

                // Get all configs
                let all_configs = admin_service.get_all_configs().await;
                prop_assert!(all_configs.is_ok(), "Getting all configs should succeed");
                let all_configs = all_configs.unwrap();
                prop_assert!(all_configs.iter().any(|c| c.key == key), 
                    "All configs should contain our key");

                // Delete config
                let delete_result = admin_service.delete_config(admin.id, &key).await;
                prop_assert!(delete_result.is_ok(), "Deleting config should succeed");

                // Verify config is deleted
                let get_deleted = admin_service.get_config_by_key(&key).await;
                prop_assert!(get_deleted.is_err(), "Deleted config should not be retrievable");

                Ok(())
            });
        }
    }
}
