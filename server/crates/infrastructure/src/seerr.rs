use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};

use crate::{
    config::ServiceEndpoint,
    http::{ensure_success, map_reqwest_error, require_api_key},
};
use domain::{
    errors::DomainError,
    media::{
        CatalogItem, CreateRequest, DiscoverFeed, MediaDetails, MediaRequest, MediaType,
        RequestStatus,
    },
    ports::{DiscoveryProvider, RequestProvider},
};

const SERVICE_NAME: &str = "seerr";
const TMDB_POSTER_BASE: &str = "https://image.tmdb.org/t/p/w780";
const TMDB_BACKDROP_BASE: &str = "https://image.tmdb.org/t/p/original";

/// HTTP adapter implementing `DiscoveryProvider` and `RequestProvider` against Seerr v1 API.
#[derive(Clone)]
pub struct SeerrAdapter {
    client: Client,
    endpoint: ServiceEndpoint,
}

impl SeerrAdapter {
    pub fn new(client: Client, endpoint: ServiceEndpoint) -> Self {
        Self { client, endpoint }
    }
}

#[async_trait]
impl DiscoveryProvider for SeerrAdapter {
    async fn trending(&self, page: u32) -> Result<Vec<CatalogItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v1/discover/trending", self.endpoint.base_url);
        let page_str = page.max(1).to_string();

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .query(&[("page", page_str.as_str())])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: SeerrPageResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(|raw| map_catalog_item(raw, None))
            .collect())
    }

    async fn discover(
        &self,
        feed: DiscoverFeed,
        page: u32,
    ) -> Result<Vec<CatalogItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let page_str = page.max(1).to_string();
        let mut owned_params: Vec<(&str, String)> = vec![("page", page_str)];

        let (path, fallback_type) = match feed {
            DiscoverFeed::PopularMovies => ("/api/v1/discover/movies".to_string(), MediaType::Movie),
            DiscoverFeed::UpcomingMovies => (
                "/api/v1/discover/movies/upcoming".to_string(),
                MediaType::Movie,
            ),
            DiscoverFeed::PopularSeries => ("/api/v1/discover/tv".to_string(), MediaType::Series),
            DiscoverFeed::UpcomingSeries => (
                "/api/v1/discover/tv/upcoming".to_string(),
                MediaType::Series,
            ),
            DiscoverFeed::AnimeMovies => {
                owned_params.push(("genre", "16".to_string()));
                owned_params.push(("language", "ja".to_string()));
                ("/api/v1/discover/movies".to_string(), MediaType::Movie)
            }
            DiscoverFeed::AnimeSeries => {
                owned_params.push(("genre", "16".to_string()));
                owned_params.push(("language", "ja".to_string()));
                ("/api/v1/discover/tv".to_string(), MediaType::Series)
            }
            DiscoverFeed::Studio(id) => {
                (format!("/api/v1/discover/movies/studio/{id}"), MediaType::Movie)
            }
            DiscoverFeed::Network(id) => {
                (format!("/api/v1/discover/tv/network/{id}"), MediaType::Series)
            }
            DiscoverFeed::Custom(filter) => {
                let path = match filter.media_type {
                    MediaType::Movie => "/api/v1/discover/movies",
                    MediaType::Series => "/api/v1/discover/tv",
                };
                if let Some(genre) = filter.genre {
                    owned_params.push(("genre", genre));
                }
                if let Some(language) = filter.language {
                    owned_params.push(("language", language));
                }
                if let Some(sort_by) = filter.sort_by {
                    owned_params.push(("sortBy", sort_by));
                }
                if let Some(studio) = filter.studio {
                    owned_params.push(("studio", studio.to_string()));
                }
                if let Some(network) = filter.network {
                    owned_params.push(("network", network.to_string()));
                }
                (path.to_string(), filter.media_type)
            }
        };

        let url = format!("{}{path}", self.endpoint.base_url);
        let query_params: Vec<(&str, &str)> = owned_params
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect();

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .query(&query_params)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: SeerrPageResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(|raw| map_catalog_item(raw, Some(fallback_type)))
            .collect())
    }

    async fn search(&self, query: &str, page: u32) -> Result<Vec<CatalogItem>, DomainError> {
        if query.trim().is_empty() {
            return Ok(Vec::new());
        }

        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v1/search", self.endpoint.base_url);
        let page_str = page.max(1).to_string();

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .query(&[("query", query.trim()), ("page", page_str.as_str())])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: SeerrPageResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(|raw| map_catalog_item(raw, None))
            .collect())
    }

    async fn details(&self, media_type: MediaType, tmdb_id: i64) -> Result<MediaDetails, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let segment = match media_type {
            MediaType::Movie => "movie",
            MediaType::Series => "tv",
        };
        let url = format!("{}/api/v1/{segment}/{tmdb_id}", self.endpoint.base_url);

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let raw: SeerrDetailsResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let title = raw
            .title
            .or(raw.name)
            .unwrap_or_else(|| format!("TMDB {tmdb_id}"));
        let date = raw.release_date.or(raw.first_air_date);

        Ok(MediaDetails {
            item: CatalogItem {
                tmdb_id: raw.id,
                media_type,
                title,
                overview: raw.overview,
                release_year: parse_year(date.as_deref()),
                poster_url: prefix_image(TMDB_POSTER_BASE, raw.poster_path),
                backdrop_url: prefix_image(TMDB_BACKDROP_BASE, raw.backdrop_path),
                rating: raw.vote_average,
            },
            tvdb_id: raw.external_ids.as_ref().and_then(|e| e.tvdb_id),
            imdb_id: raw.external_ids.and_then(|e| e.imdb_id),
            genres: raw.genres.into_iter().map(|g| g.name).collect(),
            runtime_minutes: raw.runtime,
            season_count: raw.number_of_seasons,
        })
    }

    async fn recommendations(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
        page: u32,
    ) -> Result<Vec<CatalogItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let segment = match media_type {
            MediaType::Movie => "movie",
            MediaType::Series => "tv",
        };
        let url = format!(
            "{}/api/v1/{segment}/{tmdb_id}/recommendations",
            self.endpoint.base_url
        );
        let page_str = page.max(1).to_string();

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .query(&[("page", page_str.as_str())])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: SeerrPageResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(|raw| map_catalog_item(raw, Some(media_type)))
            .collect())
    }
}

#[async_trait]
impl RequestProvider for SeerrAdapter {
    async fn create_request(&self, request: CreateRequest) -> Result<MediaRequest, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v1/request", self.endpoint.base_url);
        let media_type = match request.media_type {
            MediaType::Movie => "movie",
            MediaType::Series => "tv",
        };

        let body = SeerrCreateRequestBody {
            media_type,
            media_id: request.tmdb_id,
            seasons: request.seasons,
        };

        let response = self
            .client
            .post(&url)
            .header("X-Api-Key", api_key)
            .json(&body)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let created: SeerrRequestRecord = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(map_request_record(created))
    }

    async fn list_requests(&self) -> Result<Vec<MediaRequest>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v1/request", self.endpoint.base_url);

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .query(&[("take", "100")])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: SeerrRequestsResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload
            .results
            .into_iter()
            .map(map_request_record)
            .collect())
    }

    async fn request_status(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
    ) -> Result<Option<RequestStatus>, DomainError> {
        let requests = self.list_requests().await?;
        Ok(requests
            .into_iter()
            .find(|r| r.media_type == media_type && r.tmdb_id == tmdb_id)
            .map(|r| r.status))
    }
}

#[derive(Deserialize)]
struct SeerrPageResponse {
    #[serde(default)]
    results: Vec<SeerrRawResult>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeerrRawResult {
    id: i64,
    media_type: Option<String>,
    title: Option<String>,
    name: Option<String>,
    overview: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeerrDetailsResponse {
    id: i64,
    title: Option<String>,
    name: Option<String>,
    overview: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f32>,
    runtime: Option<i32>,
    number_of_seasons: Option<i32>,
    #[serde(default)]
    genres: Vec<SeerrGenre>,
    external_ids: Option<SeerrExternalIds>,
}

#[derive(Deserialize)]
struct SeerrGenre {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeerrExternalIds {
    tvdb_id: Option<i64>,
    imdb_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SeerrCreateRequestBody<'a> {
    media_type: &'a str,
    media_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    seasons: Option<Vec<i32>>,
}

#[derive(Deserialize)]
struct SeerrRequestsResponse {
    #[serde(default)]
    results: Vec<SeerrRequestRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeerrRequestRecord {
    id: i64,
    status: i32,
    created_at: Option<String>,
    media: SeerrRequestMedia,
    requested_by: Option<SeerrRequestedBy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeerrRequestMedia {
    tmdb_id: i64,
    media_type: String,
    status: Option<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeerrRequestedBy {
    display_name: Option<String>,
    email: Option<String>,
}

fn map_catalog_item(raw: SeerrRawResult, fallback_type: Option<MediaType>) -> Option<CatalogItem> {
    let media_type = match raw.media_type.as_deref() {
        Some("movie") => MediaType::Movie,
        Some("tv") => MediaType::Series,
        Some(_) => return None,
        None => fallback_type?,
    };

    let title = raw.title.or(raw.name)?;
    let date = raw.release_date.or(raw.first_air_date);

    Some(CatalogItem {
        tmdb_id: raw.id,
        media_type,
        title,
        overview: raw.overview,
        release_year: parse_year(date.as_deref()),
        poster_url: prefix_image(TMDB_POSTER_BASE, raw.poster_path),
        backdrop_url: prefix_image(TMDB_BACKDROP_BASE, raw.backdrop_path),
        rating: raw.vote_average,
    })
}

fn map_request_record(raw: SeerrRequestRecord) -> MediaRequest {
    let media_type = match raw.media.media_type.as_str() {
        "tv" => MediaType::Series,
        _ => MediaType::Movie,
    };

    MediaRequest {
        id: raw.id.to_string(),
        tmdb_id: raw.media.tmdb_id,
        media_type,
        status: map_seerr_status(raw.status, raw.media.status),
        requested_by: raw
            .requested_by
            .and_then(|u| u.display_name.or(u.email)),
        created_at: raw.created_at,
    }
}

fn map_seerr_status(request_status: i32, media_status: Option<i32>) -> RequestStatus {
    if request_status == 3 {
        return RequestStatus::Declined;
    }

    match media_status {
        Some(5) => RequestStatus::Available,
        Some(4) => RequestStatus::PartiallyAvailable,
        Some(3) => RequestStatus::Processing,
        _ => match request_status {
            2 => RequestStatus::Approved,
            _ => RequestStatus::Pending,
        },
    }
}

fn parse_year(date: Option<&str>) -> Option<i32> {
    let prefix = date?.get(..4)?;
    prefix.parse::<i32>().ok()
}

fn prefix_image(base: &str, path: Option<String>) -> Option<String> {
    let path = path?;
    if path.is_empty() {
        None
    } else if path.starts_with("http") {
        Some(path)
    } else {
        Some(format!("{base}{path}"))
    }
}
