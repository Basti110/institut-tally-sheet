//! Pricing management service for dynamic pricing, profit calculations, and cost tracking
//!
//! Requirements: 6.1, 6.2, 6.3, 6.4, 6.5, 6.9

use crate::{
    BeverageCostHistory, BeveragePriceHistory, StockManager, AdminService,
    Result, BarTallyError,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::{ToPrimitive, FromPrimitive};
use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;

/// System configuration keys for pricing
pub const CONFIG_TICK_COST_EUR: &str = "tick_cost_eur";
pub const CONFIG_DEFAULT_PROFIT_MARGIN: &str = "default_profit_margin";

/// Pricing configuration for the system
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingConfig {
    /// Cost per tick in real currency (EUR)
    pub tick_cost_eur: Decimal,
    /// Default profit margin percentage for new beverages
    pub default_profit_margin: Decimal,
    /// Last updated timestamp
    pub updated_at: DateTime<Utc>,
    /// Admin who last updated the config
    pub updated_by: Option<Uuid>,
}

impl Default for PricingConfig {
    fn default() -> Self {
        Self {
            tick_cost_eur: Decimal::new(1, 0), // 1 EUR per tick
            default_profit_margin: Decimal::new(30, 2), // 30% profit margin
            updated_at: Utc::now(),
            updated_by: None,
        }
    }
}

/// Beverage profit analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeverageProfitAnalysis {
    pub beverage_id: Uuid,
    pub beverage_name: String,
    /// Current selling price in ticks
    pub selling_price_ticks: Decimal,
    /// Current selling price in EUR
    pub selling_price_eur: Decimal,
    /// Current cost per bottle in EUR
    pub cost_per_bottle_eur: Option<Decimal>,
    /// Profit margin in EUR (selling price - cost)
    pub profit_margin_eur: Option<Decimal>,
    /// Profit margin percentage
    pub profit_margin_percent: Option<Decimal>,
    /// Total units sold
    pub total_units_sold: i64,
    /// Total revenue in ticks
    pub total_revenue_ticks: Decimal,
    /// Total revenue in EUR
    pub total_revenue_eur: Decimal,
    /// Total cost of goods sold in EUR
    pub total_cogs_eur: Option<Decimal>,
    /// Total profit in EUR
    pub total_profit_eur: Option<Decimal>,
}

/// Delivery cost entry for tracking expenses
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryCost {
    pub id: Uuid,
    pub beverage_id: Option<Uuid>,
    pub description: String,
    pub amount_eur: Decimal,
    pub admin_id: Uuid,
    pub created_at: DateTime<Utc>,
}

impl DeliveryCost {
    pub fn new(
        beverage_id: Option<Uuid>,
        description: String,
        amount_eur: Decimal,
        admin_id: Uuid,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            beverage_id,
            description,
            amount_eur,
            admin_id,
            created_at: Utc::now(),
        }
    }
}

/// Price change record for historical tracking
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceChangeRecord {
    pub beverage_id: Uuid,
    pub beverage_name: String,
    pub old_price_ticks: Option<Decimal>,
    pub new_price_ticks: Decimal,
    pub old_price_eur: Option<Decimal>,
    pub new_price_eur: Decimal,
    pub changed_at: DateTime<Utc>,
    pub changed_by: Uuid,
}

/// Pricing manager service
/// Requirements: 6.1, 6.2, 6.3, 6.4, 6.5, 6.9
pub struct PricingManager {
    pub db: Arc<SqlitePool>,
    pub stock_manager: Arc<StockManager>,
    pub admin_service: Arc<AdminService>,
}

impl PricingManager {
    /// Creates a new PricingManager instance
    pub fn new(
        db: Arc<SqlitePool>,
        stock_manager: Arc<StockManager>,
        admin_service: Arc<AdminService>,
    ) -> Self {
        Self {
            db,
            stock_manager,
            admin_service,
        }
    }

    // ==================== Tick Cost Configuration ====================

    /// Gets the current tick cost in EUR
    /// Requirements: 6.1
    pub async fn get_tick_cost_eur(&self) -> Result<Decimal> {
        let value = self.admin_service
            .get_config_value_or_default(CONFIG_TICK_COST_EUR, "1.0")
            .await?;
        
        Decimal::from_str_exact(&value).map_err(|e| BarTallyError::Configuration {
            message: format!("Invalid tick cost configuration: {}", e),
        })
    }

    /// Sets the tick cost in EUR (admin only)
    /// Requirements: 6.1, 6.2
    pub async fn set_tick_cost_eur(&self, admin_id: Uuid, new_cost: Decimal) -> Result<()> {
        if new_cost <= Decimal::ZERO {
            return Err(BarTallyError::Configuration {
                message: "Tick cost must be positive".to_string(),
            });
        }

        // Get old cost for logging
        let old_cost = self.get_tick_cost_eur().await.unwrap_or(Decimal::new(1, 0));

        // Update the configuration
        self.admin_service.set_config(
            admin_id,
            CONFIG_TICK_COST_EUR,
            &new_cost.to_string(),
            Some("Cost per tick in EUR"),
        ).await?;

        // Log the price change
        self.admin_service.log_action(
            admin_id,
            "tick_cost_change",
            None,
            &format!("Changed tick cost from {} EUR to {} EUR", old_cost, new_cost),
        ).await?;

        Ok(())
    }

    /// Gets the full pricing configuration
    pub async fn get_pricing_config(&self) -> Result<PricingConfig> {
        let tick_cost_eur = self.get_tick_cost_eur().await?;
        
        let default_margin_str = self.admin_service
            .get_config_value_or_default(CONFIG_DEFAULT_PROFIT_MARGIN, "0.30")
            .await?;
        let default_profit_margin = Decimal::from_str_exact(&default_margin_str)
            .unwrap_or(Decimal::new(30, 2));

        // Get the config entry for updated_at and updated_by
        let config = self.admin_service.get_config_by_key(CONFIG_TICK_COST_EUR).await;
        
        let (updated_at, updated_by) = match config {
            Ok(c) => (c.updated_at, c.updated_by),
            Err(_) => (Utc::now(), None),
        };

        Ok(PricingConfig {
            tick_cost_eur,
            default_profit_margin,
            updated_at,
            updated_by,
        })
    }

    // ==================== Beverage Pricing ====================

    /// Updates a beverage's selling price with history tracking
    /// Requirements: 6.2, 6.9
    pub async fn update_beverage_price(
        &self,
        admin_id: Uuid,
        beverage_id: Uuid,
        new_tick_cost: Decimal,
    ) -> Result<PriceChangeRecord> {
        // Get current beverage info
        let beverage = self.stock_manager.get_beverage_by_id(beverage_id).await?;
        let old_price_ticks = beverage.tick_cost;
        
        let tick_cost_eur = self.get_tick_cost_eur().await?;
        let old_price_eur = old_price_ticks * tick_cost_eur;
        let new_price_eur = new_tick_cost * tick_cost_eur;

        // Update the price using stock manager (which handles history)
        self.stock_manager.update_beverage_price(beverage_id, new_tick_cost, admin_id).await?;

        let record = PriceChangeRecord {
            beverage_id,
            beverage_name: beverage.name,
            old_price_ticks: Some(old_price_ticks),
            new_price_ticks: new_tick_cost,
            old_price_eur: Some(old_price_eur),
            new_price_eur,
            changed_at: Utc::now(),
            changed_by: admin_id,
        };

        Ok(record)
    }

    /// Gets the historical price of a beverage at a specific time
    /// Requirements: 6.3, 6.9
    pub async fn get_historical_price(
        &self,
        beverage_id: Uuid,
        timestamp: DateTime<Utc>,
    ) -> Result<(Decimal, Decimal)> {
        let tick_price = self.stock_manager.get_price_at_time(beverage_id, timestamp).await?;
        let tick_cost_eur = self.get_tick_cost_eur().await?;
        let eur_price = tick_price * tick_cost_eur;
        
        Ok((tick_price, eur_price))
    }

    // ==================== Profit Calculations ====================

    /// Calculates profit analysis for a single beverage
    /// Requirements: 6.5
    pub async fn calculate_beverage_profit(&self, beverage_id: Uuid) -> Result<BeverageProfitAnalysis> {
        let beverage = self.stock_manager.get_beverage_by_id(beverage_id).await?;
        let tick_cost_eur = self.get_tick_cost_eur().await?;
        
        let selling_price_eur = beverage.tick_cost * tick_cost_eur;
        
        // Calculate profit margin if cost is available
        let (profit_margin_eur, profit_margin_percent) = if let Some(cost) = beverage.current_bottle_cost {
            let margin = selling_price_eur - cost;
            let percent = if cost > Decimal::ZERO {
                (margin / cost) * Decimal::new(100, 0)
            } else {
                Decimal::ZERO
            };
            (Some(margin), Some(percent))
        } else {
            (None, None)
        };

        // Get sales data
        let sales_data = self.get_beverage_sales_data(beverage_id).await?;
        
        let total_revenue_eur = sales_data.total_revenue_ticks * tick_cost_eur;
        let total_cogs_eur = beverage.current_bottle_cost
            .map(|cost| cost * Decimal::from(sales_data.total_units_sold));
        let total_profit_eur = total_cogs_eur.map(|cogs| total_revenue_eur - cogs);

        Ok(BeverageProfitAnalysis {
            beverage_id,
            beverage_name: beverage.name,
            selling_price_ticks: beverage.tick_cost,
            selling_price_eur,
            cost_per_bottle_eur: beverage.current_bottle_cost,
            profit_margin_eur,
            profit_margin_percent,
            total_units_sold: sales_data.total_units_sold,
            total_revenue_ticks: sales_data.total_revenue_ticks,
            total_revenue_eur,
            total_cogs_eur,
            total_profit_eur,
        })
    }

    /// Calculates profit analysis for all beverages
    /// Requirements: 6.5
    pub async fn calculate_all_beverage_profits(&self) -> Result<Vec<BeverageProfitAnalysis>> {
        let beverages = self.stock_manager.get_all_beverages().await?;
        let mut analyses = Vec::new();
        
        for beverage in beverages {
            let analysis = self.calculate_beverage_profit(beverage.id).await?;
            analyses.push(analysis);
        }
        
        Ok(analyses)
    }

    /// Gets sales data for a beverage
    async fn get_beverage_sales_data(&self, beverage_id: Uuid) -> Result<BeverageSalesData> {
        let row = sqlx::query(
            r#"
            SELECT 
                COALESCE(COUNT(*), 0) as total_units,
                COALESCE(SUM(tick_amount), 0.0) as total_revenue
            FROM transactions 
            WHERE beverage_id = ? 
            AND transaction_type = 'BeveragePurchase'
            AND is_reverted = FALSE
            "#,
        )
        .bind(beverage_id.to_string())
        .fetch_one(&*self.db)
        .await
        .map_err(|e| BarTallyError::Configuration {
            message: format!("Failed to get sales data: {}", e),
        })?;

        let total_units: i64 = row.get::<i64, _>("total_units");
        let total_revenue: f64 = row.get::<f64, _>("total_revenue");

        Ok(BeverageSalesData {
            total_units_sold: total_units,
            total_revenue_ticks: Decimal::from_f64(total_revenue.abs()).unwrap_or(Decimal::ZERO),
        })
    }

    // ==================== Delivery Cost Tracking ====================

    /// Records a delivery cost/expense
    /// Requirements: 6.4
    pub async fn record_delivery_cost(
        &self,
        admin_id: Uuid,
        beverage_id: Option<Uuid>,
        description: &str,
        amount_eur: Decimal,
    ) -> Result<DeliveryCost> {
        if description.trim().is_empty() {
            return Err(BarTallyError::Configuration {
                message: "Delivery cost description cannot be empty".to_string(),
            });
        }

        if amount_eur <= Decimal::ZERO {
            return Err(BarTallyError::Configuration {
                message: "Delivery cost amount must be positive".to_string(),
            });
        }

        let cost = DeliveryCost::new(
            beverage_id,
            description.to_string(),
            amount_eur,
            admin_id,
        );

        sqlx::query(
            r#"
            INSERT INTO delivery_costs (id, beverage_id, description, amount_eur, admin_id, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(cost.id.to_string())
        .bind(cost.beverage_id.map(|id| id.to_string()))
        .bind(&cost.description)
        .bind(cost.amount_eur.to_f64().unwrap_or(0.0))
        .bind(cost.admin_id.to_string())
        .bind(cost.created_at.to_rfc3339())
        .execute(&*self.db)
        .await
        .map_err(|e| BarTallyError::Configuration {
            message: format!("Failed to record delivery cost: {}", e),
        })?;

        // Log the action
        self.admin_service.log_action(
            admin_id,
            "delivery_cost_record",
            beverage_id.as_ref().map(|id| id.to_string()).as_deref(),
            &format!("Recorded delivery cost: {} - {} EUR", description, amount_eur),
        ).await?;

        Ok(cost)
    }

    /// Gets delivery costs with optional filtering
    /// Requirements: 6.4
    pub async fn get_delivery_costs(
        &self,
        beverage_id: Option<Uuid>,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<Vec<DeliveryCost>> {
        let mut query = String::from(
            r#"
            SELECT id, beverage_id, description, amount_eur, admin_id, created_at
            FROM delivery_costs
            WHERE 1=1
            "#,
        );

        if beverage_id.is_some() {
            query.push_str(" AND beverage_id = ?");
        }
        if start_date.is_some() {
            query.push_str(" AND created_at >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND created_at <= ?");
        }
        query.push_str(" ORDER BY created_at DESC");

        let mut query_builder = sqlx::query(&query);

        if let Some(bid) = beverage_id {
            query_builder = query_builder.bind(bid.to_string());
        }
        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let rows = query_builder.fetch_all(&*self.db).await.map_err(|e| BarTallyError::Configuration {
            message: format!("Failed to get delivery costs: {}", e),
        })?;

        let mut costs = Vec::new();
        for row in rows {
            costs.push(self.row_to_delivery_cost(&row)?);
        }

        Ok(costs)
    }

    /// Gets total delivery costs for a period
    pub async fn get_total_delivery_costs(
        &self,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<Decimal> {
        let mut query = String::from(
            "SELECT COALESCE(SUM(amount_eur), 0.0) as total FROM delivery_costs WHERE 1=1"
        );

        if start_date.is_some() {
            query.push_str(" AND created_at >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND created_at <= ?");
        }

        let mut query_builder = sqlx::query_scalar::<_, f64>(&query);

        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let total: f64 = query_builder.fetch_one(&*self.db).await.map_err(|e| BarTallyError::Configuration {
            message: format!("Failed to get total delivery costs: {}", e),
        })?;

        Ok(Decimal::from_f64(total).unwrap_or(Decimal::ZERO))
    }

    // ==================== Price History ====================

    /// Gets price change history for a beverage
    /// Requirements: 6.9
    pub async fn get_price_history(&self, beverage_id: Uuid) -> Result<Vec<BeveragePriceHistory>> {
        self.stock_manager.get_price_history(beverage_id).await
    }

    /// Gets cost history for a beverage
    /// Requirements: 6.9
    pub async fn get_cost_history(&self, beverage_id: Uuid) -> Result<Vec<BeverageCostHistory>> {
        self.stock_manager.get_cost_history(beverage_id).await
    }

    /// Gets all price changes across all beverages within a date range
    pub async fn get_all_price_changes(
        &self,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<Vec<PriceChangeRecord>> {
        let mut query = String::from(
            r#"
            SELECT 
                ph.beverage_id,
                b.name as beverage_name,
                ph.tick_cost as new_price_ticks,
                ph.effective_from as changed_at,
                ph.created_by as changed_by,
                LAG(ph.tick_cost) OVER (PARTITION BY ph.beverage_id ORDER BY ph.effective_from) as old_price_ticks
            FROM beverage_price_history ph
            JOIN beverages b ON ph.beverage_id = b.id
            WHERE 1=1
            "#,
        );

        if start_date.is_some() {
            query.push_str(" AND ph.effective_from >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND ph.effective_from <= ?");
        }
        query.push_str(" ORDER BY ph.effective_from DESC");

        let mut query_builder = sqlx::query(&query);

        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let rows = query_builder.fetch_all(&*self.db).await.map_err(|e| BarTallyError::Configuration {
            message: format!("Failed to get price changes: {}", e),
        })?;

        let tick_cost_eur = self.get_tick_cost_eur().await?;
        let mut records = Vec::new();

        for row in rows {
            let beverage_id = Uuid::parse_str(&row.get::<String, _>("beverage_id"))
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to parse beverage ID: {}", e),
                })?;
            
            let changed_by = Uuid::parse_str(&row.get::<String, _>("changed_by"))
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to parse changed_by ID: {}", e),
                })?;

            let changed_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("changed_at"))
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to parse changed_at: {}", e),
                })?
                .with_timezone(&Utc);

            let new_price_ticks = Decimal::from_f64(row.get::<f64, _>("new_price_ticks"))
                .unwrap_or(Decimal::ZERO);
            let old_price_ticks = row.get::<Option<f64>, _>("old_price_ticks")
                .and_then(|p| Decimal::from_f64(p));

            records.push(PriceChangeRecord {
                beverage_id,
                beverage_name: row.get("beverage_name"),
                old_price_ticks,
                new_price_ticks,
                old_price_eur: old_price_ticks.map(|p| p * tick_cost_eur),
                new_price_eur: new_price_ticks * tick_cost_eur,
                changed_at,
                changed_by,
            });
        }

        Ok(records)
    }

    // ==================== Helper Methods ====================

    fn row_to_delivery_cost(&self, row: &sqlx::sqlite::SqliteRow) -> Result<DeliveryCost> {
        let id = Uuid::parse_str(&row.get::<String, _>("id"))
            .map_err(|e| BarTallyError::Configuration {
                message: format!("Failed to parse delivery cost ID: {}", e),
            })?;

        let beverage_id = row.get::<Option<String>, _>("beverage_id")
            .map(|s| Uuid::parse_str(&s))
            .transpose()
            .map_err(|e| BarTallyError::Configuration {
                message: format!("Failed to parse beverage ID: {}", e),
            })?;

        let admin_id = Uuid::parse_str(&row.get::<String, _>("admin_id"))
            .map_err(|e| BarTallyError::Configuration {
                message: format!("Failed to parse admin ID: {}", e),
            })?;

        let created_at = DateTime::parse_from_rfc3339(&row.get::<String, _>("created_at"))
            .map_err(|e| BarTallyError::Configuration {
                message: format!("Failed to parse created_at: {}", e),
            })?
            .with_timezone(&Utc);

        let amount_eur = Decimal::from_f64(row.get::<f64, _>("amount_eur"))
            .unwrap_or(Decimal::ZERO);

        Ok(DeliveryCost {
            id,
            beverage_id,
            description: row.get("description"),
            amount_eur,
            admin_id,
            created_at,
        })
    }
}

/// Internal struct for sales data
struct BeverageSalesData {
    total_units_sold: i64,
    total_revenue_ticks: Decimal,
}
