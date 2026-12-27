use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::io::Read;

use crate::{AppState, api::domain_error_response};
use domain::{
    auth::{AuthSession, AuthenticatedUser, ClientDeviceInfo},
    errors::DomainError,
};

pub const SESSION_COOKIE_NAME: &str = "hubarr_session";
const SESSION_MAX_AGE_SECS: u64 = 60 * 60 * 24 * 30;

/// Credentials payload accepted by `POST /api/v1/auth/login`.
#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub device_id: Option<String>,
    #[serde(default)]
    pub device_name: Option<String>,
}

/// Public session payload returned to web, desktop, and TV clients on login.
#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub user: AuthenticatedUser,
    pub token: String,
}

/// Current authenticated identity payload returned by `GET /api/v1/auth/me`.
#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user: AuthenticatedUser,
}

/// Authenticates a user against the configured `AuthProvider` and starts a persisted session.
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> impl IntoResponse {
    let token = match generate_session_token() {
        Ok(token) => token,
        Err(err) => {
            tracing::error!(error = %err, "failed to generate session token");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let device = resolve_client_device(&payload, &token);
    let auth_provider = state.provider_set().await.auth_provider;
    let auth_result = match auth_provider
        .authenticate(&payload.username, &payload.password, &device)
        .await
    {
        Ok(res) => res,
        Err(err) => return domain_error_response(err).into_response(),
    };

    let session = AuthSession {
        id: token.clone(),
        user: auth_result.user.clone(),
        provider_access_token: auth_result.access_token,
        created_at: String::new(),
    };

    if let Err(err) = state.session_repo.create_session(&session).await {
        return domain_error_response(err).into_response();
    }

    let cookie = build_session_cookie(&token, SESSION_MAX_AGE_SECS, is_https_request(&headers));
    let mut response = (
        StatusCode::OK,
        Json(LoginResponse {
            user: auth_result.user,
            token,
        }),
    )
        .into_response();

    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }

    response
}

/// Invalidates the active session both locally and upstream, clearing the browser cookie.
pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(token) = extract_token(&headers)
        && let Ok(Some(session)) = state.session_repo.find_session(&token).await
    {
        let auth_provider = state.provider_set().await.auth_provider;
        if let Err(err) = auth_provider
            .logout(session.provider_access_token.as_deref())
            .await
        {
            tracing::warn!(error = %err, "upstream logout failed");
        }
        let _ = state.session_repo.delete_session(&token).await;
    }

    let cookie = build_session_cookie("", 0, is_https_request(&headers));
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

/// Returns the authenticated user attached by `require_auth`.
pub async fn me(req: Request) -> impl IntoResponse {
    match req.extensions().get::<AuthSession>() {
        Some(session) => (
            StatusCode::OK,
            Json(MeResponse {
                user: session.user.clone(),
            }),
        )
            .into_response(),
        None => unauthorized_response(),
    }
}

/// Middleware enforcing an active user session via `Authorization: Bearer` or `HttpOnly` cookie.
pub async fn require_auth(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let Some(token) = extract_token(req.headers()) else {
        return unauthorized_response();
    };

    authorize_with_token(&state, token, req, next).await
}

/// Middleware for browser-loaded media routes (`<img>`, `<video>`, `<track>`) that also accepts `?token=`.
pub async fn require_media_auth(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let token = extract_token(req.headers()).or_else(|| extract_query_token(req.uri().query()));
    let Some(token) = token else {
        return unauthorized_response();
    };

    authorize_with_token(&state, token, req, next).await
}

async fn authorize_with_token(
    state: &AppState,
    token: String,
    mut req: Request,
    next: Next,
) -> Response {
    match state.session_repo.find_session(&token).await {
        Ok(Some(session)) => {
            req.extensions_mut().insert(session);
            next.run(req).await
        }
        Ok(None) => unauthorized_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

/// Middleware restricting access to sessions whose identity carries administrator privileges.
pub async fn require_admin(req: Request, next: Next) -> Response {
    match req.extensions().get::<AuthSession>() {
        Some(session) if session.user.is_admin => next.run(req).await,
        Some(_) => domain_error_response(DomainError::Forbidden("admin role required"))
            .into_response(),
        None => unauthorized_response(),
    }
}

fn unauthorized_response() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "authentication required" })),
    )
        .into_response()
}

/// Deletes an expired upstream-backed session, clears its cookie, and returns HTTP 401.
pub async fn invalidate_session_response(
    state: &AppState,
    headers: &HeaderMap,
    session_id: &str,
) -> Response {
    let _ = state.session_repo.delete_session(session_id).await;
    let cookie = build_session_cookie("", 0, is_https_request(headers));
    let mut response = (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "session expired" })),
    )
        .into_response();
    if let Ok(value) = HeaderValue::from_str(&cookie) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

fn extract_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth_value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        let mut parts = auth_value.splitn(2, ' ');
        if let (Some(scheme), Some(token)) = (parts.next(), parts.next())
            && scheme.eq_ignore_ascii_case("bearer")
        {
            let trimmed = token.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    for cookie_header in headers.get_all(header::COOKIE) {
        let Ok(raw) = cookie_header.to_str() else {
            continue;
        };
        for pair in raw.split(';') {
            let trimmed = pair.trim();
            if let Some((name, value)) = trimmed.split_once('=')
                && name.trim() == SESSION_COOKIE_NAME
            {
                let token = value.trim();
                if !token.is_empty() {
                    return Some(token.to_string());
                }
            }
        }
    }

    None
}

fn extract_query_token(query: Option<&str>) -> Option<String> {
    let raw = query?;
    for pair in raw.split('&') {
        if let Some((key, value)) = pair.split_once('=')
            && key == "token"
        {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn is_https_request(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|proto| {
            proto
                .split(',')
                .any(|part| part.trim().eq_ignore_ascii_case("https"))
        })
}

fn build_session_cookie(value: &str, max_age_secs: u64, secure: bool) -> String {
    let secure_attr = if secure { "; Secure" } else { "" };
    format!(
        "{SESSION_COOKIE_NAME}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure_attr}"
    )
}

fn resolve_client_device(payload: &LoginRequest, fallback_token: &str) -> ClientDeviceInfo {
    let device_id = payload
        .device_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| format!("hubarr-{}", &fallback_token[..16]));
    let device_name = payload
        .device_name
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| "hubarr".to_string());
    ClientDeviceInfo {
        device_id,
        device_name,
    }
}

fn generate_session_token() -> Result<String, std::io::Error> {
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_bearer_token_over_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::AUTHORIZATION,
            HeaderValue::from_static("Bearer bearer_tok"),
        );
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("other=1; hubarr_session=cookie_tok"),
        );
        assert_eq!(extract_token(&headers).as_deref(), Some("bearer_tok"));
    }

    #[test]
    fn extracts_session_cookie_when_bearer_absent() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("foo=bar; hubarr_session=abc123; baz=qux"),
        );
        assert_eq!(extract_token(&headers).as_deref(), Some("abc123"));
    }

    #[test]
    fn extracts_query_token_for_media_routes() {
        assert_eq!(extract_query_token(Some("foo=1&token=xyz789&bar=2")).as_deref(), Some("xyz789"));
        assert_eq!(extract_query_token(Some("token=")), None);
        assert_eq!(extract_query_token(None), None);
    }

    #[test]
    fn builds_cookie_with_conditional_secure_attribute() {
        let http = build_session_cookie("tok", 3600, false);
        assert!(http.contains("HttpOnly"));
        assert!(http.contains("SameSite=Lax"));
        assert!(!http.contains("; Secure"));

        let https = build_session_cookie("tok", 3600, true);
        assert!(https.contains("; Secure"));
    }
}
