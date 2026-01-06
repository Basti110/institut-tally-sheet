//! Transaction data models

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use validator::ValidationError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub beverage_id: Option<Uuid>,
    pub transaction_type: TransactionType,
    pub amount: Decimal, // Amount in real currency (EUR)
    pub tick_amount: Decimal, // Amount in ticks
    pub tick_price_at_time: Option<Decimal>, // Price per tick when transaction occurred
    pub beverage_price_at_time: Option<Decimal>, // Beverage price in ticks when purchased
    pub description: String,
    pub is_reverted: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionType {
    BeveragePurchase,
    TickPurchase,
    PrepaidCardPurchase,
    PayPalPayment,
    CashPayment,
    AdminAdjustment,
    InterestCharge,
    PfandDeposit,
    PfandReturn,
}

impl sqlx::Encode<'_, sqlx::Sqlite> for TransactionType {
    fn encode_by_ref(&self, buf: &mut <sqlx::Sqlite as sqlx::database::HasArguments<'_>>::ArgumentBuffer) -> sqlx::encode::IsNull {
        let s = match self {
            TransactionType::BeveragePurchase => "BeveragePurchase",
            TransactionType::TickPurchase => "TickPurchase",
            TransactionType::PrepaidCardPurchase => "PrepaidCardPurchase",
            TransactionType::PayPalPayment => "PayPalPayment",
            TransactionType::CashPayment => "CashPayment",
            TransactionType::AdminAdjustment => "AdminAdjustment",
            TransactionType::InterestCharge => "InterestCharge",
            TransactionType::PfandDeposit => "PfandDeposit",
            TransactionType::PfandReturn => "PfandReturn",
        };
        <&str as sqlx::Encode<sqlx::Sqlite>>::encode(s, buf)
    }
}

impl sqlx::Decode<'_, sqlx::Sqlite> for TransactionType {
    fn decode(value: sqlx::sqlite::SqliteValueRef<'_>) -> Result<Self, sqlx::error::BoxDynError> {
        let s = <&str as sqlx::Decode<sqlx::Sqlite>>::decode(value)?;
        match s {
            "BeveragePurchase" => Ok(TransactionType::BeveragePurchase),
            "TickPurchase" => Ok(TransactionType::TickPurchase),
            "PrepaidCardPurchase" => Ok(TransactionType::PrepaidCardPurchase),
            "PayPalPayment" => Ok(TransactionType::PayPalPayment),
            "CashPayment" => Ok(TransactionType::CashPayment),
            "AdminAdjustment" => Ok(TransactionType::AdminAdjustment),
            "InterestCharge" => Ok(TransactionType::InterestCharge),
            "PfandDeposit" => Ok(TransactionType::PfandDeposit),
            "PfandReturn" => Ok(TransactionType::PfandReturn),
            _ => Err(format!("Invalid TransactionType: {}", s).into()),
        }
    }
}

impl Transaction {
    /// Validates that the transaction has all required fields properly set
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.description.trim().is_empty() {
            return Err(ValidationError::new("description_required"));
        }
        
        // Validate that beverage transactions have beverage_id
        match self.transaction_type {
            TransactionType::BeveragePurchase | TransactionType::PfandDeposit | TransactionType::PfandReturn => {
                if self.beverage_id.is_none() {
                    return Err(ValidationError::new("beverage_id_required"));
                }
                if self.beverage_price_at_time.is_none() {
                    return Err(ValidationError::new("beverage_price_required"));
                }
            }
            _ => {}
        }
        
        // Validate that payment transactions have positive amounts
        match self.transaction_type {
            TransactionType::TickPurchase | TransactionType::PayPalPayment | TransactionType::CashPayment => {
                if self.amount <= Decimal::ZERO {
                    return Err(ValidationError::new("invalid_payment_amount"));
                }
                if self.tick_amount <= Decimal::ZERO {
                    return Err(ValidationError::new("invalid_tick_amount"));
                }
            }
            _ => {}
        }
        
        // Validate tick price consistency for payment transactions
        if let Some(tick_price) = self.tick_price_at_time {
            if tick_price <= Decimal::ZERO {
                return Err(ValidationError::new("invalid_tick_price"));
            }
        }
        
        Ok(())
    }
    
    /// Creates a new transaction
    pub fn new(
        user_id: Uuid,
        beverage_id: Option<Uuid>,
        transaction_type: TransactionType,
        amount: Decimal,
        tick_amount: Decimal,
        tick_price_at_time: Option<Decimal>,
        beverage_price_at_time: Option<Decimal>,
        description: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            beverage_id,
            transaction_type,
            amount,
            tick_amount,
            tick_price_at_time,
            beverage_price_at_time,
            description,
            is_reverted: false,
            created_at: Utc::now(),
        }
    }
}