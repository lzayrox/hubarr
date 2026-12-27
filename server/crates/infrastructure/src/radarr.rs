use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::{
    config::ServiceEndpoint,
    http::{
        ensure_success, map_reqwest_error, parse_arr_timeleft, progress_percent, require_api_key,
    },
};
use domain::{
    errors::DomainError,
    media::{ArrItem, MediaType, QueueItem},
    ports::ArrProvider,
};

const SERVICE_NAME: &str = "radarr";

/// HTTP adapter implementing `ArrProvider` against the Radarr v3 API.
#[derive(Clone)]
pub struct RadarrAdapter {
    client: Client,
    endpoint: ServiceEndpoint,
}

impl RadarrAdapter {
    pub fn new(client: Client, endpoint: ServiceEndpoint) -> Self {
        Self { client, endpoint }
    }
}

#[async_trait]
impl ArrProvider for RadarrAdapter {
    fn media_type(&self) -> MediaType {
        MediaType::Movie
    }

    async fn list_items(&self) -> Result<Vec<ArrItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v3/movie", self.endpoint.base_url);

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let movies: Vec<RadarrMovie> = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(movies
            .into_iter()
            .map(|movie| ArrItem {
                arr_id: movie.id,
                tmdb_id: Some(movie.tmdb_id),
                tvdb_id: None,
                media_type: MediaType::Movie,
                title: movie.title,
                has_file: movie.has_file,
                monitored: movie.monitored,
                path: movie
                    .movie_file
                    .and_then(|f| f.path)
                    .or(movie.path)
                    .map(PathBuf::from),
            })
            .collect())
    }

    async fn list_queue(&self) -> Result<Vec<QueueItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v3/queue", self.endpoint.base_url);

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .query(&[("pageSize", "200"), ("includeMovie", "true")])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let queue: RadarrQueueResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(queue
            .records
            .into_iter()
            .map(|record| QueueItem {
                arr_item_id: record.movie_id,
                tmdb_id: record.movie.and_then(|m| m.tmdb_id),
                media_type: MediaType::Movie,
                title: record.title.unwrap_or_default(),
                status: record.status.unwrap_or_else(|| "unknown".to_string()),
                progress_percent: progress_percent(record.size, record.sizeleft),
                eta_seconds: parse_arr_timeleft(record.timeleft.as_deref()),
            })
            .collect())
    }

    async fn rescan_item(&self, arr_id: i64) -> Result<(), DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v3/command", self.endpoint.base_url);
        let body = RescanMovieCommand {
            name: "RescanMovie",
            movie_id: arr_id,
        };

        let response = self
            .client
            .post(&url)
            .header("X-Api-Key", api_key)
            .json(&body)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        ensure_success(SERVICE_NAME, response).await?;
        Ok(())
    }

    async fn search_item(&self, arr_id: i64) -> Result<(), DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v3/command", self.endpoint.base_url);
        let body = SearchMoviesCommand {
            name: "MoviesSearch",
            movie_ids: vec![arr_id],
        };

        let response = self
            .client
            .post(&url)
            .header("X-Api-Key", api_key)
            .json(&body)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        ensure_success(SERVICE_NAME, response).await?;
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadarrMovie {
    id: i64,
    tmdb_id: i64,
    title: String,
    #[serde(default)]
    has_file: bool,
    #[serde(default)]
    monitored: bool,
    path: Option<String>,
    movie_file: Option<RadarrMovieFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadarrMovieFile {
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadarrQueueResponse {
    #[serde(default)]
    records: Vec<RadarrQueueRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadarrQueueRecord {
    movie_id: Option<i64>,
    movie: Option<RadarrQueueMovie>,
    title: Option<String>,
    status: Option<String>,
    #[serde(default)]
    size: f64,
    #[serde(default)]
    sizeleft: f64,
    timeleft: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadarrQueueMovie {
    tmdb_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RescanMovieCommand<'a> {
    name: &'a str,
    movie_id: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchMoviesCommand<'a> {
    name: &'a str,
    movie_ids: Vec<i64>,
}
