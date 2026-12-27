use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Distinguishes movies from series across TMDB, Jellyfin, Seerr, and *arr services.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaType {
    Movie,
    Series,
}

/// Flexible TMDB/Seerr discovery filter used by custom catalog rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverFilter {
    pub media_type: MediaType,
    pub genre: Option<String>,
    pub language: Option<String>,
    pub sort_by: Option<String>,
    pub studio: Option<i64>,
    pub network: Option<i64>,
}

/// Discovery feed selector used across Seerr and future TMDB adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoverFeed {
    PopularMovies,
    UpcomingMovies,
    PopularSeries,
    UpcomingSeries,
    AnimeMovies,
    AnimeSeries,
    Studio(i64),
    Network(i64),
    Custom(DiscoverFilter),
}

/// Reconciled availability state for a media item across APIs and disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    Available,
    Downloading,
    PendingImport,
    MissingOnDisk,
    NotRequested,
}

/// Lifecycle state of a user request for a movie or series.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    Pending,
    Approved,
    Processing,
    PartiallyAvailable,
    Available,
    Declined,
}

/// Summary entry returned by discovery and search endpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItem {
    pub tmdb_id: i64,
    pub media_type: MediaType,
    pub title: String,
    pub overview: Option<String>,
    pub release_year: Option<i32>,
    pub poster_url: Option<String>,
    pub backdrop_url: Option<String>,
    pub rating: Option<f32>,
}

/// Extended metadata for a single title from a discovery provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaDetails {
    pub item: CatalogItem,
    pub tvdb_id: Option<i64>,
    pub imdb_id: Option<String>,
    pub genres: Vec<String>,
    pub runtime_minutes: Option<i32>,
    pub season_count: Option<i32>,
}

/// Media item indexed inside the media server (Jellyfin).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub jellyfin_id: String,
    pub tmdb_id: Option<i64>,
    pub tvdb_id: Option<i64>,
    pub media_type: MediaType,
    pub title: String,
    pub overview: Option<String>,
    pub release_year: Option<i32>,
    pub rating: Option<f32>,
    pub path: Option<PathBuf>,
    pub quality: Option<String>,
}

/// Movie or series tracked by an *arr service (Radarr or Sonarr).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArrItem {
    pub arr_id: i64,
    pub tmdb_id: Option<i64>,
    pub tvdb_id: Option<i64>,
    pub media_type: MediaType,
    pub title: String,
    pub has_file: bool,
    pub monitored: bool,
    pub path: Option<PathBuf>,
}

/// Active download progress entry reported by Radarr or Sonarr.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub arr_item_id: Option<i64>,
    pub tmdb_id: Option<i64>,
    pub media_type: MediaType,
    pub title: String,
    pub status: String,
    pub progress_percent: f32,
    pub eta_seconds: Option<i64>,
}

/// Input required to submit a media request through a `RequestProvider`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRequest {
    pub tmdb_id: i64,
    pub media_type: MediaType,
    pub seasons: Option<Vec<i32>>,
}

/// Persisted or upstream request record.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaRequest {
    pub id: String,
    pub tmdb_id: i64,
    pub media_type: MediaType,
    pub status: RequestStatus,
    pub requested_by: Option<String>,
    pub created_at: Option<String>,
}

/// Catalog entry enriched with reconciled local availability and active queue progress.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedMediaItem {
    pub catalog: CatalogItem,
    pub availability: AvailabilityState,
    pub jellyfin_id: Option<String>,
    pub request_status: Option<RequestStatus>,
    pub queue: Option<QueueItem>,
}

/// Composite key identifying a work across external and local sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MediaKey {
    pub tmdb_id: i64,
    pub media_type: MediaType,
}

/// Persisted snapshot of a media item across Jellyfin, *arr, and disk verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedMediaItem {
    pub tmdb_id: i64,
    pub media_type: MediaType,
    pub tvdb_id: Option<i64>,
    pub title: String,
    pub overview: Option<String>,
    pub release_year: Option<i32>,
    pub rating: Option<f32>,
    pub jellyfin_id: Option<String>,
    pub jellyfin_path: Option<PathBuf>,
    pub jellyfin_quality: Option<String>,
    pub arr_id: Option<i64>,
    pub arr_has_file: bool,
    pub arr_monitored: bool,
    pub arr_path: Option<PathBuf>,
    pub disk_exists: Option<bool>,
    pub availability: AvailabilityState,
    pub request_status: Option<RequestStatus>,
    pub last_seen_jellyfin: Option<String>,
    pub last_seen_arr: Option<String>,
    pub last_disk_check: Option<String>,
    pub updated_at: String,
}

/// Jellyfin item lacking a TMDB identifier, kept for reconciliation visibility.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnmatchedLibraryItem {
    pub jellyfin_id: String,
    pub media_type: MediaType,
    pub title: String,
    pub path: Option<PathBuf>,
    pub tvdb_id: Option<i64>,
}

/// Discrepancy or self-healing action recorded by the reconciler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationEvent {
    pub tmdb_id: Option<i64>,
    pub media_type: Option<MediaType>,
    pub event_type: String,
    pub detail: String,
}

/// Persisted reconciliation event returned by diagnostic endpoints.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredReconciliationEvent {
    pub id: i64,
    pub tmdb_id: Option<i64>,
    pub media_type: Option<MediaType>,
    pub event_type: String,
    pub detail: String,
    pub created_at: String,
}

/// Enriched detail payload for a single movie or series modal view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedMediaDetails {
    pub details: MediaDetails,
    pub availability: AvailabilityState,
    pub jellyfin_id: Option<String>,
    pub jellyfin_quality: Option<String>,
    pub arr_id: Option<i64>,
    pub request_status: Option<RequestStatus>,
    pub queue: Option<QueueItem>,
}

/// Computed state snapshot written back by the reconciler for a single media key.
#[derive(Debug, Clone)]
pub struct ReconciledItemUpdate {
    pub tmdb_id: i64,
    pub media_type: MediaType,
    pub tvdb_id: Option<i64>,
    pub title: String,
    pub arr_id: Option<i64>,
    pub arr_has_file: bool,
    pub arr_monitored: bool,
    pub arr_path: Option<PathBuf>,
    pub disk_exists: Option<bool>,
    pub availability: AvailabilityState,
    pub touched_arr: bool,
    pub checked_disk: bool,
}

impl MediaType {
    /// Stable lowercase database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Movie => "movie",
            Self::Series => "series",
        }
    }

    /// Parses the database representation back into `MediaType`.
    pub fn from_db_str(value: &str) -> Option<Self> {
        match value {
            "movie" => Some(Self::Movie),
            "series" => Some(Self::Series),
            _ => None,
        }
    }
}

impl AvailabilityState {
    /// Stable snake_case database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Available => "available",
            Self::Downloading => "downloading",
            Self::PendingImport => "pending_import",
            Self::MissingOnDisk => "missing_on_disk",
            Self::NotRequested => "not_requested",
        }
    }

    /// Parses the database representation back into `AvailabilityState`.
    pub fn from_db_str(value: &str) -> Option<Self> {
        match value {
            "available" => Some(Self::Available),
            "downloading" => Some(Self::Downloading),
            "pending_import" => Some(Self::PendingImport),
            "missing_on_disk" => Some(Self::MissingOnDisk),
            "not_requested" => Some(Self::NotRequested),
            _ => None,
        }
    }
}

impl RequestStatus {
    /// Stable snake_case database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Processing => "processing",
            Self::PartiallyAvailable => "partially_available",
            Self::Available => "available",
            Self::Declined => "declined",
        }
    }

    /// Parses the database representation back into `RequestStatus`.
    pub fn from_db_str(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "approved" => Some(Self::Approved),
            "processing" => Some(Self::Processing),
            "partially_available" => Some(Self::PartiallyAvailable),
            "available" => Some(Self::Available),
            "declined" => Some(Self::Declined),
            _ => None,
        }
    }
}
