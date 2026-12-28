use async_trait::async_trait;
use sqlx::{Row, SqlitePool};

use domain::{
    errors::DomainError,
    ports::{CachedEntry, CatalogCache},
};

const SERVICE_NAME: &str = "sqlite";

/// SQLite-backed implementation of `CatalogCache` for portable offline catalog resilience.
#[derive(Clone)]
pub struct SqliteCatalogCache {
    pool: SqlitePool,
}

impl SqliteCatalogCache {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CatalogCache for SqliteCatalogCache {
    async fn get(&self, key: &str) -> Result<Option<CachedEntry>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT payload_json, updated_at
            FROM catalog_cache
            WHERE cache_key = ?1
            "#,
        )
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_err)?;

        Ok(row.map(|r| CachedEntry {
            payload_json: r.get("payload_json"),
            updated_at_epoch: r.get("updated_at"),
        }))
    }

    async fn set(
        &self,
        key: &str,
        payload_json: &str,
        updated_at_epoch: i64,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO catalog_cache (cache_key, payload_json, updated_at)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(cache_key) DO UPDATE SET
                payload_json = excluded.payload_json,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(key)
        .bind(payload_json)
        .bind(updated_at_epoch)
        .execute(&self.pool)
        .await
        .map_err(map_db_err)?;

        Ok(())
    }
}

fn map_db_err(err: sqlx::Error) -> DomainError {
    DomainError::Upstream {
        service: SERVICE_NAME,
        message: err.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_pool;

    #[tokio::test]
    async fn stores_reads_and_overwrites_cached_entries() {
        let pool = init_pool("sqlite::memory:").await.unwrap();
        let cache = SqliteCatalogCache::new(pool);

        assert!(cache.get("trending:p1").await.unwrap().is_none());

        cache.set("trending:p1", "[{\"id\":1}]", 1000).await.unwrap();
        let stored = cache.get("trending:p1").await.unwrap().unwrap();
        assert_eq!(stored.payload_json, "[{\"id\":1}]");
        assert_eq!(stored.updated_at_epoch, 1000);

        cache.set("trending:p1", "[{\"id\":2}]", 2000).await.unwrap();
        let updated = cache.get("trending:p1").await.unwrap().unwrap();
        assert_eq!(updated.payload_json, "[{\"id\":2}]");
        assert_eq!(updated.updated_at_epoch, 2000);
    }
}
