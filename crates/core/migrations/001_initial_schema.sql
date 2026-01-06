-- Initial database schema for Bar Tally System
-- This migration creates all core tables with proper constraints and indexes

-- Users table - stores user accounts and authentication data
CREATE TABLE users (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    name TEXT NOT NULL UNIQUE,
    email TEXT NOT NULL UNIQUE,
    fantasy_name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    tick_balance REAL NOT NULL DEFAULT 0.0,
    is_admin BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TEXT NOT NULL, -- ISO 8601 timestamp
    updated_at TEXT NOT NULL  -- ISO 8601 timestamp
);

-- NFC identifiers table - supports multiple NFC tags per user
CREATE TABLE nfc_identifiers (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    user_id TEXT NOT NULL,
    nfc_id TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

-- Beverages table - stores beverage types and current pricing
CREATE TABLE beverages (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    name TEXT NOT NULL UNIQUE,
    tick_cost REAL NOT NULL, -- Current selling price in ticks
    current_stock INTEGER NOT NULL DEFAULT 0,
    current_bottle_cost REAL, -- Current cost per bottle for profit calculation
    pfand_cost REAL, -- Deposit cost for returnable containers
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Beverage cost history - tracks purchase costs over time
CREATE TABLE beverage_cost_history (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    beverage_id TEXT NOT NULL,
    case_price REAL NOT NULL,
    bottles_per_case INTEGER NOT NULL,
    bottle_cost REAL NOT NULL, -- Calculated: case_price / bottles_per_case
    effective_from TEXT NOT NULL, -- ISO 8601 timestamp
    created_by TEXT NOT NULL, -- Admin who set this price
    FOREIGN KEY (beverage_id) REFERENCES beverages(id) ON DELETE CASCADE,
    FOREIGN KEY (created_by) REFERENCES users(id)
);

-- Beverage price history - tracks selling prices over time
CREATE TABLE beverage_price_history (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    beverage_id TEXT NOT NULL,
    tick_cost REAL NOT NULL, -- Selling price in ticks at this time
    effective_from TEXT NOT NULL, -- ISO 8601 timestamp
    effective_until TEXT, -- NULL for current price
    created_by TEXT NOT NULL, -- Admin who set this price
    FOREIGN KEY (beverage_id) REFERENCES beverages(id) ON DELETE CASCADE,
    FOREIGN KEY (created_by) REFERENCES users(id)
);

-- Transactions table - stores all financial transactions
CREATE TABLE transactions (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    user_id TEXT NOT NULL,
    beverage_id TEXT, -- NULL for non-beverage transactions
    transaction_type TEXT NOT NULL, -- TransactionType enum as string
    amount REAL NOT NULL, -- Amount in real currency (EUR)
    tick_amount REAL NOT NULL, -- Amount in ticks
    tick_price_at_time REAL, -- Price per tick when transaction occurred
    beverage_price_at_time REAL, -- Beverage price in ticks when purchased
    description TEXT NOT NULL,
    is_reverted BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (beverage_id) REFERENCES beverages(id)
);

-- Stock logs table - immutable audit trail for stock changes
CREATE TABLE stock_logs (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    beverage_id TEXT NOT NULL,
    admin_id TEXT NOT NULL,
    quantity_before INTEGER NOT NULL,
    quantity_after INTEGER NOT NULL,
    quantity_change INTEGER NOT NULL,
    reason TEXT NOT NULL,
    case_price REAL, -- Price paid for case (if adding stock)
    bottles_per_case INTEGER, -- Bottles per case (if adding stock)
    calculated_bottle_cost REAL, -- Calculated cost per bottle
    created_at TEXT NOT NULL,
    FOREIGN KEY (beverage_id) REFERENCES beverages(id) ON DELETE CASCADE,
    FOREIGN KEY (admin_id) REFERENCES users(id)
);

-- Payments table - tracks payment processing details
CREATE TABLE payments (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    user_id TEXT NOT NULL,
    payment_method TEXT NOT NULL, -- PayPal, Cash, PrepaidCard
    amount REAL NOT NULL, -- Amount paid in real currency
    tick_amount REAL NOT NULL, -- Ticks credited to account
    bonus_ticks REAL NOT NULL DEFAULT 0.0, -- Bonus ticks for prepaid cards
    external_transaction_id TEXT, -- PayPal transaction ID, etc.
    admin_id TEXT, -- Required for cash payments
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (admin_id) REFERENCES users(id)
);

-- Prepaid cards table - defines available prepaid card options
CREATE TABLE prepaid_cards (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    name TEXT NOT NULL,
    cost_ticks REAL NOT NULL, -- How much user pays
    bonus_ticks REAL NOT NULL, -- How much user receives
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TEXT NOT NULL
);

-- Email confirmation sessions table - tracks pending email confirmations
CREATE TABLE email_confirmation_sessions (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    user_id TEXT NOT NULL,
    confirmation_token TEXT NOT NULL UNIQUE,
    expires_at TEXT NOT NULL, -- ISO 8601 timestamp
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

-- Cash tracking table - maintains cash balance and movements
CREATE TABLE cash_movements (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    admin_id TEXT NOT NULL,
    amount REAL NOT NULL, -- Positive for receipts, negative for withdrawals
    balance_before REAL NOT NULL,
    balance_after REAL NOT NULL,
    description TEXT NOT NULL,
    created_at TEXT NOT NULL,
    FOREIGN KEY (admin_id) REFERENCES users(id)
);

-- Admin action logs table - audit trail for administrative actions
CREATE TABLE admin_action_logs (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    admin_id TEXT NOT NULL,
    action_type TEXT NOT NULL,
    target_id TEXT, -- ID of affected entity (user, beverage, etc.)
    details TEXT NOT NULL, -- JSON or description of action
    created_at TEXT NOT NULL,
    FOREIGN KEY (admin_id) REFERENCES users(id)
);

-- Performance indexes
CREATE INDEX idx_users_email ON users(email);
CREATE INDEX idx_users_name ON users(name);
CREATE INDEX idx_nfc_identifiers_nfc_id ON nfc_identifiers(nfc_id);
CREATE INDEX idx_nfc_identifiers_user_id ON nfc_identifiers(user_id);

CREATE INDEX idx_beverages_name ON beverages(name);

CREATE INDEX idx_beverage_cost_history_beverage_id ON beverage_cost_history(beverage_id);
CREATE INDEX idx_beverage_cost_history_effective_from ON beverage_cost_history(effective_from);

CREATE INDEX idx_beverage_price_history_beverage_id ON beverage_price_history(beverage_id);
CREATE INDEX idx_beverage_price_history_effective_from ON beverage_price_history(effective_from);
CREATE INDEX idx_beverage_price_history_effective_until ON beverage_price_history(effective_until);

CREATE INDEX idx_transactions_user_id ON transactions(user_id);
CREATE INDEX idx_transactions_beverage_id ON transactions(beverage_id);
CREATE INDEX idx_transactions_created_at ON transactions(created_at);
CREATE INDEX idx_transactions_type ON transactions(transaction_type);

CREATE INDEX idx_stock_logs_beverage_id ON stock_logs(beverage_id);
CREATE INDEX idx_stock_logs_admin_id ON stock_logs(admin_id);
CREATE INDEX idx_stock_logs_created_at ON stock_logs(created_at);

CREATE INDEX idx_payments_user_id ON payments(user_id);
CREATE INDEX idx_payments_created_at ON payments(created_at);
CREATE INDEX idx_payments_method ON payments(payment_method);

CREATE INDEX idx_email_confirmation_sessions_token ON email_confirmation_sessions(confirmation_token);
CREATE INDEX idx_email_confirmation_sessions_user_id ON email_confirmation_sessions(user_id);
CREATE INDEX idx_email_confirmation_sessions_expires_at ON email_confirmation_sessions(expires_at);

CREATE INDEX idx_cash_movements_admin_id ON cash_movements(admin_id);
CREATE INDEX idx_cash_movements_created_at ON cash_movements(created_at);

CREATE INDEX idx_admin_action_logs_admin_id ON admin_action_logs(admin_id);
CREATE INDEX idx_admin_action_logs_created_at ON admin_action_logs(created_at);
CREATE INDEX idx_admin_action_logs_action_type ON admin_action_logs(action_type);