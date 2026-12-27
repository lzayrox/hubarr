use serde::Serialize;
use std::{
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
};

use crate::sync_jellyfin::sync_jellyfin_library;
use domain::{
    errors::DomainError,
    media::{
        ArrItem, AvailabilityState, IndexedMediaItem, MediaType, ReconciledItemUpdate,
        ReconciliationEvent,
    },
    ports::{
        ArrProvider, MediaIndexRepository, MediaServerProvider, PathSource, StorageVerifier,
    },
    state_machine::{AvailabilitySignals, resolve_availability},
};

/// Borrowed provider references used by a single reconciliation pass.
pub struct ReconcileDeps<'a> {
    pub media_server: &'a dyn MediaServerProvider,
    pub radarr: &'a dyn ArrProvider,
    pub sonarr: &'a dyn ArrProvider,
    pub index_repo: &'a dyn MediaIndexRepository,
    pub storage: &'a dyn StorageVerifier,
}

/// Summary metrics emitted after a reconciliation cycle completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReconciliationReport {
    pub mount_ready: bool,
    pub arr_items_seen: usize,
    pub reconciled_count: usize,
    pub missing_on_disk: usize,
    pub pending_import: usize,
    pub jellyfin_refreshes_triggered: usize,
    pub arr_rescans_triggered: usize,
    pub events_recorded: usize,
}

/// Runs a full reconciliation pass across Jellyfin, Radarr, Sonarr, and the storage mount.
pub async fn run_reconciliation(
    deps: &ReconcileDeps<'_>,
) -> Result<ReconciliationReport, DomainError> {
    if let Err(err) = sync_jellyfin_library(deps.media_server, deps.index_repo).await {
        match err {
            DomainError::NotConfigured(_) => {}
            other => tracing::warn!(error = %other, "jellyfin sync skipped during reconciliation"),
        }
    }

    let mount_ready = deps.storage.is_mount_ready().await;
    if !mount_ready {
        tracing::error!("storage mount is not ready; skipping destructive disk checks");
        deps.index_repo
            .record_event(&ReconciliationEvent {
                tmdb_id: None,
                media_type: None,
                event_type: "storage_root_unavailable".to_string(),
                detail: "Storage mount is unavailable; skipped disk verification and refreshes"
                    .to_string(),
            })
            .await?;

        return Ok(ReconciliationReport {
            mount_ready: false,
            arr_items_seen: 0,
            reconciled_count: 0,
            missing_on_disk: 0,
            pending_import: 0,
            jellyfin_refreshes_triggered: 0,
            arr_rescans_triggered: 0,
            events_recorded: 1,
        });
    }

    let existing_rows = deps.index_repo.list_all().await?;
    let existing_map: HashMap<(i64, MediaType), IndexedMediaItem> = existing_rows
        .into_iter()
        .map(|row| ((row.tmdb_id, row.media_type), row))
        .collect();

    let (arr_map, arr_items_seen) = fetch_arr_items(deps.radarr, deps.sonarr).await;
    let queue_keys = fetch_queue_keys(deps.radarr, deps.sonarr).await;

    let mut all_keys: BTreeSet<(i64, &'static str)> = BTreeSet::new();
    for key in existing_map.keys() {
        all_keys.insert((key.0, key.1.as_str()));
    }
    for key in arr_map.keys() {
        all_keys.insert((key.0, key.1.as_str()));
    }
    for key in &queue_keys {
        all_keys.insert(*key);
    }

    let mut updates: Vec<ReconciledItemUpdate> = Vec::with_capacity(all_keys.len());
    let mut events: Vec<ReconciliationEvent> = Vec::new();
    let mut refresh_paths: Vec<PathBuf> = Vec::new();
    let mut arr_rescans: Vec<(MediaType, i64)> = Vec::new();

    let mut missing_on_disk = 0usize;
    let mut pending_import = 0usize;

    for (tmdb_id, media_type_str) in all_keys {
        let Some(media_type) = MediaType::from_db_str(media_type_str) else {
            continue;
        };
        let key = (tmdb_id, media_type);
        let existing = existing_map.get(&key);
        let arr_item = arr_map.get(&key);

        let in_jellyfin = existing.is_some_and(|r| r.jellyfin_id.is_some());
        let jellyfin_path = existing.and_then(|r| r.jellyfin_path.as_deref());
        let arr_has_file = arr_item
            .map(|a| a.has_file)
            .or_else(|| existing.map(|r| r.arr_has_file))
            .unwrap_or(false);
        let arr_path = arr_item
            .and_then(|a| a.path.as_deref())
            .or_else(|| existing.and_then(|r| r.arr_path.as_deref()));
        let in_queue = queue_keys.contains(&(tmdb_id, media_type.as_str()));

        let (disk_exists, checked_disk) =
            verify_disk_presence(deps.storage, jellyfin_path, arr_path, in_jellyfin, arr_has_file)
                .await;

        let availability = resolve_availability(AvailabilitySignals {
            in_jellyfin,
            arr_has_file,
            in_queue,
            disk_exists,
        });

        let prev_availability = existing.map(|r| r.availability);
        if availability == AvailabilityState::MissingOnDisk {
            missing_on_disk += 1;
            if prev_availability != Some(AvailabilityState::MissingOnDisk) {
                events.push(ReconciliationEvent {
                    tmdb_id: Some(tmdb_id),
                    media_type: Some(media_type),
                    event_type: "missing_on_disk".to_string(),
                    detail: format!("Media item {tmdb_id} reported present but missing on disk"),
                });
            }
        }

        if availability == AvailabilityState::PendingImport {
            pending_import += 1;
            if let Some(path) = arr_path {
                refresh_paths.push(arr_path_to_jellyfin_path(path));
                events.push(ReconciliationEvent {
                    tmdb_id: Some(tmdb_id),
                    media_type: Some(media_type),
                    event_type: "pending_import_refresh".to_string(),
                    detail: format!("Triggered Jellyfin refresh for {}", path.display()),
                });
            }
        }

        let arr_id = arr_item.map(|a| a.arr_id).or_else(|| existing.and_then(|r| r.arr_id));
        if in_jellyfin && !arr_has_file && disk_exists == Some(true)
            && let Some(id) = arr_id
        {
            arr_rescans.push((media_type, id));
            events.push(ReconciliationEvent {
                tmdb_id: Some(tmdb_id),
                media_type: Some(media_type),
                event_type: "arr_missing_file_desync".to_string(),
                detail: format!(
                    "File exists on disk and in Jellyfin but *arr lacks file; triggered rescan for id {id}"
                ),
            });
        }

        let title = existing
            .map(|r| r.title.clone())
            .or_else(|| arr_item.map(|a| a.title.clone()))
            .unwrap_or_else(|| format!("TMDB {tmdb_id}"));

        updates.push(ReconciledItemUpdate {
            tmdb_id,
            media_type,
            tvdb_id: arr_item
                .and_then(|a| a.tvdb_id)
                .or_else(|| existing.and_then(|r| r.tvdb_id)),
            title,
            arr_id,
            arr_has_file,
            arr_monitored: arr_item
                .map(|a| a.monitored)
                .or_else(|| existing.map(|r| r.arr_monitored))
                .unwrap_or(false),
            arr_path: arr_path.map(Path::to_path_buf),
            disk_exists,
            availability,
            touched_arr: arr_item.is_some(),
            checked_disk,
        });
    }

    let reconciled_count = updates.len();
    deps.index_repo
        .apply_reconciliation_updates(&updates)
        .await?;

    let mut jellyfin_refreshes_triggered = 0usize;
    if !refresh_paths.is_empty() {
        match deps.media_server.refresh_paths(&refresh_paths).await {
            Ok(()) => jellyfin_refreshes_triggered = refresh_paths.len(),
            Err(DomainError::NotConfigured(_)) => {}
            Err(err) => {
                tracing::warn!(error = %err, "failed to trigger batched jellyfin refresh");
            }
        }
    }

    let mut arr_rescans_triggered = 0usize;
    for (media_type, arr_id) in arr_rescans {
        let provider = match media_type {
            MediaType::Movie => deps.radarr,
            MediaType::Series => deps.sonarr,
        };
        match provider.rescan_item(arr_id).await {
            Ok(()) => arr_rescans_triggered += 1,
            Err(DomainError::NotConfigured(_)) => {}
            Err(err) => {
                tracing::warn!(
                    media_type = media_type.as_str(),
                    arr_id,
                    error = %err,
                    "failed to trigger *arr rescan"
                );
            }
        }
    }

    let events_recorded = events.len();
    for event in &events {
        if let Err(err) = deps.index_repo.record_event(event).await {
            tracing::warn!(error = %err, "failed to persist reconciliation event");
        }
    }

    Ok(ReconciliationReport {
        mount_ready,
        arr_items_seen,
        reconciled_count,
        missing_on_disk,
        pending_import,
        jellyfin_refreshes_triggered,
        arr_rescans_triggered,
        events_recorded,
    })
}

async fn verify_disk_presence(
    storage: &dyn StorageVerifier,
    jellyfin_path: Option<&Path>,
    arr_path: Option<&Path>,
    in_jellyfin: bool,
    arr_has_file: bool,
) -> (Option<bool>, bool) {
    if !in_jellyfin && !arr_has_file {
        return (None, false);
    }

    if let Some(path) = jellyfin_path {
        let result = storage.verify_path(PathSource::Jellyfin, path).await;
        return (result, result.is_some());
    }

    if let Some(path) = arr_path {
        let result = storage.verify_path(PathSource::Arr, path).await;
        return (result, result.is_some());
    }

    (None, false)
}

async fn fetch_arr_items(
    radarr: &dyn ArrProvider,
    sonarr: &dyn ArrProvider,
) -> (HashMap<(i64, MediaType), ArrItem>, usize) {
    let mut map = HashMap::new();
    let mut count = 0usize;

    for provider in [radarr, sonarr] {
        match provider.list_items().await {
            Ok(items) => {
                for item in items {
                    if let Some(tmdb_id) = item.tmdb_id {
                        count += 1;
                        map.insert((tmdb_id, item.media_type), item);
                    }
                }
            }
            Err(DomainError::NotConfigured(_)) => {}
            Err(err) => {
                tracing::warn!(
                    media_type = provider.media_type().as_str(),
                    error = %err,
                    "failed to list *arr items during reconciliation"
                );
            }
        }
    }

    (map, count)
}

async fn fetch_queue_keys(
    radarr: &dyn ArrProvider,
    sonarr: &dyn ArrProvider,
) -> BTreeSet<(i64, &'static str)> {
    let mut keys = BTreeSet::new();

    for provider in [radarr, sonarr] {
        match provider.list_queue().await {
            Ok(items) => {
                for item in items {
                    if let Some(tmdb_id) = item.tmdb_id {
                        keys.insert((tmdb_id, item.media_type.as_str()));
                    }
                }
            }
            Err(DomainError::NotConfigured(_)) => {}
            Err(err) => {
                tracing::warn!(
                    media_type = provider.media_type().as_str(),
                    error = %err,
                    "failed to list *arr queue during reconciliation"
                );
            }
        }
    }

    keys
}

fn arr_path_to_jellyfin_path(path: &Path) -> PathBuf {
    if let Ok(rel) = path.strip_prefix("/data/media") {
        Path::new("/media").join(rel)
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::media::{LibraryItem, MediaKey, QueueItem, UnmatchedLibraryItem};
    use async_trait::async_trait;
    use std::sync::Mutex;

    struct StubMediaServer {
        refreshed: Mutex<Vec<PathBuf>>,
    }

    #[async_trait]
    impl MediaServerProvider for StubMediaServer {
        async fn list_library(&self) -> Result<Vec<LibraryItem>, DomainError> {
            Err(DomainError::NotConfigured("jellyfin"))
        }

        async fn refresh_paths(&self, paths: &[PathBuf]) -> Result<(), DomainError> {
            self.refreshed.lock().unwrap().extend_from_slice(paths);
            Ok(())
        }
    }

    struct StubArr {
        media_type: MediaType,
        items: Vec<ArrItem>,
        rescans: Mutex<Vec<i64>>,
    }

    #[async_trait]
    impl ArrProvider for StubArr {
        fn media_type(&self) -> MediaType {
            self.media_type
        }

        async fn list_items(&self) -> Result<Vec<ArrItem>, DomainError> {
            Ok(self.items.clone())
        }

        async fn list_queue(&self) -> Result<Vec<QueueItem>, DomainError> {
            Ok(Vec::new())
        }

        async fn rescan_item(&self, arr_id: i64) -> Result<(), DomainError> {
            self.rescans.lock().unwrap().push(arr_id);
            Ok(())
        }

        async fn search_item(&self, _arr_id: i64) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct StubRepo {
        rows: Vec<IndexedMediaItem>,
        updates: Mutex<Vec<ReconciledItemUpdate>>,
        events: Mutex<Vec<ReconciliationEvent>>,
    }

    #[async_trait]
    impl MediaIndexRepository for StubRepo {
        async fn sync_jellyfin_snapshot(
            &self,
            _matched: &[LibraryItem],
            _unmatched: &[UnmatchedLibraryItem],
        ) -> Result<(), DomainError> {
            Ok(())
        }

        async fn apply_reconciliation_updates(
            &self,
            updates: &[ReconciledItemUpdate],
        ) -> Result<(), DomainError> {
            *self.updates.lock().unwrap() = updates.to_vec();
            Ok(())
        }

        async fn list_by_keys(
            &self,
            _keys: &[MediaKey],
        ) -> Result<Vec<IndexedMediaItem>, DomainError> {
            Ok(Vec::new())
        }

        async fn list_all(&self) -> Result<Vec<IndexedMediaItem>, DomainError> {
            Ok(self.rows.clone())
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

    struct StubStorage {
        ready: bool,
        exists: Option<bool>,
    }

    #[async_trait]
    impl StorageVerifier for StubStorage {
        async fn is_mount_ready(&self) -> bool {
            self.ready
        }

        async fn verify_path(&self, _source: PathSource, _raw_path: &Path) -> Option<bool> {
            self.exists
        }
    }

    #[tokio::test]
    async fn aborts_safely_when_storage_mount_is_unavailable() {
        let server = StubMediaServer {
            refreshed: Mutex::new(Vec::new()),
        };
        let radarr = StubArr {
            media_type: MediaType::Movie,
            items: Vec::new(),
            rescans: Mutex::new(Vec::new()),
        };
        let sonarr = StubArr {
            media_type: MediaType::Series,
            items: Vec::new(),
            rescans: Mutex::new(Vec::new()),
        };
        let repo = StubRepo::default();
        let storage = StubStorage {
            ready: false,
            exists: Some(false),
        };

        let report = run_reconciliation(&ReconcileDeps {
            media_server: &server,
            radarr: &radarr,
            sonarr: &sonarr,
            index_repo: &repo,
            storage: &storage,
        })
        .await
        .unwrap();

        assert!(!report.mount_ready);
        assert_eq!(report.missing_on_disk, 0);
        assert_eq!(report.events_recorded, 1);
        assert_eq!(
            repo.events.lock().unwrap()[0].event_type,
            "storage_root_unavailable"
        );
        assert!(server.refreshed.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn triggers_jellyfin_refresh_for_pending_import_and_arr_rescan_on_desync() {
        let server = StubMediaServer {
            refreshed: Mutex::new(Vec::new()),
        };
        let radarr = StubArr {
            media_type: MediaType::Movie,
            items: vec![
                ArrItem {
                    arr_id: 1,
                    tmdb_id: Some(100),
                    tvdb_id: None,
                    media_type: MediaType::Movie,
                    title: "Pending Movie".to_string(),
                    has_file: true,
                    monitored: true,
                    path: Some(PathBuf::from("/data/media/movies/Pending.mkv")),
                },
                ArrItem {
                    arr_id: 2,
                    tmdb_id: Some(200),
                    tvdb_id: None,
                    media_type: MediaType::Movie,
                    title: "Desynced Movie".to_string(),
                    has_file: false,
                    monitored: true,
                    path: Some(PathBuf::from("/data/media/movies/Desynced.mkv")),
                },
            ],
            rescans: Mutex::new(Vec::new()),
        };
        let sonarr = StubArr {
            media_type: MediaType::Series,
            items: Vec::new(),
            rescans: Mutex::new(Vec::new()),
        };
        let repo = StubRepo {
            rows: vec![IndexedMediaItem {
                tmdb_id: 200,
                media_type: MediaType::Movie,
                tvdb_id: None,
                title: "Desynced Movie".to_string(),
                overview: None,
                release_year: None,
                rating: None,
                jellyfin_id: Some("jf-200".to_string()),
                jellyfin_path: Some(PathBuf::from("/media/movies/Desynced.mkv")),
                jellyfin_quality: Some("1080p".to_string()),
                arr_id: Some(2),
                arr_has_file: false,
                arr_monitored: true,
                arr_path: Some(PathBuf::from("/data/media/movies/Desynced.mkv")),
                disk_exists: Some(true),
                availability: AvailabilityState::Available,
                request_status: None,
                last_seen_jellyfin: None,
                last_seen_arr: None,
                last_disk_check: None,
                updated_at: "2026-12-26 00:00:00".to_string(),
            }],
            updates: Mutex::new(Vec::new()),
            events: Mutex::new(Vec::new()),
        };
        let storage = StubStorage {
            ready: true,
            exists: Some(true),
        };

        let report = run_reconciliation(&ReconcileDeps {
            media_server: &server,
            radarr: &radarr,
            sonarr: &sonarr,
            index_repo: &repo,
            storage: &storage,
        })
        .await
        .unwrap();

        assert!(report.mount_ready);
        assert_eq!(report.pending_import, 1);
        assert_eq!(report.jellyfin_refreshes_triggered, 1);
        assert_eq!(report.arr_rescans_triggered, 1);
        assert_eq!(
            server.refreshed.lock().unwrap().as_slice(),
            &[PathBuf::from("/media/movies/Pending.mkv")]
        );
        assert_eq!(radarr.rescans.lock().unwrap().as_slice(), &[2]);
    }
}
