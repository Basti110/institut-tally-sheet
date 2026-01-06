//! Interest and Pfand data models

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestConfig {
    pub id: Uuid,
    pub name: String, // e.g., "positive_balance", "negative_balance"
    pub rate: Decimal, // Interest rate as decimal (e.g., 0.05 for 5%)
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterestApplication {
    pub id: Uuid,
    pub user_id: Uuid,
    pub balance_before: Decimal,
    pub balance_after: Decimal,
    pub interest_amount: Decimal, // Positive for bonus, negative for charge
    pub interest_rate: Decimal, // Rate used for this calculation
    pub calculation_period_start: DateTime<Utc>,
    pub calculation_period_end: DateTime<Utc>,
    pub transaction_id: Uuid, // Reference to the transaction created
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PfandTracking {
    pub id: Uuid,
    pub user_id: Uuid,
    pub beverage_id: Uuid,
    pub pfand_amount: Decimal, // Deposit amount per container
    pub quantity: i32, // Number of containers
    pub total_pfand: Decimal, // pfand_amount * quantity
    pub pfand_type: PfandType,
    pub transaction_id: Uuid, // Reference to the transaction created
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PfandType {
    Deposit,
    Return,
}

impl sqlx::Encode<'_, sqlx::Sqlite> for PfandType {
    fn encode_by_ref(&self, buf: &mut <sqlx::Sqlite as sqlx::database::HasArguments<'_>>::ArgumentBuffer) -> sqlx::encode::IsNull {
        let s = match self {
            PfandType::Deposit => "Deposit",
            PfandType::Return => "Return",
        };
        <&str as sqlx::Encode<sqlx::Sqlite>>::encode(s, buf)
    }
}

impl sqlx::Decode<'_, sqlx::Sqlite> for PfandType {
    fn decode(value: sqlx::sqlite::SqliteValueRef<'_>) -> Result<Self, sqlx::error::BoxDynError> {
        let s = <&str as sqlx::Decode<sqlx::Sqlite>>::decode(value)?;
        match s {
            "Deposit" => Ok(PfandType::Deposit),
            "Return" => Ok(PfandType::Return),
            _ => Err(format!("Invalid PfandType: {}", s).into()),
        }
    }
}

impl InterestConfig {
    pub fn new(name: String, rate: Decimal) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            rate,
            is_active: true,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }
}

impl InterestApplication {
    pub fn new(
        user_id: Uuid,
        balance_before: Decimal,
        balance_after: Decimal,
        interest_amount: Decimal,
        interest_rate: Decimal,
        calculation_period_start: DateTime<Utc>,
        calculation_period_end: DateTime<Utc>,
        transaction_id: Uuid,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            balance_before,
            balance_after,
            interest_amount,
            interest_rate,
            calculation_period_start,
            calculation_period_end,
            transaction_id,
            created_at: Utc::now(),
        }
    }
}

impl PfandTracking {
    pub fn new(
        user_id: Uuid,
        beverage_id: Uuid,
        pfand_amount: Decimal,
        quantity: i32,
        pfand_type: PfandType,
        transaction_id: Uuid,
    ) -> Self {
        let total_pfand = pfand_amount * Decimal::from(quantity);
        Self {
            id: Uuid::new_v4(),
            user_id,
            beverage_id,
            pfand_amount,
            quantity,
            total_pfand,
            pfand_type,
            transaction_id,
            created_at: Utc::now(),
        }
    }
}