use async_trait::async_trait;
use std::path::{Path, PathBuf};

use super::{
    auth::{AuthSession, ClientDeviceInfo, CreateUserInput, ManagedUser, ProviderAuthResult},
    errors::DomainError,
    media::{
        ArrItem, CatalogItem, CreateRequest, DiscoverFeed, IndexedMediaItem, LibraryItem,
        MediaDetails, MediaKey, MediaRequest, MediaType, QueueItem, ReconciledItemUpdate,
        ReconciliationEvent, RequestStatus, StoredReconciliationEvent, UnmatchedLibraryItem,
    },
    settings::{ProviderConfigRecord, ProviderKind},
};

/// External catalog discovery port (initially backed by Seerr, later replaceable by TMDB).
#[async_trait]
pub trait DiscoveryProvider: Send + Sync {
    async fn trending(&self, page: u32) -> Result<Vec<CatalogItem>, DomainError>;
    async fn discover(&self, feed: DiscoverFeed, page: u32) -> Result<Vec<CatalogItem>, DomainError>;
    async fn search(&self, query: &str, page: u32) -> Result<Vec<CatalogItem>, DomainError>;
    async fn details(&self, media_type: MediaType, tmdb_id: i64) -> Result<MediaDetails, DomainError>;
    async fn recommendations(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
        page: u32,
    ) -> Result<Vec<CatalogItem>, DomainError>;
}

/// Media request management port (initially backed by Seerr, later replaceable by native SQLite + *arr).
#[async_trait]
pub trait RequestProvider: Send + Sync {
    async fn create_request(&self, request: CreateRequest) -> Result<MediaRequest, DomainError>;
    async fn list_requests(&self) -> Result<Vec<MediaRequest>, DomainError>;
    async fn request_status(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
    ) -> Result<Option<RequestStatus>, DomainError>;
}

/// Local media server port (Jellyfin) used to index playable items and trigger targeted refreshes.
#[async_trait]
pub trait MediaServerProvider: Send + Sync {
    async fn list_library(&self) -> Result<Vec<LibraryItem>, DomainError>;
    async fn refresh_paths(&self, paths: &[PathBuf]) -> Result<(), DomainError>;
}

/// Automation service port implemented separately for Radarr (`Movie`) and Sonarr (`Series`).
#[async_trait]
pub trait ArrProvider: Send + Sync {
    fn media_type(&self) -> MediaType;
    async fn list_items(&self) -> Result<Vec<ArrItem>, DomainError>;
    async fn list_queue(&self) -> Result<Vec<QueueItem>, DomainError>;
    async fn rescan_item(&self, arr_id: i64) -> Result<(), DomainError>;
    async fn search_item(&self, arr_id: i64) -> Result<(), DomainError>;
}

/// Origin container whose path prefix must be translated to the host/hubarr mount root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathSource {
    Jellyfin,
    Arr,
}

/// Read-only filesystem verification port anchored at the shared storage mount.
#[async_trait]
pub trait StorageVerifier: Send + Sync {
    async fn is_mount_ready(&self) -> bool;
    async fn verify_path(&self, source: PathSource, raw_path: &Path) -> Option<bool>;
}

/// Persistence port for the unified local index and reconciliation audit log.
#[async_trait]
pub trait MediaIndexRepository: Send + Sync {
    async fn sync_jellyfin_snapshot(
        &self,
        matched: &[LibraryItem],
        unmatched: &[UnmatchedLibraryItem],
    ) -> Result<(), DomainError>;
    async fn apply_reconciliation_updates(
        &self,
        updates: &[ReconciledItemUpdate],
    ) -> Result<(), DomainError>;
    async fn list_by_keys(&self, keys: &[MediaKey]) -> Result<Vec<IndexedMediaItem>, DomainError>;
    async fn list_all(&self) -> Result<Vec<IndexedMediaItem>, DomainError>;
    async fn record_event(&self, event: &ReconciliationEvent) -> Result<(), DomainError>;
    async fn list_events(&self, limit: i64) -> Result<Vec<StoredReconciliationEvent>, DomainError>;
    async fn list_unmatched(&self) -> Result<Vec<UnmatchedLibraryItem>, DomainError>;
}

/// Identity verification port decoupled from Jellyfin so local or alternate providers can plug in.
#[async_trait]
pub trait AuthProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;
    async fn authenticate(
        &self,
        username: &str,
        password: &str,
        device: &ClientDeviceInfo,
    ) -> Result<ProviderAuthResult, DomainError>;
    async fn logout(&self, access_token: Option<&str>) -> Result<(), DomainError>;
}

/// Persistence port for provider-agnostic server-side user sessions.
#[async_trait]
pub trait SessionRepository: Send + Sync {
    async fn create_session(&self, session: &AuthSession) -> Result<(), DomainError>;
    async fn find_session(&self, session_id: &str) -> Result<Option<AuthSession>, DomainError>;
    async fn delete_session(&self, session_id: &str) -> Result<(), DomainError>;
}

/// Persistence port for runtime provider overrides falling back to `.env` configuration.
#[async_trait]
pub trait ProviderConfigRepository: Send + Sync {
    async fn list_provider_configs(&self) -> Result<Vec<ProviderConfigRecord>, DomainError>;
    async fn upsert_provider_config(
        &self,
        provider: ProviderKind,
        base_url: &str,
        api_key: Option<&str>,
    ) -> Result<ProviderConfigRecord, DomainError>;
    async fn delete_provider_config(&self, provider: ProviderKind) -> Result<(), DomainError>;
}

/// Serialized cache entry persisted by a `CatalogCache` adapter.
#[derive(Debug, Clone)]
pub struct CachedEntry {
    pub payload_json: String,
    pub updated_at_epoch: i64,
}

/// Persistence port for stale-while-revalidate caching of external discovery payloads.
#[async_trait]
pub trait CatalogCache: Send + Sync {
    async fn get(&self, key: &str) -> Result<Option<CachedEntry>, DomainError>;
    async fn set(
        &self,
        key: &str,
        payload_json: &str,
        updated_at_epoch: i64,
    ) -> Result<(), DomainError>;
}

/// Administrative user management port backed by the active identity provider.
#[async_trait]
pub trait UserAdminProvider: Send + Sync {
    async fn list_users(&self) -> Result<Vec<ManagedUser>, DomainError>;
    async fn create_user(&self, input: CreateUserInput) -> Result<ManagedUser, DomainError>;
    async fn delete_user(&self, external_user_id: &str) -> Result<(), DomainError>;
}
