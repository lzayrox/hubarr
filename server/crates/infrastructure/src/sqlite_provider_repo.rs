use async_trait::async_trait;
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use domain::{
    errors::DomainError,
    ports::ProviderConfigRepository,
    settings::{ProviderConfigRecord, ProviderKind},
};

const SERVICE_NAME: &str = "sqlite";

/// SQLite-backed implementation of `ProviderConfigRepository`.
#[derive(Clone)]
pub struct SqliteProviderConfigRepository {
    pool: SqlitePool,
}

impl SqliteProviderConfigRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ProviderConfigRepository for SqliteProviderConfigRepository {
    async fn list_provider_configs(&self) -> Result<Vec<ProviderConfigRecord>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT provider, base_url, api_key, updated_at
            FROM provider_configs
            ORDER BY provider ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_err)?;

        Ok(rows.into_iter().filter_map(map_row).collect())
    }

    async fn upsert_provider_config(
        &self,
        provider: ProviderKind,
        base_url: &str,
        api_key: Option<&str>,
    ) -> Result<ProviderConfigRecord, DomainError> {
        let normalized_url = base_url.trim().trim_end_matches('/');

        sqlx::query(
            r#"
            INSERT INTO provider_configs (provider, base_url, api_key, updated_at)
            VALUES (?1, ?2, ?3, datetime('now'))
            ON CONFLICT(provider) DO UPDATE SET
                base_url = excluded.base_url,
                api_key = excluded.api_key,
                updated_at = datetime('now')
            "#,
        )
        .bind(provider.as_str())
        .bind(normalized_url)
        .bind(api_key)
        .execute(&self.pool)
        .await
        .map_err(map_db_err)?;

        let row = sqlx::query(
            r#"
            SELECT provider, base_url, api_key, updated_at
            FROM provider_configs
            WHERE provider = ?1
            "#,
        )
        .bind(provider.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(map_db_err)?;

        map_row(row).ok_or_else(|| DomainError::Upstream {
            service: SERVICE_NAME,
            message: "stored provider config could not be decoded".to_string(),
        })
    }

    async fn delete_provider_config(&self, provider: ProviderKind) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM provider_configs WHERE provider = ?1")
            .bind(provider.as_str())
            .execute(&self.pool)
            .await
            .map_err(map_db_err)?;

        Ok(())
    }
}

fn map_row(row: SqliteRow) -> Option<ProviderConfigRecord> {
    let provider_raw: String = row.get("provider");
    let provider = ProviderKind::parse(&provider_raw)?;
    Some(ProviderConfigRecord {
        provider,
        base_url: row.get("base_url"),
        api_key: row.get("api_key"),
        updated_at: row.get("updated_at"),
    })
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
    async fn upserts_lists_and_deletes_provider_configs() {
        let pool = init_pool("sqlite::memory:").await.unwrap();
        let repo = SqliteProviderConfigRepository::new(pool);

        let saved = repo
            .upsert_provider_config(
                ProviderKind::Tmdb,
                "https://api.themoviedb.org/3/",
                Some("secret-key-9876"),
            )
            .await
            .unwrap();
        assert_eq!(saved.provider, ProviderKind::Tmdb);
        assert_eq!(saved.base_url, "https://api.themoviedb.org/3");
        assert_eq!(saved.api_key.as_deref(), Some("secret-key-9876"));

        let list = repo.list_provider_configs().await.unwrap();
        assert_eq!(list.len(), 1);

        repo.delete_provider_config(ProviderKind::Tmdb).await.unwrap();
        assert!(repo.list_provider_configs().await.unwrap().is_empty());
    }
}
