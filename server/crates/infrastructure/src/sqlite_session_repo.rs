use async_trait::async_trait;
use sqlx::{Row, SqlitePool, sqlite::SqliteRow};

use domain::{
    auth::{AuthSession, AuthenticatedUser},
    errors::DomainError,
    ports::SessionRepository,
};

const SERVICE_NAME: &str = "sqlite";

/// SQLite-backed implementation of `SessionRepository`.
#[derive(Clone)]
pub struct SqliteSessionRepository {
    pool: SqlitePool,
}

impl SqliteSessionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionRepository for SqliteSessionRepository {
    async fn create_session(&self, session: &AuthSession) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO sessions (id, auth_provider, external_user_id, username, is_admin, provider_access_token)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
        )
        .bind(&session.id)
        .bind(&session.user.provider)
        .bind(&session.user.external_user_id)
        .bind(&session.user.username)
        .bind(i64::from(session.user.is_admin))
        .bind(&session.provider_access_token)
        .execute(&self.pool)
        .await
        .map_err(map_db_err)?;

        Ok(())
    }

    async fn find_session(&self, session_id: &str) -> Result<Option<AuthSession>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, auth_provider, external_user_id, username, is_admin, provider_access_token, created_at
            FROM sessions
            WHERE id = ?1
            "#,
        )
        .bind(session_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_db_err)?;

        Ok(row.map(map_row))
    }

    async fn delete_session(&self, session_id: &str) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM sessions WHERE id = ?1")
            .bind(session_id)
            .execute(&self.pool)
            .await
            .map_err(map_db_err)?;

        Ok(())
    }
}

fn map_row(row: SqliteRow) -> AuthSession {
    AuthSession {
        id: row.get("id"),
        user: AuthenticatedUser {
            provider: row.get("auth_provider"),
            external_user_id: row.get("external_user_id"),
            username: row.get("username"),
            is_admin: row.get::<i64, _>("is_admin") != 0,
        },
        provider_access_token: row.get("provider_access_token"),
        created_at: row.get("created_at"),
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
    async fn persists_finds_and_deletes_provider_agnostic_sessions() {
        let pool = init_pool("sqlite::memory:").await.unwrap();
        let repo = SqliteSessionRepository::new(pool);

        let session = AuthSession {
            id: "tok_test_123".to_string(),
            user: AuthenticatedUser {
                provider: "jellyfin".to_string(),
                external_user_id: "ext-user-1".to_string(),
                username: "lzirox".to_string(),
                is_admin: true,
            },
            provider_access_token: Some("upstream-secret".to_string()),
            created_at: String::new(),
        };

        repo.create_session(&session).await.unwrap();

        let loaded = repo.find_session("tok_test_123").await.unwrap().unwrap();
        assert_eq!(loaded.user.provider, "jellyfin");
        assert_eq!(loaded.user.external_user_id, "ext-user-1");
        assert_eq!(loaded.user.username, "lzirox");
        assert!(loaded.user.is_admin);
        assert_eq!(
            loaded.provider_access_token.as_deref(),
            Some("upstream-secret")
        );

        repo.delete_session("tok_test_123").await.unwrap();
        assert!(repo.find_session("tok_test_123").await.unwrap().is_none());
    }
}
