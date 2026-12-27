use async_trait::async_trait;
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};
use std::path::PathBuf;

use domain::{
    errors::DomainError,
    media::{
        AvailabilityState, IndexedMediaItem, LibraryItem, MediaKey, MediaType,
        ReconciledItemUpdate, ReconciliationEvent, RequestStatus, StoredReconciliationEvent,
        UnmatchedLibraryItem,
    },
    ports::MediaIndexRepository,
};

const SERVICE_NAME: &str = "sqlite";

/// SQLite-backed implementation of `MediaIndexRepository`.
#[derive(Clone)]
pub struct SqliteMediaIndexRepository {
    pool: SqlitePool,
}

impl SqliteMediaIndexRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MediaIndexRepository for SqliteMediaIndexRepository {
    async fn sync_jellyfin_snapshot(
        &self,
        matched: &[LibraryItem],
        unmatched: &[UnmatchedLibraryItem],
    ) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_err)?;

        sqlx::query(
            "UPDATE media_items SET jellyfin_id = NULL, jellyfin_path = NULL, jellyfin_quality = NULL",
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

        for item in matched {
            let Some(tmdb_id) = item.tmdb_id else {
                continue;
            };
            let path = item.path.as_ref().map(|p| p.display().to_string());

            sqlx::query(
                r#"
                INSERT INTO media_items (
                    tmdb_id, media_type, tvdb_id, title,
                    overview, release_year, rating,
                    jellyfin_id, jellyfin_path, jellyfin_quality,
                    availability, last_seen_jellyfin, updated_at
                )
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'available', datetime('now'), datetime('now'))
                ON CONFLICT (tmdb_id, media_type) DO UPDATE SET
                    tvdb_id = COALESCE(excluded.tvdb_id, media_items.tvdb_id),
                    title = excluded.title,
                    overview = COALESCE(excluded.overview, media_items.overview),
                    release_year = COALESCE(excluded.release_year, media_items.release_year),
                    rating = COALESCE(excluded.rating, media_items.rating),
                    jellyfin_id = excluded.jellyfin_id,
                    jellyfin_path = excluded.jellyfin_path,
                    jellyfin_quality = excluded.jellyfin_quality,
                    availability = CASE
                        WHEN media_items.disk_exists = 0 THEN 'missing_on_disk'
                        ELSE 'available'
                    END,
                    last_seen_jellyfin = datetime('now'),
                    updated_at = datetime('now')
                "#,
            )
            .bind(tmdb_id)
            .bind(item.media_type.as_str())
            .bind(item.tvdb_id)
            .bind(&item.title)
            .bind(&item.overview)
            .bind(item.release_year)
            .bind(item.rating)
            .bind(&item.jellyfin_id)
            .bind(path)
            .bind(&item.quality)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
        }

        sqlx::query(
            r#"
            UPDATE media_items
            SET availability = CASE
                    WHEN arr_has_file = 1 THEN 'pending_import'
                    ELSE 'not_requested'
                END,
                updated_at = datetime('now')
            WHERE jellyfin_id IS NULL
              AND availability = 'available'
            "#,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

        sqlx::query("DELETE FROM unmatched_library_items")
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;

        for item in unmatched {
            let path = item.path.as_ref().map(|p| p.display().to_string());
            sqlx::query(
                r#"
                INSERT INTO unmatched_library_items (jellyfin_id, media_type, title, path, tvdb_id, updated_at)
                VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))
                "#,
            )
            .bind(&item.jellyfin_id)
            .bind(item.media_type.as_str())
            .bind(&item.title)
            .bind(path)
            .bind(item.tvdb_id)
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
        }

        sqlx::query(
            r#"
            INSERT INTO sync_state (key, value, updated_at)
            VALUES ('last_jellyfin_sync', datetime('now'), datetime('now'))
            ON CONFLICT (key) DO UPDATE SET
                value = excluded.value,
                updated_at = datetime('now')
            "#,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

        tx.commit().await.map_err(map_db_err)?;
        Ok(())
    }

    async fn apply_reconciliation_updates(
        &self,
        updates: &[ReconciledItemUpdate],
    ) -> Result<(), DomainError> {
        let mut tx = self.pool.begin().await.map_err(map_db_err)?;

        for item in updates {
            let arr_path = item.arr_path.as_ref().map(|p| p.display().to_string());
            let disk_exists = item.disk_exists.map(|v| i64::from(v));

            sqlx::query(
                r#"
                INSERT INTO media_items (
                    tmdb_id, media_type, tvdb_id, title,
                    arr_id, arr_has_file, arr_monitored, arr_path,
                    disk_exists, availability,
                    last_seen_arr, last_disk_check, updated_at
                )
                VALUES (
                    ?1, ?2, ?3, ?4,
                    ?5, ?6, ?7, ?8,
                    ?9, ?10,
                    CASE WHEN ?11 = 1 THEN datetime('now') ELSE NULL END,
                    CASE WHEN ?12 = 1 THEN datetime('now') ELSE NULL END,
                    datetime('now')
                )
                ON CONFLICT (tmdb_id, media_type) DO UPDATE SET
                    tvdb_id = COALESCE(excluded.tvdb_id, media_items.tvdb_id),
                    title = CASE
                        WHEN media_items.jellyfin_id IS NULL THEN excluded.title
                        ELSE media_items.title
                    END,
                    arr_id = COALESCE(excluded.arr_id, media_items.arr_id),
                    arr_has_file = CASE
                        WHEN ?11 = 1 THEN excluded.arr_has_file
                        ELSE media_items.arr_has_file
                    END,
                    arr_monitored = CASE
                        WHEN ?11 = 1 THEN excluded.arr_monitored
                        ELSE media_items.arr_monitored
                    END,
                    arr_path = CASE
                        WHEN ?11 = 1 THEN excluded.arr_path
                        ELSE media_items.arr_path
                    END,
                    disk_exists = CASE
                        WHEN ?12 = 1 THEN excluded.disk_exists
                        ELSE media_items.disk_exists
                    END,
                    availability = excluded.availability,
                    last_seen_arr = CASE
                        WHEN ?11 = 1 THEN datetime('now')
                        ELSE media_items.last_seen_arr
                    END,
                    last_disk_check = CASE
                        WHEN ?12 = 1 THEN datetime('now')
                        ELSE media_items.last_disk_check
                    END,
                    updated_at = datetime('now')
                "#,
            )
            .bind(item.tmdb_id)
            .bind(item.media_type.as_str())
            .bind(item.tvdb_id)
            .bind(&item.title)
            .bind(item.arr_id)
            .bind(i64::from(item.arr_has_file))
            .bind(i64::from(item.arr_monitored))
            .bind(arr_path)
            .bind(disk_exists)
            .bind(item.availability.as_str())
            .bind(i64::from(item.touched_arr))
            .bind(i64::from(item.checked_disk))
            .execute(&mut *tx)
            .await
            .map_err(map_db_err)?;
        }

        sqlx::query(
            r#"
            INSERT INTO sync_state (key, value, updated_at)
            VALUES ('last_reconcile_sync', datetime('now'), datetime('now'))
            ON CONFLICT (key) DO UPDATE SET
                value = excluded.value,
                updated_at = datetime('now')
            "#,
        )
        .execute(&mut *tx)
        .await
        .map_err(map_db_err)?;

        tx.commit().await.map_err(map_db_err)?;
        Ok(())
    }

    async fn list_by_keys(&self, keys: &[MediaKey]) -> Result<Vec<IndexedMediaItem>, DomainError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }

        let mut query = sqlx::QueryBuilder::new(
            r#"
            SELECT
                tmdb_id, media_type, tvdb_id, title,
                overview, release_year, rating,
                jellyfin_id, jellyfin_path, jellyfin_quality,
                arr_id, arr_has_file, arr_monitored, arr_path,
                disk_exists, availability, request_status,
                last_seen_jellyfin, last_seen_arr, last_disk_check, updated_at
            FROM media_items
            WHERE (tmdb_id, media_type) IN (
            "#,
        );

        let mut separated = query.separated(", ");
        for key in keys {
            separated.push("(");
            separated.push_bind_unseparated(key.tmdb_id);
            separated.push_unseparated(", ");
            separated.push_bind_unseparated(key.media_type.as_str());
            separated.push_unseparated(")");
        }
        separated.push_unseparated(")");

        let rows = query
            .build()
            .fetch_all(&self.pool)
            .await
            .map_err(map_db_err)?;

        rows.into_iter().map(map_row).collect()
    }

    async fn list_all(&self) -> Result<Vec<IndexedMediaItem>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT
                tmdb_id, media_type, tvdb_id, title,
                overview, release_year, rating,
                jellyfin_id, jellyfin_path, jellyfin_quality,
                arr_id, arr_has_file, arr_monitored, arr_path,
                disk_exists, availability, request_status,
                last_seen_jellyfin, last_seen_arr, last_disk_check, updated_at
            FROM media_items
            ORDER BY title ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_err)?;

        rows.into_iter().map(map_row).collect()
    }

    async fn record_event(&self, event: &ReconciliationEvent) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO reconciliation_events (tmdb_id, media_type, event_type, detail)
            VALUES (?1, ?2, ?3, ?4)
            "#,
        )
        .bind(event.tmdb_id)
        .bind(event.media_type.map(MediaType::as_str))
        .bind(&event.event_type)
        .bind(&event.detail)
        .execute(&self.pool)
        .await
        .map_err(map_db_err)?;

        Ok(())
    }

    async fn list_events(&self, limit: i64) -> Result<Vec<StoredReconciliationEvent>, DomainError> {
        let clamped = limit.clamp(1, 500);
        let rows = sqlx::query(
            r#"
            SELECT id, tmdb_id, media_type, event_type, detail, created_at
            FROM reconciliation_events
            ORDER BY id DESC
            LIMIT ?1
            "#,
        )
        .bind(clamped)
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_err)?;

        rows.into_iter()
            .map(|row| {
                let media_type_raw: Option<String> =
                    row.try_get("media_type").map_err(map_db_err)?;
                Ok(StoredReconciliationEvent {
                    id: row.try_get("id").map_err(map_db_err)?,
                    tmdb_id: row.try_get("tmdb_id").map_err(map_db_err)?,
                    media_type: media_type_raw.as_deref().and_then(MediaType::from_db_str),
                    event_type: row.try_get("event_type").map_err(map_db_err)?,
                    detail: row.try_get("detail").map_err(map_db_err)?,
                    created_at: row.try_get("created_at").map_err(map_db_err)?,
                })
            })
            .collect()
    }

    async fn list_unmatched(&self) -> Result<Vec<UnmatchedLibraryItem>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT jellyfin_id, media_type, title, path, tvdb_id
            FROM unmatched_library_items
            ORDER BY title ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_err)?;

        rows.into_iter()
            .map(|row| {
                let media_type_raw: String = row.try_get("media_type").map_err(map_db_err)?;
                let media_type =
                    MediaType::from_db_str(&media_type_raw).ok_or_else(|| DomainError::Upstream {
                        service: SERVICE_NAME,
                        message: format!("unknown media_type: {media_type_raw}"),
                    })?;
                let path: Option<String> = row.try_get("path").map_err(map_db_err)?;
                Ok(UnmatchedLibraryItem {
                    jellyfin_id: row.try_get("jellyfin_id").map_err(map_db_err)?,
                    media_type,
                    title: row.try_get("title").map_err(map_db_err)?,
                    path: path.map(PathBuf::from),
                    tvdb_id: row.try_get("tvdb_id").map_err(map_db_err)?,
                })
            })
            .collect()
    }
}

fn map_row(row: SqliteRow) -> Result<IndexedMediaItem, DomainError> {
    let media_type_raw: String = row.try_get("media_type").map_err(map_db_err)?;
    let availability_raw: String = row.try_get("availability").map_err(map_db_err)?;
    let request_status_raw: Option<String> = row.try_get("request_status").map_err(map_db_err)?;

    let media_type = MediaType::from_db_str(&media_type_raw).ok_or_else(|| DomainError::Upstream {
        service: SERVICE_NAME,
        message: format!("unknown media_type: {media_type_raw}"),
    })?;
    let availability =
        AvailabilityState::from_db_str(&availability_raw).ok_or_else(|| DomainError::Upstream {
            service: SERVICE_NAME,
            message: format!("unknown availability: {availability_raw}"),
        })?;
    let request_status = request_status_raw
        .as_deref()
        .and_then(RequestStatus::from_db_str);

    let arr_has_file: i64 = row.try_get("arr_has_file").map_err(map_db_err)?;
    let arr_monitored: i64 = row.try_get("arr_monitored").map_err(map_db_err)?;
    let disk_exists: Option<i64> = row.try_get("disk_exists").map_err(map_db_err)?;
    let jellyfin_path: Option<String> = row.try_get("jellyfin_path").map_err(map_db_err)?;
    let arr_path: Option<String> = row.try_get("arr_path").map_err(map_db_err)?;

    Ok(IndexedMediaItem {
        tmdb_id: row.try_get("tmdb_id").map_err(map_db_err)?,
        media_type,
        tvdb_id: row.try_get("tvdb_id").map_err(map_db_err)?,
        title: row.try_get("title").map_err(map_db_err)?,
        overview: row.try_get("overview").map_err(map_db_err)?,
        release_year: row.try_get("release_year").map_err(map_db_err)?,
        rating: row.try_get("rating").map_err(map_db_err)?,
        jellyfin_id: row.try_get("jellyfin_id").map_err(map_db_err)?,
        jellyfin_path: jellyfin_path.map(PathBuf::from),
        jellyfin_quality: row.try_get("jellyfin_quality").map_err(map_db_err)?,
        arr_id: row.try_get("arr_id").map_err(map_db_err)?,
        arr_has_file: arr_has_file != 0,
        arr_monitored: arr_monitored != 0,
        arr_path: arr_path.map(PathBuf::from),
        disk_exists: disk_exists.map(|v| v != 0),
        availability,
        request_status,
        last_seen_jellyfin: row.try_get("last_seen_jellyfin").map_err(map_db_err)?,
        last_seen_arr: row.try_get("last_seen_arr").map_err(map_db_err)?,
        last_disk_check: row.try_get("last_disk_check").map_err(map_db_err)?,
        updated_at: row.try_get("updated_at").map_err(map_db_err)?,
    })
}

fn map_db_err(err: sqlx::Error) -> DomainError {
    DomainError::Upstream {
        service: SERVICE_NAME,
        message: err.to_string(),
    }
}
