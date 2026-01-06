//! Stock management data models

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::ValidationError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockLog {
    pub id: Uuid,
    pub beverage_id: Uuid,
    pub admin_id: Uuid,
    pub quantity_before: i32,
    pub quantity_after: i32,
    pub quantity_change: i32,
    pub reason: String,
    pub case_price: Option<Decimal>, // Price paid for case (if adding stock)
    pub bottles_per_case: Option<i32>, // Bottles per case (if adding stock)
    pub calculated_bottle_cost: Option<Decimal>, // Calculated cost per bottle
    pub created_at: DateTime<Utc>,
}

impl StockLog {
    /// Validates that the stock log entry is valid
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.reason.trim().is_empty() {
            return Err(ValidationError::new("reason_required"));
        }
        
        // Validate quantity consistency
        if self.quantity_after != self.quantity_before + self.quantity_change {
            return Err(ValidationError::new("quantity_calculation_mismatch"));
        }
        
        // Validate pricing information consistency
        if let (Some(case_price), Some(bottles_per_case)) = (self.case_price, self.bottles_per_case) {
            if case_price <= Decimal::ZERO {
                return Err(ValidationError::new("invalid_case_price"));
            }
            
            if bottles_per_case <= 0 {
                return Err(ValidationError::new("invalid_bottles_per_case"));
            }
            
            if let Some(calculated_cost) = self.calculated_bottle_cost {
                let expected_cost = case_price / Decimal::from(bottles_per_case);
                if (calculated_cost - expected_cost).abs() > Decimal::new(1, 4) { // Allow 0.0001 tolerance
                    return Err(ValidationError::new("bottle_cost_calculation_mismatch"));
                }
            }
        }
        
        // If we have case_price, we should have bottles_per_case and calculated_bottle_cost
        if self.case_price.is_some() && (self.bottles_per_case.is_none() || self.calculated_bottle_cost.is_none()) {
            return Err(ValidationError::new("incomplete_pricing_information"));
        }
        
        Ok(())
    }
    
    /// Creates a new stock log entry
    pub fn new(
        beverage_id: Uuid,
        admin_id: Uuid,
        quantity_before: i32,
        quantity_change: i32,
        reason: String,
        case_price: Option<Decimal>,
        bottles_per_case: Option<i32>,
    ) -> Self {
        let quantity_after = quantity_before + quantity_change;
        let calculated_bottle_cost = if let (Some(price), Some(count)) = (case_price, bottles_per_case) {
            Some(price / Decimal::from(count))
        } else {
            None
        };
        
        Self {
            id: Uuid::new_v4(),
            beverage_id,
            admin_id,
            quantity_before,
            quantity_after,
            quantity_change,
            reason,
            case_price,
            bottles_per_case,
            calculated_bottle_cost,
            created_at: Utc::now(),
        }
    }
}