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

const SERVICE_NAME: &str = "sonarr";

/// HTTP adapter implementing `ArrProvider` against the Sonarr v3 API.
#[derive(Clone)]
pub struct SonarrAdapter {
    client: Client,
    endpoint: ServiceEndpoint,
}

impl SonarrAdapter {
    pub fn new(client: Client, endpoint: ServiceEndpoint) -> Self {
        Self { client, endpoint }
    }
}

#[async_trait]
impl ArrProvider for SonarrAdapter {
    fn media_type(&self) -> MediaType {
        MediaType::Series
    }

    async fn list_items(&self) -> Result<Vec<ArrItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/api/v3/series", self.endpoint.base_url);

        let response = self
            .client
            .get(&url)
            .header("X-Api-Key", api_key)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let series_list: Vec<SonarrSeries> = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(series_list
            .into_iter()
            .map(|series| {
                let has_file = series
                    .statistics
                    .map(|stats| stats.episode_file_count > 0)
                    .unwrap_or(false);
                ArrItem {
                    arr_id: series.id,
                    tmdb_id: series.tmdb_id,
                    tvdb_id: series.tvdb_id,
                    media_type: MediaType::Series,
                    title: series.title,
                    has_file,
                    monitored: series.monitored,
                    path: series.path.map(PathBuf::from),
                }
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
            .query(&[("pageSize", "200"), ("includeSeries", "true")])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let queue: SonarrQueueResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(queue
            .records
            .into_iter()
            .map(|record| QueueItem {
                arr_item_id: record.series_id,
                tmdb_id: record.series.and_then(|s| s.tmdb_id),
                media_type: MediaType::Series,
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
        let body = RescanSeriesCommand {
            name: "RescanSeries",
            series_id: arr_id,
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
        let body = RescanSeriesCommand {
            name: "SeriesSearch",
            series_id: arr_id,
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
struct SonarrSeries {
    id: i64,
    tmdb_id: Option<i64>,
    tvdb_id: Option<i64>,
    title: String,
    #[serde(default)]
    monitored: bool,
    path: Option<String>,
    statistics: Option<SonarrStatistics>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SonarrStatistics {
    #[serde(default)]
    episode_file_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SonarrQueueResponse {
    #[serde(default)]
    records: Vec<SonarrQueueRecord>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SonarrQueueRecord {
    series_id: Option<i64>,
    series: Option<SonarrQueueSeries>,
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
struct SonarrQueueSeries {
    tmdb_id: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RescanSeriesCommand<'a> {
    name: &'a str,
    series_id: i64,
}
