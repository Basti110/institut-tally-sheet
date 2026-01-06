-- System configuration table for admin-managed settings
-- Requirements: 11.10

CREATE TABLE IF NOT EXISTS system_config (
    id TEXT PRIMARY KEY NOT NULL, -- UUID as TEXT
    key TEXT NOT NULL UNIQUE,
    value TEXT NOT NULL,
    description TEXT,
    updated_by TEXT, -- Admin who last updated this config (NULL for system defaults)
    created_at TEXT NOT NULL, -- ISO 8601 timestamp
    updated_at TEXT NOT NULL, -- ISO 8601 timestamp
    FOREIGN KEY (updated_by) REFERENCES users(id)
);

-- Performance indexes
CREATE INDEX IF NOT EXISTS idx_system_config_key ON system_config(key);
CREATE INDEX IF NOT EXISTS idx_system_config_updated_by ON system_config(updated_by);
