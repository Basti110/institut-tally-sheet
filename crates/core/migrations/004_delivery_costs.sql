-- Delivery costs table for tracking beverage delivery expenses
-- Requirements: 6.4

CREATE TABLE IF NOT EXISTS delivery_costs (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    beverage_id TEXT, -- NULL for general delivery costs not tied to specific beverage
    description TEXT NOT NULL,
    amount_eur REAL NOT NULL,
    admin_id TEXT NOT NULL,
    created_at TEXT NOT NULL, -- ISO 8601 timestamp
    FOREIGN KEY (beverage_id) REFERENCES beverages(id) ON DELETE SET NULL,
    FOREIGN KEY (admin_id) REFERENCES users(id)
);

-- Performance indexes
CREATE INDEX IF NOT EXISTS idx_delivery_costs_beverage_id ON delivery_costs(beverage_id);
CREATE INDEX IF NOT EXISTS idx_delivery_costs_admin_id ON delivery_costs(admin_id);
CREATE INDEX IF NOT EXISTS idx_delivery_costs_created_at ON delivery_costs(created_at);
