//! Stock management service

use crate::{
    Beverage, CreateBeverageRequest, BeverageCostHistory, BeveragePriceHistory, StockLog, 
    BarTallyError, Result
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::{ToPrimitive, FromPrimitive};
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;
use validator::Validate;

pub struct StockManager {
    pub db: Arc<SqlitePool>,
}

impl StockManager {
    pub fn new(db: Arc<SqlitePool>) -> Self {
        Self { db }
    }

    /// Add a new beverage type to the system
    pub async fn add_beverage_type(&self, name: &str, tick_cost: Decimal, pfand_cost: Option<Decimal>, admin_id: Uuid) -> Result<Beverage> {
        let new_beverage = Beverage::new(
            name.to_string(),
            tick_cost,
            0, // Initial stock is 0
            pfand_cost,
        );

        // Insert the beverage into the database
        sqlx::query(
            r#"
            INSERT INTO beverages (id, name, tick_cost, current_stock, current_bottle_cost, pfand_cost, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(new_beverage.id.to_string())
        .bind(&new_beverage.name)
        .bind(new_beverage.tick_cost.to_f64().unwrap_or(0.0))
        .bind(new_beverage.current_stock)
        .bind(new_beverage.current_bottle_cost.map(|c| c.to_f64().unwrap_or(0.0)))
        .bind(new_beverage.pfand_cost.map(|c| c.to_f64().unwrap_or(0.0)))
        .bind(new_beverage.created_at.to_rfc3339())
        .bind(new_beverage.updated_at.to_rfc3339())
        .execute(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to create beverage: {}", e),
        })?;

        Ok(new_beverage)
    }

    /// Update stock levels with audit logging
    pub async fn update_stock(&self, beverage_id: Uuid, quantity_change: i32, reason: String, admin_id: Uuid) -> Result<()> {
        if reason.trim().is_empty() {
            return Err(BarTallyError::Stock {
                message: "Stock change reason cannot be empty".to_string(),
            });
        }

        let mut tx = self.db.begin().await.map_err(|e| BarTallyError::Stock {
            message: format!("Failed to start transaction: {}", e),
        })?;

        // Get current stock level
        let current_stock: i32 = sqlx::query_scalar(
            "SELECT current_stock FROM beverages WHERE id = ?"
        )
        .bind(beverage_id.to_string())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get current stock: {}", e),
        })?
        .ok_or_else(|| BarTallyError::Stock {
            message: "Beverage not found".to_string(),
        })?;

        let new_stock = current_stock + quantity_change;

        if new_stock < 0 {
            return Err(BarTallyError::Stock {
                message: "Stock cannot be negative".to_string(),
            });
        }

        // Update the stock level
        sqlx::query(
            "UPDATE beverages SET current_stock = ?, updated_at = ? WHERE id = ?"
        )
        .bind(new_stock)
        .bind(Utc::now().to_rfc3339())
        .bind(beverage_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to update stock: {}", e),
        })?;

        // Create audit log entry
        let stock_log = StockLog::new(
            beverage_id,
            admin_id,
            current_stock,
            quantity_change,
            reason,
            None,
            None,
        );

        sqlx::query(
            r#"
            INSERT INTO stock_logs (id, beverage_id, admin_id, quantity_before, quantity_after, quantity_change, reason, case_price, bottles_per_case, calculated_bottle_cost, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(stock_log.id.to_string())
        .bind(stock_log.beverage_id.to_string())
        .bind(stock_log.admin_id.to_string())
        .bind(stock_log.quantity_before)
        .bind(stock_log.quantity_after)
        .bind(stock_log.quantity_change)
        .bind(&stock_log.reason)
        .bind(stock_log.case_price.map(|c| c.to_f64().unwrap_or(0.0)))
        .bind(stock_log.bottles_per_case)
        .bind(stock_log.calculated_bottle_cost.map(|c| c.to_f64().unwrap_or(0.0)))
        .bind(stock_log.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to create stock log: {}", e),
        })?;

        tx.commit().await.map_err(|e| BarTallyError::Stock {
            message: format!("Failed to commit transaction: {}", e),
        })?;

        Ok(())
    }

    /// Add stock with case pricing information
    pub async fn add_stock_with_pricing(&self, beverage_id: Uuid, quantity: i32, case_price: Decimal, bottles_per_case: i32, admin_id: Uuid) -> Result<()> {
        if quantity <= 0 {
            return Err(BarTallyError::Stock {
                message: "Quantity must be positive".to_string(),
            });
        }

        if case_price <= Decimal::ZERO {
            return Err(BarTallyError::Stock {
                message: "Case price must be positive".to_string(),
            });
        }

        if bottles_per_case <= 0 {
            return Err(BarTallyError::Stock {
                message: "Bottles per case must be positive".to_string(),
            });
        }

        let bottle_cost = case_price / Decimal::from(bottles_per_case);

        let mut tx = self.db.begin().await.map_err(|e| BarTallyError::Stock {
            message: format!("Failed to start transaction: {}", e),
        })?;

        // Get current stock level
        let current_stock: i32 = sqlx::query_scalar(
            "SELECT current_stock FROM beverages WHERE id = ?"
        )
        .bind(beverage_id.to_string())
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get current stock: {}", e),
        })?
        .ok_or_else(|| BarTallyError::Stock {
            message: "Beverage not found".to_string(),
        })?;

        let new_stock = current_stock + quantity;

        // Update the stock level and bottle cost
        sqlx::query(
            "UPDATE beverages SET current_stock = ?, current_bottle_cost = ?, updated_at = ? WHERE id = ?"
        )
        .bind(new_stock)
        .bind(bottle_cost.to_f64().unwrap_or(0.0))
        .bind(Utc::now().to_rfc3339())
        .bind(beverage_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to update stock: {}", e),
        })?;

        // Create cost history entry
        let cost_history = BeverageCostHistory::new(beverage_id, case_price, bottles_per_case, admin_id);

        sqlx::query(
            r#"
            INSERT INTO beverage_cost_history (id, beverage_id, case_price, bottles_per_case, bottle_cost, effective_from, created_by)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(cost_history.id.to_string())
        .bind(cost_history.beverage_id.to_string())
        .bind(cost_history.case_price.to_f64().unwrap_or(0.0))
        .bind(cost_history.bottles_per_case)
        .bind(cost_history.bottle_cost.to_f64().unwrap_or(0.0))
        .bind(cost_history.effective_from.to_rfc3339())
        .bind(cost_history.created_by.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to create cost history: {}", e),
        })?;

        // Create audit log entry
        let stock_log = StockLog::new(
            beverage_id,
            admin_id,
            current_stock,
            quantity,
            "Stock delivery".to_string(),
            Some(case_price),
            Some(bottles_per_case),
        );

        sqlx::query(
            r#"
            INSERT INTO stock_logs (id, beverage_id, admin_id, quantity_before, quantity_after, quantity_change, reason, case_price, bottles_per_case, calculated_bottle_cost, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(stock_log.id.to_string())
        .bind(stock_log.beverage_id.to_string())
        .bind(stock_log.admin_id.to_string())
        .bind(stock_log.quantity_before)
        .bind(stock_log.quantity_after)
        .bind(stock_log.quantity_change)
        .bind(&stock_log.reason)
        .bind(stock_log.case_price.map(|c| c.to_f64().unwrap_or(0.0)))
        .bind(stock_log.bottles_per_case)
        .bind(stock_log.calculated_bottle_cost.map(|c| c.to_f64().unwrap_or(0.0)))
        .bind(stock_log.created_at.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to create stock log: {}", e),
        })?;

        tx.commit().await.map_err(|e| BarTallyError::Stock {
            message: format!("Failed to commit transaction: {}", e),
        })?;

        Ok(())
    }

    /// Update beverage selling price with history tracking
    pub async fn update_beverage_price(&self, beverage_id: Uuid, new_tick_cost: Decimal, admin_id: Uuid) -> Result<()> {
        if new_tick_cost <= Decimal::ZERO {
            return Err(BarTallyError::Stock {
                message: "Tick cost must be positive".to_string(),
            });
        }

        let mut tx = self.db.begin().await.map_err(|e| BarTallyError::Stock {
            message: format!("Failed to start transaction: {}", e),
        })?;

        // Check if beverage exists
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM beverages WHERE id = ?)"
        )
        .bind(beverage_id.to_string())
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to check beverage existence: {}", e),
        })?;

        if !exists {
            return Err(BarTallyError::Stock {
                message: "Beverage not found".to_string(),
            });
        }

        // Close current price history entry
        let now = Utc::now();
        sqlx::query(
            "UPDATE beverage_price_history SET effective_until = ? WHERE beverage_id = ? AND effective_until IS NULL"
        )
        .bind(now.to_rfc3339())
        .bind(beverage_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to close current price history: {}", e),
        })?;

        // Create new price history entry
        let price_history = BeveragePriceHistory::new(beverage_id, new_tick_cost, admin_id);

        sqlx::query(
            r#"
            INSERT INTO beverage_price_history (id, beverage_id, tick_cost, effective_from, effective_until, created_by)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(price_history.id.to_string())
        .bind(price_history.beverage_id.to_string())
        .bind(price_history.tick_cost.to_f64().unwrap_or(0.0))
        .bind(price_history.effective_from.to_rfc3339())
        .bind(price_history.effective_until.map(|dt| dt.to_rfc3339()))
        .bind(price_history.created_by.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to create price history: {}", e),
        })?;

        // Update current price in beverages table
        sqlx::query(
            "UPDATE beverages SET tick_cost = ?, updated_at = ? WHERE id = ?"
        )
        .bind(new_tick_cost.to_f64().unwrap_or(0.0))
        .bind(now.to_rfc3339())
        .bind(beverage_id.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to update beverage price: {}", e),
        })?;

        tx.commit().await.map_err(|e| BarTallyError::Stock {
            message: format!("Failed to commit transaction: {}", e),
        })?;

        Ok(())
    }

    /// Get current stock level for a beverage
    pub async fn get_current_stock(&self, beverage_id: Uuid) -> Result<i32> {
        let stock: i32 = sqlx::query_scalar(
            "SELECT current_stock FROM beverages WHERE id = ?"
        )
        .bind(beverage_id.to_string())
        .fetch_optional(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get current stock: {}", e),
        })?
        .ok_or_else(|| BarTallyError::Stock {
            message: "Beverage not found".to_string(),
        })?;

        Ok(stock)
    }

    /// Get a beverage by ID
    pub async fn get_beverage_by_id(&self, beverage_id: Uuid) -> Result<Beverage> {
        let row = sqlx::query(
            r#"
            SELECT id, name, tick_cost, current_stock, current_bottle_cost, pfand_cost, created_at, updated_at
            FROM beverages 
            WHERE id = ?
            "#
        )
        .bind(beverage_id.to_string())
        .fetch_one(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get beverage: {}", e),
        })?;

        let id = Uuid::parse_str(&row.get::<String, _>("id")).map_err(|e| BarTallyError::Stock {
            message: format!("Failed to parse beverage ID: {}", e),
        })?;

        let tick_cost = Decimal::from_f64(row.get::<f64, _>("tick_cost")).ok_or_else(|| BarTallyError::Stock {
            message: "Failed to parse tick cost".to_string(),
        })?;

        let current_bottle_cost = row.get::<Option<f64>, _>("current_bottle_cost")
            .and_then(|cost| Decimal::from_f64(cost));

        let pfand_cost = row.get::<Option<f64>, _>("pfand_cost")
            .and_then(|cost| Decimal::from_f64(cost));

        let created_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
            .map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse created_at: {}", e),
            })?
            .with_timezone(&Utc);

        let updated_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("updated_at"))
            .map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse updated_at: {}", e),
            })?
            .with_timezone(&Utc);

        Ok(Beverage {
            id,
            name: row.get("name"),
            tick_cost,
            current_stock: row.get("current_stock"),
            current_bottle_cost,
            pfand_cost,
            created_at,
            updated_at,
        })
    }

    /// Get the selling price of a beverage at a specific time
    pub async fn get_price_at_time(&self, beverage_id: Uuid, timestamp: DateTime<Utc>) -> Result<Decimal> {
        let price: Option<f64> = sqlx::query_scalar(
            r#"
            SELECT tick_cost FROM beverage_price_history 
            WHERE beverage_id = ? 
            AND effective_from <= ? 
            AND (effective_until IS NULL OR effective_until > ?)
            ORDER BY effective_from DESC
            LIMIT 1
            "#,
        )
        .bind(beverage_id.to_string())
        .bind(timestamp.to_rfc3339())
        .bind(timestamp.to_rfc3339())
        .fetch_optional(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get price at time: {}", e),
        })?;

        if let Some(price_value) = price {
            Ok(Decimal::try_from(price_value).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to convert price: {}", e),
            })?)
        } else {
            // Fallback to current price if no history found
            let current_price: f64 = sqlx::query_scalar(
                "SELECT tick_cost FROM beverages WHERE id = ?"
            )
            .bind(beverage_id.to_string())
            .fetch_optional(&*self.db)
            .await
            .map_err(|e| BarTallyError::Stock {
                message: format!("Failed to get current price: {}", e),
            })?
            .ok_or_else(|| BarTallyError::Stock {
                message: "Beverage not found".to_string(),
            })?;

            Ok(Decimal::try_from(current_price).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to convert current price: {}", e),
            })?)
        }
    }

    /// Calculate profit margin for a beverage
    pub async fn calculate_profit_margin(&self, beverage_id: Uuid) -> Result<Decimal> {
        let row = sqlx::query(
            "SELECT tick_cost, current_bottle_cost FROM beverages WHERE id = ?"
        )
        .bind(beverage_id.to_string())
        .fetch_optional(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get beverage data: {}", e),
        })?
        .ok_or_else(|| BarTallyError::Stock {
            message: "Beverage not found".to_string(),
        })?;

        let selling_price: f64 = row.get("tick_cost");
        let selling_price = Decimal::try_from(selling_price).map_err(|e| BarTallyError::Stock {
            message: format!("Failed to convert selling price: {}", e),
        })?;

        if let Some(bottle_cost_f64) = row.get::<Option<f64>, _>("current_bottle_cost") {
            let cost = Decimal::try_from(bottle_cost_f64).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to convert bottle cost: {}", e),
            })?;
            Ok(selling_price - cost)
        } else {
            Err(BarTallyError::Stock {
                message: "No cost information available for profit calculation".to_string(),
            })
        }
    }

    /// Get cost history for a beverage
    pub async fn get_cost_history(&self, beverage_id: Uuid) -> Result<Vec<BeverageCostHistory>> {
        let rows = sqlx::query(
            r#"
            SELECT id, beverage_id, case_price, bottles_per_case, bottle_cost, effective_from, created_by
            FROM beverage_cost_history 
            WHERE beverage_id = ? 
            ORDER BY effective_from DESC
            "#,
        )
        .bind(beverage_id.to_string())
        .fetch_all(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get cost history: {}", e),
        })?;

        let mut history = Vec::new();
        for row in rows {
            let id = Uuid::parse_str(&row.get::<String, _>("id")).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse cost history ID: {}", e),
            })?;
            let beverage_id = Uuid::parse_str(&row.get::<String, _>("beverage_id")).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse beverage ID: {}", e),
            })?;
            let created_by = Uuid::parse_str(&row.get::<String, _>("created_by")).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse created_by ID: {}", e),
            })?;
            let effective_from = DateTime::parse_from_rfc3339(&row.get::<String, _>("effective_from"))
                .map_err(|e| BarTallyError::Stock {
                    message: format!("Failed to parse effective_from: {}", e),
                })?
                .with_timezone(&Utc);

            history.push(BeverageCostHistory {
                id,
                beverage_id,
                case_price: Decimal::try_from(row.get::<f64, _>("case_price")).map_err(|e| BarTallyError::Stock {
                    message: format!("Failed to convert case price: {}", e),
                })?,
                bottles_per_case: row.get("bottles_per_case"),
                bottle_cost: Decimal::try_from(row.get::<f64, _>("bottle_cost")).map_err(|e| BarTallyError::Stock {
                    message: format!("Failed to convert bottle cost: {}", e),
                })?,
                effective_from,
                created_by,
            });
        }

        Ok(history)
    }

    /// Get price history for a beverage
    pub async fn get_price_history(&self, beverage_id: Uuid) -> Result<Vec<BeveragePriceHistory>> {
        let rows = sqlx::query(
            r#"
            SELECT id, beverage_id, tick_cost, effective_from, effective_until, created_by
            FROM beverage_price_history 
            WHERE beverage_id = ? 
            ORDER BY effective_from DESC
            "#,
        )
        .bind(beverage_id.to_string())
        .fetch_all(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to get price history: {}", e),
        })?;

        let mut history = Vec::new();
        for row in rows {
            let id = Uuid::parse_str(&row.get::<String, _>("id")).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse price history ID: {}", e),
            })?;
            let beverage_id = Uuid::parse_str(&row.get::<String, _>("beverage_id")).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse beverage ID: {}", e),
            })?;
            let created_by = Uuid::parse_str(&row.get::<String, _>("created_by")).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse created_by ID: {}", e),
            })?;
            let effective_from = DateTime::parse_from_rfc3339(&row.get::<String, _>("effective_from"))
                .map_err(|e| BarTallyError::Stock {
                    message: format!("Failed to parse effective_from: {}", e),
                })?
                .with_timezone(&Utc);
            let effective_until = if let Some(until_str) = row.get::<Option<String>, _>("effective_until") {
                Some(DateTime::parse_from_rfc3339(&until_str)
                    .map_err(|e| BarTallyError::Stock {
                        message: format!("Failed to parse effective_until: {}", e),
                    })?
                    .with_timezone(&Utc))
            } else {
                None
            };

            history.push(BeveragePriceHistory {
                id,
                beverage_id,
                tick_cost: Decimal::try_from(row.get::<f64, _>("tick_cost")).map_err(|e| BarTallyError::Stock {
                    message: format!("Failed to convert tick cost: {}", e),
                })?,
                effective_from,
                effective_until,
                created_by,
            });
        }

        Ok(history)
    }

    /// Get all beverages in the system
    pub async fn get_all_beverages(&self) -> Result<Vec<Beverage>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, tick_cost, current_stock, current_bottle_cost, pfand_cost, created_at, updated_at
            FROM beverages
            ORDER BY name ASC
            "#,
        )
        .fetch_all(&*self.db)
        .await
        .map_err(|e| BarTallyError::Stock {
            message: format!("Failed to fetch beverages: {}", e),
        })?;

        let mut beverages = Vec::new();
        for row in rows {
            let beverage = self.build_beverage_from_row(row)?;
            beverages.push(beverage);
        }

        Ok(beverages)
    }

    /// Helper method to build a Beverage from a database row
    fn build_beverage_from_row(&self, row: sqlx::sqlite::SqliteRow) -> Result<Beverage> {
        let id_str: String = row.get("id");
        let id = Uuid::parse_str(&id_str).map_err(|e| BarTallyError::Stock {
            message: format!("Failed to parse beverage ID: {}", e),
        })?;

        let tick_cost = Decimal::try_from(row.get::<f64, _>("tick_cost")).map_err(|e| BarTallyError::Stock {
            message: format!("Failed to convert tick cost: {}", e),
        })?;

        let current_bottle_cost = if let Some(cost) = row.get::<Option<f64>, _>("current_bottle_cost") {
            Some(Decimal::try_from(cost).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to convert bottle cost: {}", e),
            })?)
        } else {
            None
        };

        let pfand_cost = if let Some(cost) = row.get::<Option<f64>, _>("pfand_cost") {
            Some(Decimal::try_from(cost).map_err(|e| BarTallyError::Stock {
                message: format!("Failed to convert pfand cost: {}", e),
            })?)
        } else {
            None
        };

        let created_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
            .map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse created_at: {}", e),
            })?
            .with_timezone(&Utc);

        let updated_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("updated_at"))
            .map_err(|e| BarTallyError::Stock {
                message: format!("Failed to parse updated_at: {}", e),
            })?
            .with_timezone(&Utc);

        Ok(Beverage {
            id,
            name: row.get("name"),
            tick_cost,
            current_stock: row.get("current_stock"),
            current_bottle_cost,
            pfand_cost,
            created_at,
            updated_at,
        })
    }
}