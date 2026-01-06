-- Interest and Pfand system tables
-- This migration adds tables for interest configuration and Pfand tracking

-- Interest configuration table - stores configurable interest rates
CREATE TABLE interest_config (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    name TEXT NOT NULL UNIQUE, -- e.g., "positive_balance", "negative_balance"
    rate REAL NOT NULL, -- Interest rate as decimal (e.g., 0.05 for 5%)
    is_active BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Interest applications table - tracks when interest was applied
CREATE TABLE interest_applications (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    user_id TEXT NOT NULL,
    balance_before REAL NOT NULL,
    balance_after REAL NOT NULL,
    interest_amount REAL NOT NULL, -- Positive for bonus, negative for charge
    interest_rate REAL NOT NULL, -- Rate used for this calculation
    calculation_period_start TEXT NOT NULL, -- ISO 8601 timestamp
    calculation_period_end TEXT NOT NULL, -- ISO 8601 timestamp
    transaction_id TEXT NOT NULL, -- Reference to the transaction created
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (transaction_id) REFERENCES transactions(id)
);

-- Pfand tracking table - tracks Pfand deposits and returns
CREATE TABLE pfand_tracking (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    user_id TEXT NOT NULL,
    beverage_id TEXT NOT NULL,
    pfand_amount REAL NOT NULL, -- Deposit amount per container
    quantity INTEGER NOT NULL, -- Number of containers
    total_pfand REAL NOT NULL, -- pfand_amount * quantity
    pfand_type TEXT NOT NULL, -- "deposit" or "return"
    transaction_id TEXT NOT NULL, -- Reference to the transaction created
    created_at TEXT NOT NULL,
    FOREIGN KEY (user_id) REFERENCES users(id),
    FOREIGN KEY (beverage_id) REFERENCES beverages(id),
    FOREIGN KEY (transaction_id) REFERENCES transactions(id)
);

-- Indexes for performance
CREATE INDEX idx_interest_config_name ON interest_config(name);
CREATE INDEX idx_interest_config_is_active ON interest_config(is_active);

CREATE INDEX idx_interest_applications_user_id ON interest_applications(user_id);
CREATE INDEX idx_interest_applications_created_at ON interest_applications(created_at);
CREATE INDEX idx_interest_applications_period_start ON interest_applications(calculation_period_start);
CREATE INDEX idx_interest_applications_period_end ON interest_applications(calculation_period_end);

CREATE INDEX idx_pfand_tracking_user_id ON pfand_tracking(user_id);
CREATE INDEX idx_pfand_tracking_beverage_id ON pfand_tracking(beverage_id);
CREATE INDEX idx_pfand_tracking_created_at ON pfand_tracking(created_at);
CREATE INDEX idx_pfand_tracking_type ON pfand_tracking(pfand_type);

-- Insert default interest configuration
INSERT INTO interest_config (id, name, rate, is_active, created_at, updated_at) VALUES
    ('550e8400-e29b-41d4-a716-446655440001', 'positive_balance', 0.02, TRUE, datetime('now'), datetime('now')),
    ('550e8400-e29b-41d4-a716-446655440002', 'negative_balance', 0.05, TRUE, datetime('now'), datetime('now'));