//! Interest calculation and Pfand management service

use crate::errors::BarTallyError;
use crate::models::{
    InterestApplication, InterestConfig, PfandTracking, PfandType, Transaction, TransactionType, User,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

#[derive(Debug)]
pub struct InterestService {
    db: Arc<SqlitePool>,
}

#[derive(Debug, thiserror::Error)]
pub enum InterestError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Database error: {0}")]
    DatabaseError(String),
    #[error("Interest configuration not found: {0}")]
    ConfigNotFound(String),
    #[error("Invalid interest rate: {0}")]
    InvalidRate(String),
    #[error("User not found: {0}")]
    UserNotFound(Uuid),
    #[error("Beverage not found: {0}")]
    BeverageNotFound(Uuid),
    #[error("Invalid Pfand amount: {0}")]
    InvalidPfandAmount(String),
    #[error("Insufficient Pfand balance for return")]
    InsufficientPfandBalance,
    #[error("Transaction creation failed: {0}")]
    TransactionFailed(String),
}

impl From<InterestError> for BarTallyError {
    fn from(err: InterestError) -> Self {
        BarTallyError::Interest(err.to_string())
    }
}

impl InterestService {
    pub fn new(db: Arc<SqlitePool>) -> Self {
        Self { db }
    }

    /// Get active interest configuration by name
    pub async fn get_interest_config(&self, name: &str) -> Result<InterestConfig, InterestError> {
        let row = sqlx::query!(
            r#"
            SELECT id, name, rate, is_active, created_at, updated_at
            FROM interest_config 
            WHERE name = ? AND is_active = TRUE
            "#,
            name
        )
        .fetch_optional(&*self.db)
        .await?;

        if let Some(row) = row {
            Ok(InterestConfig {
                id: Uuid::parse_str(&row.id).map_err(|_| InterestError::ConfigNotFound(name.to_string()))?,
                name: row.name,
                rate: Decimal::try_from(row.rate).map_err(|_| InterestError::InvalidRate("Invalid rate format".to_string()))?,
                is_active: row.is_active,
                created_at: DateTime::parse_from_rfc3339(&row.created_at)
                    .map_err(|_| InterestError::ConfigNotFound(name.to_string()))?
                    .with_timezone(&Utc),
                updated_at: DateTime::parse_from_rfc3339(&row.updated_at)
                    .map_err(|_| InterestError::ConfigNotFound(name.to_string()))?
                    .with_timezone(&Utc),
            })
        } else {
            Err(InterestError::ConfigNotFound(name.to_string()))
        }
    }

    /// Update interest configuration
    pub async fn update_interest_config(
        &self,
        name: &str,
        rate: Decimal,
    ) -> Result<InterestConfig, InterestError> {
        if rate < Decimal::ZERO {
            return Err(InterestError::InvalidRate(
                "Interest rate cannot be negative".to_string(),
            ));
        }

        let now = Utc::now();
        let rate_f64 = rate.to_string().parse::<f64>().map_err(|_| {
            InterestError::InvalidRate("Rate conversion failed".to_string())
        })?;
        
        let now_str = now.to_rfc3339();
        sqlx::query!(
            r#"
            UPDATE interest_config 
            SET rate = ?, updated_at = ?
            WHERE name = ? AND is_active = TRUE
            "#,
            rate_f64,
            now_str,
            name
        )
        .execute(&*self.db)
        .await?;

        self.get_interest_config(name).await
    }

    /// Calculate interest for a user based on their balance and time period
    pub async fn calculate_interest(
        &self,
        _user_id: Uuid,
        balance: Decimal,
        period_start: DateTime<Utc>,
        period_end: DateTime<Utc>,
    ) -> Result<Decimal, InterestError> {
        let config_name = if balance >= Decimal::ZERO {
            "positive_balance"
        } else {
            "negative_balance"
        };

        let config = self.get_interest_config(config_name).await?;
        
        // Calculate time period in days
        let duration = period_end - period_start;
        let days = Decimal::from(duration.num_days());
        
        // Simple interest calculation: balance * rate * (days / 365)
        let interest = balance * config.rate * (days / Decimal::from(365));
        
        Ok(interest)
    }

    /// Apply interest to a user's account
    pub async fn apply_interest(
        &self,
        user_id: Uuid,
        period_start: DateTime<Utc>,
        period_end: DateTime<Utc>,
    ) -> Result<InterestApplication, InterestError> {
        let mut tx = self.db.begin().await?;

        // Get current user balance
        let user_id_str = user_id.to_string();
        let user_row = sqlx::query!(
            r#"
            SELECT id, name, email, fantasy_name, password_hash,
                   tick_balance, is_admin, created_at, updated_at
            FROM users WHERE id = ?
            "#,
            user_id_str
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(InterestError::UserNotFound(user_id))?;

        let balance_before = Decimal::try_from(user_row.tick_balance).map_err(|_| {
            InterestError::InvalidRate("Invalid balance format".to_string())
        })?;
        
        let interest_amount = self
            .calculate_interest(user_id, balance_before, period_start, period_end)
            .await?;

        // Skip if interest amount is negligible (less than 0.01)
        if interest_amount.abs() < Decimal::from_f32_retain(0.01).unwrap() {
            tx.rollback().await?;
            return Ok(InterestApplication::new(
                user_id,
                balance_before,
                balance_before,
                Decimal::ZERO,
                Decimal::ZERO,
                period_start,
                period_end,
                Uuid::new_v4(), // Dummy transaction ID since no transaction was created
            ));
        }

        let balance_after = balance_before + interest_amount;
        let config_name = if balance_before >= Decimal::ZERO {
            "positive_balance"
        } else {
            "negative_balance"
        };
        let config = self.get_interest_config(config_name).await?;

        // Create transaction for interest application
        let transaction = Transaction::new(
            user_id,
            None, // No beverage involved
            TransactionType::InterestCharge,
            Decimal::ZERO, // No real currency amount
            interest_amount,
            None, // No tick price
            None, // No beverage price
            format!(
                "Interest {} for period {} to {}",
                if interest_amount >= Decimal::ZERO {
                    "bonus"
                } else {
                    "charge"
                },
                period_start.format("%Y-%m-%d"),
                period_end.format("%Y-%m-%d")
            ),
        );

        // Convert values for database storage
        let transaction_type_str = match transaction.transaction_type {
            TransactionType::InterestCharge => "InterestCharge",
            TransactionType::BeveragePurchase => "BeveragePurchase",
            TransactionType::TickPurchase => "TickPurchase",
            TransactionType::PrepaidCardPurchase => "PrepaidCardPurchase",
            TransactionType::PayPalPayment => "PayPalPayment",
            TransactionType::CashPayment => "CashPayment",
            TransactionType::AdminAdjustment => "AdminAdjustment",
            TransactionType::PfandDeposit => "PfandDeposit",
            TransactionType::PfandReturn => "PfandReturn",
        };

        // Insert transaction
        let transaction_id_str = transaction.id.to_string();
        let transaction_user_id_str = transaction.user_id.to_string();
        let transaction_beverage_id_str = transaction.beverage_id.map(|id| id.to_string());
        let transaction_amount_f64 = transaction.amount.to_string().parse::<f64>().unwrap_or(0.0);
        let transaction_tick_amount_f64 = transaction.tick_amount.to_string().parse::<f64>().unwrap_or(0.0);
        let transaction_tick_price_f64 = transaction.tick_price_at_time.map(|p| p.to_string().parse::<f64>().unwrap_or(0.0));
        let transaction_beverage_price_f64 = transaction.beverage_price_at_time.map(|p| p.to_string().parse::<f64>().unwrap_or(0.0));
        let transaction_created_str = transaction.created_at.to_rfc3339();
        
        sqlx::query!(
            r#"
            INSERT INTO transactions (
                id, user_id, beverage_id, transaction_type, amount, tick_amount,
                tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            transaction_id_str,
            transaction_user_id_str,
            transaction_beverage_id_str,
            transaction_type_str,
            transaction_amount_f64,
            transaction_tick_amount_f64,
            transaction_tick_price_f64,
            transaction_beverage_price_f64,
            transaction.description,
            transaction.is_reverted,
            transaction_created_str
        )
        .execute(&mut *tx)
        .await?;

        // Update user balance
        let balance_after_f64 = balance_after.to_string().parse::<f64>().unwrap_or(0.0);
        let now_str = Utc::now().to_rfc3339();
        let user_id_str2 = user_id.to_string();
        sqlx::query!(
            "UPDATE users SET tick_balance = ?, updated_at = ? WHERE id = ?",
            balance_after_f64,
            now_str,
            user_id_str2
        )
        .execute(&mut *tx)
        .await?;

        // Create interest application record
        let application = InterestApplication::new(
            user_id,
            balance_before,
            balance_after,
            interest_amount,
            config.rate,
            period_start,
            period_end,
            transaction.id,
        );

        // Create temporary variables to avoid lifetime issues
        let app_id = application.id.to_string();
        let user_id = application.user_id.to_string();
        let balance_before = application.balance_before.to_string().parse::<f64>().unwrap_or(0.0);
        let balance_after = application.balance_after.to_string().parse::<f64>().unwrap_or(0.0);
        let interest_amount = application.interest_amount.to_string().parse::<f64>().unwrap_or(0.0);
        let interest_rate = application.interest_rate.to_string().parse::<f64>().unwrap_or(0.0);
        let period_start = application.calculation_period_start.to_rfc3339();
        let period_end = application.calculation_period_end.to_rfc3339();
        let transaction_id = application.transaction_id.to_string();
        let created_at = application.created_at.to_rfc3339();

        sqlx::query!(
            r#"
            INSERT INTO interest_applications (
                id, user_id, balance_before, balance_after, interest_amount,
                interest_rate, calculation_period_start, calculation_period_end,
                transaction_id, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            app_id,
            user_id,
            balance_before,
            balance_after,
            interest_amount,
            interest_rate,
            period_start,
            period_end,
            transaction_id,
            created_at
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(application)
    }

    /// Apply interest to all users for a given period
    pub async fn apply_interest_to_all_users(
        &self,
        period_start: DateTime<Utc>,
        period_end: DateTime<Utc>,
    ) -> Result<Vec<InterestApplication>, InterestError> {
        // Get all users
        let user_rows = sqlx::query!(
            r#"
            SELECT id, name, email, fantasy_name, password_hash,
                   tick_balance, is_admin, created_at, updated_at
            FROM users
            "#
        )
        .fetch_all(&*self.db)
        .await?;

        let mut users = Vec::new();
        for row in user_rows {
            let user = User {
                id: Uuid::parse_str(&row.id).map_err(|_| InterestError::DatabaseError("Invalid UUID".to_string()))?,
                name: row.name,
                email: row.email,
                fantasy_name: row.fantasy_name,
                password_hash: row.password_hash,
                tick_balance: Decimal::try_from(row.tick_balance).map_err(|_| InterestError::DatabaseError("Invalid decimal".to_string()))?,
                is_admin: row.is_admin,
                nfc_identifiers: Vec::new(), // Will be loaded separately if needed
                created_at: DateTime::parse_from_rfc3339(&row.created_at)
                    .map_err(|_| InterestError::DatabaseError("Invalid datetime".to_string()))?
                    .with_timezone(&Utc),
                updated_at: DateTime::parse_from_rfc3339(&row.updated_at)
                    .map_err(|_| InterestError::DatabaseError("Invalid datetime".to_string()))?
                    .with_timezone(&Utc),
            };
            users.push(user);
        }

        let mut applications = Vec::new();
        for user in users {
            match self.apply_interest(user.id, period_start, period_end).await {
                Ok(application) => {
                    if application.interest_amount != Decimal::ZERO {
                        applications.push(application);
                    }
                }
                Err(e) => {
                    // Log error but continue with other users
                    eprintln!("Failed to apply interest to user {}: {}", user.id, e);
                }
            }
        }

        Ok(applications)
    }

    /// Process Pfand deposit
    pub async fn process_pfand_deposit(
        &self,
        user_id: Uuid,
        beverage_id: Uuid,
        quantity: i32,
    ) -> Result<PfandTracking, InterestError> {
        if quantity <= 0 {
            return Err(InterestError::InvalidPfandAmount(
                "Quantity must be positive".to_string(),
            ));
        }

        let mut tx = self.db.begin().await?;

        // Get beverage with Pfand cost
        let beverage = sqlx::query!(
            "SELECT pfand_cost FROM beverages WHERE id = ?",
            beverage_id
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(InterestError::BeverageNotFound(beverage_id))?;

        let pfand_cost = beverage
            .pfand_cost
            .ok_or_else(|| {
                InterestError::InvalidPfandAmount("Beverage has no Pfand cost".to_string())
            })?;

        let pfand_amount = Decimal::try_from(pfand_cost).map_err(|_| {
            InterestError::InvalidPfandAmount("Invalid Pfand cost format".to_string())
        })?;

        let total_pfand = pfand_amount * Decimal::from(quantity);

        // Create transaction for Pfand deposit
        let transaction = Transaction::new(
            user_id,
            Some(beverage_id),
            TransactionType::PfandDeposit,
            total_pfand, // Real currency amount
            -total_pfand, // Negative tick amount (user pays)
            None, // No tick price conversion for Pfand
            Some(pfand_amount), // Pfand amount per container
            format!("Pfand deposit: {} containers", quantity),
        );

        // Insert transaction
        // Insert transaction
        let tx_id = transaction.id.to_string();
        let tx_user_id = transaction.user_id.to_string();
        let tx_beverage_id = transaction.beverage_id.map(|id| id.to_string());
        let tx_type_str = match transaction.transaction_type {
            TransactionType::PfandDeposit => "PfandDeposit",
            TransactionType::PfandReturn => "PfandReturn",
            TransactionType::InterestCharge => "InterestCharge",
            _ => "Other",
        };
        let tx_amount = transaction.amount.to_string();
        let tx_tick_amount = transaction.tick_amount.to_string();
        let tx_tick_price = transaction.tick_price_at_time.map(|p| p.to_string());
        let tx_beverage_price = transaction.beverage_price_at_time.map(|p| p.to_string());
        let tx_created_at = transaction.created_at.to_rfc3339();

        sqlx::query!(
            r#"
            INSERT INTO transactions (
                id, user_id, beverage_id, transaction_type, amount, tick_amount,
                tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            tx_id,
            tx_user_id,
            tx_beverage_id,
            tx_type_str,
            tx_amount,
            tx_tick_amount,
            tx_tick_price,
            tx_beverage_price,
            transaction.description,
            transaction.is_reverted,
            tx_created_at
        )
        .execute(&mut *tx)
        .await?;

        // Update user balance (subtract Pfand deposit)
        let total_pfand_str = total_pfand.to_string();
        let now = Utc::now().to_rfc3339();
        let user_id_str = user_id.to_string();
        sqlx::query!(
            "UPDATE users SET tick_balance = tick_balance - ?, updated_at = ? WHERE id = ?",
            total_pfand_str,
            now,
            user_id_str
        )
        .execute(&mut *tx)
        .await?;

        // Create Pfand tracking record
        let pfand_tracking = PfandTracking::new(
            user_id,
            beverage_id,
            pfand_amount,
            quantity,
            PfandType::Deposit,
            transaction.id,
        );

        // Insert Pfand tracking record
        let pf_id = pfand_tracking.id.to_string();
        let pf_user_id = pfand_tracking.user_id.to_string();
        let pf_beverage_id = pfand_tracking.beverage_id.to_string();
        let pf_amount = pfand_tracking.pfand_amount.to_string();
        let pf_total = pfand_tracking.total_pfand.to_string();
        let pf_type_str = match pfand_tracking.pfand_type {
            PfandType::Deposit => "Deposit",
            PfandType::Return => "Return",
        };
        let pf_tx_id = pfand_tracking.transaction_id.to_string();
        let pf_created_at = pfand_tracking.created_at.to_rfc3339();

        sqlx::query!(
            r#"
            INSERT INTO pfand_tracking (
                id, user_id, beverage_id, pfand_amount, quantity, total_pfand,
                pfand_type, transaction_id, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            pf_id,
            pf_user_id,
            pf_beverage_id,
            pf_amount,
            pfand_tracking.quantity,
            pf_total,
            pf_type_str,
            pf_tx_id,
            pf_created_at
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(pfand_tracking)
    }

    /// Process Pfand return
    pub async fn process_pfand_return(
        &self,
        user_id: Uuid,
        beverage_id: Uuid,
        quantity: i32,
    ) -> Result<PfandTracking, InterestError> {
        if quantity <= 0 {
            return Err(InterestError::InvalidPfandAmount(
                "Quantity must be positive".to_string(),
            ));
        }

        let mut tx = self.db.begin().await?;

        // Get beverage with Pfand cost
        let beverage = sqlx::query!(
            "SELECT pfand_cost FROM beverages WHERE id = ?",
            beverage_id
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(InterestError::BeverageNotFound(beverage_id))?;

        let pfand_cost = beverage
            .pfand_cost
            .ok_or_else(|| {
                InterestError::InvalidPfandAmount("Beverage has no Pfand cost".to_string())
            })?;

        let pfand_amount = Decimal::try_from(pfand_cost).map_err(|_| {
            InterestError::InvalidPfandAmount("Invalid Pfand cost format".to_string())
        })?;

        // Check if user has enough Pfand deposits to return
        let user_id_str = user_id.to_string();
        let beverage_id_str = beverage_id.to_string();
        let total_deposits: i32 = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(SUM(
                CASE 
                    WHEN pfand_type = 'Deposit' THEN quantity
                    WHEN pfand_type = 'Return' THEN -quantity
                    ELSE 0
                END
            ), 0) as total
            FROM pfand_tracking 
            WHERE user_id = ? AND beverage_id = ?
            "#,
            user_id_str,
            beverage_id_str
        )
        .fetch_one(&mut *tx)
        .await?;

        let available_deposits = total_deposits;
        if available_deposits < quantity {
            return Err(InterestError::InsufficientPfandBalance);
        }

        let total_pfand = pfand_amount * Decimal::from(quantity);

        // Create transaction for Pfand return
        let transaction = Transaction::new(
            user_id,
            Some(beverage_id),
            TransactionType::PfandReturn,
            total_pfand, // Real currency amount
            total_pfand, // Positive tick amount (user receives)
            None, // No tick price conversion for Pfand
            Some(pfand_amount), // Pfand amount per container
            format!("Pfand return: {} containers", quantity),
        );

        // Insert transaction
        let tx_id = transaction.id.to_string();
        let tx_user_id = transaction.user_id.to_string();
        let tx_beverage_id = transaction.beverage_id.map(|id| id.to_string());
        let tx_type_str = match transaction.transaction_type {
            TransactionType::PfandReturn => "PfandReturn",
            TransactionType::PfandDeposit => "PfandDeposit",
            TransactionType::InterestCharge => "InterestCharge",
            _ => "Other",
        };
        let tx_amount = transaction.amount.to_string();
        let tx_tick_amount = transaction.tick_amount.to_string();
        let tx_tick_price = transaction.tick_price_at_time.map(|p| p.to_string());
        let tx_beverage_price = transaction.beverage_price_at_time.map(|p| p.to_string());
        let tx_created_at = transaction.created_at.to_rfc3339();

        sqlx::query!(
            r#"
            INSERT INTO transactions (
                id, user_id, beverage_id, transaction_type, amount, tick_amount,
                tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            tx_id,
            tx_user_id,
            tx_beverage_id,
            tx_type_str,
            tx_amount,
            tx_tick_amount,
            tx_tick_price,
            tx_beverage_price,
            transaction.description,
            transaction.is_reverted,
            tx_created_at
        )
        .execute(&mut *tx)
        .await?;

        // Create Pfand tracking record
        let pfand_tracking = PfandTracking::new(
            user_id,
            beverage_id,
            pfand_amount,
            quantity,
            PfandType::Return,
            transaction.id,
        );

        // Insert Pfand tracking record
        let pf_id = pfand_tracking.id.to_string();
        let pf_user_id = pfand_tracking.user_id.to_string();
        let pf_beverage_id = pfand_tracking.beverage_id.to_string();
        let pf_amount = pfand_tracking.pfand_amount.to_string();
        let pf_total = pfand_tracking.total_pfand.to_string();
        let pf_type_str = match pfand_tracking.pfand_type {
            PfandType::Deposit => "Deposit",
            PfandType::Return => "Return",
        };
        let pf_tx_id = pfand_tracking.transaction_id.to_string();
        let pf_created_at = pfand_tracking.created_at.to_rfc3339();

        sqlx::query!(
            r#"
            INSERT INTO pfand_tracking (
                id, user_id, beverage_id, pfand_amount, quantity, total_pfand,
                pfand_type, transaction_id, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            pf_id,
            pf_user_id,
            pf_beverage_id,
            pf_amount,
            pfand_tracking.quantity,
            pf_total,
            pf_type_str,
            pf_tx_id,
            pf_created_at
        )
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(pfand_tracking)
    }

    /// Get Pfand balance for a user and beverage
    pub async fn get_pfand_balance(
        &self,
        user_id: Uuid,
        beverage_id: Uuid,
    ) -> Result<i32, InterestError> {
        let user_id_str = user_id.to_string();
        let beverage_id_str = beverage_id.to_string();
        let balance: i32 = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(SUM(
                CASE 
                    WHEN pfand_type = 'Deposit' THEN quantity
                    WHEN pfand_type = 'Return' THEN -quantity
                    ELSE 0
                END
            ), 0) as balance
            FROM pfand_tracking 
            WHERE user_id = ? AND beverage_id = ?
            "#,
            user_id_str,
            beverage_id_str
        )
        .fetch_one(&*self.db)
        .await?;

        Ok(balance)
    }

    /// Get all Pfand balances for a user
    pub async fn get_user_pfand_balances(
        &self,
        user_id: Uuid,
    ) -> Result<HashMap<Uuid, i32>, InterestError> {
        let user_id_str = user_id.to_string();
        let balances = sqlx::query!(
            r#"
            SELECT beverage_id as "beverage_id: Uuid",
                   COALESCE(SUM(
                       CASE 
                           WHEN pfand_type = 'Deposit' THEN quantity
                           WHEN pfand_type = 'Return' THEN -quantity
                           ELSE 0
                       END
                   ), 0) as balance
            FROM pfand_tracking 
            WHERE user_id = ?
            GROUP BY beverage_id
            HAVING balance > 0
            "#,
            user_id_str
        )
        .fetch_all(&*self.db)
        .await?;

        let mut result = HashMap::new();
        for row in balances {
            result.insert(row.beverage_id, row.balance);
        }

        Ok(result)
    }

    /// Get interest application history for a user
    pub async fn get_user_interest_history(
        &self,
        user_id: Uuid,
        limit: Option<i64>,
    ) -> Result<Vec<InterestApplication>, InterestError> {
        let limit = limit.unwrap_or(50);
        
        let user_id_str = user_id.to_string();
        let application_rows = sqlx::query!(
            r#"
            SELECT id, user_id, balance_before, balance_after, interest_amount,
                   interest_rate, calculation_period_start, calculation_period_end,
                   transaction_id, created_at
            FROM interest_applications 
            WHERE user_id = ?
            ORDER BY created_at DESC
            LIMIT ?
            "#,
            user_id_str,
            limit
        )
        .fetch_all(&*self.db)
        .await?;

        let mut applications = Vec::new();
        for row in application_rows {
            let application = InterestApplication {
                id: Uuid::parse_str(&row.id).map_err(|_| InterestError::DatabaseError("Invalid UUID".to_string()))?,
                user_id: Uuid::parse_str(&row.user_id).map_err(|_| InterestError::DatabaseError("Invalid UUID".to_string()))?,
                balance_before: Decimal::try_from(row.balance_before).map_err(|_| InterestError::DatabaseError("Invalid decimal".to_string()))?,
                balance_after: Decimal::try_from(row.balance_after).map_err(|_| InterestError::DatabaseError("Invalid decimal".to_string()))?,
                interest_amount: Decimal::try_from(row.interest_amount).map_err(|_| InterestError::DatabaseError("Invalid decimal".to_string()))?,
                interest_rate: Decimal::try_from(row.interest_rate).map_err(|_| InterestError::DatabaseError("Invalid decimal".to_string()))?,
                calculation_period_start: DateTime::parse_from_rfc3339(&row.calculation_period_start)
                    .map_err(|_| InterestError::DatabaseError("Invalid datetime".to_string()))?
                    .with_timezone(&Utc),
                calculation_period_end: DateTime::parse_from_rfc3339(&row.calculation_period_end)
                    .map_err(|_| InterestError::DatabaseError("Invalid datetime".to_string()))?
                    .with_timezone(&Utc),
                transaction_id: Uuid::parse_str(&row.transaction_id).map_err(|_| InterestError::DatabaseError("Invalid UUID".to_string()))?,
                created_at: DateTime::parse_from_rfc3339(&row.created_at)
                    .map_err(|_| InterestError::DatabaseError("Invalid datetime".to_string()))?
                    .with_timezone(&Utc),
            };
            applications.push(application);
        }

        Ok(applications)
    }
}