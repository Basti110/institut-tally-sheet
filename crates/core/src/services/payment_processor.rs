//! Payment processing service

use crate::{Payment, PrepaidCard, PaymentMethod, PaymentStatus, Transaction, TransactionType, UserManager, Result, BarTallyError};
use chrono::Utc;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;

pub struct PaymentProcessor {
    pub db: Arc<SqlitePool>,
    pub user_manager: Arc<UserManager>,
    // TODO: Add PayPal client when implementing actual PayPal integration
}

impl PaymentProcessor {
    pub fn new(db: Arc<SqlitePool>, user_manager: Arc<UserManager>) -> Self {
        Self { db, user_manager }
    }

    /// Process PayPal payment for tick purchase
    /// Requirements: 5.1, 5.2, 5.3
    pub async fn process_paypal_payment(&self, user_id: Uuid, amount: Decimal) -> Result<Payment> {
        // Validate user exists
        let _user = self.user_manager.get_user_by_id(user_id).await?;

        // Validate amount
        if amount <= Decimal::ZERO {
            return Err(BarTallyError::Payment {
                message: "Payment amount must be positive".to_string(),
            });
        }

        // For now, simulate PayPal payment processing
        // In a real implementation, this would integrate with PayPal API
        let external_transaction_id = format!("PAYPAL_{}", Uuid::new_v4());

        // Calculate tick amount (1:1 ratio for now, could be configurable)
        let tick_amount = amount;

        // Create payment record
        let mut payment = Payment::new(user_id, PaymentMethod::PayPal, amount, tick_amount);
        payment.external_transaction_id = Some(external_transaction_id);
        payment.status = PaymentStatus::Completed;
        payment.processed_at = Some(Utc::now());

        // Start database transaction
        let mut tx = self.db.begin().await?;

        // Insert payment record
        sqlx::query(
            r#"
            INSERT INTO payments (id, user_id, payment_method, amount, tick_amount, bonus_ticks, external_transaction_id, admin_id, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(payment.id.to_string())
        .bind(payment.user_id.to_string())
        .bind("PayPal")
        .bind(payment.amount.to_f64().unwrap_or(0.0))
        .bind(payment.tick_amount.to_f64().unwrap_or(0.0))
        .bind(0.0) // No bonus for regular PayPal payments
        .bind(&payment.external_transaction_id)
        .bind(None::<String>) // No admin required for PayPal
        .bind(payment.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Create transaction record
        let transaction = Transaction::new(
            user_id,
            None, // No beverage involved
            TransactionType::PayPalPayment,
            amount,
            tick_amount,
            Some(Decimal::ONE), // 1 EUR = 1 tick for now
            None,
            format!("PayPal payment: {} EUR", amount),
        );

        sqlx::query(
            r#"
            INSERT INTO transactions (id, user_id, beverage_id, transaction_type, amount, tick_amount, tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(transaction.id.to_string())
        .bind(transaction.user_id.to_string())
        .bind(transaction.beverage_id.map(|id| id.to_string()))
        .bind("PayPalPayment")
        .bind(transaction.amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(transaction.beverage_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(&transaction.description)
        .bind(transaction.is_reverted)
        .bind(transaction.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Update user's tick balance
        sqlx::query(
            r#"
            UPDATE users 
            SET tick_balance = tick_balance + ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(tick_amount.to_f64().unwrap_or(0.0))
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;

        // Commit transaction
        tx.commit().await?;

        Ok(payment)
    }

    /// Process cash payment with admin verification
    /// Requirements: 5.2, 5.3
    pub async fn process_cash_payment(&self, user_id: Uuid, amount: Decimal, admin_id: Uuid) -> Result<Payment> {
        // Validate user exists
        let _user = self.user_manager.get_user_by_id(user_id).await?;

        // Validate admin exists and has admin privileges
        let admin = self.user_manager.get_user_by_id(admin_id).await?;
        if !admin.is_admin {
            return Err(BarTallyError::Authorization {
                message: "Only admin users can process cash payments".to_string(),
            });
        }

        // Validate amount
        if amount <= Decimal::ZERO {
            return Err(BarTallyError::Payment {
                message: "Payment amount must be positive".to_string(),
            });
        }

        // Calculate tick amount (1:1 ratio for now, could be configurable)
        let tick_amount = amount;

        // Create payment record
        let mut payment = Payment::new(user_id, PaymentMethod::Cash, amount, tick_amount);
        payment.status = PaymentStatus::Completed;
        payment.processed_at = Some(Utc::now());

        // Start database transaction
        let mut tx = self.db.begin().await?;

        // Insert payment record
        sqlx::query(
            r#"
            INSERT INTO payments (id, user_id, payment_method, amount, tick_amount, bonus_ticks, external_transaction_id, admin_id, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(payment.id.to_string())
        .bind(payment.user_id.to_string())
        .bind("Cash")
        .bind(payment.amount.to_f64().unwrap_or(0.0))
        .bind(payment.tick_amount.to_f64().unwrap_or(0.0))
        .bind(0.0) // No bonus for cash payments
        .bind(None::<String>) // No external transaction ID for cash
        .bind(admin_id.to_string())
        .bind(payment.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Create transaction record
        let transaction = Transaction::new(
            user_id,
            None, // No beverage involved
            TransactionType::CashPayment,
            amount,
            tick_amount,
            Some(Decimal::ONE), // 1 EUR = 1 tick for now
            None,
            format!("Cash payment: {} EUR (processed by {})", amount, admin.name),
        );

        sqlx::query(
            r#"
            INSERT INTO transactions (id, user_id, beverage_id, transaction_type, amount, tick_amount, tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(transaction.id.to_string())
        .bind(transaction.user_id.to_string())
        .bind(transaction.beverage_id.map(|id| id.to_string()))
        .bind("CashPayment")
        .bind(transaction.amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(transaction.beverage_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(&transaction.description)
        .bind(transaction.is_reverted)
        .bind(transaction.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Update user's tick balance
        sqlx::query(
            r#"
            UPDATE users 
            SET tick_balance = tick_balance + ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(tick_amount.to_f64().unwrap_or(0.0))
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;

        // Record cash movement for tracking
        let cash_balance_before = self.get_current_cash_balance().await?;
        let cash_balance_after = cash_balance_before + amount;

        sqlx::query(
            r#"
            INSERT INTO cash_movements (id, admin_id, amount, balance_before, balance_after, description, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(Uuid::new_v4().to_string())
        .bind(admin_id.to_string())
        .bind(amount.to_f64().unwrap_or(0.0))
        .bind(cash_balance_before.to_f64().unwrap_or(0.0))
        .bind(cash_balance_after.to_f64().unwrap_or(0.0))
        .bind(format!("Cash payment from user {}", _user.name))
        .bind(Utc::now().to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Commit transaction
        tx.commit().await?;

        Ok(payment)
    }

    /// Purchase prepaid card with bonus calculations
    /// Requirements: 5.6, 5.7, 5.8
    pub async fn purchase_prepaid_card(&self, user_id: Uuid, card_id: Uuid, payment_method: PaymentMethod) -> Result<Payment> {
        // Validate user exists
        let _user = self.user_manager.get_user_by_id(user_id).await?;

        // Get prepaid card configuration
        let card = self.get_prepaid_card_by_id(card_id).await?;
        if !card.is_active {
            return Err(BarTallyError::Payment {
                message: "Prepaid card is not available".to_string(),
            });
        }

        // Validate payment method (only PayPal and Cash supported for prepaid cards)
        match payment_method {
            PaymentMethod::PayPal | PaymentMethod::Cash => {},
            PaymentMethod::PrepaidCard => {
                return Err(BarTallyError::Payment {
                    message: "Cannot purchase prepaid card with another prepaid card".to_string(),
                });
            }
        }

        // Calculate amounts
        let cost_amount = card.cost_ticks; // Cost in EUR
        let total_ticks = card.bonus_ticks; // Total ticks user receives (includes bonus)
        let bonus_ticks = total_ticks - card.cost_ticks; // Bonus ticks

        // Create payment record
        let mut payment = Payment::new(user_id, PaymentMethod::PrepaidCard, cost_amount, total_ticks);
        payment.status = PaymentStatus::Completed;
        payment.processed_at = Some(Utc::now());

        // For PayPal, simulate external transaction
        if matches!(payment_method, PaymentMethod::PayPal) {
            payment.external_transaction_id = Some(format!("PAYPAL_CARD_{}", Uuid::new_v4()));
        }

        // Start database transaction
        let mut tx = self.db.begin().await?;

        // Insert payment record
        sqlx::query(
            r#"
            INSERT INTO payments (id, user_id, payment_method, amount, tick_amount, bonus_ticks, external_transaction_id, admin_id, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(payment.id.to_string())
        .bind(payment.user_id.to_string())
        .bind("PrepaidCard")
        .bind(payment.amount.to_f64().unwrap_or(0.0))
        .bind(payment.tick_amount.to_f64().unwrap_or(0.0))
        .bind(bonus_ticks.to_f64().unwrap_or(0.0))
        .bind(&payment.external_transaction_id)
        .bind(None::<String>) // Admin not required for prepaid card purchase
        .bind(payment.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Create transaction record
        let transaction = Transaction::new(
            user_id,
            None, // No beverage involved
            TransactionType::PrepaidCardPurchase,
            cost_amount,
            total_ticks,
            Some(Decimal::ONE), // 1 EUR = 1 tick base rate
            None,
            format!("Prepaid card purchase: {} (cost: {} EUR, bonus: {} ticks)", card.name, cost_amount, bonus_ticks),
        );

        sqlx::query(
            r#"
            INSERT INTO transactions (id, user_id, beverage_id, transaction_type, amount, tick_amount, tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(transaction.id.to_string())
        .bind(transaction.user_id.to_string())
        .bind(transaction.beverage_id.map(|id| id.to_string()))
        .bind("PrepaidCardPurchase")
        .bind(transaction.amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(transaction.beverage_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(&transaction.description)
        .bind(transaction.is_reverted)
        .bind(transaction.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Update user's tick balance with total ticks (including bonus)
        sqlx::query(
            r#"
            UPDATE users 
            SET tick_balance = tick_balance + ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(total_ticks.to_f64().unwrap_or(0.0))
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;

        // Commit transaction
        tx.commit().await?;

        Ok(payment)
    }

    /// Get all available prepaid card options
    /// Requirements: 5.6, 5.7, 5.8
    pub async fn get_available_prepaid_cards(&self) -> Result<Vec<PrepaidCard>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, cost_ticks, bonus_ticks, is_active, created_at
            FROM prepaid_cards
            WHERE is_active = TRUE
            ORDER BY cost_ticks ASC
            "#,
        )
        .fetch_all(&*self.db)
        .await?;

        let mut cards = Vec::new();
        for row in rows {
            let id_str: String = row.get("id");
            let id = Uuid::parse_str(&id_str).map_err(|e| {
                BarTallyError::Database(sqlx::Error::Decode(Box::new(e)))
            })?;

            let cost_ticks: f64 = row.get("cost_ticks");
            let cost_ticks = Decimal::from_f64_retain(cost_ticks).unwrap_or(Decimal::ZERO);

            let bonus_ticks: f64 = row.get("bonus_ticks");
            let bonus_ticks = Decimal::from_f64_retain(bonus_ticks).unwrap_or(Decimal::ZERO);

            let created_at_str: String = row.get("created_at");
            let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
                .with_timezone(&Utc);

            cards.push(PrepaidCard {
                id,
                name: row.get("name"),
                cost_ticks,
                bonus_ticks,
                is_active: row.get("is_active"),
                created_at,
            });
        }

        Ok(cards)
    }

    /// Get prepaid card by ID
    async fn get_prepaid_card_by_id(&self, card_id: Uuid) -> Result<PrepaidCard> {
        let row = sqlx::query(
            r#"
            SELECT id, name, cost_ticks, bonus_ticks, is_active, created_at
            FROM prepaid_cards
            WHERE id = ?
            "#,
        )
        .bind(card_id.to_string())
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => {
                let id_str: String = row.get("id");
                let id = Uuid::parse_str(&id_str).map_err(|e| {
                    BarTallyError::Database(sqlx::Error::Decode(Box::new(e)))
                })?;

                let cost_ticks: f64 = row.get("cost_ticks");
                let cost_ticks = Decimal::from_f64_retain(cost_ticks).unwrap_or(Decimal::ZERO);

                let bonus_ticks: f64 = row.get("bonus_ticks");
                let bonus_ticks = Decimal::from_f64_retain(bonus_ticks).unwrap_or(Decimal::ZERO);

                let created_at_str: String = row.get("created_at");
                let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
                    .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
                    .with_timezone(&Utc);

                Ok(PrepaidCard {
                    id,
                    name: row.get("name"),
                    cost_ticks,
                    bonus_ticks,
                    is_active: row.get("is_active"),
                    created_at,
                })
            }
            None => Err(BarTallyError::Payment {
                message: format!("Prepaid card with ID {} not found", card_id),
            }),
        }
    }

    /// Get current cash balance from cash movements
    async fn get_current_cash_balance(&self) -> Result<Decimal> {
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

        Ok(balance.map(|b| Decimal::from_f64_retain(b).unwrap_or(Decimal::ZERO)).unwrap_or(Decimal::ZERO))
    }

    /// Create default prepaid card configurations (for admin setup)
    pub async fn create_default_prepaid_cards(&self) -> Result<()> {
        let cards = vec![
            PrepaidCard::new("10er Karte".to_string(), Decimal::from(10), Decimal::from(11)),
            PrepaidCard::new("20er Karte".to_string(), Decimal::from(20), Decimal::from(22)),
            PrepaidCard::new("50er Karte".to_string(), Decimal::from(50), Decimal::from(55)),
        ];

        for card in cards {
            // Check if card already exists
            let existing = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM prepaid_cards WHERE name = ?",
            )
            .bind(&card.name)
            .fetch_one(&*self.db)
            .await?;

            if existing == 0 {
                sqlx::query(
                    r#"
                    INSERT INTO prepaid_cards (id, name, cost_ticks, bonus_ticks, is_active, created_at)
                    VALUES (?, ?, ?, ?, ?, ?)
                    "#,
                )
                .bind(card.id.to_string())
                .bind(&card.name)
                .bind(card.cost_ticks.to_f64().unwrap_or(0.0))
                .bind(card.bonus_ticks.to_f64().unwrap_or(0.0))
                .bind(card.is_active)
                .bind(card.created_at.to_rfc3339())
                .execute(&*self.db)
                .await?;
            }
        }

        Ok(())
    }
}