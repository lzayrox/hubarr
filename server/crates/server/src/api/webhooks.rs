use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::AppState;
use application::sync_jellyfin::sync_jellyfin_library;
use domain::media::{MediaType, ReconciliationEvent};

/// Optional query token accepted for webhook callers that cannot set custom headers.
#[derive(Debug, Default, Deserialize)]
pub struct WebhookQuery {
    pub token: Option<String>,
}

/// Standard acknowledgement payload returned by webhook endpoints.
#[derive(Debug, Serialize)]
pub struct WebhookAck {
    pub ok: bool,
    pub event: String,
}

/// Subset of fields sent by Radarr and Sonarr webhook notifications.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrWebhookPayload {
    pub event_type: String,
    pub movie: Option<ArrWebhookMovie>,
    pub movie_file: Option<ArrWebhookFile>,
    pub series: Option<ArrWebhookSeries>,
    pub episode_file: Option<ArrWebhookFile>,
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrWebhookMovie {
    pub tmdb_id: Option<i64>,
    pub title: Option<String>,
    pub folder_path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrWebhookSeries {
    pub tmdb_id: Option<i64>,
    pub title: Option<String>,
    pub path: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArrWebhookFile {
    pub path: Option<String>,
}

/// Subset of fields sent by the Jellyfin Webhook plugin.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct JellyfinWebhookPayload {
    pub notification_type: Option<String>,
    pub name: Option<String>,
    pub item_type: Option<String>,
    #[serde(rename = "Provider_tmdb")]
    pub provider_tmdb: Option<String>,
}

/// Receives real-time notifications from Radarr and Sonarr (`POST /webhooks/arr`).
pub async fn arr_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WebhookQuery>,
    Json(payload): Json<ArrWebhookPayload>,
) -> impl IntoResponse {
    if !is_authorized(state.config.webhook_secret.as_deref(), &headers, &query) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    let event_type = payload.event_type.trim().to_string();
    let (tmdb_id, media_type, title, raw_path) = extract_arr_context(&payload);

    let detail = payload
        .message
        .clone()
        .or(title.clone())
        .unwrap_or_else(|| format!("*arr event {event_type}"));

    let event = ReconciliationEvent {
        tmdb_id,
        media_type,
        event_type: format!("arr_{}", event_type.to_lowercase()),
        detail,
    };

    if let Err(err) = state.index_repo.record_event(&event).await {
        tracing::warn!(error = %err, event_type = %event_type, "failed to persist *arr webhook event");
    }

    if event_type.eq_ignore_ascii_case("Download")
        && let Some(raw_path) = raw_path
    {
        let jellyfin_path = arr_path_to_jellyfin_path(Path::new(&raw_path));
        let media_server = state.provider_set().await.media_server;
        tokio::spawn(async move {
            if let Err(err) = media_server.refresh_paths(&[jellyfin_path]).await {
                tracing::warn!(error = %err, "failed to refresh jellyfin after *arr download");
            }
        });
    }

    (
        StatusCode::OK,
        Json(WebhookAck {
            ok: true,
            event: event_type,
        }),
    )
        .into_response()
}

/// Receives real-time notifications from Jellyfin (`POST /webhooks/jellyfin`).
pub async fn jellyfin_webhook(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<WebhookQuery>,
    Json(payload): Json<JellyfinWebhookPayload>,
) -> impl IntoResponse {
    if !is_authorized(state.config.webhook_secret.as_deref(), &headers, &query) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    let event_type = payload
        .notification_type
        .clone()
        .unwrap_or_else(|| "unknown".to_string());
    let media_type = payload.item_type.as_deref().and_then(|t| match t {
        "Movie" => Some(MediaType::Movie),
        "Series" => Some(MediaType::Series),
        _ => None,
    });
    let tmdb_id = payload
        .provider_tmdb
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok());

    let detail = payload
        .name
        .clone()
        .unwrap_or_else(|| format!("jellyfin event {event_type}"));

    let event = ReconciliationEvent {
        tmdb_id,
        media_type,
        event_type: format!("jellyfin_{}", event_type.to_lowercase()),
        detail,
    };

    if let Err(err) = state.index_repo.record_event(&event).await {
        tracing::warn!(error = %err, event_type = %event_type, "failed to persist jellyfin webhook event");
    }

    if should_resync_jellyfin(&event_type) {
        let sync_state = state.clone();
        tokio::spawn(async move {
            let media_server = sync_state.provider_set().await.media_server;
            match sync_jellyfin_library(
                media_server.as_ref(),
                sync_state.index_repo.as_ref(),
            )
            .await
            {
                Ok(report) => {
                    tracing::info!(?report, "jellyfin webhook triggered sync completed");
                }
                Err(err) => {
                    tracing::warn!(error = %err, "jellyfin webhook triggered sync failed");
                }
            }
        });
    }

    (
        StatusCode::OK,
        Json(WebhookAck {
            ok: true,
            event: event_type,
        }),
    )
        .into_response()
}

fn is_authorized(expected: Option<&str>, headers: &HeaderMap, query: &WebhookQuery) -> bool {
    let Some(secret) = expected else {
        return true;
    };

    let header_match = headers
        .get("x-hubarr-secret")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v == secret);
    let query_match = query.token.as_deref().is_some_and(|v| v == secret);

    header_match || query_match
}

fn extract_arr_context(
    payload: &ArrWebhookPayload,
) -> (Option<i64>, Option<MediaType>, Option<String>, Option<String>) {
    if let Some(movie) = &payload.movie {
        let path = payload
            .movie_file
            .as_ref()
            .and_then(|f| f.path.clone())
            .or_else(|| movie.folder_path.clone());
        return (movie.tmdb_id, Some(MediaType::Movie), movie.title.clone(), path);
    }

    if let Some(series) = &payload.series {
        let path = payload
            .episode_file
            .as_ref()
            .and_then(|f| f.path.clone())
            .or_else(|| series.path.clone());
        return (
            series.tmdb_id,
            Some(MediaType::Series),
            series.title.clone(),
            path,
        );
    }

    (None, None, None, None)
}

fn arr_path_to_jellyfin_path(path: &Path) -> PathBuf {
    if let Ok(rel) = path.strip_prefix("/data/media") {
        Path::new("/media").join(rel)
    } else {
        path.to_path_buf()
    }
}

fn should_resync_jellyfin(event_type: &str) -> bool {
    event_type.eq_ignore_ascii_case("ItemAdded")
        || event_type.eq_ignore_ascii_case("ItemDeleted")
        || event_type.eq_ignore_ascii_case("ItemRemoved")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_arr_media_paths_to_jellyfin_container_paths() {
        assert_eq!(
            arr_path_to_jellyfin_path(Path::new("/data/media/movies/Dune.mkv")),
            PathBuf::from("/media/movies/Dune.mkv")
        );
        assert_eq!(
            arr_path_to_jellyfin_path(Path::new("/media/movies/Dune.mkv")),
            PathBuf::from("/media/movies/Dune.mkv")
        );
    }

    #[test]
    fn authorizes_only_matching_secret_when_configured() {
        let mut headers = HeaderMap::new();
        assert!(is_authorized(None, &headers, &WebhookQuery::default()));
        assert!(!is_authorized(
            Some("secret"),
            &headers,
            &WebhookQuery::default()
        ));

        headers.insert("x-hubarr-secret", "secret".parse().unwrap());
        assert!(is_authorized(
            Some("secret"),
            &headers,
            &WebhookQuery::default()
        ));

        let empty_headers = HeaderMap::new();
        let query = WebhookQuery {
            token: Some("secret".to_string()),
        };
        assert!(is_authorized(Some("secret"), &empty_headers, &query));
    }

    #[test]
    fn recognizes_jellyfin_resync_events() {
        assert!(should_resync_jellyfin("ItemAdded"));
        assert!(should_resync_jellyfin("itemdeleted"));
        assert!(should_resync_jellyfin("ItemRemoved"));
        assert!(!should_resync_jellyfin("PlaybackStart"));
    }
}
