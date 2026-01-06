//! Transaction processing service

use crate::{Transaction, TransactionType, Result, BarTallyError};
use crate::services::{StockManager, UserManager};
use chrono::{DateTime, Utc, Duration};
use rust_decimal::Decimal;
use rust_decimal::prelude::{ToPrimitive, FromPrimitive};
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;

pub struct TransactionProcessor {
    pub db: Arc<SqlitePool>,
    pub stock_manager: Arc<StockManager>,
    pub user_manager: Arc<UserManager>,
}

impl TransactionProcessor {
    pub fn new(db: Arc<SqlitePool>, stock_manager: Arc<StockManager>, user_manager: Arc<UserManager>) -> Self {
        Self { 
            db,
            stock_manager,
            user_manager,
        }
    }

    /// Process a beverage purchase transaction
    /// Requirements: 4.2, 4.3, 4.4, 4.5, 8.1, 8.2, 8.4, 6.11, 6.12
    pub async fn process_beverage_purchase(&self, user_id: Uuid, beverage_id: Uuid, quantity: i32) -> Result<Transaction> {
        if quantity <= 0 {
            return Err(BarTallyError::Transaction {
                message: "Quantity must be positive".to_string(),
            });
        }

        // Get beverage information
        let beverage = self.stock_manager.get_beverage_by_id(beverage_id).await?;
        
        // Check if sufficient stock is available
        if beverage.current_stock < quantity {
            return Err(BarTallyError::Transaction {
                message: format!("Insufficient stock. Available: {}, Requested: {}", beverage.current_stock, quantity),
            });
        }

        // Calculate total cost in ticks
        let total_tick_cost = beverage.tick_cost * Decimal::from(quantity);
        
        // Get current user to check balance (though negative balances are allowed)
        let _user = self.user_manager.get_user_by_id(user_id).await?;
        
        // Create transaction record with price history tracking
        let transaction = Transaction::new(
            user_id,
            Some(beverage_id),
            TransactionType::BeveragePurchase,
            Decimal::ZERO, // No real currency amount for beverage purchases
            -total_tick_cost, // Negative because it's a deduction
            None, // No tick price conversion for beverage purchases
            Some(beverage.tick_cost), // Store the beverage price at time of purchase
            format!("Purchase of {} x {} ({})", quantity, beverage.name, beverage.tick_cost),
        );

        // Start database transaction
        let mut tx = self.db.begin().await.map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to start transaction: {}", e),
        })?;

        // Insert transaction record
        sqlx::query(
            r#"
            INSERT INTO transactions (
                id, user_id, beverage_id, transaction_type, amount, tick_amount, 
                tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(transaction.id.to_string())
        .bind(transaction.user_id.to_string())
        .bind(transaction.beverage_id.map(|id| id.to_string()))
        .bind("BeveragePurchase")
        .bind(transaction.amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_amount.to_f64().unwrap_or(0.0))
        .bind(transaction.tick_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(transaction.beverage_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(&transaction.description)
        .bind(transaction.is_reverted)
        .bind(transaction.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to insert transaction: {}", e),
        })?;

        // Update user's tick balance
        sqlx::query("UPDATE users SET tick_balance = tick_balance + ? WHERE id = ?")
            .bind(transaction.tick_amount.to_f64().unwrap_or(0.0))
            .bind(user_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to update user balance: {}", e),
            })?;

        // Update beverage stock
        sqlx::query("UPDATE beverages SET current_stock = current_stock - ? WHERE id = ?")
            .bind(quantity)
            .bind(beverage_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to update stock: {}", e),
            })?;

        // Commit the transaction
        tx.commit().await.map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to commit transaction: {}", e),
        })?;

        Ok(transaction)
    }

    /// Revert a transaction within the allowed time limit
    /// Requirements: 8.1, 8.2, 8.3, 8.4
    pub async fn revert_transaction(&self, transaction_id: Uuid, user_id: Uuid) -> Result<()> {
        // Get the original transaction
        let row = sqlx::query(
            r#"
            SELECT id, user_id, beverage_id, transaction_type, amount, tick_amount, 
                   tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            FROM transactions 
            WHERE id = ? AND user_id = ?
            "#
        )
        .bind(transaction_id.to_string())
        .bind(user_id.to_string())
        .fetch_optional(&*self.db)
        .await
        .map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to get transaction: {}", e),
        })?
        .ok_or_else(|| BarTallyError::Transaction {
            message: "Transaction not found or not owned by user".to_string(),
        })?;

        // Check if already reverted
        if row.get::<bool, _>("is_reverted") {
            return Err(BarTallyError::Transaction {
                message: "Transaction is already reverted".to_string(),
            });
        }

        // Check time limit (allow reversal within 30 minutes)
        let created_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to parse transaction timestamp: {}", e),
            })?
            .with_timezone(&Utc);

        let time_limit = Duration::minutes(30);
        if Utc::now() - created_at > time_limit {
            return Err(BarTallyError::Transaction {
                message: "Transaction reversal time limit exceeded (30 minutes)".to_string(),
            });
        }

        // Parse transaction data
        let transaction_type = row.get::<String, _>("transaction_type");
        let tick_amount = Decimal::from_f64(row.get::<f64, _>("tick_amount")).ok_or_else(|| BarTallyError::Transaction {
            message: "Failed to parse tick amount".to_string(),
        })?;

        let beverage_id = row.get::<Option<String>, _>("beverage_id")
            .map(|id| Uuid::parse_str(&id))
            .transpose()
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to parse beverage ID: {}", e),
            })?;

        // Start database transaction for reversal
        let mut tx = self.db.begin().await.map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to start reversal transaction: {}", e),
        })?;

        // Mark original transaction as reverted
        sqlx::query("UPDATE transactions SET is_reverted = TRUE WHERE id = ?")
            .bind(transaction_id.to_string())
            .execute(&mut *tx)
            .await
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to mark transaction as reverted: {}", e),
            })?;

        // Reverse the effects based on transaction type
        match transaction_type.as_str() {
            "BeveragePurchase" => {
                // Restore user's tick balance (reverse the deduction)
                sqlx::query("UPDATE users SET tick_balance = tick_balance - ? WHERE id = ?")
                    .bind(tick_amount.to_f64().unwrap_or(0.0))
                    .bind(user_id.to_string())
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| BarTallyError::Transaction {
                        message: format!("Failed to restore user balance: {}", e),
                    })?;

                // Restore beverage stock if it was a beverage purchase
                if let Some(beverage_id) = beverage_id {
                    // Calculate quantity from tick amount and beverage price
                    let beverage_price = Decimal::from_f64(row.get::<Option<f64>, _>("beverage_price_at_time").unwrap_or(0.0))
                        .ok_or_else(|| BarTallyError::Transaction {
                            message: "Failed to parse beverage price".to_string(),
                        })?;
                    
                    if beverage_price > Decimal::ZERO {
                        let quantity = (-tick_amount / beverage_price).round().to_i32().unwrap_or(0);
                        
                        sqlx::query("UPDATE beverages SET current_stock = current_stock + ? WHERE id = ?")
                            .bind(quantity)
                            .bind(beverage_id.to_string())
                            .execute(&mut *tx)
                            .await
                            .map_err(|e| BarTallyError::Transaction {
                                message: format!("Failed to restore stock: {}", e),
                            })?;
                    }
                }
            }
            _ => {
                // For other transaction types, just reverse the tick balance change
                sqlx::query("UPDATE users SET tick_balance = tick_balance - ? WHERE id = ?")
                    .bind(tick_amount.to_f64().unwrap_or(0.0))
                    .bind(user_id.to_string())
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| BarTallyError::Transaction {
                        message: format!("Failed to reverse balance change: {}", e),
                    })?;
            }
        }

        // Create a reversal transaction record for audit trail
        let reversal_transaction = Transaction::new(
            user_id,
            beverage_id,
            TransactionType::AdminAdjustment, // Use AdminAdjustment for reversals
            Decimal::ZERO,
            -tick_amount, // Opposite of original transaction
            None,
            None,
            format!("Reversal of transaction {}", transaction_id),
        );

        sqlx::query(
            r#"
            INSERT INTO transactions (
                id, user_id, beverage_id, transaction_type, amount, tick_amount, 
                tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(reversal_transaction.id.to_string())
        .bind(reversal_transaction.user_id.to_string())
        .bind(reversal_transaction.beverage_id.map(|id| id.to_string()))
        .bind("AdminAdjustment")
        .bind(reversal_transaction.amount.to_f64().unwrap_or(0.0))
        .bind(reversal_transaction.tick_amount.to_f64().unwrap_or(0.0))
        .bind(reversal_transaction.tick_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(reversal_transaction.beverage_price_at_time.map(|p| p.to_f64().unwrap_or(0.0)))
        .bind(&reversal_transaction.description)
        .bind(reversal_transaction.is_reverted)
        .bind(reversal_transaction.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to insert reversal transaction: {}", e),
        })?;

        // Commit the reversal transaction
        tx.commit().await.map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to commit reversal: {}", e),
        })?;

        Ok(())
    }

    /// Get transaction by ID for verification
    pub async fn get_transaction_by_id(&self, transaction_id: Uuid) -> Result<Transaction> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, beverage_id, transaction_type, amount, tick_amount, 
                   tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            FROM transactions 
            WHERE id = ?
            "#
        )
        .bind(transaction_id.to_string())
        .fetch_one(&*self.db)
        .await
        .map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to get transaction: {}", e),
        })?;

        let id = Uuid::parse_str(&row.get::<String, _>("id")).map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to parse transaction ID: {}", e),
        })?;

        let user_id = Uuid::parse_str(&row.get::<String, _>("user_id")).map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to parse user ID: {}", e),
        })?;

        let beverage_id = row.get::<Option<String>, _>("beverage_id")
            .map(|id| Uuid::parse_str(&id))
            .transpose()
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to parse beverage ID: {}", e),
            })?;

        let transaction_type = match row.get::<String, _>("transaction_type").as_str() {
            "BeveragePurchase" => TransactionType::BeveragePurchase,
            "TickPurchase" => TransactionType::TickPurchase,
            "PrepaidCardPurchase" => TransactionType::PrepaidCardPurchase,
            "PayPalPayment" => TransactionType::PayPalPayment,
            "CashPayment" => TransactionType::CashPayment,
            "AdminAdjustment" => TransactionType::AdminAdjustment,
            "InterestCharge" => TransactionType::InterestCharge,
            "PfandDeposit" => TransactionType::PfandDeposit,
            "PfandReturn" => TransactionType::PfandReturn,
            _ => return Err(BarTallyError::Transaction {
                message: "Unknown transaction type".to_string(),
            }),
        };

        let amount = Decimal::from_f64(row.get::<f64, _>("amount")).ok_or_else(|| BarTallyError::Transaction {
            message: "Failed to parse amount".to_string(),
        })?;

        let tick_amount = Decimal::from_f64(row.get::<f64, _>("tick_amount")).ok_or_else(|| BarTallyError::Transaction {
            message: "Failed to parse tick amount".to_string(),
        })?;

        let tick_price_at_time = row.get::<Option<f64>, _>("tick_price_at_time")
            .and_then(|p| Decimal::from_f64(p));

        let beverage_price_at_time = row.get::<Option<f64>, _>("beverage_price_at_time")
            .and_then(|p| Decimal::from_f64(p));

        let created_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to parse created_at: {}", e),
            })?
            .with_timezone(&Utc);

        Ok(Transaction {
            id,
            user_id,
            beverage_id,
            transaction_type,
            amount,
            tick_amount,
            tick_price_at_time,
            beverage_price_at_time,
            description: row.get("description"),
            is_reverted: row.get("is_reverted"),
            created_at,
        })
    }

    /// Get user transactions with optional limit
    pub async fn get_user_transactions(&self, user_id: Uuid, limit: Option<usize>) -> Result<Vec<Transaction>> {
        let limit_clause = if let Some(l) = limit {
            format!("LIMIT {}", l)
        } else {
            String::new()
        };

        let query = format!(
            r#"
            SELECT id, user_id, beverage_id, transaction_type, amount, tick_amount, 
                   tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            FROM transactions
            WHERE user_id = ?
            ORDER BY created_at DESC
            {}
            "#,
            limit_clause
        );

        let rows = sqlx::query(&query)
            .bind(user_id.to_string())
            .fetch_all(&*self.db)
            .await
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to fetch user transactions: {}", e),
            })?;

        let mut transactions = Vec::new();
        for row in rows {
            let transaction = self.build_transaction_from_row(row)?;
            transactions.push(transaction);
        }

        Ok(transactions)
    }

    /// Get reference to user manager for balance updates
    pub fn get_user_manager(&self) -> &Arc<UserManager> {
        &self.user_manager
    }

    /// Helper method to build a Transaction from a database row
    fn build_transaction_from_row(&self, row: sqlx::sqlite::SqliteRow) -> Result<Transaction> {
        let id_str: String = row.get("id");
        let id = Uuid::parse_str(&id_str).map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to parse transaction ID: {}", e),
        })?;

        let user_id_str: String = row.get("user_id");
        let user_id = Uuid::parse_str(&user_id_str).map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to parse user ID: {}", e),
        })?;

        let beverage_id = if let Some(beverage_id_str) = row.get::<Option<String>, _>("beverage_id") {
            Some(Uuid::parse_str(&beverage_id_str).map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to parse beverage ID: {}", e),
            })?)
        } else {
            None
        };

        let transaction_type_str: String = row.get("transaction_type");
        let transaction_type = match transaction_type_str.as_str() {
            "BeveragePurchase" => crate::TransactionType::BeveragePurchase,
            "TickPurchase" => crate::TransactionType::TickPurchase,
            "PrepaidCardPurchase" => crate::TransactionType::PrepaidCardPurchase,
            "PayPalPayment" => crate::TransactionType::PayPalPayment,
            "CashPayment" => crate::TransactionType::CashPayment,
            "AdminAdjustment" => crate::TransactionType::AdminAdjustment,
            "InterestCharge" => crate::TransactionType::InterestCharge,
            "PfandDeposit" => crate::TransactionType::PfandDeposit,
            "PfandReturn" => crate::TransactionType::PfandReturn,
            _ => return Err(BarTallyError::Transaction {
                message: format!("Unknown transaction type: {}", transaction_type_str),
            }),
        };

        let amount = Decimal::try_from(row.get::<f64, _>("amount")).map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to convert amount: {}", e),
        })?;

        let tick_amount = Decimal::try_from(row.get::<f64, _>("tick_amount")).map_err(|e| BarTallyError::Transaction {
            message: format!("Failed to convert tick amount: {}", e),
        })?;

        let tick_price_at_time = if let Some(price) = row.get::<Option<f64>, _>("tick_price_at_time") {
            Some(Decimal::try_from(price).map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to convert tick price: {}", e),
            })?)
        } else {
            None
        };

        let beverage_price_at_time = if let Some(price) = row.get::<Option<f64>, _>("beverage_price_at_time") {
            Some(Decimal::try_from(price).map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to convert beverage price: {}", e),
            })?)
        } else {
            None
        };

        let created_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
            .map_err(|e| BarTallyError::Transaction {
                message: format!("Failed to parse created_at: {}", e),
            })?
            .with_timezone(&Utc);

        Ok(Transaction {
            id,
            user_id,
            beverage_id,
            transaction_type,
            amount,
            tick_amount,
            tick_price_at_time,
            beverage_price_at_time,
            description: row.get("description"),
            is_reverted: row.get("is_reverted"),
            created_at,
        })
    }
}