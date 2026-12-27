use axum::{
    Json,
    extract::{Extension, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::{
    AppState,
    api::{auth::invalidate_session_response, domain_error_response},
};
use domain::{
    auth::AuthSession,
    errors::DomainError,
    media::{MediaKey, MediaType},
};

/// Optional season filter accepted by `GET /api/v1/series/{tmdb_id}/episodes`.
#[derive(Debug, Default, Deserialize)]
pub struct SeriesEpisodesQuery {
    pub season: Option<i32>,
}

/// Season summary returned for the series detail side tab.
#[derive(Debug, Clone, Serialize)]
pub struct SeasonSummary {
    pub season_number: i32,
    pub name: String,
    pub episode_count: usize,
}

/// Episode entry returned for the series detail side tab.
#[derive(Debug, Clone, Serialize)]
pub struct SeriesEpisodeItem {
    pub id: String,
    pub season_number: i32,
    pub episode_number: i32,
    pub name: String,
    pub duration_seconds: Option<f64>,
    pub playable: bool,
    pub played: bool,
    pub resume_seconds: Option<f64>,
}

/// Combined seasons list and episodes for the selected season.
#[derive(Debug, Clone, Serialize)]
pub struct SeriesEpisodesResponse {
    pub source: &'static str,
    pub seasons: Vec<SeasonSummary>,
    pub selected_season: i32,
    pub episodes: Vec<SeriesEpisodeItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinEpisodesEnvelope {
    #[serde(default)]
    items: Vec<JellyfinEpisode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinEpisode {
    id: String,
    name: Option<String>,
    parent_index_number: Option<i32>,
    index_number: Option<i32>,
    run_time_ticks: Option<i64>,
    user_data: Option<JellyfinEpisodeUserData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinEpisodeUserData {
    #[serde(default)]
    played: bool,
    playback_position_ticks: Option<i64>,
}

#[derive(Deserialize)]
struct TmdbShowDetails {
    #[serde(default)]
    seasons: Vec<TmdbSeasonMeta>,
}

#[derive(Deserialize)]
struct TmdbSeasonMeta {
    season_number: i32,
    name: Option<String>,
    #[serde(default)]
    episode_count: usize,
}

#[derive(Deserialize)]
struct TmdbSeasonDetails {
    #[serde(default)]
    episodes: Vec<TmdbEpisode>,
}

#[derive(Deserialize)]
struct TmdbEpisode {
    id: i64,
    season_number: i32,
    episode_number: i32,
    name: Option<String>,
    runtime: Option<i32>,
}

/// Lists available seasons and episodes for a series from Jellyfin when local, falling back to TMDB.
pub async fn get_series_episodes(
    State(state): State<AppState>,
    Extension(session): Extension<AuthSession>,
    headers: HeaderMap,
    Path(tmdb_id): Path<i64>,
    Query(query): Query<SeriesEpisodesQuery>,
) -> impl IntoResponse {
    if tmdb_id <= 0 {
        return domain_error_response(DomainError::InvalidInput("invalid tmdb_id".to_string()))
            .into_response();
    }

    let key = MediaKey {
        tmdb_id,
        media_type: MediaType::Series,
    };
    let jellyfin_id = state
        .index_repo
        .list_by_keys(&[key])
        .await
        .ok()
        .and_then(|rows| rows.into_iter().next())
        .and_then(|row| row.jellyfin_id);

    let set = state.provider_set().await;

    if let Some(jf_id) = jellyfin_id {
        match fetch_jellyfin_season_episodes(&state.http_client, &set.jellyfin.base_url, &session, set.jellyfin.api_key.as_deref(), &jf_id, query.season).await {
            Ok(resp) if !resp.seasons.is_empty() => {
                return (StatusCode::OK, Json(resp)).into_response();
            }
            Ok(_) => {}
            Err(DomainError::Unauthorized {
                service: "jellyfin",
            }) if session.provider_access_token.is_some() => {
                return invalidate_session_response(&state, &headers, &session.id).await;
            }
            Err(err) => {
                tracing::warn!(error = %err, tmdb_id, "failed to fetch jellyfin episodes, trying TMDB");
            }
        }
    }

    if let Some(api_key) = set.tmdb.api_key.as_deref() {
        match fetch_tmdb_season_episodes(&state.http_client, &set.tmdb.base_url, api_key, tmdb_id, query.season).await {
            Ok(resp) => return (StatusCode::OK, Json(resp)).into_response(),
            Err(err) => return domain_error_response(err).into_response(),
        }
    }

    (
        StatusCode::OK,
        Json(SeriesEpisodesResponse {
            source: "none",
            seasons: Vec::new(),
            selected_season: query.season.unwrap_or(1),
            episodes: Vec::new(),
        }),
    )
        .into_response()
}

async fn fetch_jellyfin_season_episodes(
    client: &reqwest::Client,
    base_url: &str,
    session: &AuthSession,
    api_key: Option<&str>,
    series_id: &str,
    requested_season: Option<i32>,
) -> Result<SeriesEpisodesResponse, DomainError> {
    let token = session
        .provider_access_token
        .as_deref()
        .or(api_key)
        .ok_or(DomainError::NotConfigured("jellyfin"))?;

    let url = if session.provider_access_token.is_some() {
        format!(
            "{base_url}/Shows/{series_id}/Episodes?UserId={}&Fields=Overview",
            session.user.external_user_id
        )
    } else {
        format!("{base_url}/Shows/{series_id}/Episodes?Fields=Overview")
    };

    let response = client
        .get(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{token}""#))
        .send()
        .await
        .map_err(|err| DomainError::Upstream {
            service: "jellyfin",
            message: err.to_string(),
        })?;

    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(DomainError::Unauthorized { service: "jellyfin" });
    }
    if !response.status().is_success() {
        return Err(DomainError::Upstream {
            service: "jellyfin",
            message: format!("HTTP {}", response.status()),
        });
    }

    let envelope: JellyfinEpisodesEnvelope =
        response.json().await.map_err(|err| DomainError::Upstream {
            service: "jellyfin",
            message: err.to_string(),
        })?;

    let mut season_numbers = BTreeSet::new();
    for ep in &envelope.items {
        season_numbers.insert(ep.parent_index_number.unwrap_or(1));
    }

    let seasons: Vec<SeasonSummary> = season_numbers
        .iter()
        .map(|&num| {
            let count = envelope
                .items
                .iter()
                .filter(|ep| ep.parent_index_number.unwrap_or(1) == num)
                .count();
            SeasonSummary {
                season_number: num,
                name: if num == 0 {
                    "Specials".to_string()
                } else {
                    format!("Season {num}")
                },
                episode_count: count,
            }
        })
        .collect();

    let selected_season = requested_season
        .filter(|num| season_numbers.contains(num))
        .or_else(|| season_numbers.iter().copied().find(|&n| n > 0))
        .or_else(|| season_numbers.iter().copied().next())
        .unwrap_or(1);

    let episodes: Vec<SeriesEpisodeItem> = envelope
        .items
        .into_iter()
        .filter(|ep| ep.parent_index_number.unwrap_or(1) == selected_season)
        .map(|ep| {
            let duration_seconds = ep.run_time_ticks.map(|t| t as f64 / 10_000_000.0);
            let (played, resume_seconds) = match ep.user_data {
                Some(data) => {
                    let resume = data
                        .playback_position_ticks
                        .map(|t| t as f64 / 10_000_000.0)
                        .filter(|&s| s > 5.0);
                    (data.played, resume)
                }
                None => (false, None),
            };
            SeriesEpisodeItem {
                id: ep.id,
                season_number: ep.parent_index_number.unwrap_or(selected_season),
                episode_number: ep.index_number.unwrap_or(0),
                name: ep.name.unwrap_or_else(|| "Episode".to_string()),
                duration_seconds,
                playable: true,
                played,
                resume_seconds,
            }
        })
        .collect();

    Ok(SeriesEpisodesResponse {
        source: "jellyfin",
        seasons,
        selected_season,
        episodes,
    })
}

async fn fetch_tmdb_season_episodes(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
    tmdb_id: i64,
    requested_season: Option<i32>,
) -> Result<SeriesEpisodesResponse, DomainError> {
    let is_bearer = api_key.starts_with("eyJ") || api_key.contains('.');
    let show_url = format!("{base_url}/tv/{tmdb_id}");
    let req = if is_bearer {
        client.get(&show_url).bearer_auth(api_key)
    } else {
        client.get(&show_url).query(&[("api_key", api_key)])
    };

    let response = req.send().await.map_err(|err| DomainError::Upstream {
        service: "tmdb",
        message: err.to_string(),
    })?;
    if !response.status().is_success() {
        return Err(DomainError::Upstream {
            service: "tmdb",
            message: format!("HTTP {}", response.status()),
        });
    }

    let show: TmdbShowDetails = response.json().await.map_err(|err| DomainError::Upstream {
        service: "tmdb",
        message: err.to_string(),
    })?;

    let regular_exists = show.seasons.iter().any(|s| s.season_number > 0 && s.episode_count > 0);
    let seasons: Vec<SeasonSummary> = show
        .seasons
        .into_iter()
        .filter(|s| s.episode_count > 0 && (!regular_exists || s.season_number > 0))
        .map(|s| SeasonSummary {
            season_number: s.season_number,
            name: s.name.unwrap_or_else(|| format!("Season {}", s.season_number)),
            episode_count: s.episode_count,
        })
        .collect();

    let Some(first) = seasons.first() else {
        return Ok(SeriesEpisodesResponse {
            source: "tmdb",
            seasons,
            selected_season: requested_season.unwrap_or(1),
            episodes: Vec::new(),
        });
    };

    let selected_season = requested_season
        .filter(|num| seasons.iter().any(|s| s.season_number == *num))
        .unwrap_or(first.season_number);

    let season_url = format!("{base_url}/tv/{tmdb_id}/season/{selected_season}");
    let req = if is_bearer {
        client.get(&season_url).bearer_auth(api_key)
    } else {
        client.get(&season_url).query(&[("api_key", api_key)])
    };

    let response = req.send().await.map_err(|err| DomainError::Upstream {
        service: "tmdb",
        message: err.to_string(),
    })?;
    if !response.status().is_success() {
        return Err(DomainError::Upstream {
            service: "tmdb",
            message: format!("HTTP {}", response.status()),
        });
    }

    let season: TmdbSeasonDetails =
        response.json().await.map_err(|err| DomainError::Upstream {
            service: "tmdb",
            message: err.to_string(),
        })?;

    let episodes = season
        .episodes
        .into_iter()
        .map(|ep| SeriesEpisodeItem {
            id: ep.id.to_string(),
            season_number: ep.season_number,
            episode_number: ep.episode_number,
            name: ep.name.unwrap_or_else(|| format!("Episode {}", ep.episode_number)),
            duration_seconds: ep.runtime.map(|m| f64::from(m) * 60.0),
            playable: false,
            played: false,
            resume_seconds: None,
        })
        .collect();

    Ok(SeriesEpisodesResponse {
        source: "tmdb",
        seasons,
        selected_season,
        episodes,
    })
}
