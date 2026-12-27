use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::{
    config::ServiceEndpoint,
    http::{ensure_success, map_reqwest_error, require_api_key},
};
use domain::{
    auth::{AuthenticatedUser, ClientDeviceInfo, CreateUserInput, ManagedUser, ProviderAuthResult},
    errors::DomainError,
    media::{LibraryItem, MediaType},
    ports::{AuthProvider, MediaServerProvider, UserAdminProvider},
};

const SERVICE_NAME: &str = "jellyfin";

fn sanitize_header_value(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ' '))
        .take(64)
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn build_auth_client_header(device: &ClientDeviceInfo) -> String {
    let device_name = sanitize_header_value(&device.device_name, "hubarr");
    let device_id = sanitize_header_value(&device.device_id, "hubarr");
    format!(
        r#"MediaBrowser Client="hubarr", Device="{device_name}", DeviceId="{device_id}", Version="1.0.0""#
    )
}

/// HTTP adapter implementing `MediaServerProvider` against the Jellyfin REST API.
#[derive(Clone)]
pub struct JellyfinAdapter {
    client: Client,
    endpoint: ServiceEndpoint,
}

impl JellyfinAdapter {
    pub fn new(client: Client, endpoint: ServiceEndpoint) -> Self {
        Self { client, endpoint }
    }
}

#[async_trait]
impl MediaServerProvider for JellyfinAdapter {
    async fn list_library(&self) -> Result<Vec<LibraryItem>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/Items", self.endpoint.base_url);

        let auth_header = format!(r#"MediaBrowser Token="{api_key}""#);
        let response = self
            .client
            .get(&url)
            .header("Authorization", auth_header)
            .query(&[
                ("Recursive", "true"),
                ("IncludeItemTypes", "Movie,Series"),
                ("Fields", "ProviderIds,Path,MediaSources,Overview"),
            ])
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: JellyfinItemsResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(payload.items.into_iter().filter_map(map_item).collect())
    }

    async fn refresh_paths(&self, paths: &[PathBuf]) -> Result<(), DomainError> {
        if paths.is_empty() {
            return Ok(());
        }

        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/Library/Media/Updated", self.endpoint.base_url);
        let body = MediaUpdatedRequest {
            updates: paths
                .iter()
                .map(|path| MediaPathUpdate {
                    path: path.display().to_string(),
                    update_type: "Modified",
                })
                .collect(),
        };

        let auth_header = format!(r#"MediaBrowser Token="{api_key}""#);
        let response = self
            .client
            .post(&url)
            .header("Authorization", auth_header)
            .json(&body)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        ensure_success(SERVICE_NAME, response).await?;
        Ok(())
    }
}

#[async_trait]
impl AuthProvider for JellyfinAdapter {
    fn provider_name(&self) -> &'static str {
        SERVICE_NAME
    }

    async fn authenticate(
        &self,
        username: &str,
        password: &str,
        device: &ClientDeviceInfo,
    ) -> Result<ProviderAuthResult, DomainError> {
        let trimmed_user = username.trim();
        if trimmed_user.is_empty() || password.is_empty() {
            return Err(DomainError::InvalidInput(
                "username and password are required".to_string(),
            ));
        }

        let url = format!("{}/Users/AuthenticateByName", self.endpoint.base_url);
        let body = AuthenticateByNameRequest {
            username: trimmed_user,
            pw: password,
        };
        let auth_header = build_auth_client_header(device);

        let response = self
            .client
            .post(&url)
            .header("Authorization", auth_header)
            .json(&body)
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED
            || status == reqwest::StatusCode::FORBIDDEN
            || status == reqwest::StatusCode::BAD_REQUEST
        {
            return Err(DomainError::InvalidCredentials);
        }

        let response = ensure_success(SERVICE_NAME, response).await?;
        let payload: AuthenticateByNameResponse = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let is_admin = payload
            .user
            .policy
            .as_ref()
            .is_some_and(|policy| policy.is_administrator);

        Ok(ProviderAuthResult {
            user: AuthenticatedUser {
                provider: SERVICE_NAME.to_string(),
                external_user_id: payload.user.id,
                username: payload.user.name,
                is_admin,
            },
            access_token: Some(payload.access_token),
        })
    }

    async fn logout(&self, access_token: Option<&str>) -> Result<(), DomainError> {
        let Some(token) = access_token else {
            return Ok(());
        };

        let url = format!("{}/Sessions/Logout", self.endpoint.base_url);
        let response = self
            .client
            .post(&url)
            .header("Authorization", format!(r#"MediaBrowser Token="{token}""#))
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        ensure_success(SERVICE_NAME, response).await?;
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct AuthenticateByNameRequest<'a> {
    username: &'a str,
    pw: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AuthenticateByNameResponse {
    access_token: String,
    user: JellyfinAuthUser,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinAuthUser {
    id: String,
    name: String,
    policy: Option<JellyfinUserPolicy>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinUserPolicy {
    #[serde(default)]
    is_administrator: bool,
    #[serde(default)]
    is_disabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinDirectoryUser {
    id: String,
    name: String,
    policy: Option<JellyfinUserPolicy>,
    last_activity_date: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct CreateJellyfinUserRequest<'a> {
    name: &'a str,
    password: &'a str,
}

#[async_trait]
impl UserAdminProvider for JellyfinAdapter {
    async fn list_users(&self) -> Result<Vec<ManagedUser>, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/Users", self.endpoint.base_url);

        let response = self
            .client
            .get(&url)
            .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let users: Vec<JellyfinDirectoryUser> = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        Ok(users.into_iter().map(map_directory_user).collect())
    }

    async fn create_user(&self, input: CreateUserInput) -> Result<ManagedUser, DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let username = input.username.trim();
        if username.is_empty() || input.password.is_empty() {
            return Err(DomainError::InvalidInput(
                "username and password are required".to_string(),
            ));
        }

        let url = format!("{}/Users/New", self.endpoint.base_url);
        let auth_header = format!(r#"MediaBrowser Token="{api_key}""#);
        let response = self
            .client
            .post(&url)
            .header("Authorization", &auth_header)
            .json(&CreateJellyfinUserRequest {
                name: username,
                password: &input.password,
            })
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        let response = ensure_success(SERVICE_NAME, response).await?;
        let mut created: JellyfinDirectoryUser = response
            .json()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        if input.is_admin {
            let user_url = format!("{}/Users/{}", self.endpoint.base_url, created.id);
            let policy_url = format!("{user_url}/Policy");

            let full_res = self
                .client
                .get(&user_url)
                .header("Authorization", &auth_header)
                .send()
                .await
                .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;
            let full_res = ensure_success(SERVICE_NAME, full_res).await?;
            let mut full_json: serde_json::Value = full_res
                .json()
                .await
                .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

            let mut policy = full_json
                .get_mut("Policy")
                .and_then(|v| v.as_object_mut())
                .cloned()
                .unwrap_or_default();
            policy.insert("IsAdministrator".to_string(), serde_json::Value::Bool(true));

            let update_res = self
                .client
                .post(&policy_url)
                .header("Authorization", &auth_header)
                .json(&policy)
                .send()
                .await
                .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;
            ensure_success(SERVICE_NAME, update_res).await?;

            if let Some(ref mut p) = created.policy {
                p.is_administrator = true;
            } else {
                created.policy = Some(JellyfinUserPolicy {
                    is_administrator: true,
                    is_disabled: false,
                });
            }
        }

        Ok(map_directory_user(created))
    }

    async fn delete_user(&self, external_user_id: &str) -> Result<(), DomainError> {
        let api_key = require_api_key(&self.endpoint, SERVICE_NAME)?;
        let url = format!("{}/Users/{external_user_id}", self.endpoint.base_url);

        let response = self
            .client
            .delete(&url)
            .header("Authorization", format!(r#"MediaBrowser Token="{api_key}""#))
            .send()
            .await
            .map_err(|err| map_reqwest_error(SERVICE_NAME, err))?;

        ensure_success(SERVICE_NAME, response).await?;
        Ok(())
    }
}

fn map_directory_user(raw: JellyfinDirectoryUser) -> ManagedUser {
    let (is_admin, is_disabled) = match raw.policy {
        Some(policy) => (policy.is_administrator, policy.is_disabled),
        None => (false, false),
    };

    ManagedUser {
        external_user_id: raw.id,
        username: raw.name,
        is_admin,
        is_disabled,
        last_activity_date: raw.last_activity_date,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinItemsResponse {
    #[serde(default)]
    items: Vec<JellyfinRawItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinRawItem {
    id: String,
    name: String,
    #[serde(rename = "Type")]
    item_type: String,
    overview: Option<String>,
    production_year: Option<i32>,
    community_rating: Option<f32>,
    path: Option<String>,
    #[serde(default)]
    provider_ids: JellyfinProviderIds,
    #[serde(default)]
    media_sources: Vec<JellyfinMediaSource>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinProviderIds {
    tmdb: Option<String>,
    tvdb: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinMediaSource {
    #[serde(default)]
    media_streams: Vec<JellyfinMediaStream>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct JellyfinMediaStream {
    #[serde(rename = "Type")]
    stream_type: Option<String>,
    height: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct MediaUpdatedRequest<'a> {
    updates: Vec<MediaPathUpdate<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct MediaPathUpdate<'a> {
    path: String,
    update_type: &'a str,
}

fn map_item(raw: JellyfinRawItem) -> Option<LibraryItem> {
    let media_type = match raw.item_type.as_str() {
        "Movie" => MediaType::Movie,
        "Series" => MediaType::Series,
        _ => return None,
    };

    let tmdb_id = raw
        .provider_ids
        .tmdb
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok());
    let tvdb_id = raw
        .provider_ids
        .tvdb
        .as_deref()
        .and_then(|v| v.trim().parse::<i64>().ok());

    let quality = extract_quality(&raw.media_sources);

    Some(LibraryItem {
        jellyfin_id: raw.id,
        tmdb_id,
        tvdb_id,
        media_type,
        title: raw.name,
        overview: raw.overview,
        release_year: raw.production_year,
        rating: raw.community_rating,
        path: raw.path.map(PathBuf::from),
        quality,
    })
}

fn extract_quality(sources: &[JellyfinMediaSource]) -> Option<String> {
    let height = sources
        .first()?
        .media_streams
        .iter()
        .find(|s| s.stream_type.as_deref() == Some("Video"))
        .and_then(|s| s.height)?;

    let label = match height {
        h if h >= 2000 => "2160p",
        h if h >= 1000 => "1080p",
        h if h >= 700 => "720p",
        h if h >= 400 => "480p",
        _ => return Some(format!("{height}p")),
    };

    Some(label.to_string())
}
