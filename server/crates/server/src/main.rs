mod api;

use api::{
    auth::{login, logout, me, require_admin, require_auth, require_media_auth},
    domain_error_response,
    playback::{
        get_playback_info, list_resume_items, proxy_jellyfin_stream, proxy_jellyfin_subtitle,
        proxy_jellyfin_subtitle_ass, report_playback_progress, stop_playback_session,
    },
    providers::{
        ProviderSet, list_providers, reset_provider, setup_jellyfin, setup_status, test_provider,
        update_provider,
    },
    series::get_series_episodes,
    users::{create_user, delete_user, list_users},
    webhooks::{arr_webhook, jellyfin_webhook},
};
use application::{
    catalog::{
        CatalogDeps, get_unified_details, get_unified_discover, get_unified_recommendations,
        get_unified_trending, list_enriched_library, search_unified_catalog,
    },
    reconciler::{ReconcileDeps, run_reconciliation},
    sync_jellyfin::sync_jellyfin_library,
};
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    middleware,
    response::IntoResponse,
    routing::{any, delete, get, post},
};
use infrastructure::config::AppConfig;
use domain::{
    media::{CreateRequest, DiscoverFeed, DiscoverFilter, MediaType},
    ports::{
        CatalogCache, MediaIndexRepository, ProviderConfigRepository, SessionRepository,
        StorageVerifier,
    },
};
use infrastructure::{
    http::{build_client, build_stream_client},
    sqlite_cache_repo::SqliteCatalogCache,
    sqlite_provider_repo::SqliteProviderConfigRepository,
    sqlite_repo::SqliteMediaIndexRepository,
    sqlite_session_repo::SqliteSessionRepository,
    storage::StorageProbe,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::{path::PathBuf, sync::Arc};
use tokio::sync::RwLock;
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[derive(Clone)]
struct AppState {
    config: Arc<AppConfig>,
    db: SqlitePool,
    http_client: reqwest::Client,
    stream_http_client: reqwest::Client,
    providers: Arc<RwLock<ProviderSet>>,
    provider_config_repo: Arc<dyn ProviderConfigRepository>,
    session_repo: Arc<dyn SessionRepository>,
    index_repo: Arc<dyn MediaIndexRepository>,
    catalog_cache: Arc<dyn CatalogCache>,
    storage: Arc<dyn StorageVerifier>,
}

#[derive(Serialize)]
struct HealthResponse {
    version: &'static str,
    status: &'static str,
    database: &'static str,
    storage_root: String,
    storage_ready: bool,
    configured_services: ConfiguredServices,
}

#[derive(Serialize)]
struct ConfiguredServices {
    jellyfin: bool,
    seerr: bool,
    tmdb: bool,
    radarr: bool,
    sonarr: bool,
}

#[derive(Deserialize)]
struct PageQuery {
    #[serde(default = "default_page")]
    page: u32,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default = "default_page")]
    page: u32,
}

#[derive(Deserialize)]
struct DiscoverQuery {
    #[serde(rename = "type")]
    media_type: String,
    genre: Option<String>,
    language: Option<String>,
    sort: Option<String>,
    studio: Option<i64>,
    network: Option<i64>,
    #[serde(default = "default_page")]
    page: u32,
}

#[derive(Deserialize)]
struct EventsQuery {
    #[serde(default = "default_events_limit")]
    limit: i64,
}

fn default_events_limit() -> i64 {
    50
}

fn default_page() -> u32 {
    1
}

impl AppState {
    async fn provider_set(&self) -> ProviderSet {
        self.providers.read().await.clone()
    }

    fn catalog_deps<'a>(&'a self, set: &'a ProviderSet) -> CatalogDeps<'a> {
        CatalogDeps {
            discovery: set.discovery.as_ref(),
            requests: set.requests.as_ref(),
            index_repo: self.index_repo.as_ref(),
            cache: self.catalog_cache.as_ref(),
            radarr: set.radarr_client.as_ref(),
            sonarr: set.sonarr_client.as_ref(),
        }
    }

    fn reconcile_deps<'a>(&'a self, set: &'a ProviderSet) -> ReconcileDeps<'a> {
        ReconcileDeps {
            media_server: set.media_server.as_ref(),
            radarr: set.radarr_client.as_ref(),
            sonarr: set.sonarr_client.as_ref(),
            index_repo: self.index_repo.as_ref(),
            storage: self.storage.as_ref(),
        }
    }
}

#[tokio::main]
async fn main() {
    init_tracing();

    let config = match AppConfig::from_env() {
        Ok(cfg) => Arc::new(cfg),
        Err(err) => {
            tracing::error!(error = %err, "failed to load configuration");
            std::process::exit(1);
        }
    };

    let pool = match infrastructure::db::init_pool(&config.database_url).await {
        Ok(pool) => pool,
        Err(err) => {
            tracing::error!(error = %err, "failed to initialize database");
            std::process::exit(1);
        }
    };

    let http_client = match build_client() {
        Ok(client) => client,
        Err(err) => {
            tracing::error!(error = %err, "failed to initialize http client");
            std::process::exit(1);
        }
    };

    let stream_http_client = match build_stream_client() {
        Ok(client) => client,
        Err(err) => {
            tracing::error!(error = %err, "failed to initialize stream http client");
            std::process::exit(1);
        }
    };

    let index_repo: Arc<dyn MediaIndexRepository> =
        Arc::new(SqliteMediaIndexRepository::new(pool.clone()));
    let catalog_cache: Arc<dyn CatalogCache> = Arc::new(SqliteCatalogCache::new(pool.clone()));
    let session_repo: Arc<dyn SessionRepository> =
        Arc::new(SqliteSessionRepository::new(pool.clone()));
    let provider_config_repo: Arc<dyn ProviderConfigRepository> =
        Arc::new(SqliteProviderConfigRepository::new(pool.clone()));
    let storage: Arc<dyn StorageVerifier> = Arc::new(StorageProbe::new(config.storage_root.clone()));

    let overrides = match provider_config_repo.list_provider_configs().await {
        Ok(items) => items,
        Err(err) => {
            tracing::warn!(error = %err, "failed to load provider overrides, using env defaults");
            Vec::new()
        }
    };
    let initial_providers = ProviderSet::build(&http_client, &config, &overrides);
    if initial_providers.tmdb.api_key.is_some() {
        tracing::info!("using TMDB direct discovery provider");
    } else {
        tracing::info!("using Seerr discovery provider");
    }
    let providers = Arc::new(RwLock::new(initial_providers));

    let listen_addr = config.listen_addr;
    let reconcile_interval_secs = config.reconcile_interval_secs;
    let state = AppState {
        config,
        db: pool,
        http_client,
        stream_http_client,
        providers,
        provider_config_repo,
        session_repo,
        index_repo,
        catalog_cache,
        storage,
    };

    let worker_state = state.clone();
    tokio::spawn(async move {
        let mut ticker =
            tokio::time::interval(std::time::Duration::from_secs(reconcile_interval_secs));
        loop {
            ticker.tick().await;
            let set = worker_state.provider_set().await;
            match run_reconciliation(&worker_state.reconcile_deps(&set)).await {
                Ok(report) => tracing::info!(?report, "reconciliation cycle completed"),
                Err(err) => tracing::warn!(error = %err, "reconciliation cycle failed"),
            }
        }
    });

    let admin_routes = Router::new()
        .route("/api/v1/sync/jellyfin", post(trigger_jellyfin_sync))
        .route("/api/v1/reconcile", post(trigger_reconcile))
        .route("/api/v1/reconcile/events", get(reconcile_events))
        .route("/api/v1/reconcile/unmatched", get(reconcile_unmatched))
        .route("/api/v1/admin/providers", get(list_providers))
        .route(
            "/api/v1/admin/providers/{provider}",
            axum::routing::put(update_provider).delete(reset_provider),
        )
        .route(
            "/api/v1/admin/providers/{provider}/test",
            post(test_provider),
        )
        .route("/api/v1/admin/users", get(list_users).post(create_user))
        .route("/api/v1/admin/users/{id}", delete(delete_user))
        .route_layer(middleware::from_fn(require_admin));

    let media_routes = Router::new()
        .route(
            "/api/v1/images/jellyfin/{id}/{kind}",
            get(jellyfin_image_proxy),
        )
        .route(
            "/api/v1/stream/jellyfin/{id}/{*subpath}",
            get(proxy_jellyfin_stream),
        )
        .route(
            "/api/v1/subtitles/jellyfin/{jellyfin_id}/{media_source_id}/{index}",
            get(proxy_jellyfin_subtitle),
        )
        .route(
            "/api/v1/subtitles/jellyfin/{jellyfin_id}/{media_source_id}/{index}/raw",
            get(proxy_jellyfin_subtitle_ass),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_media_auth,
        ));

    let protected_routes = Router::new()
        .route("/api/v1/auth/me", get(me))
        .route("/api/v1/catalog/trending", get(catalog_trending))
        .route("/api/v1/catalog/movies/popular", get(catalog_popular_movies))
        .route("/api/v1/catalog/movies/upcoming", get(catalog_upcoming_movies))
        .route("/api/v1/catalog/series/popular", get(catalog_popular_series))
        .route("/api/v1/catalog/series/upcoming", get(catalog_upcoming_series))
        .route("/api/v1/catalog/anime/movies", get(catalog_anime_movies))
        .route("/api/v1/catalog/anime/series", get(catalog_anime_series))
        .route("/api/v1/catalog/discover", get(catalog_discover))
        .route("/api/v1/catalog/studios/{id}", get(catalog_studio))
        .route("/api/v1/catalog/networks/{id}", get(catalog_network))
        .route("/api/v1/catalog/search", get(catalog_search))
        .route("/api/v1/catalog/library", get(catalog_library))
        .route("/api/v1/playback/resume", get(list_resume_items))
        .route("/api/v1/playback/progress", post(report_playback_progress))
        .route("/api/v1/playback/{jellyfin_id}", get(get_playback_info))
        .route(
            "/api/v1/playback/session/{play_session_id}",
            delete(stop_playback_session),
        )
        .route(
            "/api/v1/catalog/details/{media_type}/{tmdb_id}",
            get(catalog_details),
        )
        .route(
            "/api/v1/catalog/recommendations/{media_type}/{tmdb_id}",
            get(catalog_recommendations),
        )
        .route(
            "/api/v1/series/{tmdb_id}/episodes",
            get(get_series_episodes),
        )
        .route("/api/v1/requests", get(list_requests).post(create_request))
        .route(
            "/api/v1/arr/{media_type}/{arr_id}/search",
            post(trigger_arr_search),
        )
        .merge(admin_routes)
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth));

    let mut app = Router::new()
        .route("/health", get(health))
        .route("/api/v1/setup/status", get(setup_status))
        .route("/api/v1/setup/jellyfin", post(setup_jellyfin))
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/logout", post(logout))
        .route("/webhooks/arr", post(arr_webhook))
        .route("/webhooks/jellyfin", post(jellyfin_webhook))
        .route("/api/{*rest}", any(api_not_found))
        .route("/webhooks/{*rest}", any(api_not_found))
        .merge(media_routes)
        .merge(protected_routes);

    let spa_dir = static_dir();
    let spa_index = spa_dir.join("index.html");
    if spa_index.is_file() {
        tracing::info!(dir = %spa_dir.display(), "serving SPA static assets");
        let spa_service = ServeDir::new(&spa_dir).fallback(ServeFile::new(spa_index));
        app = app.fallback_service(spa_service);
    } else {
        tracing::warn!(dir = %spa_dir.display(), "static SPA directory not found; serving API only");
    }

    let app = app
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    tracing::info!(version = env!("CARGO_PKG_VERSION"), %listen_addr, "hubarr listening");

    let listener = match tokio::net::TcpListener::bind(listen_addr).await {
        Ok(l) => l,
        Err(err) => {
            tracing::error!(error = %err, %listen_addr, "failed to bind tcp listener");
            std::process::exit(1);
        }
    };

    if let Err(err) = axum::serve(listener, app).await {
        tracing::error!(error = %err, "server error");
        std::process::exit(1);
    }
}

async fn health(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let db_ok = sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();

    let status_code = if db_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    let storage_ready = state.storage.is_mount_ready().await;
    let set = state.provider_set().await;

    let body = HealthResponse {
        version: env!("CARGO_PKG_VERSION"),
        status: if db_ok { "ok" } else { "degraded" },
        database: if db_ok { "up" } else { "down" },
        storage_root: state.config.storage_root.display().to_string(),
        storage_ready,
        configured_services: ConfiguredServices {
            jellyfin: set.jellyfin.api_key.is_some(),
            seerr: set.seerr.api_key.is_some(),
            tmdb: set.tmdb.api_key.is_some(),
            radarr: set.radarr.api_key.is_some(),
            sonarr: set.sonarr.api_key.is_some(),
        },
    };

    (status_code, Json(body))
}

async fn trigger_jellyfin_sync(State(state): State<AppState>) -> impl IntoResponse {
    let set = state.provider_set().await;
    match sync_jellyfin_library(set.media_server.as_ref(), state.index_repo.as_ref()).await {
        Ok(report) => (StatusCode::OK, Json(report)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn trigger_reconcile(State(state): State<AppState>) -> impl IntoResponse {
    let set = state.provider_set().await;
    match run_reconciliation(&state.reconcile_deps(&set)).await {
        Ok(report) => (StatusCode::OK, Json(report)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn catalog_trending(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    let set = state.provider_set().await;
    match get_unified_trending(&state.catalog_deps(&set), params.page).await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn respond_discover(state: AppState, feed: DiscoverFeed, page: u32) -> impl IntoResponse {
    let set = state.provider_set().await;
    match get_unified_discover(&state.catalog_deps(&set), feed, page).await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn catalog_popular_movies(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::PopularMovies, params.page).await
}

async fn catalog_upcoming_movies(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::UpcomingMovies, params.page).await
}

async fn catalog_popular_series(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::PopularSeries, params.page).await
}

async fn catalog_upcoming_series(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::UpcomingSeries, params.page).await
}

async fn catalog_anime_movies(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::AnimeMovies, params.page).await
}

async fn catalog_anime_series(
    State(state): State<AppState>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::AnimeSeries, params.page).await
}

async fn catalog_discover(
    State(state): State<AppState>,
    Query(params): Query<DiscoverQuery>,
) -> impl IntoResponse {
    let media_type = match MediaType::from_db_str(&params.media_type) {
        Some(mt) => mt,
        None => {
            return domain_error_response(domain::errors::DomainError::InvalidInput(format!(
                "invalid type '{}', expected 'movie' or 'series'",
                params.media_type
            )))
            .into_response();
        }
    };

    let clean = |v: Option<String>| v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());

    respond_discover(
        state,
        DiscoverFeed::Custom(DiscoverFilter {
            media_type,
            genre: clean(params.genre),
            language: clean(params.language),
            sort_by: clean(params.sort),
            studio: params.studio,
            network: params.network,
        }),
        params.page,
    )
    .await
    .into_response()
}

async fn catalog_studio(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::Studio(id), params.page).await
}

async fn catalog_network(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    respond_discover(state, DiscoverFeed::Network(id), params.page).await
}

async fn catalog_search(
    State(state): State<AppState>,
    Query(params): Query<SearchQuery>,
) -> impl IntoResponse {
    let set = state.provider_set().await;
    match search_unified_catalog(&state.catalog_deps(&set), &params.q, params.page).await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn catalog_library(State(state): State<AppState>) -> impl IntoResponse {
    let set = state.provider_set().await;
    match list_enriched_library(&state.catalog_deps(&set)).await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn catalog_details(
    State(state): State<AppState>,
    Path((media_type_raw, tmdb_id)): Path<(String, i64)>,
) -> impl IntoResponse {
    let media_type = match MediaType::from_db_str(&media_type_raw) {
        Some(mt) => mt,
        None => {
            return domain_error_response(domain::errors::DomainError::InvalidInput(format!(
                "invalid media_type '{media_type_raw}', expected 'movie' or 'series'"
            )))
            .into_response();
        }
    };

    let set = state.provider_set().await;
    match get_unified_details(&state.catalog_deps(&set), media_type, tmdb_id).await {
        Ok(details) => (StatusCode::OK, Json(details)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn catalog_recommendations(
    State(state): State<AppState>,
    Path((media_type_raw, tmdb_id)): Path<(String, i64)>,
    Query(params): Query<PageQuery>,
) -> impl IntoResponse {
    let media_type = match MediaType::from_db_str(&media_type_raw) {
        Some(mt) => mt,
        None => {
            return domain_error_response(domain::errors::DomainError::InvalidInput(format!(
                "invalid media_type '{media_type_raw}', expected 'movie' or 'series'"
            )))
            .into_response();
        }
    };

    let set = state.provider_set().await;
    match get_unified_recommendations(&state.catalog_deps(&set), media_type, tmdb_id, params.page)
        .await
    {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn list_requests(State(state): State<AppState>) -> impl IntoResponse {
    let set = state.provider_set().await;
    match set.requests.list_requests().await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn create_request(
    State(state): State<AppState>,
    Json(payload): Json<CreateRequest>,
) -> impl IntoResponse {
    let set = state.provider_set().await;
    match set.requests.create_request(payload).await {
        Ok(created) => (StatusCode::CREATED, Json(created)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn trigger_arr_search(
    State(state): State<AppState>,
    Path((media_type_raw, arr_id)): Path<(String, i64)>,
) -> impl IntoResponse {
    let media_type = match MediaType::from_db_str(&media_type_raw) {
        Some(mt) => mt,
        None => {
            return domain_error_response(domain::errors::DomainError::InvalidInput(format!(
                "invalid media_type '{media_type_raw}', expected 'movie' or 'series'"
            )))
            .into_response();
        }
    };

    if arr_id <= 0 {
        return domain_error_response(domain::errors::DomainError::InvalidInput(
            "invalid arr_id".to_string(),
        ))
        .into_response();
    }

    let set = state.provider_set().await;
    let result = match media_type {
        MediaType::Movie => set.radarr_client.search_item(arr_id).await,
        MediaType::Series => set.sonarr_client.search_item(arr_id).await,
    };

    match result {
        Ok(()) => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({
                "ok": true,
                "media_type": media_type,
                "arr_id": arr_id,
            })),
        )
            .into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn reconcile_events(
    State(state): State<AppState>,
    Query(params): Query<EventsQuery>,
) -> impl IntoResponse {
    match state.index_repo.list_events(params.limit).await {
        Ok(events) => (StatusCode::OK, Json(events)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn reconcile_unmatched(State(state): State<AppState>) -> impl IntoResponse {
    match state.index_repo.list_unmatched().await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn jellyfin_image_proxy(
    State(state): State<AppState>,
    Path((id, kind)): Path<(String, String)>,
) -> impl IntoResponse {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let url = match kind.as_str() {
        "primary" => format!(
            "{}/Items/{id}/Images/Primary?maxWidth=600&quality=92",
            jellyfin.base_url
        ),
        "backdrop" => format!(
            "{}/Items/{id}/Images/Backdrop",
            jellyfin.base_url
        ),
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };

    let mut request = state.http_client.get(&url);
    if let Some(api_key) = jellyfin.api_key.as_deref() {
        request = request.header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#));
    }

    let response = match request.send().await {
        Ok(res) if res.status().is_success() => res,
        Ok(res) => return res.status().into_response(),
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };

    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .cloned()
        .unwrap_or_else(|| HeaderValue::from_static("image/jpeg"));

    let bytes = match response.bytes().await {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_GATEWAY.into_response(),
    };

    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=86400"),
            ),
        ],
        Body::from(bytes),
    )
        .into_response()
}

async fn api_not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

fn static_dir() -> PathBuf {
    std::env::var("STATIC_DIR")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("dist"))
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("hubarr=info,tower_http=info"));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();
}
