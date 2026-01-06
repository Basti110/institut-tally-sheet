//! Payment data models

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::{Validate, ValidationError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payment {
    pub id: Uuid,
    pub user_id: Uuid,
    pub payment_method: PaymentMethod,
    pub amount: Decimal, // Amount in real currency (EUR)
    pub tick_amount: Decimal, // Amount in ticks credited
    pub status: PaymentStatus,
    pub external_transaction_id: Option<String>, // PayPal transaction ID, etc.
    pub created_at: DateTime<Utc>,
    pub processed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum PaymentMethod {
    PayPal,
    Cash,
    PrepaidCard,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PaymentStatus {
    Pending,
    Completed,
    Failed,
    Refunded,
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct PrepaidCard {
    pub id: Uuid,
    
    #[validate(length(min = 1, max = 100, message = "Card name must be between 1 and 100 characters"))]
    pub name: String,
    
    #[validate(custom = "validate_positive_decimal")]
    pub cost_ticks: Decimal, // How much user pays
    
    #[validate(custom = "validate_positive_decimal")]
    pub bonus_ticks: Decimal, // How much user receives
    
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
}

impl Payment {
    /// Validates that the payment has all required fields properly set
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.amount <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_amount"));
        }
        
        if self.tick_amount <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_tick_amount"));
        }
        
        // Validate that processed payments have processed_at timestamp
        if matches!(self.status, PaymentStatus::Completed | PaymentStatus::Failed | PaymentStatus::Refunded) {
            if self.processed_at.is_none() {
                return Err(ValidationError::new("processed_at_required"));
            }
        }
        
        // Validate that PayPal payments have external transaction ID when completed
        if matches!(self.payment_method, PaymentMethod::PayPal) && matches!(self.status, PaymentStatus::Completed) {
            if self.external_transaction_id.is_none() {
                return Err(ValidationError::new("external_transaction_id_required"));
            }
        }
        
        Ok(())
    }
    
    /// Creates a new payment
    pub fn new(
        user_id: Uuid,
        payment_method: PaymentMethod,
        amount: Decimal,
        tick_amount: Decimal,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            payment_method,
            amount,
            tick_amount,
            status: PaymentStatus::Pending,
            external_transaction_id: None,
            created_at: Utc::now(),
            processed_at: None,
        }
    }
}

impl PrepaidCard {
    /// Validates that the prepaid card configuration is valid
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.trim().is_empty() {
            return Err(ValidationError::new("name_required"));
        }
        
        if self.cost_ticks <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_cost_ticks"));
        }
        
        if self.bonus_ticks <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_bonus_ticks"));
        }
        
        // Bonus should be greater than cost to make sense
        if self.bonus_ticks <= self.cost_ticks {
            return Err(ValidationError::new("bonus_should_exceed_cost"));
        }
        
        Ok(())
    }
    
    /// Creates a new prepaid card configuration
    pub fn new(
        name: String,
        cost_ticks: Decimal,
        bonus_ticks: Decimal,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            cost_ticks,
            bonus_ticks,
            is_active: true,
            created_at: Utc::now(),
        }
    }
}

/// Custom validator for positive decimal values
fn validate_positive_decimal(value: &Decimal) -> Result<(), ValidationError> {
    if *value <= Decimal::ZERO {
        return Err(ValidationError::new("must_be_positive"));
    }
    Ok(())
}