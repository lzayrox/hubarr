CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    auth_provider TEXT NOT NULL,
    external_user_id TEXT NOT NULL,
    username TEXT NOT NULL,
    is_admin INTEGER NOT NULL DEFAULT 0,
    provider_access_token TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_sessions_provider_user
    ON sessions (auth_provider, external_user_id);
