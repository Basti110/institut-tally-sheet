//! Cash management service for tracking cash balance and movements
//! 
//! Requirements: 12.1, 12.2, 12.3

use crate::{
    CashMovement, CashMovementType, CashReconciliationReport, CashWithdrawalRequest,
    CashAdjustmentRequest, UserManager, Result, BarTallyError,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;

/// Service for managing cash balance and movements
/// Requirements: 12.1, 12.2, 12.3
pub struct CashManager {
    pub db: Arc<SqlitePool>,
    pub user_manager: Arc<UserManager>,
}

impl CashManager {
    /// Creates a new CashManager instance
    pub fn new(db: Arc<SqlitePool>, user_manager: Arc<UserManager>) -> Self {
        Self { db, user_manager }
    }

    /// Gets the current cash balance
    /// Requirements: 12.2
    pub async fn get_current_balance(&self) -> Result<Decimal> {
        let balance: Option<f64> = sqlx::query_scalar(
            r#"
            SELECT balance_after
            FROM cash_movements
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .fetch_optional(&*self.db)
        .await?;

        Ok(balance
            .map(|b| Decimal::from_f64_retain(b).unwrap_or(Decimal::ZERO))
            .unwrap_or(Decimal::ZERO))
    }

    /// Records a cash receipt (payment received)
    /// Requirements: 12.1
    pub async fn record_receipt(
        &self,
        admin_id: Uuid,
        amount: Decimal,
        description: String,
    ) -> Result<CashMovement> {
        self.validate_admin(admin_id).await?;
        self.validate_positive_amount(amount)?;

        let balance_before = self.get_current_balance().await?;
        let movement = CashMovement::new(
            admin_id,
            amount,
            balance_before,
            CashMovementType::Receipt,
            description,
        );

        self.insert_movement(&movement).await?;
        self.log_admin_action(admin_id, "cash_receipt", &movement.id.to_string(), 
            &format!("Recorded cash receipt: {} EUR", amount)).await?;

        Ok(movement)
    }

    /// Records a cash withdrawal with admin documentation
    /// Requirements: 12.3
    pub async fn record_withdrawal(
        &self,
        admin_id: Uuid,
        request: CashWithdrawalRequest,
    ) -> Result<CashMovement> {
        self.validate_admin(admin_id).await?;
        self.validate_positive_amount(request.amount)?;

        if request.description.trim().is_empty() {
            return Err(BarTallyError::Payment {
                message: "Withdrawal description is required".to_string(),
            });
        }

        let balance_before = self.get_current_balance().await?;
        
        // Check if there's enough cash for withdrawal
        if balance_before < request.amount {
            return Err(BarTallyError::Payment {
                message: format!(
                    "Insufficient cash balance. Current: {} EUR, Requested: {} EUR",
                    balance_before, request.amount
                ),
            });
        }

        // Withdrawals are recorded as negative amounts
        let movement = CashMovement::new(
            admin_id,
            -request.amount,
            balance_before,
            CashMovementType::Withdrawal,
            request.description,
        );

        self.insert_movement(&movement).await?;
        self.log_admin_action(admin_id, "cash_withdrawal", &movement.id.to_string(),
            &format!("Recorded cash withdrawal: {} EUR", request.amount)).await?;

        Ok(movement)
    }

    /// Records a cash adjustment for reconciliation
    /// Requirements: 12.3
    pub async fn record_adjustment(
        &self,
        admin_id: Uuid,
        request: CashAdjustmentRequest,
    ) -> Result<CashMovement> {
        self.validate_admin(admin_id).await?;

        if request.description.trim().is_empty() {
            return Err(BarTallyError::Payment {
                message: "Adjustment description is required".to_string(),
            });
        }

        let balance_before = self.get_current_balance().await?;
        let movement = CashMovement::new(
            admin_id,
            request.amount,
            balance_before,
            CashMovementType::Adjustment,
            request.description,
        );

        self.insert_movement(&movement).await?;
        self.log_admin_action(admin_id, "cash_adjustment", &movement.id.to_string(),
            &format!("Recorded cash adjustment: {} EUR", request.amount)).await?;

        Ok(movement)
    }


    /// Sets the initial cash balance (for system setup)
    pub async fn set_initial_balance(
        &self,
        admin_id: Uuid,
        amount: Decimal,
    ) -> Result<CashMovement> {
        self.validate_admin(admin_id).await?;

        // Check if there are any existing movements
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cash_movements")
            .fetch_one(&*self.db)
            .await?;

        if count > 0 {
            return Err(BarTallyError::Payment {
                message: "Initial balance can only be set when there are no existing cash movements".to_string(),
            });
        }

        let movement = CashMovement::new(
            admin_id,
            amount,
            Decimal::ZERO,
            CashMovementType::InitialBalance,
            "Initial cash balance setup".to_string(),
        );

        self.insert_movement(&movement).await?;
        self.log_admin_action(admin_id, "cash_initial_balance", &movement.id.to_string(),
            &format!("Set initial cash balance: {} EUR", amount)).await?;

        Ok(movement)
    }

    /// Gets all cash movements within a date range
    pub async fn get_movements(
        &self,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<Vec<CashMovement>> {
        let mut query = String::from(
            r#"
            SELECT id, admin_id, amount, balance_before, balance_after, description, created_at
            FROM cash_movements
            WHERE 1=1
            "#,
        );

        if start_date.is_some() {
            query.push_str(" AND created_at >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND created_at <= ?");
        }
        query.push_str(" ORDER BY created_at ASC");

        let mut query_builder = sqlx::query(&query);
        
        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let rows = query_builder.fetch_all(&*self.db).await?;
        
        let mut movements = Vec::new();
        for row in rows {
            movements.push(self.row_to_movement(&row)?);
        }

        Ok(movements)
    }

    /// Gets a specific cash movement by ID
    pub async fn get_movement_by_id(&self, movement_id: Uuid) -> Result<CashMovement> {
        let row = sqlx::query(
            r#"
            SELECT id, admin_id, amount, balance_before, balance_after, description, created_at
            FROM cash_movements
            WHERE id = ?
            "#,
        )
        .bind(movement_id.to_string())
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => self.row_to_movement(&row),
            None => Err(BarTallyError::Payment {
                message: format!("Cash movement with ID {} not found", movement_id),
            }),
        }
    }

    /// Generates a cash reconciliation report for a given period
    /// Requirements: 12.3
    pub async fn generate_reconciliation_report(
        &self,
        admin_id: Uuid,
        period_start: DateTime<Utc>,
        period_end: DateTime<Utc>,
    ) -> Result<CashReconciliationReport> {
        self.validate_admin(admin_id).await?;

        if period_start >= period_end {
            return Err(BarTallyError::Payment {
                message: "Period start must be before period end".to_string(),
            });
        }

        // Get opening balance (balance at period start)
        let opening_balance = self.get_balance_at_time(period_start).await?;

        // Get closing balance (balance at period end)
        let closing_balance = self.get_balance_at_time(period_end).await?;

        // Get all movements in the period
        let movements = self.get_movements(Some(period_start), Some(period_end)).await?;

        // Calculate totals
        let mut total_receipts = Decimal::ZERO;
        let mut total_withdrawals = Decimal::ZERO;

        for movement in &movements {
            if movement.amount > Decimal::ZERO {
                total_receipts += movement.amount;
            } else {
                total_withdrawals += movement.amount.abs();
            }
        }

        let report = CashReconciliationReport::new(
            admin_id,
            period_start,
            period_end,
            opening_balance,
            closing_balance,
            total_receipts,
            total_withdrawals,
            movements,
        );

        self.log_admin_action(admin_id, "cash_reconciliation_report", &report.report_id.to_string(),
            &format!("Generated reconciliation report for {} to {}", period_start, period_end)).await?;

        Ok(report)
    }

    /// Gets the cash balance at a specific point in time
    async fn get_balance_at_time(&self, timestamp: DateTime<Utc>) -> Result<Decimal> {
        let balance: Option<f64> = sqlx::query_scalar(
            r#"
            SELECT balance_after
            FROM cash_movements
            WHERE created_at <= ?
            ORDER BY created_at DESC
            LIMIT 1
            "#,
        )
        .bind(timestamp.to_rfc3339())
        .fetch_optional(&*self.db)
        .await?;

        Ok(balance
            .map(|b| Decimal::from_f64_retain(b).unwrap_or(Decimal::ZERO))
            .unwrap_or(Decimal::ZERO))
    }


    /// Checks for discrepancies between expected and actual balance
    /// Requirements: 12.3
    pub async fn check_balance_discrepancy(
        &self,
        admin_id: Uuid,
        actual_balance: Decimal,
    ) -> Result<Option<Decimal>> {
        self.validate_admin(admin_id).await?;

        let expected_balance = self.get_current_balance().await?;
        let discrepancy = actual_balance - expected_balance;

        if discrepancy != Decimal::ZERO {
            self.log_admin_action(admin_id, "cash_discrepancy_check", "",
                &format!("Cash discrepancy detected: expected {} EUR, actual {} EUR, difference {} EUR",
                    expected_balance, actual_balance, discrepancy)).await?;
            Ok(Some(discrepancy))
        } else {
            Ok(None)
        }
    }

    /// Gets summary statistics for cash movements
    pub async fn get_summary_stats(&self) -> Result<CashSummaryStats> {
        let current_balance = self.get_current_balance().await?;

        let total_receipts: Option<f64> = sqlx::query_scalar(
            "SELECT SUM(amount) FROM cash_movements WHERE amount > 0"
        )
        .fetch_optional(&*self.db)
        .await?
        .flatten();

        let total_withdrawals: Option<f64> = sqlx::query_scalar(
            "SELECT SUM(ABS(amount)) FROM cash_movements WHERE amount < 0"
        )
        .fetch_optional(&*self.db)
        .await?
        .flatten();

        let movement_count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM cash_movements"
        )
        .fetch_one(&*self.db)
        .await?;

        Ok(CashSummaryStats {
            current_balance,
            total_receipts: Decimal::from_f64_retain(total_receipts.unwrap_or(0.0))
                .unwrap_or(Decimal::ZERO),
            total_withdrawals: Decimal::from_f64_retain(total_withdrawals.unwrap_or(0.0))
                .unwrap_or(Decimal::ZERO),
            movement_count: movement_count as u64,
        })
    }

    // Helper methods

    /// Validates that the user is an admin
    async fn validate_admin(&self, admin_id: Uuid) -> Result<()> {
        let admin = self.user_manager.get_user_by_id(admin_id).await?;
        if !admin.is_admin {
            return Err(BarTallyError::Authorization {
                message: "Only admin users can perform cash management operations".to_string(),
            });
        }
        Ok(())
    }

    /// Validates that an amount is positive
    fn validate_positive_amount(&self, amount: Decimal) -> Result<()> {
        if amount <= Decimal::ZERO {
            return Err(BarTallyError::Payment {
                message: "Amount must be positive".to_string(),
            });
        }
        Ok(())
    }

    /// Inserts a cash movement into the database
    async fn insert_movement(&self, movement: &CashMovement) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO cash_movements (id, admin_id, amount, balance_before, balance_after, description, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(movement.id.to_string())
        .bind(movement.admin_id.to_string())
        .bind(movement.amount.to_f64().unwrap_or(0.0))
        .bind(movement.balance_before.to_f64().unwrap_or(0.0))
        .bind(movement.balance_after.to_f64().unwrap_or(0.0))
        .bind(&movement.description)
        .bind(movement.created_at.to_rfc3339())
        .execute(&*self.db)
        .await?;

        Ok(())
    }

    /// Converts a database row to a CashMovement
    fn row_to_movement(&self, row: &sqlx::sqlite::SqliteRow) -> Result<CashMovement> {
        let id_str: String = row.get("id");
        let id = Uuid::parse_str(&id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let admin_id_str: String = row.get("admin_id");
        let admin_id = Uuid::parse_str(&admin_id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let amount: f64 = row.get("amount");
        let balance_before: f64 = row.get("balance_before");
        let balance_after: f64 = row.get("balance_after");

        let created_at_str: String = row.get("created_at");
        let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        // Determine movement type based on amount and description
        let description: String = row.get("description");
        let movement_type = if description.contains("Initial") {
            CashMovementType::InitialBalance
        } else if description.contains("adjustment") || description.contains("Adjustment") {
            CashMovementType::Adjustment
        } else if amount < 0.0 {
            CashMovementType::Withdrawal
        } else {
            CashMovementType::Receipt
        };

        Ok(CashMovement {
            id,
            admin_id,
            amount: Decimal::from_f64_retain(amount).unwrap_or(Decimal::ZERO),
            balance_before: Decimal::from_f64_retain(balance_before).unwrap_or(Decimal::ZERO),
            balance_after: Decimal::from_f64_retain(balance_after).unwrap_or(Decimal::ZERO),
            movement_type,
            description,
            created_at,
        })
    }

    /// Logs an admin action
    async fn log_admin_action(
        &self,
        admin_id: Uuid,
        action_type: &str,
        target_id: &str,
        details: &str,
    ) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO admin_action_logs (id, admin_id, action_type, target_id, details, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(admin_id.to_string())
        .bind(action_type)
        .bind(target_id)
        .bind(details)
        .bind(Utc::now().to_rfc3339())
        .execute(&*self.db)
        .await?;

        Ok(())
    }
}

/// Summary statistics for cash movements
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CashSummaryStats {
    pub current_balance: Decimal,
    pub total_receipts: Decimal,
    pub total_withdrawals: Decimal,
    pub movement_count: u64,
}
