//! Admin service for comprehensive admin action logging, system configuration management,
//! and data export functionality.
//!
//! Requirements: 11.5, 11.10, 13.5

use crate::{
    User, Beverage, Transaction, StockLog, UserManager, StockManager, 
    Result, BarTallyError,
};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;

/// Admin action log entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminActionLog {
    pub id: Uuid,
    pub admin_id: Uuid,
    pub action_type: String,
    pub target_id: Option<String>,
    pub details: String,
    pub created_at: DateTime<Utc>,
}

impl AdminActionLog {
    /// Creates a new admin action log entry
    pub fn new(
        admin_id: Uuid,
        action_type: String,
        target_id: Option<String>,
        details: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            admin_id,
            action_type,
            target_id,
            details,
            created_at: Utc::now(),
        }
    }
}


/// System configuration entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemConfig {
    pub id: Uuid,
    pub key: String,
    pub value: String,
    pub description: Option<String>,
    pub updated_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl SystemConfig {
    /// Creates a new system configuration entry
    pub fn new(
        key: String,
        value: String,
        description: Option<String>,
        updated_by: Uuid,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            key,
            value,
            description,
            updated_by: Some(updated_by),
            created_at: now,
            updated_at: now,
        }
    }
}

/// Data export format
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum ExportFormat {
    Json,
    Csv,
}

/// Data export request
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataExportRequest {
    pub export_type: DataExportType,
    pub format: ExportFormat,
    pub start_date: Option<DateTime<Utc>>,
    pub end_date: Option<DateTime<Utc>>,
}


/// Type of data to export
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum DataExportType {
    Users,
    Transactions,
    Beverages,
    StockLogs,
    AdminLogs,
    All,
}

/// Exported data container
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportedData {
    pub export_id: Uuid,
    pub export_type: DataExportType,
    pub format: ExportFormat,
    pub exported_at: DateTime<Utc>,
    pub exported_by: Uuid,
    pub record_count: usize,
    pub data: String, // JSON or CSV string
}

impl ExportedData {
    /// Creates a new exported data container
    pub fn new(
        export_type: DataExportType,
        format: ExportFormat,
        exported_by: Uuid,
        record_count: usize,
        data: String,
    ) -> Self {
        Self {
            export_id: Uuid::new_v4(),
            export_type,
            format,
            exported_at: Utc::now(),
            exported_by,
            record_count,
            data,
        }
    }
}


/// Admin service for managing admin actions, system configuration, and data exports
/// Requirements: 11.5, 11.10, 13.5
pub struct AdminService {
    pub db: Arc<SqlitePool>,
    pub user_manager: Arc<UserManager>,
    pub stock_manager: Arc<StockManager>,
}

impl AdminService {
    /// Creates a new AdminService instance
    pub fn new(
        db: Arc<SqlitePool>,
        user_manager: Arc<UserManager>,
        stock_manager: Arc<StockManager>,
    ) -> Self {
        Self {
            db,
            user_manager,
            stock_manager,
        }
    }

    // ==================== Admin Action Logging ====================

    /// Logs an admin action
    /// Requirements: 11.5
    pub async fn log_action(
        &self,
        admin_id: Uuid,
        action_type: &str,
        target_id: Option<&str>,
        details: &str,
    ) -> Result<AdminActionLog> {
        self.validate_admin(admin_id).await?;

        let log_entry = AdminActionLog::new(
            admin_id,
            action_type.to_string(),
            target_id.map(|s| s.to_string()),
            details.to_string(),
        );

        sqlx::query(
            r#"
            INSERT INTO admin_action_logs (id, admin_id, action_type, target_id, details, created_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(log_entry.id.to_string())
        .bind(log_entry.admin_id.to_string())
        .bind(&log_entry.action_type)
        .bind(&log_entry.target_id)
        .bind(&log_entry.details)
        .bind(log_entry.created_at.to_rfc3339())
        .execute(&*self.db)
        .await?;

        Ok(log_entry)
    }


    /// Gets admin action logs with optional filtering
    /// Requirements: 11.5
    pub async fn get_action_logs(
        &self,
        admin_id: Option<Uuid>,
        action_type: Option<&str>,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
        limit: Option<i64>,
    ) -> Result<Vec<AdminActionLog>> {
        let mut query = String::from(
            r#"
            SELECT id, admin_id, action_type, target_id, details, created_at
            FROM admin_action_logs
            WHERE 1=1
            "#,
        );

        if admin_id.is_some() {
            query.push_str(" AND admin_id = ?");
        }
        if action_type.is_some() {
            query.push_str(" AND action_type = ?");
        }
        if start_date.is_some() {
            query.push_str(" AND created_at >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND created_at <= ?");
        }
        query.push_str(" ORDER BY created_at DESC");
        if let Some(lim) = limit {
            query.push_str(&format!(" LIMIT {}", lim));
        }

        let mut query_builder = sqlx::query(&query);

        if let Some(aid) = admin_id {
            query_builder = query_builder.bind(aid.to_string());
        }
        if let Some(atype) = action_type {
            query_builder = query_builder.bind(atype);
        }
        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let rows = query_builder.fetch_all(&*self.db).await?;

        let mut logs = Vec::new();
        for row in rows {
            logs.push(self.row_to_action_log(&row)?);
        }

        Ok(logs)
    }


    /// Gets a specific admin action log by ID
    pub async fn get_action_log_by_id(&self, log_id: Uuid) -> Result<AdminActionLog> {
        let row = sqlx::query(
            r#"
            SELECT id, admin_id, action_type, target_id, details, created_at
            FROM admin_action_logs
            WHERE id = ?
            "#,
        )
        .bind(log_id.to_string())
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => self.row_to_action_log(&row),
            None => Err(BarTallyError::Configuration {
                message: format!("Admin action log with ID {} not found", log_id),
            }),
        }
    }

    // ==================== System Configuration Management ====================

    /// Sets a system configuration value
    /// Requirements: 11.10
    pub async fn set_config(
        &self,
        admin_id: Uuid,
        key: &str,
        value: &str,
        description: Option<&str>,
    ) -> Result<SystemConfig> {
        self.validate_admin(admin_id).await?;

        if key.trim().is_empty() {
            return Err(BarTallyError::Configuration {
                message: "Configuration key cannot be empty".to_string(),
            });
        }

        let now = Utc::now();

        // Check if config exists
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT id FROM system_config WHERE key = ?"
        )
        .bind(key)
        .fetch_optional(&*self.db)
        .await?;

        let config = if let Some(existing_id) = existing {
            // Update existing config
            sqlx::query(
                r#"
                UPDATE system_config 
                SET value = ?, description = ?, updated_by = ?, updated_at = ?
                WHERE key = ?
                "#,
            )
            .bind(value)
            .bind(description)
            .bind(admin_id.to_string())
            .bind(now.to_rfc3339())
            .bind(key)
            .execute(&*self.db)
            .await?;

            self.get_config_by_key(key).await?
        } else {
            // Create new config
            let config = SystemConfig::new(
                key.to_string(),
                value.to_string(),
                description.map(|s| s.to_string()),
                admin_id,
            );

            sqlx::query(
                r#"
                INSERT INTO system_config (id, key, value, description, updated_by, created_at, updated_at)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(config.id.to_string())
            .bind(&config.key)
            .bind(&config.value)
            .bind(&config.description)
            .bind(config.updated_by.map(|u| u.to_string()))
            .bind(config.created_at.to_rfc3339())
            .bind(config.updated_at.to_rfc3339())
            .execute(&*self.db)
            .await?;

            config
        };

        // Log the action
        self.log_action(
            admin_id,
            "config_update",
            Some(key),
            &format!("Set configuration '{}' to '{}'", key, value),
        ).await?;

        Ok(config)
    }


    /// Gets a system configuration value by key
    /// Requirements: 11.10
    pub async fn get_config_by_key(&self, key: &str) -> Result<SystemConfig> {
        let row = sqlx::query(
            r#"
            SELECT id, key, value, description, updated_by, created_at, updated_at
            FROM system_config
            WHERE key = ?
            "#,
        )
        .bind(key)
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => self.row_to_config(&row),
            None => Err(BarTallyError::Configuration {
                message: format!("Configuration key '{}' not found", key),
            }),
        }
    }

    /// Gets a configuration value with a default if not found
    pub async fn get_config_value_or_default(&self, key: &str, default: &str) -> Result<String> {
        match self.get_config_by_key(key).await {
            Ok(config) => Ok(config.value),
            Err(_) => Ok(default.to_string()),
        }
    }

    /// Gets all system configuration entries
    /// Requirements: 11.10
    pub async fn get_all_configs(&self) -> Result<Vec<SystemConfig>> {
        let rows = sqlx::query(
            r#"
            SELECT id, key, value, description, updated_by, created_at, updated_at
            FROM system_config
            ORDER BY key ASC
            "#,
        )
        .fetch_all(&*self.db)
        .await?;

        let mut configs = Vec::new();
        for row in rows {
            configs.push(self.row_to_config(&row)?);
        }

        Ok(configs)
    }

    /// Deletes a system configuration entry
    /// Requirements: 11.10
    pub async fn delete_config(&self, admin_id: Uuid, key: &str) -> Result<()> {
        self.validate_admin(admin_id).await?;

        let result = sqlx::query("DELETE FROM system_config WHERE key = ?")
            .bind(key)
            .execute(&*self.db)
            .await?;

        if result.rows_affected() == 0 {
            return Err(BarTallyError::Configuration {
                message: format!("Configuration key '{}' not found", key),
            });
        }

        // Log the action
        self.log_action(
            admin_id,
            "config_delete",
            Some(key),
            &format!("Deleted configuration '{}'", key),
        ).await?;

        Ok(())
    }


    // ==================== Data Export Functionality ====================

    /// Exports data based on the request
    /// Requirements: 13.5
    pub async fn export_data(
        &self,
        admin_id: Uuid,
        request: DataExportRequest,
    ) -> Result<ExportedData> {
        self.validate_admin(admin_id).await?;

        let exported_data = match request.export_type {
            DataExportType::Users => self.export_users(admin_id, request.format).await?,
            DataExportType::Transactions => {
                self.export_transactions(admin_id, request.format, request.start_date, request.end_date).await?
            }
            DataExportType::Beverages => self.export_beverages(admin_id, request.format).await?,
            DataExportType::StockLogs => {
                self.export_stock_logs(admin_id, request.format, request.start_date, request.end_date).await?
            }
            DataExportType::AdminLogs => {
                self.export_admin_logs(admin_id, request.format, request.start_date, request.end_date).await?
            }
            DataExportType::All => self.export_all(admin_id, request.format).await?,
        };

        // Log the export action
        self.log_action(
            admin_id,
            "data_export",
            None,
            &format!(
                "Exported {:?} data in {:?} format ({} records)",
                request.export_type, request.format, exported_data.record_count
            ),
        ).await?;

        Ok(exported_data)
    }

    /// Exports all users
    async fn export_users(&self, admin_id: Uuid, format: ExportFormat) -> Result<ExportedData> {
        let users = self.user_manager.get_all_users().await?;
        let record_count = users.len();

        let data = match format {
            ExportFormat::Json => serde_json::to_string_pretty(&users)
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to serialize users: {}", e),
                })?,
            ExportFormat::Csv => self.users_to_csv(&users)?,
        };

        Ok(ExportedData::new(
            DataExportType::Users,
            format,
            admin_id,
            record_count,
            data,
        ))
    }


    /// Exports transactions with optional date filtering
    async fn export_transactions(
        &self,
        admin_id: Uuid,
        format: ExportFormat,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<ExportedData> {
        let transactions = self.get_transactions(start_date, end_date).await?;
        let record_count = transactions.len();

        let data = match format {
            ExportFormat::Json => serde_json::to_string_pretty(&transactions)
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to serialize transactions: {}", e),
                })?,
            ExportFormat::Csv => self.transactions_to_csv(&transactions)?,
        };

        Ok(ExportedData::new(
            DataExportType::Transactions,
            format,
            admin_id,
            record_count,
            data,
        ))
    }

    /// Exports all beverages
    async fn export_beverages(&self, admin_id: Uuid, format: ExportFormat) -> Result<ExportedData> {
        let beverages = self.stock_manager.get_all_beverages().await?;
        let record_count = beverages.len();

        let data = match format {
            ExportFormat::Json => serde_json::to_string_pretty(&beverages)
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to serialize beverages: {}", e),
                })?,
            ExportFormat::Csv => self.beverages_to_csv(&beverages)?,
        };

        Ok(ExportedData::new(
            DataExportType::Beverages,
            format,
            admin_id,
            record_count,
            data,
        ))
    }

    /// Exports stock logs with optional date filtering
    async fn export_stock_logs(
        &self,
        admin_id: Uuid,
        format: ExportFormat,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<ExportedData> {
        let logs = self.get_stock_logs(start_date, end_date).await?;
        let record_count = logs.len();

        let data = match format {
            ExportFormat::Json => serde_json::to_string_pretty(&logs)
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to serialize stock logs: {}", e),
                })?,
            ExportFormat::Csv => self.stock_logs_to_csv(&logs)?,
        };

        Ok(ExportedData::new(
            DataExportType::StockLogs,
            format,
            admin_id,
            record_count,
            data,
        ))
    }


    /// Exports admin action logs with optional date filtering
    async fn export_admin_logs(
        &self,
        admin_id: Uuid,
        format: ExportFormat,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<ExportedData> {
        let logs = self.get_action_logs(None, None, start_date, end_date, None).await?;
        let record_count = logs.len();

        let data = match format {
            ExportFormat::Json => serde_json::to_string_pretty(&logs)
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to serialize admin logs: {}", e),
                })?,
            ExportFormat::Csv => self.admin_logs_to_csv(&logs)?,
        };

        Ok(ExportedData::new(
            DataExportType::AdminLogs,
            format,
            admin_id,
            record_count,
            data,
        ))
    }

    /// Exports all data types
    async fn export_all(&self, admin_id: Uuid, format: ExportFormat) -> Result<ExportedData> {
        let users = self.user_manager.get_all_users().await?;
        let beverages = self.stock_manager.get_all_beverages().await?;
        let transactions = self.get_transactions(None, None).await?;
        let stock_logs = self.get_stock_logs(None, None).await?;
        let admin_logs = self.get_action_logs(None, None, None, None, None).await?;

        let total_count = users.len() + beverages.len() + transactions.len() 
            + stock_logs.len() + admin_logs.len();

        #[derive(Serialize)]
        struct AllData {
            users: Vec<User>,
            beverages: Vec<Beverage>,
            transactions: Vec<Transaction>,
            stock_logs: Vec<StockLog>,
            admin_logs: Vec<AdminActionLog>,
        }

        let all_data = AllData {
            users,
            beverages,
            transactions,
            stock_logs,
            admin_logs,
        };

        let data = match format {
            ExportFormat::Json => serde_json::to_string_pretty(&all_data)
                .map_err(|e| BarTallyError::Configuration {
                    message: format!("Failed to serialize all data: {}", e),
                })?,
            ExportFormat::Csv => {
                // For CSV, we concatenate all CSV exports with headers
                let mut csv_data = String::new();
                csv_data.push_str("=== USERS ===\n");
                csv_data.push_str(&self.users_to_csv(&all_data.users)?);
                csv_data.push_str("\n=== BEVERAGES ===\n");
                csv_data.push_str(&self.beverages_to_csv(&all_data.beverages)?);
                csv_data.push_str("\n=== TRANSACTIONS ===\n");
                csv_data.push_str(&self.transactions_to_csv(&all_data.transactions)?);
                csv_data.push_str("\n=== STOCK LOGS ===\n");
                csv_data.push_str(&self.stock_logs_to_csv(&all_data.stock_logs)?);
                csv_data.push_str("\n=== ADMIN LOGS ===\n");
                csv_data.push_str(&self.admin_logs_to_csv(&all_data.admin_logs)?);
                csv_data
            }
        };

        Ok(ExportedData::new(
            DataExportType::All,
            format,
            admin_id,
            total_count,
            data,
        ))
    }


    // ==================== Admin Functionality Access ====================

    /// Modifies a user's tick balance (admin only)
    /// Requirements: 11.7
    pub async fn modify_user_balance(
        &self,
        admin_id: Uuid,
        user_id: Uuid,
        amount: Decimal,
        reason: &str,
    ) -> Result<()> {
        self.validate_admin(admin_id).await?;

        if reason.trim().is_empty() {
            return Err(BarTallyError::Authorization {
                message: "Reason for balance modification is required".to_string(),
            });
        }

        // Get user before modification for logging
        let user_before = self.user_manager.get_user_by_id(user_id).await?;
        let balance_before = user_before.tick_balance;

        // Update the balance
        self.user_manager.update_tick_balance(user_id, amount).await?;

        // Log the action
        self.log_action(
            admin_id,
            "user_balance_modify",
            Some(&user_id.to_string()),
            &format!(
                "Modified user {} balance from {} to {} (change: {}). Reason: {}",
                user_id, balance_before, balance_before + amount, amount, reason
            ),
        ).await?;

        Ok(())
    }

    /// Modifies user account data (admin only)
    /// Requirements: 11.8
    pub async fn modify_user_data(
        &self,
        admin_id: Uuid,
        user_id: Uuid,
        updated_user: &User,
    ) -> Result<()> {
        self.validate_admin(admin_id).await?;

        // Get user before modification for logging
        let user_before = self.user_manager.get_user_by_id(user_id).await?;

        // Update the user
        self.user_manager.update_user(user_id, updated_user).await?;

        // Log the action
        self.log_action(
            admin_id,
            "user_data_modify",
            Some(&user_id.to_string()),
            &format!(
                "Modified user {} data. Name: {} -> {}, Email: {} -> {}, Fantasy: {} -> {}",
                user_id,
                user_before.name, updated_user.name,
                user_before.email, updated_user.email,
                user_before.fantasy_name, updated_user.fantasy_name
            ),
        ).await?;

        Ok(())
    }


    /// Adds a new beverage type (admin only)
    /// Requirements: 11.6
    pub async fn add_beverage_type(
        &self,
        admin_id: Uuid,
        name: &str,
        tick_cost: Decimal,
        pfand_cost: Option<Decimal>,
    ) -> Result<Beverage> {
        self.validate_admin(admin_id).await?;

        let beverage = self.stock_manager.add_beverage_type(name, tick_cost, pfand_cost, admin_id).await?;

        // Log the action
        self.log_action(
            admin_id,
            "beverage_add",
            Some(&beverage.id.to_string()),
            &format!(
                "Added new beverage type '{}' with tick cost {} and pfand {:?}",
                name, tick_cost, pfand_cost
            ),
        ).await?;

        Ok(beverage)
    }

    /// Removes a beverage type (admin only)
    /// Requirements: 11.6
    pub async fn remove_beverage_type(
        &self,
        admin_id: Uuid,
        beverage_id: Uuid,
    ) -> Result<()> {
        self.validate_admin(admin_id).await?;

        // Get beverage info for logging
        let beverage = self.stock_manager.get_beverage_by_id(beverage_id).await?;

        // Delete the beverage
        sqlx::query("DELETE FROM beverages WHERE id = ?")
            .bind(beverage_id.to_string())
            .execute(&*self.db)
            .await?;

        // Log the action
        self.log_action(
            admin_id,
            "beverage_remove",
            Some(&beverage_id.to_string()),
            &format!("Removed beverage type '{}'", beverage.name),
        ).await?;

        Ok(())
    }


    // ==================== Helper Methods ====================

    /// Validates that the user is an admin
    async fn validate_admin(&self, admin_id: Uuid) -> Result<()> {
        let admin = self.user_manager.get_user_by_id(admin_id).await?;
        if !admin.is_admin {
            return Err(BarTallyError::Authorization {
                message: "Only admin users can perform this operation".to_string(),
            });
        }
        Ok(())
    }

    /// Converts a database row to an AdminActionLog
    fn row_to_action_log(&self, row: &sqlx::sqlite::SqliteRow) -> Result<AdminActionLog> {
        let id_str: String = row.get("id");
        let id = Uuid::parse_str(&id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let admin_id_str: String = row.get("admin_id");
        let admin_id = Uuid::parse_str(&admin_id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let created_at_str: String = row.get("created_at");
        let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        Ok(AdminActionLog {
            id,
            admin_id,
            action_type: row.get("action_type"),
            target_id: row.get("target_id"),
            details: row.get("details"),
            created_at,
        })
    }

    /// Converts a database row to a SystemConfig
    fn row_to_config(&self, row: &sqlx::sqlite::SqliteRow) -> Result<SystemConfig> {
        let id_str: String = row.get("id");
        let id = Uuid::parse_str(&id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let updated_by: Option<Uuid> = if let Some(updated_by_str) = row.get::<Option<String>, _>("updated_by") {
            Some(Uuid::parse_str(&updated_by_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?)
        } else {
            None
        };

        let created_at_str: String = row.get("created_at");
        let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        let updated_at_str: String = row.get("updated_at");
        let updated_at = chrono::DateTime::parse_from_rfc3339(&updated_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        Ok(SystemConfig {
            id,
            key: row.get("key"),
            value: row.get("value"),
            description: row.get("description"),
            updated_by,
            created_at,
            updated_at,
        })
    }


    /// Gets transactions with optional date filtering
    async fn get_transactions(
        &self,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<Vec<Transaction>> {
        let mut query = String::from(
            r#"
            SELECT id, user_id, beverage_id, transaction_type, amount, tick_amount, 
                   tick_price_at_time, beverage_price_at_time, description, is_reverted, created_at
            FROM transactions
            WHERE 1=1
            "#,
        );

        if start_date.is_some() {
            query.push_str(" AND created_at >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND created_at <= ?");
        }
        query.push_str(" ORDER BY created_at DESC");

        let mut query_builder = sqlx::query(&query);

        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let rows = query_builder.fetch_all(&*self.db).await?;

        let mut transactions = Vec::new();
        for row in rows {
            transactions.push(self.row_to_transaction(&row)?);
        }

        Ok(transactions)
    }

    /// Converts a database row to a Transaction
    fn row_to_transaction(&self, row: &sqlx::sqlite::SqliteRow) -> Result<Transaction> {
        use rust_decimal::prelude::FromPrimitive;

        let id_str: String = row.get("id");
        let id = Uuid::parse_str(&id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let user_id_str: String = row.get("user_id");
        let user_id = Uuid::parse_str(&user_id_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

        let beverage_id: Option<Uuid> = if let Some(bid_str) = row.get::<Option<String>, _>("beverage_id") {
            Some(Uuid::parse_str(&bid_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?)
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
            _ => return Err(BarTallyError::Configuration {
                message: format!("Unknown transaction type: {}", transaction_type_str),
            }),
        };

        let amount: f64 = row.get("amount");
        let tick_amount: f64 = row.get("tick_amount");
        let tick_price_at_time: Option<f64> = row.get("tick_price_at_time");
        let beverage_price_at_time: Option<f64> = row.get("beverage_price_at_time");

        let created_at_str: String = row.get("created_at");
        let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        Ok(Transaction {
            id,
            user_id,
            beverage_id,
            transaction_type,
            amount: Decimal::from_f64(amount).unwrap_or(Decimal::ZERO),
            tick_amount: Decimal::from_f64(tick_amount).unwrap_or(Decimal::ZERO),
            tick_price_at_time: tick_price_at_time.and_then(Decimal::from_f64),
            beverage_price_at_time: beverage_price_at_time.and_then(Decimal::from_f64),
            description: row.get("description"),
            is_reverted: row.get("is_reverted"),
            created_at,
        })
    }


    /// Gets stock logs with optional date filtering
    async fn get_stock_logs(
        &self,
        start_date: Option<DateTime<Utc>>,
        end_date: Option<DateTime<Utc>>,
    ) -> Result<Vec<StockLog>> {
        use rust_decimal::prelude::FromPrimitive;

        let mut query = String::from(
            r#"
            SELECT id, beverage_id, admin_id, quantity_before, quantity_after, quantity_change,
                   reason, case_price, bottles_per_case, calculated_bottle_cost, created_at
            FROM stock_logs
            WHERE 1=1
            "#,
        );

        if start_date.is_some() {
            query.push_str(" AND created_at >= ?");
        }
        if end_date.is_some() {
            query.push_str(" AND created_at <= ?");
        }
        query.push_str(" ORDER BY created_at DESC");

        let mut query_builder = sqlx::query(&query);

        if let Some(start) = start_date {
            query_builder = query_builder.bind(start.to_rfc3339());
        }
        if let Some(end) = end_date {
            query_builder = query_builder.bind(end.to_rfc3339());
        }

        let rows = query_builder.fetch_all(&*self.db).await?;

        let mut logs = Vec::new();
        for row in rows {
            let id_str: String = row.get("id");
            let id = Uuid::parse_str(&id_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

            let beverage_id_str: String = row.get("beverage_id");
            let beverage_id = Uuid::parse_str(&beverage_id_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

            let admin_id_str: String = row.get("admin_id");
            let admin_id = Uuid::parse_str(&admin_id_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?;

            let case_price: Option<f64> = row.get("case_price");
            let calculated_bottle_cost: Option<f64> = row.get("calculated_bottle_cost");

            let created_at_str: String = row.get("created_at");
            let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
                .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
                .with_timezone(&Utc);

            logs.push(StockLog {
                id,
                beverage_id,
                admin_id,
                quantity_before: row.get("quantity_before"),
                quantity_after: row.get("quantity_after"),
                quantity_change: row.get("quantity_change"),
                reason: row.get("reason"),
                case_price: case_price.and_then(Decimal::from_f64),
                bottles_per_case: row.get("bottles_per_case"),
                calculated_bottle_cost: calculated_bottle_cost.and_then(Decimal::from_f64),
                created_at,
            });
        }

        Ok(logs)
    }


    // ==================== CSV Export Helpers ====================

    /// Converts users to CSV format
    fn users_to_csv(&self, users: &[User]) -> Result<String> {
        let mut csv = String::from("id,name,email,fantasy_name,tick_balance,is_admin,created_at,updated_at\n");
        for user in users {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                user.id,
                escape_csv(&user.name),
                escape_csv(&user.email),
                escape_csv(&user.fantasy_name),
                user.tick_balance,
                user.is_admin,
                user.created_at.to_rfc3339(),
                user.updated_at.to_rfc3339()
            ));
        }
        Ok(csv)
    }

    /// Converts beverages to CSV format
    fn beverages_to_csv(&self, beverages: &[Beverage]) -> Result<String> {
        let mut csv = String::from("id,name,tick_cost,current_stock,current_bottle_cost,pfand_cost,created_at,updated_at\n");
        for bev in beverages {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{}\n",
                bev.id,
                escape_csv(&bev.name),
                bev.tick_cost,
                bev.current_stock,
                bev.current_bottle_cost.map(|c| c.to_string()).unwrap_or_default(),
                bev.pfand_cost.map(|c| c.to_string()).unwrap_or_default(),
                bev.created_at.to_rfc3339(),
                bev.updated_at.to_rfc3339()
            ));
        }
        Ok(csv)
    }

    /// Converts transactions to CSV format
    fn transactions_to_csv(&self, transactions: &[Transaction]) -> Result<String> {
        let mut csv = String::from("id,user_id,beverage_id,transaction_type,amount,tick_amount,description,is_reverted,created_at\n");
        for tx in transactions {
            csv.push_str(&format!(
                "{},{},{},{:?},{},{},{},{},{}\n",
                tx.id,
                tx.user_id,
                tx.beverage_id.map(|id| id.to_string()).unwrap_or_default(),
                tx.transaction_type,
                tx.amount,
                tx.tick_amount,
                escape_csv(&tx.description),
                tx.is_reverted,
                tx.created_at.to_rfc3339()
            ));
        }
        Ok(csv)
    }

    /// Converts stock logs to CSV format
    fn stock_logs_to_csv(&self, logs: &[StockLog]) -> Result<String> {
        let mut csv = String::from("id,beverage_id,admin_id,quantity_before,quantity_after,quantity_change,reason,case_price,bottles_per_case,created_at\n");
        for log in logs {
            csv.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{}\n",
                log.id,
                log.beverage_id,
                log.admin_id,
                log.quantity_before,
                log.quantity_after,
                log.quantity_change,
                escape_csv(&log.reason),
                log.case_price.map(|c| c.to_string()).unwrap_or_default(),
                log.bottles_per_case.map(|b| b.to_string()).unwrap_or_default(),
                log.created_at.to_rfc3339()
            ));
        }
        Ok(csv)
    }

    /// Converts admin action logs to CSV format
    fn admin_logs_to_csv(&self, logs: &[AdminActionLog]) -> Result<String> {
        let mut csv = String::from("id,admin_id,action_type,target_id,details,created_at\n");
        for log in logs {
            csv.push_str(&format!(
                "{},{},{},{},{},{}\n",
                log.id,
                log.admin_id,
                escape_csv(&log.action_type),
                log.target_id.as_deref().unwrap_or(""),
                escape_csv(&log.details),
                log.created_at.to_rfc3339()
            ));
        }
        Ok(csv)
    }
}

/// Escapes a string for CSV format
fn escape_csv(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}
