use async_trait::async_trait;
use reqwest::{Client, RequestBuilder};
use serde::Deserialize;

use crate::{
    config::ServiceEndpoint,
    http::{ensure_success, map_reqwest_error, require_api_key},
};
use domain::{
    errors::DomainError,
    media::{CatalogItem, DiscoverFeed, MediaDetails, MediaType},
    ports::DiscoveryProvider,
};

const SERVICE_NAME: &str = "tmdb";
const TMDB_POSTER_BASE: &str = "https://image.tmdb.org/t/p/w780";
const TMDB_BACKDROP_BASE: &str = "https://image.tmdb.org/t/p/original";

/// HTTP adapter implementing `DiscoveryProvider` directly against TMDB v3 API.
/// Accepts either a v3 API key (`?api_key=...`) or a v4 read access token (`Bearer`).
#[derive(Clone)]
pub struct TmdbAdapter {
    client: Client,
    endpoint: ServiceEndpoint,
}

impl TmdbAdapter {
    pub fn new(client: Client, endpoint: ServiceEndpoint) -> Self {
        Self { client, endpoint }
    }

    fn apply_auth(&self, request: RequestBuilder, key: &str) -> RequestBuilder {
        if is_bearer_token(key) {
            request.bearer_auth(key)
        } else {
            request.query(&[("api_key", key)])
        }
    }
}

fn is_bearer_token(key: &str) -> bool {
    key.starts_with("eyJ") || key.contains('.')
}

#[async_trait]
impl DiscoveryProvider for TmdbAdapter {
    async fn trending(&self, page: u32) -> Result<Vec<CatalogItem>, DomainError> {
        let key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/trending/all/week", self.endpoint.base_url);
        let page_str = page.max(1).to_string();

        let request = self
            .client
            .get(&url)
            .query(&[("page", page_str.as_str())]);
        let response = self
            .apply_auth(request, key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: TmdbPageResponse = response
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
        let key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let page_str = page.max(1).to_string();
        let mut owned_params: Vec<(&str, String)> = vec![("page", page_str)];

        let (path, fallback_type) = match feed {
            DiscoverFeed::PopularMovies => {
                owned_params.push(("sort_by", "popularity.desc".to_string()));
                ("/discover/movie", MediaType::Movie)
            }
            DiscoverFeed::UpcomingMovies => ("/movie/upcoming", MediaType::Movie),
            DiscoverFeed::PopularSeries => {
                owned_params.push(("sort_by", "popularity.desc".to_string()));
                ("/discover/tv", MediaType::Series)
            }
            DiscoverFeed::UpcomingSeries => ("/tv/on_the_air", MediaType::Series),
            DiscoverFeed::AnimeMovies => {
                owned_params.push(("with_genres", "16".to_string()));
                owned_params.push(("with_original_language", "ja".to_string()));
                owned_params.push(("sort_by", "popularity.desc".to_string()));
                ("/discover/movie", MediaType::Movie)
            }
            DiscoverFeed::AnimeSeries => {
                owned_params.push(("with_genres", "16".to_string()));
                owned_params.push(("with_original_language", "ja".to_string()));
                owned_params.push(("sort_by", "popularity.desc".to_string()));
                ("/discover/tv", MediaType::Series)
            }
            DiscoverFeed::Studio(id) => {
                owned_params.push(("with_companies", id.to_string()));
                owned_params.push(("sort_by", "popularity.desc".to_string()));
                ("/discover/movie", MediaType::Movie)
            }
            DiscoverFeed::Network(id) => {
                owned_params.push(("with_networks", id.to_string()));
                owned_params.push(("sort_by", "popularity.desc".to_string()));
                ("/discover/tv", MediaType::Series)
            }
            DiscoverFeed::Custom(filter) => {
                let path = match filter.media_type {
                    MediaType::Movie => "/discover/movie",
                    MediaType::Series => "/discover/tv",
                };
                if let Some(genre) = filter.genre {
                    owned_params.push(("with_genres", genre));
                }
                if let Some(language) = filter.language {
                    owned_params.push(("with_original_language", language));
                }
                if let Some(sort_by) = filter.sort_by {
                    owned_params.push(("sort_by", sort_by));
                }
                if let Some(studio) = filter.studio {
                    owned_params.push(("with_companies", studio.to_string()));
                }
                if let Some(network) = filter.network {
                    owned_params.push(("with_networks", network.to_string()));
                }
                (path, filter.media_type)
            }
        };

        let url = format!("{}{path}", self.endpoint.base_url);
        let query_params: Vec<(&str, &str)> = owned_params
            .iter()
            .map(|(k, v)| (*k, v.as_str()))
            .collect();

        let request = self.client.get(&url).query(&query_params);
        let response = self
            .apply_auth(request, key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: TmdbPageResponse = response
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
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/search/multi", self.endpoint.base_url);
        let page_str = page.max(1).to_string();

        let request = self
            .client
            .get(&url)
            .query(&[("query", trimmed), ("page", page_str.as_str())]);
        let response = self
            .apply_auth(request, key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: TmdbPageResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload
            .results
            .into_iter()
            .filter_map(|raw| map_catalog_item(raw, None))
            .collect())
    }

    async fn details(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
    ) -> Result<MediaDetails, DomainError> {
        let key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let segment = match media_type {
            MediaType::Movie => "movie",
            MediaType::Series => "tv",
        };
        let url = format!("{}/{segment}/{tmdb_id}", self.endpoint.base_url);

        let request = self
            .client
            .get(&url)
            .query(&[("append_to_response", "external_ids")]);
        let response = self
            .apply_auth(request, key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let raw: TmdbDetailsResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let title = raw
            .title
            .or(raw.name)
            .or(raw.original_title)
            .or(raw.original_name)
            .unwrap_or_default();
        let release_year = raw
            .release_date
            .as_deref()
            .or(raw.first_air_date.as_deref())
            .and_then(parse_year);

        let runtime_minutes = raw
            .runtime
            .or_else(|| raw.episode_run_time.and_then(|list| list.into_iter().next()));

        let item = CatalogItem {
            tmdb_id: raw.id,
            media_type,
            title,
            overview: raw.overview.filter(|s| !s.trim().is_empty()),
            release_year,
            poster_url: raw
                .poster_path
                .map(|p| format!("{TMDB_POSTER_BASE}{p}")),
            backdrop_url: raw
                .backdrop_path
                .map(|p| format!("{TMDB_BACKDROP_BASE}{p}")),
            rating: raw.vote_average,
        };

        Ok(MediaDetails {
            item,
            tvdb_id: raw.external_ids.as_ref().and_then(|ids| ids.tvdb_id),
            imdb_id: raw
                .imdb_id
                .or_else(|| raw.external_ids.and_then(|ids| ids.imdb_id)),
            genres: raw.genres.into_iter().map(|g| g.name).collect(),
            runtime_minutes,
            season_count: raw.number_of_seasons,
        })
    }

    async fn recommendations(
        &self,
        media_type: MediaType,
        tmdb_id: i64,
        page: u32,
    ) -> Result<Vec<CatalogItem>, DomainError> {
        let key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let segment = match media_type {
            MediaType::Movie => "movie",
            MediaType::Series => "tv",
        };
        let url = format!("{}/{segment}/{tmdb_id}/recommendations", self.endpoint.base_url);
        let page_str = page.max(1).to_string();

        let request = self
            .client
            .get(&url)
            .query(&[("page", page_str.as_str())]);
        let response = self
            .apply_auth(request, key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: TmdbPageResponse = response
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

#[derive(Deserialize)]
struct TmdbPageResponse {
    #[serde(default)]
    results: Vec<TmdbResult>,
}

#[derive(Deserialize)]
struct TmdbResult {
    id: i64,
    media_type: Option<String>,
    title: Option<String>,
    name: Option<String>,
    original_title: Option<String>,
    original_name: Option<String>,
    overview: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f32>,
}

#[derive(Deserialize)]
struct TmdbDetailsResponse {
    id: i64,
    title: Option<String>,
    name: Option<String>,
    original_title: Option<String>,
    original_name: Option<String>,
    overview: Option<String>,
    release_date: Option<String>,
    first_air_date: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    vote_average: Option<f32>,
    imdb_id: Option<String>,
    runtime: Option<i32>,
    episode_run_time: Option<Vec<i32>>,
    number_of_seasons: Option<i32>,
    #[serde(default)]
    genres: Vec<TmdbGenre>,
    external_ids: Option<TmdbExternalIds>,
}

#[derive(Deserialize)]
struct TmdbGenre {
    name: String,
}

#[derive(Deserialize)]
struct TmdbExternalIds {
    tvdb_id: Option<i64>,
    imdb_id: Option<String>,
}

fn map_catalog_item(raw: TmdbResult, fallback_type: Option<MediaType>) -> Option<CatalogItem> {
    let media_type = match raw.media_type.as_deref() {
        Some("movie") => MediaType::Movie,
        Some("tv") => MediaType::Series,
        Some(_) => return None,
        None => fallback_type?,
    };

    let title = raw
        .title
        .or(raw.name)
        .or(raw.original_title)
        .or(raw.original_name)?;

    let release_year = raw
        .release_date
        .as_deref()
        .or(raw.first_air_date.as_deref())
        .and_then(parse_year);

    Some(CatalogItem {
        tmdb_id: raw.id,
        media_type,
        title,
        overview: raw.overview.filter(|s| !s.trim().is_empty()),
        release_year,
        poster_url: raw.poster_path.map(|p| format!("{TMDB_POSTER_BASE}{p}")),
        backdrop_url: raw
            .backdrop_path
            .map(|p| format!("{TMDB_BACKDROP_BASE}{p}")),
        rating: raw.vote_average,
    })
}

fn parse_year(raw: &str) -> Option<i32> {
    raw.split('-').next()?.parse::<i32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_v3_key_from_v4_bearer_token() {
        assert!(is_bearer_token("eyJhbGciOiJIUzI1NiJ9.payload.sig"));
        assert!(!is_bearer_token("8b96f80d5e3cf632ded72e3c00000000"));
    }

    #[test]
    fn maps_tmdb_movie_and_skips_person_results() {
        let movie = TmdbResult {
            id: 569094,
            media_type: Some("movie".to_string()),
            title: Some("Spider-Man: Across the Spider-Verse".to_string()),
            name: None,
            original_title: None,
            original_name: None,
            overview: Some("Miles Morales returns.".to_string()),
            release_date: Some("2023-05-31".to_string()),
            first_air_date: None,
            poster_path: Some("/poster.jpg".to_string()),
            backdrop_path: Some("/backdrop.jpg".to_string()),
            vote_average: Some(8.4),
        };
        let mapped = map_catalog_item(movie, None).expect("movie should map");
        assert_eq!(mapped.media_type, MediaType::Movie);
        assert_eq!(mapped.release_year, Some(2023));
        assert_eq!(
            mapped.poster_url.as_deref(),
            Some("https://image.tmdb.org/t/p/w780/poster.jpg")
        );
        assert_eq!(
            mapped.backdrop_url.as_deref(),
            Some("https://image.tmdb.org/t/p/original/backdrop.jpg")
        );

        let person = TmdbResult {
            id: 1,
            media_type: Some("person".to_string()),
            title: None,
            name: Some("Someone".to_string()),
            original_title: None,
            original_name: None,
            overview: None,
            release_date: None,
            first_air_date: None,
            poster_path: None,
            backdrop_path: None,
            vote_average: None,
        };
        assert!(map_catalog_item(person, None).is_none());
    }
}
