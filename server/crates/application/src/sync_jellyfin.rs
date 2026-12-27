use serde::Serialize;

use domain::{
    errors::DomainError,
    media::{LibraryItem, ReconciliationEvent, UnmatchedLibraryItem},
    ports::{MediaIndexRepository, MediaServerProvider},
};

/// Summary returned after syncing the Jellyfin library into the local index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JellyfinSyncReport {
    pub total_fetched: usize,
    pub matched_count: usize,
    pub unmatched_count: usize,
}

/// Pulls the current Jellyfin library, splits items by TMDB identifier, and persists the snapshot.
pub async fn sync_jellyfin_library(
    media_server: &dyn MediaServerProvider,
    repo: &dyn MediaIndexRepository,
) -> Result<JellyfinSyncReport, DomainError> {
    let items = media_server.list_library().await?;
    let total_fetched = items.len();

    let mut matched: Vec<LibraryItem> = Vec::new();
    let mut unmatched: Vec<UnmatchedLibraryItem> = Vec::new();

    for item in items {
        if item.tmdb_id.is_some() {
            matched.push(item);
        } else {
            unmatched.push(UnmatchedLibraryItem {
                jellyfin_id: item.jellyfin_id,
                media_type: item.media_type,
                title: item.title,
                path: item.path,
                tvdb_id: item.tvdb_id,
            });
        }
    }

    repo.sync_jellyfin_snapshot(&matched, &unmatched).await?;

    if !unmatched.is_empty() {
        tracing::warn!(
            unmatched_count = unmatched.len(),
            "jellyfin items missing tmdb id"
        );
        repo.record_event(&ReconciliationEvent {
            tmdb_id: None,
            media_type: None,
            event_type: "jellyfin_unmatched_items".to_string(),
            detail: format!("{} Jellyfin item(s) lack a TMDB identifier", unmatched.len()),
        })
        .await?;
    }

    Ok(JellyfinSyncReport {
        total_fetched,
        matched_count: matched.len(),
        unmatched_count: unmatched.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::media::{IndexedMediaItem, MediaKey, MediaType};
    use async_trait::async_trait;
    use std::{path::PathBuf, sync::Mutex};

    struct StubMediaServer(Vec<LibraryItem>);

    #[async_trait]
    impl MediaServerProvider for StubMediaServer {
        async fn list_library(&self) -> Result<Vec<LibraryItem>, DomainError> {
            Ok(self.0.clone())
        }

        async fn refresh_paths(&self, _paths: &[PathBuf]) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct StubRepo {
        matched: Mutex<Vec<LibraryItem>>,
        unmatched: Mutex<Vec<UnmatchedLibraryItem>>,
        events: Mutex<Vec<ReconciliationEvent>>,
    }

    #[async_trait]
    impl MediaIndexRepository for StubRepo {
        async fn sync_jellyfin_snapshot(
            &self,
            matched: &[LibraryItem],
            unmatched: &[UnmatchedLibraryItem],
        ) -> Result<(), DomainError> {
            *self.matched.lock().unwrap() = matched.to_vec();
            *self.unmatched.lock().unwrap() = unmatched.to_vec();
            Ok(())
        }

        async fn apply_reconciliation_updates(
            &self,
            _updates: &[domain::media::ReconciledItemUpdate],
        ) -> Result<(), DomainError> {
            Ok(())
        }

        async fn list_by_keys(
            &self,
            _keys: &[MediaKey],
        ) -> Result<Vec<IndexedMediaItem>, DomainError> {
            Ok(Vec::new())
        }

        async fn list_all(&self) -> Result<Vec<IndexedMediaItem>, DomainError> {
            Ok(Vec::new())
        }

        async fn record_event(&self, event: &ReconciliationEvent) -> Result<(), DomainError> {
            self.events.lock().unwrap().push(event.clone());
            Ok(())
        }

        async fn list_events(
            &self,
            _limit: i64,
        ) -> Result<Vec<domain::media::StoredReconciliationEvent>, DomainError> {
            Ok(Vec::new())
        }

        async fn list_unmatched(&self) -> Result<Vec<UnmatchedLibraryItem>, DomainError> {
            Ok(Vec::new())
        }
    }

    #[tokio::test]
    async fn splits_matched_and_unmatched_items_and_records_event() {
        let server = StubMediaServer(vec![
            LibraryItem {
                jellyfin_id: "jf-1".to_string(),
                tmdb_id: Some(603),
                tvdb_id: None,
                media_type: MediaType::Movie,
                title: "The Matrix".to_string(),
                overview: None,
                release_year: Some(1999),
                rating: Some(8.7),
                path: Some(PathBuf::from("/media/movies/The Matrix.mkv")),
                quality: Some("1080p".to_string()),
            },
            LibraryItem {
                jellyfin_id: "jf-2".to_string(),
                tmdb_id: None,
                tvdb_id: Some(81189),
                media_type: MediaType::Series,
                title: "Unmatched Show".to_string(),
                overview: None,
                release_year: None,
                rating: None,
                path: None,
                quality: None,
            },
        ]);
        let repo = StubRepo::default();

        let report = sync_jellyfin_library(&server, &repo).await.unwrap();

        assert_eq!(
            report,
            JellyfinSyncReport {
                total_fetched: 2,
                matched_count: 1,
                unmatched_count: 1,
            }
        );
        assert_eq!(repo.matched.lock().unwrap().len(), 1);
        assert_eq!(repo.unmatched.lock().unwrap().len(), 1);
        assert_eq!(repo.events.lock().unwrap().len(), 1);
    }
}
