use std::{
    collections::HashMap,
    future::Future,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use domain::{
    errors::DomainError,
    media::{
        AvailabilityState, CatalogItem, DiscoverFeed, IndexedMediaItem, MediaDetails, MediaKey,
        MediaRequest, MediaType, QueueItem, RequestStatus, UnifiedMediaDetails, UnifiedMediaItem,
    },
    ports::{ArrProvider, CatalogCache, DiscoveryProvider, MediaIndexRepository, RequestProvider},
};
use serde::{Serialize, de::DeserializeOwned};

const DISCOVERY_FRESH_TTL_SECS: i64 = 30 * 60;
const DISCOVERY_STALE_TTL_SECS: i64 = 7 * 24 * 60 * 60;
const ENRICH_TIMEOUT: Duration = Duration::from_secs(3);
const DISCOVERY_TIMEOUT: Duration = Duration::from_secs(6);

/// Borrowed provider references used to assemble the unified catalog.
pub struct CatalogDeps<'a> {
    pub discovery: &'a dyn DiscoveryProvider,
    pub requests: &'a dyn RequestProvider,
    pub index_repo: &'a dyn MediaIndexRepository,
    pub cache: &'a dyn CatalogCache,
    pub radarr: &'a dyn ArrProvider,
    pub sonarr: &'a dyn ArrProvider,
}

/// Fetches trending titles and enriches them with local availability, queue, and request state.
pub async fn get_unified_trending(
    deps: &CatalogDeps<'_>,
    page: u32,
) -> Result<Vec<UnifiedMediaItem>, DomainError> {
    let page = page.max(1);
    let cache_key = format!("trending:p{page}");
    let items: Vec<CatalogItem> = fetch_with_cache(deps.cache, &cache_key, || {
        deps.discovery.trending(page)
    })
    .await?;
    enrich_catalog_items(deps, items).await
}

/// Fetches a category, studio, or network discovery feed enriched with local availability.
pub async fn get_unified_discover(
    deps: &CatalogDeps<'_>,
    feed: DiscoverFeed,
    page: u32,
) -> Result<Vec<UnifiedMediaItem>, DomainError> {
    let page = page.max(1);
    let cache_key = feed_cache_key(&feed, page);
    let items: Vec<CatalogItem> = fetch_with_cache(deps.cache, &cache_key, || {
        deps.discovery.discover(feed.clone(), page)
    })
    .await?;
    enrich_catalog_items(deps, items).await
}

/// Fetches recommendations based on a specific title enriched with local availability.
pub async fn get_unified_recommendations(
    deps: &CatalogDeps<'_>,
    media_type: MediaType,
    tmdb_id: i64,
    page: u32,
) -> Result<Vec<UnifiedMediaItem>, DomainError> {
    let page = page.max(1);
    let cache_key = format!("rec:{}:{tmdb_id}:p{page}", media_type.as_str());
    let items: Vec<CatalogItem> = fetch_with_cache(deps.cache, &cache_key, || {
        deps.discovery.recommendations(media_type, tmdb_id, page)
    })
    .await?;
    enrich_catalog_items(deps, items).await
}

/// Searches external discovery titles and enriches them with local availability, queue, and request state.
pub async fn search_unified_catalog(
    deps: &CatalogDeps<'_>,
    query: &str,
    page: u32,
) -> Result<Vec<UnifiedMediaItem>, DomainError> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(DomainError::InvalidInput(
            "search query cannot be empty".to_string(),
        ));
    }
    let items = deps.discovery.search(trimmed, page.max(1)).await?;
    enrich_catalog_items(deps, items).await
}

/// Returns all locally indexed media items persisted in SQLite.
pub async fn list_local_library(
    index_repo: &dyn MediaIndexRepository,
) -> Result<Vec<IndexedMediaItem>, DomainError> {
    index_repo.list_all().await
}

/// Returns locally indexed library items enriched with live *arr queue and request statuses.
pub async fn list_enriched_library(
    deps: &CatalogDeps<'_>,
) -> Result<Vec<IndexedMediaItem>, DomainError> {
    let items = deps.index_repo.list_all().await?;
    if items.is_empty() {
        return Ok(Vec::new());
    }

    let (queue_map, request_map) = tokio::join!(
        fetch_queue_map(deps.radarr, deps.sonarr),
        fetch_request_map(deps.requests)
    );

    Ok(items
        .into_iter()
        .map(|mut item| {
            let key = MediaKey {
                tmdb_id: item.tmdb_id,
                media_type: item.media_type,
            };

            if item.availability != AvailabilityState::Available && queue_map.contains_key(&key) {
                item.availability = AvailabilityState::Downloading;
            }

            let live_request = request_map.get(&key).copied();
            item.request_status = live_request.or(item.request_status).or_else(|| {
                if item.jellyfin_id.is_none() && item.arr_monitored && !item.arr_has_file {
                    Some(RequestStatus::Processing)
                } else {
                    None
                }
            });

            item
        })
        .collect())
}

/// Fetches extended metadata for a title enriched with local index, request, and queue state.
pub async fn get_unified_details(
    deps: &CatalogDeps<'_>,
    media_type: MediaType,
    tmdb_id: i64,
) -> Result<UnifiedMediaDetails, DomainError> {
    let cache_key = format!("details:{}:{tmdb_id}", media_type.as_str());
    let details: MediaDetails = fetch_with_cache(deps.cache, &cache_key, || {
        deps.discovery.details(media_type, tmdb_id)
    })
    .await?;
    let key = MediaKey {
        tmdb_id,
        media_type,
    };

    let indexed = deps.index_repo.list_by_keys(&[key]).await?.into_iter().next();
    let (queue_map, live_request) = tokio::join!(
        fetch_queue_map(deps.radarr, deps.sonarr),
        fetch_request_status(deps.requests, media_type, tmdb_id)
    );
    let queue = queue_map.get(&key).cloned();

    let (availability, jellyfin_id, jellyfin_quality, arr_id, request_status) = match indexed {
        Some(row) => {
            let state = if row.availability == AvailabilityState::Available {
                AvailabilityState::Available
            } else if queue.is_some() {
                AvailabilityState::Downloading
            } else {
                row.availability
            };
            (
                state,
                row.jellyfin_id,
                row.jellyfin_quality,
                row.arr_id,
                live_request.or(row.request_status),
            )
        }
        None => {
            let state = if queue.is_some() {
                AvailabilityState::Downloading
            } else {
                AvailabilityState::NotRequested
            };
            (state, None, None, None, live_request)
        }
    };

    Ok(UnifiedMediaDetails {
        details,
        availability,
        jellyfin_id,
        jellyfin_quality,
        arr_id,
        request_status,
        queue,
    })
}

async fn enrich_catalog_items(
    deps: &CatalogDeps<'_>,
    items: Vec<CatalogItem>,
) -> Result<Vec<UnifiedMediaItem>, DomainError> {
    if items.is_empty() {
        return Ok(Vec::new());
    }

    let keys: Vec<MediaKey> = items
        .iter()
        .map(|item| MediaKey {
            tmdb_id: item.tmdb_id,
            media_type: item.media_type,
        })
        .collect();

    let indexed_rows = deps.index_repo.list_by_keys(&keys).await?;
    let indexed_map: HashMap<MediaKey, IndexedMediaItem> = indexed_rows
        .into_iter()
        .map(|row| {
            (
                MediaKey {
                    tmdb_id: row.tmdb_id,
                    media_type: row.media_type,
                },
                row,
            )
        })
        .collect();

    let (queue_map, request_map) = tokio::join!(
        fetch_queue_map(deps.radarr, deps.sonarr),
        fetch_request_map(deps.requests)
    );

    Ok(items
        .into_iter()
        .map(|catalog| {
            let key = MediaKey {
                tmdb_id: catalog.tmdb_id,
                media_type: catalog.media_type,
            };
            let indexed = indexed_map.get(&key);
            let queue = queue_map.get(&key).cloned();
            let live_request = request_map.get(&key).copied();

            let (availability, jellyfin_id, request_status) = match indexed {
                Some(row) => {
                    let state = if row.availability == AvailabilityState::Available {
                        AvailabilityState::Available
                    } else if queue.is_some() {
                        AvailabilityState::Downloading
                    } else {
                        row.availability
                    };
                    (
                        state,
                        row.jellyfin_id.clone(),
                        live_request.or(row.request_status),
                    )
                }
                None => {
                    let state = if queue.is_some() {
                        AvailabilityState::Downloading
                    } else {
                        AvailabilityState::NotRequested
                    };
                    (state, None, live_request)
                }
            };

            UnifiedMediaItem {
                catalog,
                availability,
                jellyfin_id,
                request_status,
                queue,
            }
        })
        .collect())
}

fn now_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn feed_cache_key(feed: &DiscoverFeed, page: u32) -> String {
    match feed {
        DiscoverFeed::PopularMovies => format!("discover:popular_movies:p{page}"),
        DiscoverFeed::UpcomingMovies => format!("discover:upcoming_movies:p{page}"),
        DiscoverFeed::PopularSeries => format!("discover:popular_series:p{page}"),
        DiscoverFeed::UpcomingSeries => format!("discover:upcoming_series:p{page}"),
        DiscoverFeed::AnimeMovies => format!("discover:anime_movies:p{page}"),
        DiscoverFeed::AnimeSeries => format!("discover:anime_series:p{page}"),
        DiscoverFeed::Studio(id) => format!("discover:studio:{id}:p{page}"),
        DiscoverFeed::Network(id) => format!("discover:network:{id}:p{page}"),
        DiscoverFeed::Custom(f) => format!(
            "discover:custom:{}:g={}:l={}:s={}:st={}:n={}:p{page}",
            f.media_type.as_str(),
            f.genre.as_deref().unwrap_or(""),
            f.language.as_deref().unwrap_or(""),
            f.sort_by.as_deref().unwrap_or(""),
            f.studio.map(|v| v.to_string()).unwrap_or_default(),
            f.network.map(|v| v.to_string()).unwrap_or_default(),
        ),
    }
}

async fn fetch_with_cache<T, F, Fut>(
    cache: &dyn CatalogCache,
    key: &str,
    fetch: F,
) -> Result<T, DomainError>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, DomainError>>,
{
    let now = now_epoch_secs();
    let cached = match cache.get(key).await {
        Ok(Some(entry)) => {
            let age = now.saturating_sub(entry.updated_at_epoch);
            match serde_json::from_str::<T>(&entry.payload_json) {
                Ok(value) => Some((value, age)),
                Err(err) => {
                    tracing::warn!(cache_key = key, error = %err, "discarding corrupt catalog cache entry");
                    None
                }
            }
        }
        Ok(None) => None,
        Err(err) => {
            tracing::warn!(cache_key = key, error = %err, "failed to read catalog cache");
            None
        }
    };

    if let Some((_, age)) = &cached
        && *age <= DISCOVERY_FRESH_TTL_SECS
        && let Some((value, _)) = cached
    {
        return Ok(value);
    }

    let fresh_result = match tokio::time::timeout(DISCOVERY_TIMEOUT, fetch()).await {
        Ok(res) => res,
        Err(_) => Err(DomainError::Upstream {
            service: "discovery",
            message: format!("timed out after {}s", DISCOVERY_TIMEOUT.as_secs()),
        }),
    };

    match fresh_result {
        Ok(value) => {
            if let Ok(json) = serde_json::to_string(&value)
                && let Err(err) = cache.set(key, &json, now).await
            {
                tracing::warn!(cache_key = key, error = %err, "failed to write catalog cache");
            }
            Ok(value)
        }
        Err(err) => {
            if let Some((stale_value, age)) = cached
                && age <= DISCOVERY_STALE_TTL_SECS
            {
                tracing::warn!(
                    cache_key = key,
                    age_secs = age,
                    error = %err,
                    "serving stale catalog cache entry after upstream failure"
                );
                return Ok(stale_value);
            }
            Err(err)
        }
    }
}

async fn fetch_arr_queue_bounded(provider: &dyn ArrProvider) -> Vec<QueueItem> {
    match tokio::time::timeout(ENRICH_TIMEOUT, provider.list_queue()).await {
        Ok(Ok(items)) => items,
        Ok(Err(DomainError::NotConfigured(_))) => Vec::new(),
        Ok(Err(err)) => {
            tracing::warn!(
                media_type = provider.media_type().as_str(),
                error = %err,
                "failed to fetch *arr queue while enriching catalog"
            );
            Vec::new()
        }
        Err(_) => {
            tracing::warn!(
                media_type = provider.media_type().as_str(),
                "timed out fetching *arr queue while enriching catalog"
            );
            Vec::new()
        }
    }
}

async fn fetch_queue_map(
    radarr: &dyn ArrProvider,
    sonarr: &dyn ArrProvider,
) -> HashMap<MediaKey, QueueItem> {
    let (radarr_items, sonarr_items) =
        tokio::join!(fetch_arr_queue_bounded(radarr), fetch_arr_queue_bounded(sonarr));

    let mut map = HashMap::new();
    for item in radarr_items.into_iter().chain(sonarr_items) {
        if let Some(tmdb_id) = item.tmdb_id {
            map.entry(MediaKey {
                tmdb_id,
                media_type: item.media_type,
            })
            .or_insert(item);
        }
    }
    map
}

async fn fetch_request_map(requests: &dyn RequestProvider) -> HashMap<MediaKey, RequestStatus> {
    let list: Vec<MediaRequest> = match tokio::time::timeout(ENRICH_TIMEOUT, requests.list_requests()).await {
        Ok(Ok(items)) => items,
        Ok(Err(DomainError::NotConfigured(_))) => return HashMap::new(),
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "failed to fetch requests while enriching catalog");
            return HashMap::new();
        }
        Err(_) => {
            tracing::warn!("timed out fetching requests while enriching catalog");
            return HashMap::new();
        }
    };

    list.into_iter()
        .map(|req| {
            (
                MediaKey {
                    tmdb_id: req.tmdb_id,
                    media_type: req.media_type,
                },
                req.status,
            )
        })
        .collect()
}

async fn fetch_request_status(
    requests: &dyn RequestProvider,
    media_type: MediaType,
    tmdb_id: i64,
) -> Option<RequestStatus> {
    match tokio::time::timeout(ENRICH_TIMEOUT, requests.request_status(media_type, tmdb_id)).await {
        Ok(Ok(status)) => status,
        Ok(Err(DomainError::NotConfigured(_))) => None,
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "failed to fetch request status for details");
            None
        }
        Err(_) => {
            tracing::warn!("timed out fetching request status for details");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::media::{
        ArrItem, CreateRequest, LibraryItem, MediaDetails, MediaType, ReconciliationEvent,
        UnmatchedLibraryItem,
    };
    use async_trait::async_trait;

    struct StubDiscovery(Vec<CatalogItem>);

    #[async_trait]
    impl DiscoveryProvider for StubDiscovery {
        async fn trending(&self, _page: u32) -> Result<Vec<CatalogItem>, DomainError> {
            Ok(self.0.clone())
        }

        async fn discover(
            &self,
            _feed: DiscoverFeed,
            _page: u32,
        ) -> Result<Vec<CatalogItem>, DomainError> {
            Ok(self.0.clone())
        }

        async fn search(&self, _query: &str, _page: u32) -> Result<Vec<CatalogItem>, DomainError> {
            Ok(self.0.clone())
        }

        async fn details(
            &self,
            _media_type: MediaType,
            _tmdb_id: i64,
        ) -> Result<MediaDetails, DomainError> {
            Err(DomainError::NotFound("unused".to_string()))
        }

        async fn recommendations(
            &self,
            _media_type: MediaType,
            _tmdb_id: i64,
            _page: u32,
        ) -> Result<Vec<CatalogItem>, DomainError> {
            Ok(Vec::new())
        }
    }

    struct StubRequests(Result<Vec<MediaRequest>, &'static str>);

    #[async_trait]
    impl RequestProvider for StubRequests {
        async fn create_request(
            &self,
            _request: CreateRequest,
        ) -> Result<MediaRequest, DomainError> {
            Err(DomainError::NotConfigured("seerr"))
        }

        async fn list_requests(&self) -> Result<Vec<MediaRequest>, DomainError> {
            match &self.0 {
                Ok(items) => Ok(items.clone()),
                Err(svc) => Err(DomainError::NotConfigured(svc)),
            }
        }

        async fn request_status(
            &self,
            _media_type: MediaType,
            _tmdb_id: i64,
        ) -> Result<Option<RequestStatus>, DomainError> {
            Ok(None)
        }
    }

    struct StubArr {
        media_type: MediaType,
        queue: Vec<QueueItem>,
        fail: bool,
    }

    #[async_trait]
    impl ArrProvider for StubArr {
        fn media_type(&self) -> MediaType {
            self.media_type
        }

        async fn list_items(&self) -> Result<Vec<ArrItem>, DomainError> {
            Ok(Vec::new())
        }

        async fn list_queue(&self) -> Result<Vec<QueueItem>, DomainError> {
            if self.fail {
                Err(DomainError::Upstream {
                    service: "arr",
                    message: "down".to_string(),
                })
            } else {
                Ok(self.queue.clone())
            }
        }

        async fn rescan_item(&self, _arr_id: i64) -> Result<(), DomainError> {
            Ok(())
        }

        async fn search_item(&self, _arr_id: i64) -> Result<(), DomainError> {
            Ok(())
        }
    }

    struct StubRepo(Vec<IndexedMediaItem>);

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
            _updates: &[domain::media::ReconciledItemUpdate],
        ) -> Result<(), DomainError> {
            Ok(())
        }

        async fn list_by_keys(
            &self,
            _keys: &[MediaKey],
        ) -> Result<Vec<IndexedMediaItem>, DomainError> {
            Ok(self.0.clone())
        }

        async fn list_all(&self) -> Result<Vec<IndexedMediaItem>, DomainError> {
            Ok(self.0.clone())
        }

        async fn record_event(&self, _event: &ReconciliationEvent) -> Result<(), DomainError> {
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

    fn catalog_item(tmdb_id: i64, media_type: MediaType, title: &str) -> CatalogItem {
        CatalogItem {
            tmdb_id,
            media_type,
            title: title.to_string(),
            overview: None,
            release_year: Some(2024),
            poster_url: None,
            backdrop_url: None,
            rating: Some(8.0),
        }
    }

    #[tokio::test]
    async fn enriches_catalog_across_available_downloading_and_unrequested_states() {
        let discovery = StubDiscovery(vec![
            catalog_item(1, MediaType::Movie, "Local Movie"),
            catalog_item(2, MediaType::Movie, "Queued Movie"),
            catalog_item(3, MediaType::Series, "New Show"),
        ]);
        let requests = StubRequests(Ok(vec![MediaRequest {
            id: "req-1".to_string(),
            tmdb_id: 3,
            media_type: MediaType::Series,
            status: RequestStatus::Pending,
            requested_by: None,
            created_at: None,
        }]));
        let radarr = StubArr {
            media_type: MediaType::Movie,
            queue: vec![QueueItem {
                arr_item_id: Some(10),
                tmdb_id: Some(2),
                media_type: MediaType::Movie,
                title: "Queued Movie".to_string(),
                status: "downloading".to_string(),
                progress_percent: 42.5,
                eta_seconds: Some(300),
            }],
            fail: false,
        };
        let sonarr = StubArr {
            media_type: MediaType::Series,
            queue: Vec::new(),
            fail: true,
        };
        let repo = StubRepo(vec![IndexedMediaItem {
            tmdb_id: 1,
            media_type: MediaType::Movie,
            tvdb_id: None,
            title: "Local Movie".to_string(),
            overview: None,
            release_year: Some(2024),
            rating: Some(8.0),
            jellyfin_id: Some("jf-1".to_string()),
            jellyfin_path: None,
            jellyfin_quality: Some("1080p".to_string()),
            arr_id: None,
            arr_has_file: true,
            arr_monitored: true,
            arr_path: None,
            disk_exists: Some(true),
            availability: AvailabilityState::Available,
            request_status: None,
            last_seen_jellyfin: None,
            last_seen_arr: None,
            last_disk_check: None,
            updated_at: "2026-12-26 00:00:00".to_string(),
        }]);

        let deps = CatalogDeps {
            discovery: &discovery,
            requests: &requests,
            index_repo: &repo,
            cache: &StubCache::default(),
            radarr: &radarr,
            sonarr: &sonarr,
        };

        let result = get_unified_trending(&deps, 1).await.unwrap();
        assert_eq!(result.len(), 3);
        assert_eq!(result[0].availability, AvailabilityState::Available);
        assert_eq!(result[0].jellyfin_id.as_deref(), Some("jf-1"));
        assert_eq!(result[1].availability, AvailabilityState::Downloading);
        assert_eq!(result[1].queue.as_ref().unwrap().progress_percent, 42.5);
        assert_eq!(result[2].availability, AvailabilityState::NotRequested);
        assert_eq!(result[2].request_status, Some(RequestStatus::Pending));
    }

    #[derive(Default)]
    struct StubCache {
        entries: std::sync::Mutex<HashMap<String, domain::ports::CachedEntry>>,
    }

    #[async_trait]
    impl CatalogCache for StubCache {
        async fn get(&self, key: &str) -> Result<Option<domain::ports::CachedEntry>, DomainError> {
            Ok(self.entries.lock().unwrap().get(key).cloned())
        }

        async fn set(
            &self,
            key: &str,
            payload_json: &str,
            updated_at_epoch: i64,
        ) -> Result<(), DomainError> {
            self.entries.lock().unwrap().insert(
                key.to_string(),
                domain::ports::CachedEntry {
                    payload_json: payload_json.to_string(),
                    updated_at_epoch,
                },
            );
            Ok(())
        }
    }

    struct FailingDiscovery;

    #[async_trait]
    impl DiscoveryProvider for FailingDiscovery {
        async fn trending(&self, _page: u32) -> Result<Vec<CatalogItem>, DomainError> {
            Err(DomainError::Upstream {
                service: "seerr",
                message: "offline".to_string(),
            })
        }

        async fn discover(
            &self,
            _feed: DiscoverFeed,
            _page: u32,
        ) -> Result<Vec<CatalogItem>, DomainError> {
            self.trending(1).await
        }

        async fn search(&self, _query: &str, _page: u32) -> Result<Vec<CatalogItem>, DomainError> {
            self.trending(1).await
        }

        async fn details(
            &self,
            _media_type: MediaType,
            _tmdb_id: i64,
        ) -> Result<MediaDetails, DomainError> {
            Err(DomainError::Upstream {
                service: "seerr",
                message: "offline".to_string(),
            })
        }

        async fn recommendations(
            &self,
            _media_type: MediaType,
            _tmdb_id: i64,
            _page: u32,
        ) -> Result<Vec<CatalogItem>, DomainError> {
            self.trending(1).await
        }
    }

    #[tokio::test]
    async fn serves_stale_cached_catalog_when_discovery_fails() {
        let cache = StubCache::default();
        let stale_payload = serde_json::to_string(&vec![catalog_item(
            99,
            MediaType::Movie,
            "Cached Movie",
        )])
        .unwrap();
        let stale_ts = now_epoch_secs() - DISCOVERY_FRESH_TTL_SECS - 60;
        cache.set("trending:p1", &stale_payload, stale_ts).await.unwrap();

        let deps = CatalogDeps {
            discovery: &FailingDiscovery,
            requests: &StubRequests(Err("seerr")),
            index_repo: &StubRepo(Vec::new()),
            cache: &cache,
            radarr: &StubArr {
                media_type: MediaType::Movie,
                queue: Vec::new(),
                fail: true,
            },
            sonarr: &StubArr {
                media_type: MediaType::Series,
                queue: Vec::new(),
                fail: true,
            },
        };

        let items = get_unified_trending(&deps, 1).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].catalog.title, "Cached Movie");
    }
}
