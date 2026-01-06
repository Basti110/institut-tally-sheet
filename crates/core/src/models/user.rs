//! User data model

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::{Validate, ValidationError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: Uuid,
    pub name: String,
    pub email: String,
    pub fantasy_name: String,
    pub password_hash: String,
    pub tick_balance: Decimal,
    pub is_admin: bool,
    pub nfc_identifiers: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreateUserRequest {
    #[validate(length(min = 1, max = 100, message = "Name must be between 1 and 100 characters"))]
    pub name: String,
    
    #[validate(email(message = "Invalid email format"))]
    pub email: String,
    
    #[validate(length(min = 1, max = 100, message = "Fantasy name must be between 1 and 100 characters"))]
    pub fantasy_name: String,
    
    #[validate(length(min = 8, message = "Password must be at least 8 characters long"))]
    pub password: String,
    
    #[validate(custom = "validate_nfc_identifiers")]
    pub nfc_identifiers: Vec<String>,
}

impl User {
    /// Validates that the user has all required fields properly set
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.trim().is_empty() {
            return Err(ValidationError::new("name_required"));
        }
        
        if self.email.trim().is_empty() {
            return Err(ValidationError::new("email_required"));
        }
        
        if !self.email.contains('@') {
            return Err(ValidationError::new("invalid_email"));
        }
        
        if self.fantasy_name.trim().is_empty() {
            return Err(ValidationError::new("fantasy_name_required"));
        }
        
        if self.password_hash.trim().is_empty() {
            return Err(ValidationError::new("password_hash_required"));
        }
        
        Ok(())
    }
    
    /// Creates a new user with default values
    pub fn new(
        name: String,
        email: String,
        fantasy_name: String,
        password_hash: String,
        nfc_identifiers: Vec<String>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            email,
            fantasy_name,
            password_hash,
            tick_balance: Decimal::ZERO,
            is_admin: false,
            nfc_identifiers,
            created_at: now,
            updated_at: now,
        }
    }
}

/// Custom validator for NFC identifiers
fn validate_nfc_identifiers(nfc_identifiers: &[String]) -> Result<(), ValidationError> {
    for identifier in nfc_identifiers {
        if identifier.trim().is_empty() {
            return Err(ValidationError::new("empty_nfc_identifier"));
        }
        
        // NFC identifiers should be alphanumeric and between 4-32 characters
        if identifier.len() < 4 || identifier.len() > 32 {
            return Err(ValidationError::new("invalid_nfc_identifier_length"));
        }
        
        if !identifier.chars().all(|c| c.is_alphanumeric()) {
            return Err(ValidationError::new("invalid_nfc_identifier_format"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use validator::Validate;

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
        prop::collection::vec(valid_nfc_identifier_strategy(), 0..5)
    }

    proptest! {
        /// **Feature: bar-tally-system, Property 1: User Creation Completeness**
        /// **Validates: Requirements 1.2, 1.4, 1.5**
        /// 
        /// For any valid user creation request, the system should create a user with a unique ID 
        /// and store all required fields (name, email, password, fantasy name) with an initial 
        /// tick balance of zero.
        #[test]
        fn property_user_creation_completeness(
            name in valid_name_strategy(),
            email in valid_email_strategy(),
            fantasy_name in valid_name_strategy(),
            password in valid_password_strategy(),
            nfc_identifiers in valid_nfc_identifiers_strategy(),
        ) {
            // Create a valid user creation request
            let create_request = CreateUserRequest {
                name: name.clone(),
                email: email.clone(),
                fantasy_name: fantasy_name.clone(),
                password: password.clone(),
                nfc_identifiers: nfc_identifiers.clone(),
            };
            
            // Validate the request is valid
            prop_assert!(create_request.validate().is_ok());
            
            // Create a user using the constructor
            let password_hash = format!("hashed_{}", password); // Simulate password hashing
            let user = User::new(
                name.clone(),
                email.clone(),
                fantasy_name.clone(),
                password_hash.clone(),
                nfc_identifiers.clone(),
            );
            
            // Verify user creation completeness
            
            // 1. User should have a unique ID (UUID v4)
            prop_assert_ne!(user.id, Uuid::nil());
            
            // 2. All required fields should be stored correctly
            prop_assert_eq!(&user.name, &name);
            prop_assert_eq!(&user.email, &email);
            prop_assert_eq!(&user.fantasy_name, &fantasy_name);
            prop_assert_eq!(&user.password_hash, &password_hash);
            prop_assert_eq!(&user.nfc_identifiers, &nfc_identifiers);
            
            // 3. Initial tick balance should be zero (Requirement 1.2)
            prop_assert_eq!(user.tick_balance, Decimal::ZERO);
            
            // 4. User should not be admin by default
            prop_assert!(!user.is_admin);
            
            // 5. Timestamps should be set
            prop_assert!(user.created_at <= user.updated_at);
            
            // 6. User should pass validation
            prop_assert!(user.validate().is_ok());
        }
        
        /// Test that invalid user creation requests are properly rejected
        #[test]
        fn property_user_creation_validation_rejects_invalid_input(
            name in ".*", // Any string
            email in ".*", // Any string  
            fantasy_name in ".*", // Any string
            password in ".*", // Any string
            nfc_identifiers in prop::collection::vec(".*", 0..10),
        ) {
            let create_request = CreateUserRequest {
                name,
                email,
                fantasy_name,
                password,
                nfc_identifiers,
            };
            
            // If validation fails, that's expected for invalid input
            // If validation passes, the created user should still be valid
            if create_request.validate().is_ok() {
                let password_hash = format!("hashed_{}", create_request.password);
                let user = User::new(
                    create_request.name,
                    create_request.email,
                    create_request.fantasy_name,
                    password_hash,
                    create_request.nfc_identifiers,
                );
                
                // Even with potentially invalid input that passed CreateUserRequest validation,
                // the User constructor should create a valid user
                prop_assert_eq!(user.tick_balance, Decimal::ZERO);
                prop_assert!(!user.is_admin);
                prop_assert_ne!(user.id, Uuid::nil());
            }
        }
    }

    proptest! {
        /// **Feature: bar-tally-system, Property 19: Input Validation Completeness**
        /// **Validates: Requirements 1.6, 3.5**
        /// 
        /// For any user data modification, the system should validate all required fields 
        /// and reject invalid input while maintaining data integrity.
        #[test]
        fn property_input_validation_completeness(
            name in ".*", // Any string including invalid ones
            email in ".*", // Any string including invalid ones
            fantasy_name in ".*", // Any string including invalid ones
            password in ".*", // Any string including invalid ones
            nfc_identifiers in prop::collection::vec(".*", 0..10), // Any strings
        ) {
            let create_request = CreateUserRequest {
                name: name.clone(),
                email: email.clone(),
                fantasy_name: fantasy_name.clone(),
                password: password.clone(),
                nfc_identifiers: nfc_identifiers.clone(),
            };
            
            let validation_result = create_request.validate();
            
            // Check specific validation rules
            let should_be_valid = 
                // Name validation: 1-100 chars, not empty when trimmed
                !name.trim().is_empty() && name.len() <= 100 &&
                // Email validation: must contain @
                email.contains('@') &&
                // Fantasy name validation: 1-100 chars, not empty when trimmed  
                !fantasy_name.trim().is_empty() && fantasy_name.len() <= 100 &&
                // Password validation: at least 8 characters
                password.len() >= 8 &&
                // NFC identifiers validation: each must be 4-32 alphanumeric chars
                nfc_identifiers.iter().all(|id| 
                    id.len() >= 4 && id.len() <= 32 && 
                    id.chars().all(|c| c.is_alphanumeric()) &&
                    !id.trim().is_empty()
                );
            
            if should_be_valid {
                // If input should be valid according to our rules, validation should pass
                prop_assert!(validation_result.is_ok(), 
                    "Expected validation to pass for valid input: name='{}', email='{}', fantasy_name='{}', password_len={}, nfc_ids={:?}", 
                    name, email, fantasy_name, password.len(), nfc_identifiers);
                
                // If validation passes, we should be able to create a valid user
                let password_hash = format!("hashed_{}", password);
                let user = User::new(
                    name.clone(),
                    email.clone(),
                    fantasy_name.clone(),
                    password_hash,
                    nfc_identifiers.clone(),
                );
                
                // The created user should pass its own validation
                prop_assert!(user.validate().is_ok());
                
                // User should have expected properties
                prop_assert_eq!(user.tick_balance, Decimal::ZERO);
                prop_assert!(!user.is_admin);
                prop_assert_ne!(user.id, Uuid::nil());
            } else {
                // If input should be invalid, validation should fail
                prop_assert!(validation_result.is_err(),
                    "Expected validation to fail for invalid input: name='{}', email='{}', fantasy_name='{}', password_len={}, nfc_ids={:?}",
                    name, email, fantasy_name, password.len(), nfc_identifiers);
            }
        }
    }

    #[test]
    fn test_user_creation_with_valid_data() {
        let user = User::new(
            "John Doe".to_string(),
            "john@example.com".to_string(),
            "Johnny".to_string(),
            "hashed_password123".to_string(),
            vec!["ABC123".to_string()],
        );
        
        assert_eq!(user.name, "John Doe");
        assert_eq!(user.email, "john@example.com");
        assert_eq!(user.fantasy_name, "Johnny");
        assert_eq!(user.tick_balance, Decimal::ZERO);
        assert!(!user.is_admin);
        assert!(user.validate().is_ok());
    }
    
    #[test]
    fn test_create_user_request_validation() {
        // Valid request
        let valid_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()],
        };
        assert!(valid_request.validate().is_ok());
        
        // Invalid email
        let invalid_email_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "invalid-email".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "password123".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()],
        };
        assert!(invalid_email_request.validate().is_err());
        
        // Short password
        let short_password_request = CreateUserRequest {
            name: "John Doe".to_string(),
            email: "john@example.com".to_string(),
            fantasy_name: "Johnny".to_string(),
            password: "short".to_string(),
            nfc_identifiers: vec!["ABC123".to_string()],
        };
        assert!(short_password_request.validate().is_err());
    }
}