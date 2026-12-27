CREATE TABLE IF NOT EXISTS provider_configs (
    provider TEXT PRIMARY KEY,
    base_url TEXT NOT NULL,
    api_key TEXT,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
