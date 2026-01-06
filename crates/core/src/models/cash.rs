//! Cash management data models

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Represents a cash movement (receipt or withdrawal)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashMovement {
    pub id: Uuid,
    pub admin_id: Uuid,
    pub amount: Decimal, // Positive for receipts, negative for withdrawals
    pub balance_before: Decimal,
    pub balance_after: Decimal,
    pub movement_type: CashMovementType,
    pub description: String,
    pub created_at: DateTime<Utc>,
}

/// Type of cash movement
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum CashMovementType {
    /// Cash received from user payment
    Receipt,
    /// Cash withdrawn from register
    Withdrawal,
    /// Initial balance setup
    InitialBalance,
    /// Adjustment for reconciliation
    Adjustment,
}

impl std::fmt::Display for CashMovementType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CashMovementType::Receipt => write!(f, "Receipt"),
            CashMovementType::Withdrawal => write!(f, "Withdrawal"),
            CashMovementType::InitialBalance => write!(f, "InitialBalance"),
            CashMovementType::Adjustment => write!(f, "Adjustment"),
        }
    }
}

impl CashMovement {
    /// Creates a new cash movement
    pub fn new(
        admin_id: Uuid,
        amount: Decimal,
        balance_before: Decimal,
        movement_type: CashMovementType,
        description: String,
    ) -> Self {
        let balance_after = balance_before + amount;
        Self {
            id: Uuid::new_v4(),
            admin_id,
            amount,
            balance_before,
            balance_after,
            movement_type,
            description,
            created_at: Utc::now(),
        }
    }
}

/// Cash reconciliation report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashReconciliationReport {
    pub report_id: Uuid,
    pub generated_at: DateTime<Utc>,
    pub generated_by: Uuid,
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
    pub opening_balance: Decimal,
    pub closing_balance: Decimal,
    pub total_receipts: Decimal,
    pub total_withdrawals: Decimal,
    pub expected_balance: Decimal,
    pub actual_balance: Option<Decimal>,
    pub discrepancy: Option<Decimal>,
    pub movements: Vec<CashMovement>,
}

impl CashReconciliationReport {
    /// Creates a new reconciliation report
    pub fn new(
        generated_by: Uuid,
        period_start: DateTime<Utc>,
        period_end: DateTime<Utc>,
        opening_balance: Decimal,
        closing_balance: Decimal,
        total_receipts: Decimal,
        total_withdrawals: Decimal,
        movements: Vec<CashMovement>,
    ) -> Self {
        let expected_balance = opening_balance + total_receipts - total_withdrawals;
        Self {
            report_id: Uuid::new_v4(),
            generated_at: Utc::now(),
            generated_by,
            period_start,
            period_end,
            opening_balance,
            closing_balance,
            total_receipts,
            total_withdrawals,
            expected_balance,
            actual_balance: None,
            discrepancy: None,
            movements,
        }
    }

    /// Sets the actual balance and calculates discrepancy
    pub fn set_actual_balance(&mut self, actual_balance: Decimal) {
        self.actual_balance = Some(actual_balance);
        self.discrepancy = Some(actual_balance - self.expected_balance);
    }

    /// Returns true if there is a discrepancy
    pub fn has_discrepancy(&self) -> bool {
        self.discrepancy.map(|d| d != Decimal::ZERO).unwrap_or(false)
    }
}

/// Request to record a cash withdrawal
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashWithdrawalRequest {
    pub amount: Decimal,
    pub description: String,
}

/// Request to record a cash adjustment
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashAdjustmentRequest {
    pub amount: Decimal,
    pub description: String,
}
