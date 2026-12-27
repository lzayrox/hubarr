use async_trait::async_trait;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::{AppState, api::domain_error_response};
use domain::{
    errors::DomainError,
    media::{CatalogItem, DiscoverFeed, MediaDetails, MediaType},
    ports::{
        ArrProvider, AuthProvider, DiscoveryProvider, MediaServerProvider, RequestProvider,
        UserAdminProvider,
    },
    settings::{ProviderConfigRecord, ProviderKind},
};
use infrastructure::{
    config::{AppConfig, ServiceEndpoint},
    jellyfin::JellyfinAdapter,
    radarr::RadarrAdapter,
    seerr::SeerrAdapter,
    sonarr::SonarrAdapter,
    tmdb::TmdbAdapter,
};

/// Live upstream provider adapters and resolved endpoints swapped atomically on settings updates.
#[derive(Clone)]
pub struct ProviderSet {
    pub jellyfin: ServiceEndpoint,
    pub tmdb: ServiceEndpoint,
    pub seerr: ServiceEndpoint,
    pub radarr: ServiceEndpoint,
    pub sonarr: ServiceEndpoint,
    pub discovery: Arc<dyn DiscoveryProvider>,
    pub requests: Arc<dyn RequestProvider>,
    pub media_server: Arc<dyn MediaServerProvider>,
    pub auth_provider: Arc<dyn AuthProvider>,
    pub user_admin: Arc<dyn UserAdminProvider>,
    pub radarr_client: Arc<dyn ArrProvider>,
    pub sonarr_client: Arc<dyn ArrProvider>,
}

/// Source currently supplying a provider's connection settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderConfigSource {
    Database,
    Env,
    None,
}

/// Sanitized provider descriptor returned strictly to authenticated admins without raw API keys.
#[derive(Debug, Clone, Serialize)]
pub struct ProviderStatusResponse {
    pub provider: ProviderKind,
    pub label: &'static str,
    pub role: &'static str,
    pub base_url: String,
    pub has_api_key: bool,
    pub api_key_hint: Option<String>,
    pub source: ProviderConfigSource,
    pub updated_at: Option<String>,
}

/// Update payload accepted by `PUT /api/v1/admin/providers/{provider}`.
#[derive(Debug, Deserialize)]
pub struct UpdateProviderRequest {
    pub base_url: String,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
}

/// Public response returned by `GET /api/v1/setup/status`.
#[derive(Debug, Serialize)]
pub struct SetupStatusResponse {
    pub setup_required: bool,
    pub default_jellyfin_url: String,
}

/// Initial Jellyfin configuration submitted by `POST /api/v1/setup/jellyfin`.
#[derive(Debug, Deserialize)]
pub struct SetupJellyfinRequest {
    pub base_url: String,
    pub api_key: String,
}

/// Response returned after validating and persisting initial Jellyfin credentials.
#[derive(Debug, Serialize)]
pub struct SetupJellyfinResponse {
    pub ok: bool,
    pub server_name: Option<String>,
}

/// Optional draft overrides accepted by `POST /api/v1/admin/providers/{provider}/test`.
#[derive(Debug, Default, Deserialize)]
pub struct TestProviderRequest {
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
}

/// Connection check result returned by `POST /api/v1/admin/providers/{provider}/test`.
#[derive(Debug, Serialize)]
pub struct TestProviderResponse {
    pub ok: bool,
    pub detail: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinSystemInfo {
    server_name: Option<String>,
}

#[derive(Deserialize)]
struct ArrSystemStatus {
    version: Option<String>,
}

impl ProviderSet {
    /// Builds live provider adapters by applying SQLite overrides over `.env` defaults.
    pub fn build(
        http_client: &reqwest::Client,
        env_config: &AppConfig,
        overrides: &[ProviderConfigRecord],
    ) -> Self {
        let map: HashMap<ProviderKind, &ProviderConfigRecord> =
            overrides.iter().map(|rec| (rec.provider, rec)).collect();

        let jellyfin = resolve_endpoint(&env_config.jellyfin, map.get(&ProviderKind::Jellyfin).copied());
        let tmdb = resolve_endpoint(&env_config.tmdb, map.get(&ProviderKind::Tmdb).copied());
        let seerr = resolve_endpoint(&env_config.seerr, map.get(&ProviderKind::Seerr).copied());
        let radarr = resolve_endpoint(&env_config.radarr, map.get(&ProviderKind::Radarr).copied());
        let sonarr = resolve_endpoint(&env_config.sonarr, map.get(&ProviderKind::Sonarr).copied());

        let seerr_adapter = Arc::new(SeerrAdapter::new(http_client.clone(), seerr.clone()));
        let discovery: Arc<dyn DiscoveryProvider> = match (tmdb.api_key.is_some(), seerr.api_key.is_some()) {
            (true, true) => Arc::new(FallbackDiscoveryProvider {
                primary: Arc::new(TmdbAdapter::new(http_client.clone(), tmdb.clone())),
                fallback: seerr_adapter.clone(),
            }),
            (true, false) => Arc::new(TmdbAdapter::new(http_client.clone(), tmdb.clone())),
            (false, _) => seerr_adapter.clone(),
        };
        let jellyfin_adapter = Arc::new(JellyfinAdapter::new(http_client.clone(), jellyfin.clone()));
        let radarr_client: Arc<dyn ArrProvider> =
            Arc::new(RadarrAdapter::new(http_client.clone(), radarr.clone()));
        let sonarr_client: Arc<dyn ArrProvider> =
            Arc::new(SonarrAdapter::new(http_client.clone(), sonarr.clone()));

        Self {
            jellyfin,
            tmdb,
            seerr,
            radarr,
            sonarr,
            discovery,
            requests: seerr_adapter,
            media_server: jellyfin_adapter.clone(),
            auth_provider: jellyfin_adapter.clone(),
            user_admin: jellyfin_adapter,
            radarr_client,
            sonarr_client,
        }
    }
}

/// Lists all supported providers with active source and masked key metadata.
pub async fn list_providers(State(state): State<AppState>) -> impl IntoResponse {
    let overrides = match state.provider_config_repo.list_provider_configs().await {
        Ok(items) => items,
        Err(err) => return domain_error_response(err).into_response(),
    };

    let response = build_status_list(&state.config, &overrides);
    (StatusCode::OK, Json(response)).into_response()
}

/// Persists a SQLite provider override (keeping any existing key when left blank) and reloads live adapters.
pub async fn update_provider(
    State(state): State<AppState>,
    Path(raw_provider): Path<String>,
    Json(payload): Json<UpdateProviderRequest>,
) -> impl IntoResponse {
    let Some(provider) = ProviderKind::parse(&raw_provider) else {
        return domain_error_response(DomainError::InvalidInput(format!(
            "unknown provider '{raw_provider}'"
        )))
        .into_response();
    };

    let base_url = payload.base_url.trim().trim_end_matches('/');
    if !is_valid_http_url(base_url) {
        return domain_error_response(DomainError::InvalidInput(
            "base_url must start with http:// or https://".to_string(),
        ))
        .into_response();
    }

    let existing_overrides = match state.provider_config_repo.list_provider_configs().await {
        Ok(items) => items,
        Err(err) => return domain_error_response(err).into_response(),
    };
    let existing_key = existing_overrides
        .iter()
        .find(|rec| rec.provider == provider)
        .and_then(|rec| rec.api_key.clone());

    let trimmed_new_key = payload
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);

    let next_key = if payload.clear_api_key {
        None
    } else {
        trimmed_new_key.or(existing_key)
    };

    if !payload.clear_api_key {
        let env_ep = env_endpoint_for(&state.config, provider);
        if let Some(effective_key) = next_key.as_deref().or(env_ep.api_key.as_deref())
            && let Err(err) =
                verify_provider_credentials(&state.http_client, provider, base_url, effective_key)
                    .await
        {
            return domain_error_response(err).into_response();
        }
    }

    if let Err(err) = state
        .provider_config_repo
        .upsert_provider_config(provider, base_url, next_key.as_deref())
        .await
    {
        return domain_error_response(err).into_response();
    }

    let updated = match reload_providers(&state).await {
        Ok(items) => items,
        Err(err) => return domain_error_response(err).into_response(),
    };

    let status = build_status_list(&state.config, &updated)
        .into_iter()
        .find(|item| item.provider == provider);

    (StatusCode::OK, Json(status)).into_response()
}

/// Removes a SQLite override so the provider falls back to `.env` configuration immediately.
pub async fn reset_provider(
    State(state): State<AppState>,
    Path(raw_provider): Path<String>,
) -> impl IntoResponse {
    let Some(provider) = ProviderKind::parse(&raw_provider) else {
        return domain_error_response(DomainError::InvalidInput(format!(
            "unknown provider '{raw_provider}'"
        )))
        .into_response();
    };

    if let Err(err) = state
        .provider_config_repo
        .delete_provider_config(provider)
        .await
    {
        return domain_error_response(err).into_response();
    }

    let updated = match reload_providers(&state).await {
        Ok(items) => items,
        Err(err) => return domain_error_response(err).into_response(),
    };

    let status = build_status_list(&state.config, &updated)
        .into_iter()
        .find(|item| item.provider == provider);

    (StatusCode::OK, Json(status)).into_response()
}

/// Tests connectivity and credentials against an upstream provider using draft values or saved settings.
pub async fn test_provider(
    State(state): State<AppState>,
    Path(raw_provider): Path<String>,
    Json(payload): Json<TestProviderRequest>,
) -> impl IntoResponse {
    let Some(provider) = ProviderKind::parse(&raw_provider) else {
        return domain_error_response(DomainError::InvalidInput(format!(
            "unknown provider '{raw_provider}'"
        )))
        .into_response();
    };

    let overrides = match state.provider_config_repo.list_provider_configs().await {
        Ok(items) => items,
        Err(err) => return domain_error_response(err).into_response(),
    };
    let override_rec = overrides.iter().find(|rec| rec.provider == provider);
    let resolved = resolve_endpoint(env_endpoint_for(&state.config, provider), override_rec);

    let base_url = payload
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.trim_end_matches('/'))
        .unwrap_or(resolved.base_url.as_str());

    if !is_valid_http_url(base_url) {
        return domain_error_response(DomainError::InvalidInput(
            "base_url must start with http:// or https://".to_string(),
        ))
        .into_response();
    }

    let api_key = payload
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or(resolved.api_key.as_deref());

    let Some(key) = api_key else {
        return domain_error_response(DomainError::InvalidInput(
            "API key is required to test this provider".to_string(),
        ))
        .into_response();
    };

    let result = verify_provider_credentials(&state.http_client, provider, base_url, key).await;

    match result {
        Ok(detail) => (
            StatusCode::OK,
            Json(TestProviderResponse { ok: true, detail }),
        )
            .into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

async fn verify_provider_credentials(
    client: &reqwest::Client,
    provider: ProviderKind,
    base_url: &str,
    api_key: &str,
) -> Result<String, DomainError> {
    match provider {
        ProviderKind::Jellyfin => verify_jellyfin_credentials(client, base_url, api_key)
            .await
            .map(|name| match name {
                Some(server) => format!("Connected to {server}"),
                None => "Connected to Jellyfin".to_string(),
            }),
        ProviderKind::Tmdb => verify_tmdb_credentials(client, base_url, api_key).await,
        ProviderKind::Seerr => verify_seerr_credentials(client, base_url, api_key).await,
        ProviderKind::Radarr | ProviderKind::Sonarr => {
            verify_arr_credentials(client, provider.as_str(), base_url, api_key).await
        }
    }
}

struct FallbackDiscoveryProvider {
    primary: Arc<dyn DiscoveryProvider>,
    fallback: Arc<dyn DiscoveryProvider>,
}

fn should_fallback(err: &DomainError) -> bool {
    matches!(
        err,
        DomainError::Unauthorized { .. }
            | DomainError::Upstream { .. }
            | DomainError::NotConfigured(_)
    )
}

#[async_trait]
impl DiscoveryProvider for FallbackDiscoveryProvider {
    async fn trending(&self, page: u32) -> Result<Vec<CatalogItem>, DomainError> {
        match self.primary.trending(page).await {
            Ok(items) => Ok(items),
            Err(err) if should_fallback(&err) => {
                tracing::warn!(error = %err, "primary discovery failed, falling back to seerr");
                self.fallback.trending(page).await
            }
            Err(err) => Err(err),
        }
    }

    async fn discover(
        &self,
        feed: DiscoverFeed,
        page: u32,
    ) -> Result<Vec<CatalogItem>, DomainError> {
        match self.primary.discover(feed.clone(), page).await {
            Ok(items) => Ok(items),
            Err(err) if should_fallback(&err) => {
                tracing::warn!(error = %err, "primary discover failed, falling back to seerr");
                self.fallback.discover(feed, page).await
            }
            Err(err) => Err(err),
        }
    }

    async fn search(&self, query: &str, page: u32) -> Result<Vec<CatalogItem>, DomainError> {
        match self.primary.search(query, page).await {
            Ok(items) => Ok(items),
            Err(err) if should_fallback(&err) => {
                tracing::warn!(error = %err, "primary search failed, falling back to seerr");
                self.fallback.search(query, page).await
            }
            Err(err) => Err(err),
        }
    }

    async fn details(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
    ) -> Result<MediaDetails, DomainError> {
        match self.primary.details(media_type, tmdb_id).await {
            Ok(details) => Ok(details),
            Err(err) if should_fallback(&err) => {
                tracing::warn!(error = %err, "primary details failed, falling back to seerr");
                self.fallback.details(media_type, tmdb_id).await
            }
            Err(err) => Err(err),
        }
    }

    async fn recommendations(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
        page: u32,
    ) -> Result<Vec<CatalogItem>, DomainError> {
        match self.primary.recommendations(media_type, tmdb_id, page).await {
            Ok(items) => Ok(items),
            Err(err) if should_fallback(&err) => {
                tracing::warn!(error = %err, "primary recommendations failed, falling back to seerr");
                self.fallback.recommendations(media_type, tmdb_id, page).await
            }
            Err(err) => Err(err),
        }
    }
}

async fn verify_tmdb_credentials(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<String, DomainError> {
    let url = format!("{base_url}/configuration");
    let is_bearer = api_key.starts_with("eyJ") || api_key.contains('.');
    let request = if is_bearer {
        client.get(&url).bearer_auth(api_key)
    } else {
        client.get(&url).query(&[("api_key", api_key)])
    };

    let response = request.send().await.map_err(|err| DomainError::Upstream {
        service: "tmdb",
        message: err.to_string(),
    })?;

    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(DomainError::InvalidInput(
            "TMDB rejected the provided API key".to_string(),
        ));
    }
    if !status.is_success() {
        return Err(DomainError::Upstream {
            service: "tmdb",
            message: format!("HTTP {status} while verifying /configuration"),
        });
    }

    Ok("Connected to TMDB".to_string())
}

async fn verify_seerr_credentials(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<String, DomainError> {
    let url = format!("{base_url}/api/v1/request?take=1");
    let response = client
        .get(&url)
        .header("X-Api-Key", api_key)
        .send()
        .await
        .map_err(|err| DomainError::Upstream {
            service: "seerr",
            message: err.to_string(),
        })?;

    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(DomainError::InvalidInput(
            "Seerr rejected the provided API key".to_string(),
        ));
    }
    if !status.is_success() {
        return Err(DomainError::Upstream {
            service: "seerr",
            message: format!("HTTP {status} while verifying /api/v1/request"),
        });
    }

    Ok("Connected to Seerr".to_string())
}

async fn verify_arr_credentials(
    client: &reqwest::Client,
    service: &'static str,
    base_url: &str,
    api_key: &str,
) -> Result<String, DomainError> {
    let url = format!("{base_url}/api/v3/system/status");
    let response = client
        .get(&url)
        .header("X-Api-Key", api_key)
        .send()
        .await
        .map_err(|err| DomainError::Upstream {
            service,
            message: err.to_string(),
        })?;

    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(DomainError::InvalidInput(format!(
            "{service} rejected the provided API key"
        )));
    }
    if !status.is_success() {
        return Err(DomainError::Upstream {
            service,
            message: format!("HTTP {status} while verifying /api/v3/system/status"),
        });
    }

    let info = response.json::<ArrSystemStatus>().await.ok();
    match info.and_then(|item| item.version) {
        Some(version) => Ok(format!("Connected (v{version})")),
        None => Ok(format!("Connected to {service}")),
    }
}

/// Reports whether initial Jellyfin configuration is still required before login is possible.
pub async fn setup_status(State(state): State<AppState>) -> impl IntoResponse {
    let set = state.provider_set().await;
    (
        StatusCode::OK,
        Json(SetupStatusResponse {
            setup_required: set.jellyfin.api_key.is_none(),
            default_jellyfin_url: set.jellyfin.base_url,
        }),
    )
        .into_response()
}

/// Validates and stores initial Jellyfin URL and API key. Refuses requests once Jellyfin is configured.
pub async fn setup_jellyfin(
    State(state): State<AppState>,
    Json(payload): Json<SetupJellyfinRequest>,
) -> impl IntoResponse {
    if state.provider_set().await.jellyfin.api_key.is_some() {
        return domain_error_response(DomainError::Forbidden("setup already completed"))
            .into_response();
    }

    let base_url = payload.base_url.trim().trim_end_matches('/');
    if !is_valid_http_url(base_url) {
        return domain_error_response(DomainError::InvalidInput(
            "Jellyfin URL must start with http:// or https://".to_string(),
        ))
        .into_response();
    }

    let api_key = payload.api_key.trim();
    if api_key.is_empty() {
        return domain_error_response(DomainError::InvalidInput(
            "Jellyfin API key is required".to_string(),
        ))
        .into_response();
    }

    let server_name = match verify_jellyfin_credentials(&state.http_client, base_url, api_key).await
    {
        Ok(name) => name,
        Err(err) => return domain_error_response(err).into_response(),
    };

    if let Err(err) = state
        .provider_config_repo
        .upsert_provider_config(ProviderKind::Jellyfin, base_url, Some(api_key))
        .await
    {
        return domain_error_response(err).into_response();
    }

    if let Err(err) = reload_providers(&state).await {
        return domain_error_response(err).into_response();
    }

    (
        StatusCode::OK,
        Json(SetupJellyfinResponse {
            ok: true,
            server_name,
        }),
    )
        .into_response()
}

async fn verify_jellyfin_credentials(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<Option<String>, DomainError> {
    let url = format!("{base_url}/System/Info");
    let response = client
        .get(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
        .send()
        .await
        .map_err(|err| DomainError::Upstream {
            service: "jellyfin",
            message: err.to_string(),
        })?;

    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(DomainError::InvalidInput(
            "Jellyfin rejected the provided API key".to_string(),
        ));
    }
    if !status.is_success() {
        return Err(DomainError::Upstream {
            service: "jellyfin",
            message: format!("HTTP {status} while verifying /System/Info"),
        });
    }

    let info = response.json::<JellyfinSystemInfo>().await.ok();
    Ok(info.and_then(|item| item.server_name))
}

async fn reload_providers(state: &AppState) -> Result<Vec<ProviderConfigRecord>, DomainError> {
    let overrides = state.provider_config_repo.list_provider_configs().await?;
    let next_set = ProviderSet::build(&state.http_client, &state.config, &overrides);
    *state.providers.write().await = next_set;
    Ok(overrides)
}

fn resolve_endpoint(
    env_endpoint: &ServiceEndpoint,
    override_rec: Option<&ProviderConfigRecord>,
) -> ServiceEndpoint {
    match override_rec {
        Some(rec) => ServiceEndpoint {
            base_url: rec.base_url.clone(),
            api_key: rec.api_key.clone().or_else(|| env_endpoint.api_key.clone()),
        },
        None => env_endpoint.clone(),
    }
}

fn env_endpoint_for(config: &AppConfig, provider: ProviderKind) -> &ServiceEndpoint {
    match provider {
        ProviderKind::Jellyfin => &config.jellyfin,
        ProviderKind::Tmdb => &config.tmdb,
        ProviderKind::Seerr => &config.seerr,
        ProviderKind::Radarr => &config.radarr,
        ProviderKind::Sonarr => &config.sonarr,
    }
}

fn provider_meta(provider: ProviderKind) -> (&'static str, &'static str) {
    match provider {
        ProviderKind::Jellyfin => ("Jellyfin", "Media Server & Auth"),
        ProviderKind::Tmdb => ("TMDB", "Catalog Discovery"),
        ProviderKind::Seerr => ("Seerr", "Requests & Fallback Discovery"),
        ProviderKind::Radarr => ("Radarr", "Movie Automation"),
        ProviderKind::Sonarr => ("Sonarr", "Series Automation"),
    }
}

fn mask_key_hint(key: Option<&str>) -> Option<String> {
    let raw = key?.trim();
    if raw.is_empty() {
        return None;
    }
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 4 {
        return Some("••••".to_string());
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    Some(format!("••••{tail}"))
}

fn build_status_list(
    env_config: &AppConfig,
    overrides: &[ProviderConfigRecord],
) -> Vec<ProviderStatusResponse> {
    let map: HashMap<ProviderKind, &ProviderConfigRecord> =
        overrides.iter().map(|rec| (rec.provider, rec)).collect();

    ProviderKind::ALL
        .into_iter()
        .map(|provider| {
            let env_ep = env_endpoint_for(env_config, provider);
            let override_rec = map.get(&provider).copied();
            let resolved = resolve_endpoint(env_ep, override_rec);
            let (label, role) = provider_meta(provider);

            let source = if override_rec.is_some() {
                ProviderConfigSource::Database
            } else if env_ep.api_key.is_some() {
                ProviderConfigSource::Env
            } else {
                ProviderConfigSource::None
            };

            ProviderStatusResponse {
                provider,
                label,
                role,
                base_url: resolved.base_url,
                has_api_key: resolved.api_key.is_some(),
                api_key_hint: mask_key_hint(resolved.api_key.as_deref()),
                source,
                updated_at: override_rec.map(|rec| rec.updated_at.clone()),
            }
        })
        .collect()
}

fn is_valid_http_url(value: &str) -> bool {
    (value.starts_with("http://") || value.starts_with("https://"))
        && !value.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_api_keys_without_exposing_secrets() {
        assert_eq!(mask_key_hint(None), None);
        assert_eq!(mask_key_hint(Some("1234")), Some("••••".to_string()));
        assert_eq!(
            mask_key_hint(Some("abcdef123456")),
            Some("••••3456".to_string())
        );
    }

    #[test]
    fn validates_http_urls() {
        assert!(is_valid_http_url("http://radarr:7878"));
        assert!(is_valid_http_url("https://api.themoviedb.org/3"));
        assert!(!is_valid_http_url("ftp://example.com"));
        assert!(!is_valid_http_url("http://bad url"));
    }
}
