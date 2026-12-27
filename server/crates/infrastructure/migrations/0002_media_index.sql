CREATE TABLE IF NOT EXISTS media_items (
    tmdb_id INTEGER NOT NULL,
    media_type TEXT NOT NULL CHECK (media_type IN ('movie', 'series')),
    tvdb_id INTEGER,
    title TEXT NOT NULL,
    jellyfin_id TEXT,
    jellyfin_path TEXT,
    jellyfin_quality TEXT,
    arr_id INTEGER,
    arr_has_file INTEGER NOT NULL DEFAULT 0 CHECK (arr_has_file IN (0, 1)),
    arr_monitored INTEGER NOT NULL DEFAULT 0 CHECK (arr_monitored IN (0, 1)),
    arr_path TEXT,
    disk_exists INTEGER CHECK (disk_exists IS NULL OR disk_exists IN (0, 1)),
    availability TEXT NOT NULL DEFAULT 'not_requested'
        CHECK (availability IN ('available', 'downloading', 'pending_import', 'missing_on_disk', 'not_requested')),
    request_status TEXT
        CHECK (request_status IS NULL OR request_status IN ('pending', 'approved', 'processing', 'partially_available', 'available', 'declined')),
    last_seen_jellyfin TEXT,
    last_seen_arr TEXT,
    last_disk_check TEXT,
    updated_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (tmdb_id, media_type)
);

CREATE INDEX IF NOT EXISTS idx_media_items_jellyfin_id
    ON media_items (jellyfin_id)
    WHERE jellyfin_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_media_items_availability
    ON media_items (availability);

CREATE INDEX IF NOT EXISTS idx_media_items_arr_lookup
    ON media_items (media_type, arr_id)
    WHERE arr_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS unmatched_library_items (
    jellyfin_id TEXT PRIMARY KEY NOT NULL,
    media_type TEXT NOT NULL CHECK (media_type IN ('movie', 'series')),
    title TEXT NOT NULL,
    path TEXT,
    tvdb_id INTEGER,
    updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS reconciliation_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tmdb_id INTEGER,
    media_type TEXT CHECK (media_type IS NULL OR media_type IN ('movie', 'series')),
    event_type TEXT NOT NULL,
    detail TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_reconciliation_events_created_at
    ON reconciliation_events (created_at DESC);
