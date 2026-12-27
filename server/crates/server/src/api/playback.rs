use axum::{
    Json,
    body::Body,
    extract::{Extension, Path, Query, RawQuery, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{
    AppState,
    api::{auth::invalidate_session_response, domain_error_response},
};
use domain::{auth::AuthSession, errors::DomainError, media::MediaType};

const DEVICE_ID: &str = "hubarr";
const DEFAULT_MAX_BITRATE: u64 = 120_000_000;

/// Optional query overrides accepted by `GET /api/v1/playback/{jellyfin_id}`.
#[derive(Debug, Default, Deserialize)]
pub struct PlaybackInfoQuery {
    pub episode_id: Option<String>,
    pub audio_stream_index: Option<i32>,
    pub max_bitrate: Option<u64>,
}

/// Track descriptor returned for audio streams in playback metadata.
#[derive(Debug, Clone, Serialize)]
pub struct AudioTrack {
    pub index: i32,
    pub language: Option<String>,
    pub title: Option<String>,
    pub codec: Option<String>,
    pub channels: Option<i32>,
    pub is_default: bool,
}

/// Track descriptor returned for subtitle streams in playback metadata.
#[derive(Debug, Clone, Serialize)]
pub struct SubtitleTrack {
    pub index: i32,
    pub language: Option<String>,
    pub title: Option<String>,
    pub codec: Option<String>,
    pub is_default: bool,
    pub is_text: bool,
}

/// Compact episode descriptor returned for series episode pickers.
#[derive(Debug, Clone, Serialize)]
pub struct EpisodeDescriptor {
    pub id: String,
    pub name: Option<String>,
    pub season_number: Option<i32>,
    pub episode_number: Option<i32>,
    pub duration_seconds: Option<f64>,
}

/// Playback session metadata consumed by web (`hls.js`) and desktop (`mpv`) players.
#[derive(Debug, Clone, Serialize)]
pub struct PlaybackInfoResponse {
    pub jellyfin_id: String,
    pub series_id: Option<String>,
    pub next_episode_id: Option<String>,
    pub episodes: Vec<EpisodeDescriptor>,
    pub play_session_id: String,
    pub media_source_id: String,
    pub title: Option<String>,
    pub duration_seconds: Option<f64>,
    pub resume_seconds: Option<f64>,
    pub mode: &'static str,
    pub hls_url: String,
    pub direct_url: String,
    pub selected_audio_index: Option<i32>,
    pub max_bitrate: u64,
    pub audio_tracks: Vec<AudioTrack>,
    pub subtitle_tracks: Vec<SubtitleTrack>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinItemsEnvelope {
    #[serde(default)]
    items: Vec<JellyfinItemDetails>,
}

/// Playback progress event type forwarded to Jellyfin session reporting.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackProgressEvent {
    Started,
    Progress,
    Stopped,
}

/// Payload accepted by `POST /api/v1/playback/progress`.
#[derive(Debug, Deserialize)]
pub struct PlaybackProgressRequest {
    pub item_id: String,
    pub media_source_id: String,
    pub play_session_id: String,
    pub position_seconds: f64,
    #[serde(default)]
    pub is_paused: bool,
    pub event: PlaybackProgressEvent,
}

/// Continue Watching entry returned by `GET /api/v1/playback/resume`.
#[derive(Debug, Clone, Serialize)]
pub struct ResumeItemResponse {
    pub jellyfin_id: String,
    pub series_id: Option<String>,
    pub episode_id: Option<String>,
    pub tmdb_id: Option<i64>,
    pub media_type: MediaType,
    pub title: String,
    pub release_year: Option<i32>,
    pub poster_jellyfin_id: String,
    pub position_seconds: f64,
    pub duration_seconds: Option<f64>,
    pub progress_percent: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinUserData {
    playback_position_ticks: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinProviderIds {
    tmdb: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinItemDetails {
    id: String,
    name: Option<String>,
    series_id: Option<String>,
    series_name: Option<String>,
    production_year: Option<i32>,
    #[serde(rename = "Type")]
    item_type: Option<String>,
    parent_index_number: Option<i32>,
    index_number: Option<i32>,
    #[serde(default)]
    media_sources: Vec<JellyfinMediaSource>,
    run_time_ticks: Option<i64>,
    user_data: Option<JellyfinUserData>,
    #[serde(default)]
    provider_ids: JellyfinProviderIds,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinMediaSource {
    id: Option<String>,
    run_time_ticks: Option<i64>,
    #[serde(default)]
    media_streams: Vec<JellyfinMediaStream>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinMediaStream {
    index: i32,
    #[serde(rename = "Type")]
    stream_type: Option<String>,
    language: Option<String>,
    display_title: Option<String>,
    title: Option<String>,
    codec: Option<String>,
    channels: Option<i32>,
    #[serde(default)]
    is_default: bool,
    #[serde(default)]
    is_text_subtitle_stream: bool,
}

async fn fetch_jellyfin_items(
    client: &reqwest::Client,
    url: &str,
    api_key: &str,
) -> Result<Vec<JellyfinItemDetails>, DomainError> {
    let response = client
        .get(url)
        .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
        .send()
        .await
        .map_err(|err| DomainError::Upstream {
            service: "jellyfin",
            message: err.to_string(),
        })?;

    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err(DomainError::Unauthorized { service: "jellyfin" });
    }
    if status == StatusCode::FORBIDDEN {
        return Err(DomainError::Forbidden("jellyfin access denied"));
    }
    if status == StatusCode::NOT_FOUND {
        return Err(DomainError::NotFound(format!("jellyfin resource at {url}")));
    }
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let msg = if body.is_empty() {
            format!("HTTP {status}")
        } else {
            format!("HTTP {status}: {body}")
        };
        return Err(DomainError::Upstream {
            service: "jellyfin",
            message: msg,
        });
    }

    let envelope: JellyfinItemsEnvelope =
        response.json().await.map_err(|err| DomainError::Upstream {
            service: "jellyfin",
            message: err.to_string(),
        })?;

    Ok(envelope.items)
}

fn to_episode_descriptor(ep: &JellyfinItemDetails) -> EpisodeDescriptor {
    EpisodeDescriptor {
        id: ep.id.clone(),
        name: ep.name.clone(),
        season_number: ep.parent_index_number,
        episode_number: ep.index_number,
        duration_seconds: ep.run_time_ticks.map(|ticks| ticks as f64 / 10_000_000.0),
    }
}

fn format_episode_title(series_name: &str, ep: &JellyfinItemDetails) -> String {
    let ep_code = match (ep.parent_index_number, ep.index_number) {
        (Some(s), Some(e)) => format!("S{s:02}E{e:02}"),
        _ => String::new(),
    };
    let ep_name = ep.name.clone().unwrap_or_default();
    [series_name.to_string(), ep_code, ep_name]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn find_next_episode_id(episodes: &[JellyfinItemDetails], current_id: &str) -> Option<String> {
    let pos = episodes.iter().position(|ep| ep.id == current_id)?;
    episodes.get(pos + 1).map(|ep| ep.id.clone())
}

/// Returns proxied HLS/direct playback URLs and stream tracks for a Jellyfin item.
/// When given a Series ID, automatically resolves the requested or first playable episode.
pub async fn get_playback_info(
    State(state): State<AppState>,
    Extension(session): Extension<AuthSession>,
    headers: HeaderMap,
    Path(jellyfin_id): Path<String>,
    Query(query): Query<PlaybackInfoQuery>,
) -> impl IntoResponse {
    if !is_safe_id(&jellyfin_id) {
        return domain_error_response(DomainError::InvalidInput("invalid jellyfin_id".to_string()))
            .into_response();
    }
    if let Some(ref ep_id) = query.episode_id
        && !is_safe_id(ep_id)
    {
        return domain_error_response(DomainError::InvalidInput("invalid episode_id".to_string()))
            .into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let api_key = match session
        .provider_access_token
        .as_deref()
        .or(jellyfin.api_key.as_deref())
    {
        Some(k) => k,
        None => {
            return domain_error_response(DomainError::NotConfigured("jellyfin")).into_response();
        }
    };
    let user_scope = if session.provider_access_token.is_some()
        && is_safe_id(&session.user.external_user_id)
    {
        Some(session.user.external_user_id.as_str())
    } else {
        None
    };

    let item_url = match user_scope {
        Some(user_id) => format!(
            "{}/Users/{user_id}/Items?Ids={jellyfin_id}&Fields=MediaSources",
            jellyfin.base_url
        ),
        None => format!(
            "{}/Items?Ids={jellyfin_id}&Fields=MediaSources",
            jellyfin.base_url
        ),
    };

    let mut item = match fetch_jellyfin_items(&state.http_client, &item_url, api_key).await {
        Ok(mut items) if !items.is_empty() => items.remove(0),
        Ok(_) => {
            return domain_error_response(DomainError::NotFound(format!(
                "jellyfin item {jellyfin_id}"
            )))
            .into_response();
        }
        Err(DomainError::Unauthorized {
            service: "jellyfin",
        }) if session.provider_access_token.is_some() => {
            return invalidate_session_response(&state, &headers, &session.id).await;
        }
        Err(err) => return domain_error_response(err).into_response(),
    };

    let mut resolved_title = item.name.clone();
    let mut series_id = item.series_id.clone();
    let mut next_episode_id = None;
    let mut episode_list = Vec::new();

    if item.item_type.as_deref() == Some("Series") {
        let series_name = item.name.clone().unwrap_or_default();
        let current_series_id = item.id.clone();
        series_id = Some(current_series_id.clone());
        let episodes_url = match user_scope {
            Some(user_id) => format!(
                "{}/Shows/{current_series_id}/Episodes?UserId={user_id}&Fields=MediaSources",
                jellyfin.base_url
            ),
            None => format!(
                "{}/Shows/{current_series_id}/Episodes?Fields=MediaSources",
                jellyfin.base_url
            ),
        };

        match fetch_jellyfin_items(&state.http_client, &episodes_url, api_key).await {
            Ok(mut episodes) if !episodes.is_empty() => {
                episode_list = episodes.iter().map(to_episode_descriptor).collect();
                let target_index = query
                    .episode_id
                    .as_deref()
                    .and_then(|target| episodes.iter().position(|ep| ep.id == target))
                    .unwrap_or(0);
                next_episode_id = episodes.get(target_index + 1).map(|ep| ep.id.clone());
                let ep = episodes.remove(target_index);
                resolved_title = Some(format_episode_title(&series_name, &ep));
                item = ep;
            }
            Ok(_) => {
                return domain_error_response(DomainError::NotFound(format!(
                    "no episodes found for series {jellyfin_id}"
                )))
                .into_response();
            }
            Err(DomainError::Unauthorized {
                service: "jellyfin",
            }) if session.provider_access_token.is_some() => {
                return invalidate_session_response(&state, &headers, &session.id).await;
            }
            Err(err) => return domain_error_response(err).into_response(),
        }
    } else if item.item_type.as_deref() == Some("Episode")
        && let Some(parent_series_id) = item.series_id.clone()
    {
        let series_name = item.series_name.clone().unwrap_or_default();
        resolved_title = Some(format_episode_title(&series_name, &item));
        let episodes_url = format!(
            "{}/Shows/{parent_series_id}/Episodes?Fields=Overview",
            jellyfin.base_url
        );
        if let Ok(episodes) = fetch_jellyfin_items(&state.http_client, &episodes_url, api_key).await
        {
            episode_list = episodes.iter().map(to_episode_descriptor).collect();
            next_episode_id = find_next_episode_id(&episodes, &item.id);
        }
    }

    let playable_id = item.id.clone();
    let source = item.media_sources.into_iter().next();
    let media_source_id = source
        .as_ref()
        .and_then(|s| s.id.clone())
        .unwrap_or_else(|| playable_id.clone());

    let duration_ticks = source
        .as_ref()
        .and_then(|s| s.run_time_ticks)
        .or(item.run_time_ticks);
    let duration_seconds = duration_ticks.map(|ticks| ticks as f64 / 10_000_000.0);
    let resume_seconds = item
        .user_data
        .as_ref()
        .and_then(|u| u.playback_position_ticks)
        .map(|ticks| ticks as f64 / 10_000_000.0)
        .filter(|&secs| {
            secs > 5.0
                && match duration_seconds {
                    Some(dur) if dur > 30.0 => secs < dur - 10.0,
                    _ => true,
                }
        });

    let mut audio_tracks = Vec::new();
    let mut subtitle_tracks = Vec::new();

    if let Some(src) = source {
        for stream in src.media_streams {
            match stream.stream_type.as_deref() {
                Some("Audio") => audio_tracks.push(AudioTrack {
                    index: stream.index,
                    language: stream.language,
                    title: stream.display_title.or(stream.title),
                    codec: stream.codec,
                    channels: stream.channels,
                    is_default: stream.is_default,
                }),
                Some("Subtitle") => subtitle_tracks.push(SubtitleTrack {
                    index: stream.index,
                    language: stream.language,
                    title: stream.display_title.or(stream.title),
                    codec: stream.codec,
                    is_default: stream.is_default,
                    is_text: stream.is_text_subtitle_stream,
                }),
                _ => {}
            }
        }
    }

    let selected_audio_index = query
        .audio_stream_index
        .filter(|idx| audio_tracks.iter().any(|track| track.index == *idx))
        .or_else(|| {
            audio_tracks
                .iter()
                .find(|track| track.is_default)
                .map(|track| track.index)
        })
        .or_else(|| audio_tracks.first().map(|track| track.index));

    let max_bitrate = query
        .max_bitrate
        .filter(|b| *b >= 500_000)
        .unwrap_or(DEFAULT_MAX_BITRATE);

    let audio_param = selected_audio_index
        .map(|idx| format!("&AudioStreamIndex={idx}"))
        .unwrap_or_default();

    let play_session_id = generate_session_id();
    let hls_url = format!(
        "/api/v1/stream/jellyfin/{playable_id}/master.m3u8?MediaSourceId={media_source_id}&PlaySessionId={play_session_id}&DeviceId={DEVICE_ID}&VideoCodec=hevc,h264&AudioCodec=aac&TranscodingMaxAudioChannels=2&SegmentContainer=mp4&MinSegments=1&BreakOnNonKeyFrames=true&VideoBitRate={max_bitrate}&AudioBitRate=256000&MaxStreamingBitrate={max_bitrate}&AllowVideoStreamCopy=true&AllowAudioStreamCopy=true{audio_param}"
    );
    let direct_url = format!(
        "/api/v1/stream/jellyfin/{playable_id}/direct?MediaSourceId={media_source_id}&PlaySessionId={play_session_id}&DeviceId={DEVICE_ID}{audio_param}"
    );

    (
        StatusCode::OK,
        Json(PlaybackInfoResponse {
            jellyfin_id: playable_id,
            series_id,
            next_episode_id,
            episodes: episode_list,
            play_session_id,
            media_source_id,
            title: resolved_title,
            duration_seconds,
            resume_seconds,
            mode: "hls",
            hls_url,
            direct_url,
            selected_audio_index,
            max_bitrate,
            audio_tracks,
            subtitle_tracks,
        }),
    )
        .into_response()
}

/// Streams HLS playlists (rewriting internal URLs), HLS segments, or direct video from Jellyfin.
pub async fn proxy_jellyfin_stream(
    State(state): State<AppState>,
    Path((jellyfin_id, subpath)): Path<(String, String)>,
    RawQuery(raw_query): RawQuery,
    req_headers: HeaderMap,
) -> impl IntoResponse {
    if !is_safe_id(&jellyfin_id) || !is_safe_subpath(&subpath) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let api_key = match jellyfin.api_key.as_deref() {
        Some(k) => k,
        None => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };

    let media_token = raw_query.as_deref().and_then(extract_query_token);
    let clean_query = raw_query
        .as_deref()
        .map(strip_sensitive_query)
        .unwrap_or_default();

    let upstream_path = if subpath == "direct" {
        let sep = if clean_query.is_empty() { "" } else { "&" };
        format!("stream?static=true{sep}{clean_query}")
    } else if clean_query.is_empty() {
        subpath.clone()
    } else {
        format!("{subpath}?{clean_query}")
    };

    let url = format!(
        "{}/Videos/{jellyfin_id}/{upstream_path}",
        jellyfin.base_url
    );

    let mut request = state
        .stream_http_client
        .get(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#));

    if let Some(range) = req_headers.get(header::RANGE) {
        request = request.header(header::RANGE, range);
    }

    let response = match request.send().await {
        Ok(res) => res,
        Err(err) => {
            tracing::warn!(error = %err, %subpath, "jellyfin stream proxy request failed");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    let status = response.status();
    if !status.is_success() && status != StatusCode::PARTIAL_CONTENT {
        let body = response.text().await.unwrap_or_default();
        let truncated: String = body.chars().take(500).collect();
        tracing::warn!(%status, %subpath, body = %truncated, "jellyfin stream proxy returned error");
        return status.into_response();
    }

    if subpath.ends_with(".m3u8") {
        let text = match response.text().await {
            Ok(body) => body,
            Err(err) => {
                tracing::warn!(error = %err, "failed to read m3u8 playlist");
                return StatusCode::BAD_GATEWAY.into_response();
            }
        };

        let rewritten = rewrite_m3u8(&text, &jellyfin_id, media_token.as_deref());
        return (
            StatusCode::OK,
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static("application/vnd.apple.mpegurl"),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
            ],
            rewritten,
        )
            .into_response();
    }

    let mut headers = HeaderMap::new();
    for key in [
        header::CONTENT_TYPE,
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(value) = response.headers().get(&key) {
            headers.insert(key, value.clone());
        }
    }

    (status, headers, Body::from_stream(response.bytes_stream())).into_response()
}

/// Proxies a text subtitle track from Jellyfin as WebVTT without video transcoding.
pub async fn proxy_jellyfin_subtitle(
    State(state): State<AppState>,
    Path((jellyfin_id, media_source_id, raw_index)): Path<(String, String, String)>,
) -> impl IntoResponse {
    let index_str = raw_index.strip_suffix(".vtt").unwrap_or(&raw_index);
    let Ok(index) = index_str.parse::<i32>() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !is_safe_id(&jellyfin_id) || !is_safe_id(&media_source_id) || index < 0 {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let api_key = match jellyfin.api_key.as_deref() {
        Some(k) => k,
        None => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };

    let url = format!(
        "{}/Videos/{jellyfin_id}/{media_source_id}/Subtitles/{index}/0/Stream.vtt",
        jellyfin.base_url
    );

    let response = match state
        .http_client
        .get(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            tracing::warn!(error = %err, %jellyfin_id, index, "jellyfin subtitle request failed");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let truncated: String = body.chars().take(300).collect();
        tracing::warn!(%status, %jellyfin_id, index, body = %truncated, "jellyfin subtitle returned error");
        return status.into_response();
    }

    let text = match response.text().await {
        Ok(body) => body,
        Err(err) => {
            tracing::warn!(error = %err, "failed to read vtt subtitle body");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/vtt; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=3600"),
            ),
        ],
        text,
    )
        .into_response()
}

/// Proxies a raw ASS/SSA subtitle track from Jellyfin so `jassub` can render original styles.
pub async fn proxy_jellyfin_subtitle_ass(
    State(state): State<AppState>,
    Path((jellyfin_id, media_source_id, raw_index)): Path<(String, String, String)>,
) -> impl IntoResponse {
    let index_str = raw_index.strip_suffix(".ass").unwrap_or(&raw_index);
    let Ok(index) = index_str.parse::<i32>() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if !is_safe_id(&jellyfin_id) || !is_safe_id(&media_source_id) || index < 0 {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let api_key = match jellyfin.api_key.as_deref() {
        Some(k) => k,
        None => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };

    let url = format!(
        "{}/Videos/{jellyfin_id}/{media_source_id}/Subtitles/{index}/0/Stream.ass",
        jellyfin.base_url
    );

    let response = match state
        .http_client
        .get(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            tracing::warn!(error = %err, %jellyfin_id, index, "jellyfin ass subtitle request failed");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let truncated: String = body.chars().take(300).collect();
        tracing::warn!(%status, %jellyfin_id, index, body = %truncated, "jellyfin ass subtitle returned error");
        return status.into_response();
    }

    let text = match response.text().await {
        Ok(body) => body,
        Err(err) => {
            tracing::warn!(error = %err, "failed to read ass subtitle body");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("text/plain; charset=utf-8"),
            ),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("private, max-age=3600"),
            ),
        ],
        text,
    )
        .into_response()
}

/// Stops an active Jellyfin transcode session so ffmpeg exits immediately when playback closes.
pub async fn stop_playback_session(
    State(state): State<AppState>,
    Path(play_session_id): Path<String>,
) -> impl IntoResponse {
    if !is_safe_id(&play_session_id) {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let Some(api_key) = jellyfin.api_key.as_deref() else {
        return StatusCode::NO_CONTENT.into_response();
    };

    let url = format!(
        "{}/Videos/ActiveEncodings?DeviceId={DEVICE_ID}&PlaySessionId={play_session_id}",
        jellyfin.base_url
    );

    let _ = state
        .http_client
        .delete(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
        .send()
        .await;

    StatusCode::NO_CONTENT.into_response()
}

/// Forwards user playback progress (`started`, `progress`, `stopped`) to Jellyfin session tracking.
pub async fn report_playback_progress(
    State(state): State<AppState>,
    Extension(session): Extension<AuthSession>,
    headers: HeaderMap,
    Json(payload): Json<PlaybackProgressRequest>,
) -> impl IntoResponse {
    if !is_safe_id(&payload.item_id)
        || !is_safe_id(&payload.media_source_id)
        || !is_safe_id(&payload.play_session_id)
    {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let Some(user_token) = session.provider_access_token.as_deref() else {
        return StatusCode::NO_CONTENT.into_response();
    };

    let jellyfin = state.provider_set().await.jellyfin;
    let endpoint = match payload.event {
        PlaybackProgressEvent::Started => "Sessions/Playing",
        PlaybackProgressEvent::Progress => "Sessions/Playing/Progress",
        PlaybackProgressEvent::Stopped => "Sessions/Playing/Stopped",
    };
    let url = format!("{}/{endpoint}", jellyfin.base_url);
    let position_ticks = (payload.position_seconds.max(0.0) * 10_000_000.0).round() as i64;

    let body = serde_json::json!({
        "ItemId": payload.item_id,
        "MediaSourceId": payload.media_source_id,
        "PlaySessionId": payload.play_session_id,
        "PositionTicks": position_ticks,
        "IsPaused": payload.is_paused,
        "CanSeek": true,
        "PlayMethod": "Transcode",
    });

    match state
        .http_client
        .post(&url)
        .header("Authorization", format!(r#"MediaBrowser Token="{user_token}""#))
        .json(&body)
        .send()
        .await
    {
        Ok(res) if res.status() == StatusCode::UNAUTHORIZED => {
            return invalidate_session_response(&state, &headers, &session.id).await;
        }
        Ok(res) if !res.status().is_success() => {
            tracing::warn!(status = %res.status(), endpoint, "jellyfin progress report failed");
        }
        Err(err) => {
            tracing::warn!(error = %err, endpoint, "jellyfin progress report request error");
        }
        _ => {}
    }

    StatusCode::NO_CONTENT.into_response()
}

/// Returns the signed-in user's in-progress items from Jellyfin enriched with local `tmdb_id` links.
pub async fn list_resume_items(
    State(state): State<AppState>,
    Extension(session): Extension<AuthSession>,
    headers: HeaderMap,
) -> impl IntoResponse {
    let Some(user_token) = session.provider_access_token.as_deref() else {
        return (StatusCode::OK, Json(Vec::<ResumeItemResponse>::new())).into_response();
    };
    if !is_safe_id(&session.user.external_user_id) {
        return (StatusCode::OK, Json(Vec::<ResumeItemResponse>::new())).into_response();
    }

    let jellyfin = state.provider_set().await.jellyfin;
    let url = format!(
        "{}/Users/{}/Items/Resume?IncludeItemTypes=Movie,Episode&Fields=ProviderIds,SeriesInfo&Limit=12",
        jellyfin.base_url, session.user.external_user_id
    );

    let items = match fetch_jellyfin_items(&state.http_client, &url, user_token).await {
        Ok(list) => list,
        Err(DomainError::Unauthorized {
            service: "jellyfin",
        }) => {
            return invalidate_session_response(&state, &headers, &session.id).await;
        }
        Err(err) => {
            tracing::warn!(error = %err, "failed to load resume items from jellyfin");
            return (StatusCode::OK, Json(Vec::<ResumeItemResponse>::new())).into_response();
        }
    };

    let local_by_jf: HashMap<String, i64> = state
        .index_repo
        .list_all()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|row| row.jellyfin_id.map(|jf_id| (jf_id, row.tmdb_id)))
        .collect();

    let resume: Vec<ResumeItemResponse> = items
        .into_iter()
        .filter_map(|item| {
            let position_ticks = item.user_data.as_ref()?.playback_position_ticks?;
            if position_ticks <= 0 {
                return None;
            }
            let position_seconds = position_ticks as f64 / 10_000_000.0;
            let duration_seconds = item.run_time_ticks.map(|t| t as f64 / 10_000_000.0);
            let progress_percent = match duration_seconds {
                Some(dur) if dur > 0.0 => ((position_seconds / dur) * 100.0).clamp(0.0, 100.0),
                _ => 0.0,
            };

            let is_episode = item.item_type.as_deref() == Some("Episode");
            let media_type = if is_episode {
                MediaType::Series
            } else {
                MediaType::Movie
            };
            let title = if is_episode {
                format_episode_title(item.series_name.as_deref().unwrap_or_default(), &item)
            } else {
                item.name.clone().unwrap_or_default()
            };

            let poster_jellyfin_id = item
                .series_id
                .clone()
                .filter(|_| is_episode)
                .unwrap_or_else(|| item.id.clone());

            let tmdb_id = if is_episode {
                item.series_id
                    .as_deref()
                    .and_then(|sid| local_by_jf.get(sid).copied())
            } else {
                item.provider_ids
                    .tmdb
                    .as_deref()
                    .and_then(|raw| raw.trim().parse::<i64>().ok())
                    .or_else(|| local_by_jf.get(&item.id).copied())
            };

            Some(ResumeItemResponse {
                jellyfin_id: item.id.clone(),
                series_id: item.series_id,
                episode_id: if is_episode { Some(item.id) } else { None },
                tmdb_id,
                media_type,
                title,
                release_year: item.production_year,
                poster_jellyfin_id,
                position_seconds,
                duration_seconds,
                progress_percent,
            })
        })
        .collect();

    (StatusCode::OK, Json(resume)).into_response()
}

fn rewrite_stream_url(
    raw: &str,
    base: &str,
    video_prefix: &str,
    media_token: Option<&str>,
) -> String {
    let without_host = match raw.find(video_prefix) {
        Some(idx) => &raw[idx + video_prefix.len()..],
        None => raw.trim_start_matches('/'),
    };

    let (path_part, query_part) = match without_host.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (without_host, None),
    };

    let mut clean_query = query_part.map(strip_sensitive_query).unwrap_or_default();
    if let Some(token) = media_token {
        if !clean_query.is_empty() {
            clean_query.push('&');
        }
        clean_query.push_str("token=");
        clean_query.push_str(token);
    }

    if clean_query.is_empty() {
        format!("{base}/{path_part}")
    } else {
        format!("{base}/{path_part}?{clean_query}")
    }
}

fn rewrite_tag_uri(line: &str, base: &str, video_prefix: &str, media_token: Option<&str>) -> String {
    let Some(marker) = line.find("URI=\"") else {
        return line.to_string();
    };
    let uri_start = marker + 5;
    let Some(rel_end) = line[uri_start..].find('"') else {
        return line.to_string();
    };
    let uri_end = uri_start + rel_end;
    let rewritten = rewrite_stream_url(&line[uri_start..uri_end], base, video_prefix, media_token);
    format!("{}{rewritten}{}", &line[..uri_start], &line[uri_end..])
}

fn rewrite_m3u8(playlist: &str, jellyfin_id: &str, media_token: Option<&str>) -> String {
    let base = format!("/api/v1/stream/jellyfin/{jellyfin_id}");
    let video_prefix = format!("/Videos/{jellyfin_id}/");

    playlist
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return line.to_string();
            }
            if trimmed.starts_with('#') {
                return rewrite_tag_uri(line, &base, &video_prefix, media_token);
            }
            rewrite_stream_url(trimmed, &base, &video_prefix, media_token)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn extract_query_token(query: &str) -> Option<String> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        if key == "token" && !value.trim().is_empty() {
            Some(value.trim().to_string())
        } else {
            None
        }
    })
}

fn strip_sensitive_query(query: &str) -> String {
    query
        .split('&')
        .filter(|pair| {
            let key = pair.split('=').next().unwrap_or("");
            !key.is_empty()
                && !key.eq_ignore_ascii_case("api_key")
                && !key.eq_ignore_ascii_case("ApiKey")
                && !key.eq_ignore_ascii_case("token")
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn is_safe_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn is_safe_subpath(value: &str) -> bool {
    !value.is_empty()
        && !value.contains("..")
        && !value.starts_with('/')
        && !value.contains('\\')
}

fn generate_session_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("hubarr_{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_m3u8_urls_and_strips_api_key() {
        let input = "\
#EXTM3U
#EXT-X-MAP:URI=\"hls1/main/-1.mp4?PlaySessionId=abc&api_key=SECRET\"
#EXT-X-STREAM-INF:BANDWIDTH=8000000
main.m3u8?DeviceId=hubarr&api_key=SECRET&PlaySessionId=abc
#EXTINF:3.000,
/Videos/item123/hls1/main/0.mp4?PlaySessionId=abc&ApiKey=SECRET
";
        let output = rewrite_m3u8(input, "item123", None);
        assert!(!output.contains("SECRET"));
        assert!(!output.contains("api_key"));
        assert!(output.contains(
            "#EXT-X-MAP:URI=\"/api/v1/stream/jellyfin/item123/hls1/main/-1.mp4?PlaySessionId=abc\""
        ));
        assert!(output.contains(
            "/api/v1/stream/jellyfin/item123/main.m3u8?DeviceId=hubarr&PlaySessionId=abc"
        ));
        assert!(
            output.contains("/api/v1/stream/jellyfin/item123/hls1/main/0.mp4?PlaySessionId=abc")
        );

        let tokenized = rewrite_m3u8(input, "item123", Some("sess_tok"));
        assert!(tokenized.contains(
            "#EXT-X-MAP:URI=\"/api/v1/stream/jellyfin/item123/hls1/main/-1.mp4?PlaySessionId=abc&token=sess_tok\""
        ));
        assert!(tokenized.contains(
            "/api/v1/stream/jellyfin/item123/main.m3u8?DeviceId=hubarr&PlaySessionId=abc&token=sess_tok"
        ));
        assert!(tokenized.contains(
            "/api/v1/stream/jellyfin/item123/hls1/main/0.mp4?PlaySessionId=abc&token=sess_tok"
        ));
    }

    #[test]
    fn validates_ids_and_subpaths() {
        assert!(is_safe_id("71e23f1c-5337"));
        assert!(!is_safe_id("../etc"));
        assert!(is_safe_subpath("hls1/main/0.ts"));
        assert!(!is_safe_subpath("../secret"));
        assert!(!is_safe_subpath("/abs/path"));
    }
}
