//! User management service

use crate::{User, CreateUserRequest, Result, BarTallyError};
use bcrypt::{hash, verify, DEFAULT_COST};
use chrono::Utc;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use sqlx::{SqlitePool, Row};
use std::sync::Arc;
use uuid::Uuid;
use validator::Validate;

pub struct UserManager {
    pub db: Arc<SqlitePool>,
}

impl UserManager {
    pub fn new(db: Arc<SqlitePool>) -> Self {
        Self { db }
    }

    /// Create a new user account
    /// Requirements: 1.1, 1.3, 11.1, 11.2, 11.3
    pub async fn create_user(&self, user_data: CreateUserRequest) -> Result<User> {
        // Validate input data
        user_data.validate().map_err(|e| BarTallyError::User {
            message: format!("Invalid user data: {}", e),
        })?;

        // Check if user with same name or email already exists
        if self.get_user_by_username(&user_data.name).await?.is_some() {
            return Err(BarTallyError::User {
                message: "User with this name already exists".to_string(),
            });
        }

        if self.get_user_by_email(&user_data.email).await?.is_some() {
            return Err(BarTallyError::User {
                message: "User with this email already exists".to_string(),
            });
        }

        // Check for duplicate NFC identifiers
        for nfc_id in &user_data.nfc_identifiers {
            if self.get_user_by_nfc_id(nfc_id).await?.is_some() {
                return Err(BarTallyError::User {
                    message: format!("NFC identifier '{}' is already in use", nfc_id),
                });
            }
        }

        // Hash the password
        let password_hash = hash(&user_data.password, DEFAULT_COST).map_err(|e| {
            BarTallyError::User {
                message: format!("Failed to hash password: {}", e),
            }
        })?;

        // Check if this is the first user (should be master admin)
        let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
            .fetch_one(&*self.db)
            .await?;

        let is_master_admin = user_count == 0;

        // Create user
        let user = User::new(
            user_data.name,
            user_data.email,
            user_data.fantasy_name,
            password_hash,
            user_data.nfc_identifiers.clone(),
        );

        let mut user = user;
        if is_master_admin {
            user.is_admin = true;
        }

        // Start transaction
        let mut tx = self.db.begin().await?;

        // Insert user into database
        sqlx::query(
            r#"
            INSERT INTO users (id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(user.id.to_string())
        .bind(&user.name)
        .bind(&user.email)
        .bind(&user.fantasy_name)
        .bind(&user.password_hash)
        .bind(user.tick_balance.to_f64().unwrap_or(0.0))
        .bind(user.is_admin)
        .bind(user.created_at.to_rfc3339())
        .bind(user.updated_at.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        // Insert NFC identifiers
        for nfc_id in &user.nfc_identifiers {
            sqlx::query(
                r#"
                INSERT INTO nfc_identifiers (id, user_id, nfc_id, created_at)
                VALUES (?, ?, ?, ?)
                "#,
            )
            .bind(Uuid::new_v4().to_string())
            .bind(user.id.to_string())
            .bind(nfc_id)
            .bind(Utc::now().to_rfc3339())
            .execute(&mut *tx)
            .await?;
        }

        // Commit transaction
        tx.commit().await?;

        Ok(user)
    }

    /// Helper function to build User from database row
    async fn build_user_from_row(&self, row: sqlx::sqlite::SqliteRow) -> Result<User> {
        let user_id_str: String = row.get("id");
        let user_id = Uuid::parse_str(&user_id_str).map_err(|e| {
            BarTallyError::Database(sqlx::Error::Decode(Box::new(e)))
        })?;

        // Get NFC identifiers
        let nfc_rows = sqlx::query("SELECT nfc_id FROM nfc_identifiers WHERE user_id = ?")
            .bind(user_id.to_string())
            .fetch_all(&*self.db)
            .await?;

        let nfc_identifiers: Vec<String> = nfc_rows
            .into_iter()
            .map(|row| row.get("nfc_id"))
            .collect();

        let tick_balance: f64 = row.get("tick_balance");
        let tick_balance = Decimal::from_f64_retain(tick_balance).unwrap_or(Decimal::ZERO);

        let created_at_str: String = row.get("created_at");
        let created_at = chrono::DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        let updated_at_str: String = row.get("updated_at");
        let updated_at = chrono::DateTime::parse_from_rfc3339(&updated_at_str)
            .map_err(|e| BarTallyError::Database(sqlx::Error::Decode(Box::new(e))))?
            .with_timezone(&Utc);

        Ok(User {
            id: user_id,
            name: row.get("name"),
            email: row.get("email"),
            fantasy_name: row.get("fantasy_name"),
            password_hash: row.get("password_hash"),
            tick_balance,
            is_admin: row.get("is_admin"),
            nfc_identifiers,
            created_at,
            updated_at,
        })
    }

    /// Get user by ID
    pub async fn get_user_by_id(&self, user_id: Uuid) -> Result<User> {
        let row = sqlx::query(
            r#"
            SELECT id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at
            FROM users
            WHERE id = ?
            "#,
        )
        .bind(user_id.to_string())
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => self.build_user_from_row(row).await,
            None => Err(BarTallyError::User {
                message: format!("User with ID {} not found", user_id),
            }),
        }
    }

    /// Update user's tick balance
    pub async fn update_tick_balance(&self, user_id: Uuid, amount: Decimal) -> Result<()> {
        let amount_f64 = amount.to_f64().unwrap_or(0.0);
        let result = sqlx::query(
            r#"
            UPDATE users 
            SET tick_balance = tick_balance + ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(amount_f64)
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&*self.db)
        .await?;

        if result.rows_affected() == 0 {
            return Err(BarTallyError::User {
                message: format!("User with ID {} not found", user_id),
            });
        }

        Ok(())
    }

    /// Elevate user to admin status (only master admin can do this)
    /// Requirements: 11.1, 11.2, 11.3
    pub async fn elevate_to_admin(&self, user_id: Uuid, elevated_by: Uuid) -> Result<()> {
        // Verify that the elevating user is the master admin
        let elevating_user = self.get_user_by_id(elevated_by).await?;
        if !elevating_user.is_admin {
            return Err(BarTallyError::Authorization {
                message: "Only master admin can elevate users to admin status".to_string(),
            });
        }

        // Check if target user exists
        let target_user = self.get_user_by_id(user_id).await?;
        if target_user.is_admin {
            return Err(BarTallyError::User {
                message: "User is already an admin".to_string(),
            });
        }

        // Update user to admin
        let result = sqlx::query(
            r#"
            UPDATE users 
            SET is_admin = TRUE, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&*self.db)
        .await?;

        if result.rows_affected() == 0 {
            return Err(BarTallyError::User {
                message: format!("User with ID {} not found", user_id),
            });
        }

        Ok(())
    }

    /// Revoke admin status from user (only master admin can do this)
    /// Requirements: 11.1, 11.2, 11.3
    pub async fn revoke_admin_status(&self, user_id: Uuid, revoked_by: Uuid) -> Result<()> {
        // Verify that the revoking user is the master admin
        let revoking_user = self.get_user_by_id(revoked_by).await?;
        if !revoking_user.is_admin {
            return Err(BarTallyError::Authorization {
                message: "Only master admin can revoke admin status".to_string(),
            });
        }

        // Prevent master admin from revoking their own status
        if user_id == revoked_by {
            return Err(BarTallyError::Authorization {
                message: "Master admin cannot revoke their own admin status".to_string(),
            });
        }

        // Check if target user exists and is admin
        let target_user = self.get_user_by_id(user_id).await?;
        if !target_user.is_admin {
            return Err(BarTallyError::User {
                message: "User is not an admin".to_string(),
            });
        }

        // Update user to remove admin status
        let result = sqlx::query(
            r#"
            UPDATE users 
            SET is_admin = FALSE, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&*self.db)
        .await?;

        if result.rows_affected() == 0 {
            return Err(BarTallyError::User {
                message: format!("User with ID {} not found", user_id),
            });
        }

        Ok(())
    }

    /// Get user by NFC identifier (needed for authentication)
    pub async fn get_user_by_nfc_id(&self, nfc_id: &str) -> Result<Option<User>> {
        let row = sqlx::query(
            r#"
            SELECT u.id, u.name, u.email, u.fantasy_name, u.password_hash, u.tick_balance, u.is_admin, u.created_at, u.updated_at
            FROM users u
            INNER JOIN nfc_identifiers n ON u.id = n.user_id
            WHERE n.nfc_id = ?
            "#,
        )
        .bind(nfc_id)
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => Ok(Some(self.build_user_from_row(row).await?)),
            None => Ok(None),
        }
    }

    /// Get user by username (needed for authentication)
    pub async fn get_user_by_username(&self, username: &str) -> Result<Option<User>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at
            FROM users
            WHERE name = ?
            "#,
        )
        .bind(username)
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => Ok(Some(self.build_user_from_row(row).await?)),
            None => Ok(None),
        }
    }

    /// Get user by email
    pub async fn get_user_by_email(&self, email: &str) -> Result<Option<User>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at
            FROM users
            WHERE email = ?
            "#,
        )
        .bind(email)
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => Ok(Some(self.build_user_from_row(row).await?)),
            None => Ok(None),
        }
    }

    /// Verify password against user's stored hash (needed for authentication)
    pub async fn verify_password(&self, user: &User, password: &str) -> Result<bool> {
        verify(password, &user.password_hash).map_err(|e| BarTallyError::User {
            message: format!("Failed to verify password: {}", e),
        })
    }

    /// Get the master admin user (first user created)
    pub async fn get_master_admin(&self) -> Result<Option<User>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at
            FROM users
            WHERE is_admin = TRUE
            ORDER BY created_at ASC
            LIMIT 1
            "#,
        )
        .fetch_optional(&*self.db)
        .await?;

        match row {
            Some(row) => Ok(Some(self.build_user_from_row(row).await?)),
            None => Ok(None),
        }
    }

    /// Update user profile information
    pub async fn update_user(&self, user_id: Uuid, updated_user: &User) -> Result<()> {
        let result = sqlx::query(
            r#"
            UPDATE users 
            SET name = ?, email = ?, fantasy_name = ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(&updated_user.name)
        .bind(&updated_user.email)
        .bind(&updated_user.fantasy_name)
        .bind(Utc::now().to_rfc3339())
        .bind(user_id.to_string())
        .execute(&*self.db)
        .await?;

        if result.rows_affected() == 0 {
            return Err(BarTallyError::User {
                message: format!("User with ID {} not found", user_id),
            });
        }

        Ok(())
    }

    /// Get all users in the system (admin only)
    pub async fn get_all_users(&self) -> Result<Vec<User>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, email, fantasy_name, password_hash, tick_balance, is_admin, created_at, updated_at
            FROM users
            ORDER BY name ASC
            "#,
        )
        .fetch_all(&*self.db)
        .await?;

        let mut users = Vec::new();
        for row in rows {
            let user = self.build_user_from_row(row).await?;
            users.push(user);
        }

        Ok(users)
    }
}