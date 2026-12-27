pub mod auth;
pub mod playback;
pub mod providers;
pub mod series;
pub mod users;
pub mod webhooks;

use axum::{Json, http::StatusCode, response::IntoResponse};
use serde::Serialize;

use domain::errors::DomainError;

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

/// Translates a `DomainError` into an HTTP status code and JSON error payload.
pub fn domain_error_response(err: DomainError) -> impl IntoResponse {
    let status = match &err {
        DomainError::NotFound(_) => StatusCode::NOT_FOUND,
        DomainError::InvalidInput(_) => StatusCode::BAD_REQUEST,
        DomainError::InvalidCredentials => StatusCode::UNAUTHORIZED,
        DomainError::Forbidden(_) => StatusCode::FORBIDDEN,
        DomainError::NotConfigured(_) => StatusCode::SERVICE_UNAVAILABLE,
        DomainError::Unauthorized { .. } | DomainError::Upstream { .. } => StatusCode::BAD_GATEWAY,
    };

    (
        status,
        Json(ErrorBody {
            error: err.to_string(),
        }),
    )
}
