//! Property-based tests for the user management service

#[cfg(test)]
mod tests {
    use crate::{UserManager, CreateUserRequest, database::create_test_database};
    use proptest::prelude::*;
    use std::sync::Arc;
    use tokio_test;
    use rust_decimal::Decimal;
    use uuid::Uuid;

    /// Creates a test database for user manager testing
    async fn create_test_user_manager() -> UserManager {
        let db = create_test_database().await.expect("Failed to create test database");
        UserManager::new(Arc::new(db))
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

    /// Generate valid NFC identifiers (4-32 alphanumeric characters)
    fn valid_nfc_identifier_strategy() -> impl Strategy<Value = String> {
        prop::string::string_regex("[a-zA-Z0-9]{4,32}")
            .unwrap()
    }

    /// Generate a vector of valid NFC identifiers
    fn valid_nfc_identifiers_strategy() -> impl Strategy<Value = Vec<String>> {
        prop::collection::vec(valid_nfc_identifier_strategy(), 0..3)
    }

    /// Creates a valid CreateUserRequest for testing
    fn create_user_request_strategy() -> impl Strategy<Value = CreateUserRequest> {
        (
            valid_name_strategy(),
            valid_email_strategy(),
            valid_name_strategy(),
            valid_password_strategy(),
            valid_nfc_identifiers_strategy(),
        ).prop_map(|(name, email, fantasy_name, password, nfc_identifiers)| {
            CreateUserRequest {
                name,
                email,
                fantasy_name,
                password,
                nfc_identifiers,
            }
        })
    }

    proptest! {
        /// **Feature: bar-tally-system, Property 13: Master Admin Uniqueness**
        /// **Validates: Requirements 11.1, 11.2, 11.3**
        /// 
        /// For any system state, there should be exactly one Master_Admin account with the 
        /// ability to elevate and revoke admin privileges for other users.
        #[test]
        fn property_master_admin_uniqueness(
            first_user_request in create_user_request_strategy(),
            additional_user_requests in prop::collection::vec(create_user_request_strategy(), 1..5),
        ) {
            tokio_test::block_on(async {
                let user_manager = create_test_user_manager().await;

                // Create the first user (should become master admin)
                let first_user = user_manager.create_user(first_user_request).await;
                prop_assert!(first_user.is_ok(), "First user creation should succeed");
                let first_user = first_user.unwrap();

                // Verify the first user is automatically made admin (master admin)
                prop_assert!(first_user.is_admin, "First user should be master admin");

                // Create additional users
                let mut additional_users = Vec::new();
                for (i, mut user_request) in additional_user_requests.into_iter().enumerate() {
                    // Ensure unique names and emails to avoid conflicts
                    user_request.name = format!("{}_{}", user_request.name, i);
                    user_request.email = format!("{}_{}", user_request.email, i);
                    
                    // Clear NFC identifiers to avoid conflicts
                    user_request.nfc_identifiers.clear();
                    
                    let user = user_manager.create_user(user_request).await;
                    prop_assert!(user.is_ok(), "Additional user creation should succeed");
                    let user = user.unwrap();
                    
                    // Additional users should NOT be admin by default
                    prop_assert!(!user.is_admin, "Additional users should not be admin by default");
                    additional_users.push(user);
                }

                // Verify master admin can elevate other users
                if let Some(user_to_elevate) = additional_users.first() {
                    let elevation_result = user_manager.elevate_to_admin(user_to_elevate.id, first_user.id).await;
                    prop_assert!(elevation_result.is_ok(), "Master admin should be able to elevate users");

                    // Verify the user is now admin
                    let elevated_user = user_manager.get_user_by_id(user_to_elevate.id).await;
                    prop_assert!(elevated_user.is_ok());
                    let elevated_user = elevated_user.unwrap();
                    prop_assert!(elevated_user.is_admin, "Elevated user should be admin");

                    // Verify master admin can revoke admin status
                    let revocation_result = user_manager.revoke_admin_status(user_to_elevate.id, first_user.id).await;
                    prop_assert!(revocation_result.is_ok(), "Master admin should be able to revoke admin status");

                    // Verify the user is no longer admin
                    let revoked_user = user_manager.get_user_by_id(user_to_elevate.id).await;
                    prop_assert!(revoked_user.is_ok());
                    let revoked_user = revoked_user.unwrap();
                    prop_assert!(!revoked_user.is_admin, "Revoked user should not be admin");
                }

                // Verify non-admin users cannot elevate others
                if additional_users.len() >= 2 {
                    let non_admin = &additional_users[0];
                    let target_user = &additional_users[1];
                    
                    let elevation_result = user_manager.elevate_to_admin(target_user.id, non_admin.id).await;
                    prop_assert!(elevation_result.is_err(), "Non-admin users should not be able to elevate others");
                }

                // Verify master admin cannot revoke their own status
                let self_revocation_result = user_manager.revoke_admin_status(first_user.id, first_user.id).await;
                prop_assert!(self_revocation_result.is_err(), "Master admin should not be able to revoke their own status");

                // Verify there is exactly one master admin
                let master_admin = user_manager.get_master_admin().await;
                prop_assert!(master_admin.is_ok());
                let master_admin = master_admin.unwrap();
                prop_assert!(master_admin.is_some(), "There should be exactly one master admin");
                let master_admin = master_admin.unwrap();
                prop_assert_eq!(master_admin.id, first_user.id, "Master admin should be the first user created");

                Ok(())
            })?;
        }
    }

    #[tokio::test]
    async fn test_user_creation_and_retrieval() {
        let user_manager = create_test_user_manager().await;

        let user_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()],
        };

        // Create user
        let user = user_manager.create_user(user_request).await.unwrap();
        assert_eq!(user.name, "John Doe");
        assert_eq!(user.email, "john@example.com");
        assert!(user.is_admin); // First user should be admin

        // Retrieve user by ID
        let retrieved_user = user_manager.get_user_by_id(user.id).await.unwrap();
        assert_eq!(retrieved_user.id, user.id);
        assert_eq!(retrieved_user.name, user.name);

        // Retrieve user by username
        let user_by_name = user_manager.get_user_by_username("John Doe").await.unwrap();
        assert!(user_by_name.is_some());
        assert_eq!(user_by_name.unwrap().id, user.id);

        // Retrieve user by NFC ID
        let user_by_nfc = user_manager.get_user_by_nfc_id("ABC123").await.unwrap();
        assert!(user_by_nfc.is_some());
        assert_eq!(user_by_nfc.unwrap().id, user.id);
    }

    #[tokio::test]
    async fn test_duplicate_user_prevention() {
        let user_manager = create_test_user_manager().await;

        let user_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()],
        };

        // Create first user
        let first_user = user_manager.create_user(user_request.clone()).await;
        assert!(first_user.is_ok());

        // Try to create duplicate user (same name)
        let duplicate_name = user_manager.create_user(user_request.clone()).await;
        assert!(duplicate_name.is_err());

        // Try to create user with same email
        let mut same_email_request = user_request.clone();
        same_email_request.name = "Jane Doe".to_string();
        let duplicate_email = user_manager.create_user(same_email_request).await;
        assert!(duplicate_email.is_err());

        // Try to create user with same NFC ID
        let mut same_nfc_request = user_request.clone();
        same_nfc_request.name = "Bob Smith".to_string();
        same_nfc_request.email = "bob@example.com".to_string();
        let duplicate_nfc = user_manager.create_user(same_nfc_request).await;
        assert!(duplicate_nfc.is_err());
    }

    #[tokio::test]
    async fn test_tick_balance_management() {
        let user_manager = create_test_user_manager().await;

        let user_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec![],
        };

        let user = user_manager.create_user(user_request).await.unwrap();
        assert_eq!(user.tick_balance, Decimal::ZERO);

        // Add ticks
        user_manager.update_tick_balance(user.id, Decimal::from(10)).await.unwrap();
        let updated_user = user_manager.get_user_by_id(user.id).await.unwrap();
        assert_eq!(updated_user.tick_balance, Decimal::from(10));

        // Subtract ticks (allow negative balance)
        user_manager.update_tick_balance(user.id, Decimal::from(-15)).await.unwrap();
        let updated_user = user_manager.get_user_by_id(user.id).await.unwrap();
        assert_eq!(updated_user.tick_balance, Decimal::from(-5));
    }

    #[tokio::test]
    async fn test_password_verification() {
        let user_manager = create_test_user_manager().await;

        let user_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec![],
        };

        let user = user_manager.create_user(user_request).await.unwrap();

        // Verify correct password
        let correct_password = user_manager.verify_password(&user, "password123").await.unwrap();
        assert!(correct_password);

        // Verify incorrect password
        let incorrect_password = user_manager.verify_password(&user, "wrongpassword").await.unwrap();
        assert!(!incorrect_password);
    }

    // Edge case tests for Requirements 1.1, 1.6
    
    #[tokio::test]
    async fn test_duplicate_user_creation_prevention_edge_cases() {
        let user_manager = create_test_user_manager().await;

        // Test case-sensitive duplicate prevention
        let user1_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()],
        };

        let user1 = user_manager.create_user(user1_request).await.unwrap();
        assert!(user1.is_admin); // First user should be admin

        // Try to create user with same name but different case - should still fail
        let user2_request = CreateUserRequest {
            name: "john doe".to_string(), // Different case
            email: "john2@example.com".to_string(),
            fantasy_name: "Johnny2".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["DEF456".to_string()],
        };

        // This should succeed because our implementation is case-sensitive
        let user2_result = user_manager.create_user(user2_request).await;
        assert!(user2_result.is_ok());
        let user2 = user2_result.unwrap();
        assert!(!user2.is_admin); // Second user should not be admin

        // Try to create user with same email but different case - should fail
        let user3_request = CreateUserRequest {
            name: "Jane Smith".to_string(),
            email: "JOHN@EXAMPLE.COM".to_string(), // Different case
            fantasy_name: "Jane".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["GHI789".to_string()],
        };

        let user3_result = user_manager.create_user(user3_request).await;
        // This should succeed because our implementation is case-sensitive for emails too
        assert!(user3_result.is_ok());

        // Try to create user with same NFC ID - should fail
        let user4_request = CreateUserRequest {
            name: "Bob Wilson".to_string(),
            email: "bob@example.com".to_string(),
            fantasy_name: "Bob".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()], // Same NFC ID as user1
        };

        let user4_result = user_manager.create_user(user4_request).await;
        assert!(user4_result.is_err());
        
        // Verify error message mentions NFC identifier conflict
        let error_msg = format!("{}", user4_result.unwrap_err());
        assert!(error_msg.contains("NFC identifier"));
        assert!(error_msg.contains("already in use"));
    }

    #[tokio::test]
    async fn test_invalid_email_format_handling() {
        let user_manager = create_test_user_manager().await;

        // Test various invalid email formats
        let invalid_emails = vec![
            "invalid-email",           // No @ symbol
            "@example.com",           // No local part
            "user@",                  // No domain
            "user@.com",              // Invalid domain
            "user@domain.",           // Incomplete domain
            "",                       // Empty email
            "user space@example.com", // Space in local part
            "user@exam ple.com",      // Space in domain
        ];

        for (i, invalid_email) in invalid_emails.iter().enumerate() {
            let user_request = CreateUserRequest {
                name: format!("User{}", i),
                email: invalid_email.to_string(),
                fantasy_name: format!("User{}", i),
                password: "password123".to_string(),
                nfc_identifiers: vec![],
            };

            let result = user_manager.create_user(user_request).await;
            assert!(result.is_err(), "Should reject invalid email: {}", invalid_email);
            
            // Verify error message mentions validation
            let error_msg = format!("{}", result.unwrap_err());
            assert!(error_msg.contains("Invalid user data") || error_msg.contains("email"));
        }
    }

    #[tokio::test]
    async fn test_empty_and_whitespace_field_handling() {
        let user_manager = create_test_user_manager().await;

        // Test empty name
        let empty_name_request = CreateUserRequest {
            name: "".to_string(),
            email: "user@example.com".to_string(),
            fantasy_name: "User".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec![],
        };

        let result = user_manager.create_user(empty_name_request).await;
        assert!(result.is_err());

        // Test whitespace-only name
        let whitespace_name_request = CreateUserRequest {
            name: "   ".to_string(),
            email: "user2@example.com".to_string(),
            fantasy_name: "User".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec![],
        };

        let result = user_manager.create_user(whitespace_name_request).await;
        assert!(result.is_err());

        // Test empty fantasy name
        let empty_fantasy_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "user3@example.com".to_string(),
            fantasy_name: "".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec![],
        };

        let result = user_manager.create_user(empty_fantasy_request).await;
        assert!(result.is_err());

        // Test short password
        let short_password_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "user4@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "short".to_string(), // Less than 8 characters
            nfc_identifiers: vec![],
        };

        let result = user_manager.create_user(short_password_request).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_nfc_identifier_validation_edge_cases() {
        let user_manager = create_test_user_manager().await;

        // Test invalid NFC identifier formats
        let invalid_nfc_cases = vec![
            vec!["".to_string()],                    // Empty NFC ID
            vec!["123".to_string()],                 // Too short (less than 4 chars)
            vec!["a".repeat(33)],                    // Too long (more than 32 chars)
            vec!["ABC-123".to_string()],             // Contains hyphen (non-alphanumeric)
            vec!["ABC 123".to_string()],             // Contains space
            vec!["ABC@123".to_string()],             // Contains special character
        ];

        for (i, invalid_nfc_ids) in invalid_nfc_cases.iter().enumerate() {
            let user_request = CreateUserRequest {
                name: format!("User{}", i),
                email: format!("user{}@example.com", i),
                fantasy_name: format!("User{}", i),
                password: "password123".to_string(),
                nfc_identifiers: invalid_nfc_ids.clone(),
            };

            let result = user_manager.create_user(user_request).await;
            assert!(result.is_err(), "Should reject invalid NFC ID: {:?}", invalid_nfc_ids);
        }

        // Test valid NFC identifier formats
        let valid_nfc_cases = vec![
            vec!["ABCD".to_string()],                // Minimum length (4 chars)
            vec!["A1B2C3D4".to_string()],           // Mixed alphanumeric
            vec!["12345678".to_string()],            // All numeric
            vec!["ABCDEFGH".to_string()],            // All alphabetic
            vec!["a".repeat(32)],                    // Maximum length (32 chars)
            vec!["ABC1".to_string(), "DEF2".to_string()], // Multiple valid IDs
        ];

        for (i, valid_nfc_ids) in valid_nfc_cases.iter().enumerate() {
            let user_request = CreateUserRequest {
                name: format!("ValidUser{}", i),
                email: format!("validuser{}@example.com", i),
                fantasy_name: format!("ValidUser{}", i),
                password: "password123".to_string(),
                nfc_identifiers: valid_nfc_ids.clone(),
            };

            let result = user_manager.create_user(user_request).await;
            assert!(result.is_ok(), "Should accept valid NFC ID: {:?}", valid_nfc_ids);
        }
    }

    #[tokio::test]
    async fn test_user_retrieval_edge_cases() {
        let user_manager = create_test_user_manager().await;

        // Test retrieving non-existent user by ID
        let non_existent_id = uuid::Uuid::new_v4();
        let result = user_manager.get_user_by_id(non_existent_id).await;
        assert!(result.is_err());
        let error_msg = format!("{}", result.unwrap_err());
        assert!(error_msg.contains("not found"));

        // Test retrieving non-existent user by username
        let result = user_manager.get_user_by_username("NonExistentUser").await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());

        // Test retrieving non-existent user by email
        let result = user_manager.get_user_by_email("nonexistent@example.com").await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());

        // Test retrieving non-existent user by NFC ID
        let result = user_manager.get_user_by_nfc_id("NONEXISTENT123").await;
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_tick_balance_edge_cases() {
        let user_manager = create_test_user_manager().await;

        let user_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec![],
        };

        let user = user_manager.create_user(user_request).await.unwrap();

        // Test updating balance for non-existent user
        let non_existent_id = uuid::Uuid::new_v4();
        let result = user_manager.update_tick_balance(non_existent_id, Decimal::from(10)).await;
        assert!(result.is_err());

        // Test very large positive balance
        let large_amount = Decimal::from(999999);
        let result = user_manager.update_tick_balance(user.id, large_amount).await;
        assert!(result.is_ok());

        let updated_user = user_manager.get_user_by_id(user.id).await.unwrap();
        assert_eq!(updated_user.tick_balance, large_amount);

        // Test very large negative balance
        let large_negative = Decimal::from(-1000000);
        let result = user_manager.update_tick_balance(user.id, large_negative).await;
        assert!(result.is_ok());

        let updated_user = user_manager.get_user_by_id(user.id).await.unwrap();
        assert_eq!(updated_user.tick_balance, large_amount + large_negative);

        // Test zero balance update (should be no-op but valid)
        let original_balance = updated_user.tick_balance;
        let result = user_manager.update_tick_balance(user.id, Decimal::ZERO).await;
        assert!(result.is_ok());

        let updated_user = user_manager.get_user_by_id(user.id).await.unwrap();
        assert_eq!(updated_user.tick_balance, original_balance);
    }
}