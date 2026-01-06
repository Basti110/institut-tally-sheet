//! Beverage data models

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::{Validate, ValidationError};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beverage {
    pub id: Uuid,
    pub name: String,
    pub tick_cost: Decimal, // Current selling price in ticks
    pub current_stock: i32,
    pub current_bottle_cost: Option<Decimal>, // Current cost per bottle for profit calculation
    pub pfand_cost: Option<Decimal>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeverageCostHistory {
    pub id: Uuid,
    pub beverage_id: Uuid,
    pub case_price: Decimal,
    pub bottles_per_case: i32,
    pub bottle_cost: Decimal, // Calculated: case_price / bottles_per_case
    pub effective_from: DateTime<Utc>,
    pub created_by: Uuid, // Admin who set this price
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeveragePriceHistory {
    pub id: Uuid,
    pub beverage_id: Uuid,
    pub tick_cost: Decimal, // Selling price in ticks at this time
    pub effective_from: DateTime<Utc>,
    pub effective_until: Option<DateTime<Utc>>, // NULL for current price
    pub created_by: Uuid, // Admin who set this price
}

#[derive(Debug, Clone, Serialize, Deserialize, Validate)]
pub struct CreateBeverageRequest {
    #[validate(length(min = 1, max = 100, message = "Beverage name must be between 1 and 100 characters"))]
    pub name: String,
    
    #[validate(custom = "validate_positive_decimal")]
    pub tick_cost: Decimal,
    
    #[validate(range(min = 0, message = "Initial stock cannot be negative"))]
    pub initial_stock: i32,
    
    pub pfand_cost: Option<Decimal>,
}

impl Beverage {
    /// Validates that the beverage has all required fields properly set
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.name.trim().is_empty() {
            return Err(ValidationError::new("name_required"));
        }
        
        if self.tick_cost <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_tick_cost"));
        }
        
        if let Some(pfand_cost) = self.pfand_cost {
            if pfand_cost < Decimal::ZERO {
                return Err(ValidationError::new("invalid_pfand_cost"));
            }
        }
        
        if let Some(bottle_cost) = self.current_bottle_cost {
            if bottle_cost < Decimal::ZERO {
                return Err(ValidationError::new("invalid_bottle_cost"));
            }
        }
        
        Ok(())
    }
    
    /// Creates a new beverage with default values
    pub fn new(
        name: String,
        tick_cost: Decimal,
        initial_stock: i32,
        pfand_cost: Option<Decimal>,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            name,
            tick_cost,
            current_stock: initial_stock,
            current_bottle_cost: None,
            pfand_cost,
            created_at: now,
            updated_at: now,
        }
    }
}

impl BeverageCostHistory {
    /// Validates that the cost history entry is valid
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.case_price <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_case_price"));
        }
        
        if self.bottles_per_case <= 0 {
            return Err(ValidationError::new("invalid_bottles_per_case"));
        }
        
        if self.bottle_cost <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_bottle_cost"));
        }
        
        // Verify that bottle_cost = case_price / bottles_per_case
        let expected_bottle_cost = self.case_price / Decimal::from(self.bottles_per_case);
        if (self.bottle_cost - expected_bottle_cost).abs() > Decimal::new(1, 4) { // Allow 0.0001 tolerance
            return Err(ValidationError::new("bottle_cost_calculation_mismatch"));
        }
        
        Ok(())
    }
    
    /// Creates a new cost history entry
    pub fn new(
        beverage_id: Uuid,
        case_price: Decimal,
        bottles_per_case: i32,
        created_by: Uuid,
    ) -> Self {
        let bottle_cost = case_price / Decimal::from(bottles_per_case);
        Self {
            id: Uuid::new_v4(),
            beverage_id,
            case_price,
            bottles_per_case,
            bottle_cost,
            effective_from: Utc::now(),
            created_by,
        }
    }
}

impl BeveragePriceHistory {
    /// Validates that the price history entry is valid
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.tick_cost <= Decimal::ZERO {
            return Err(ValidationError::new("invalid_tick_cost"));
        }
        
        if let Some(effective_until) = self.effective_until {
            if effective_until <= self.effective_from {
                return Err(ValidationError::new("invalid_effective_until"));
            }
        }
        
        Ok(())
    }
    
    /// Creates a new price history entry
    pub fn new(
        beverage_id: Uuid,
        tick_cost: Decimal,
        created_by: Uuid,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            beverage_id,
            tick_cost,
            effective_from: Utc::now(),
            effective_until: None,
            created_by,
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