use reqwest::{Client, Response, StatusCode};
use std::time::Duration;

use crate::config::ServiceEndpoint;
use domain::errors::DomainError;

/// Builds a shared HTTP client with bounded connect and request timeouts.
pub fn build_client() -> Result<Client, DomainError> {
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|err| DomainError::Upstream {
            service: "http_client",
            message: err.to_string(),
        })
}

/// Builds a streaming HTTP client without a total response timeout for long media transfers.
pub fn build_stream_client() -> Result<Client, DomainError> {
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|err| DomainError::Upstream {
            service: "stream_http_client",
            message: err.to_string(),
        })
}

/// Returns the configured API key for an upstream service or `DomainError::NotConfigured`.
pub fn require_api_key<'a>(
    endpoint: &'a ServiceEndpoint,
    service: &'static str,
) -> Result<&'a str, DomainError> {
    endpoint
        .api_key
        .as_deref()
        .ok_or(DomainError::NotConfigured(service))
}

/// Maps non-success HTTP responses into structured domain errors.
pub async fn ensure_success(
    service: &'static str,
    response: Response,
) -> Result<Response, DomainError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            Err(DomainError::Unauthorized { service })
        }
        StatusCode::NOT_FOUND => Err(DomainError::NotFound(format!("{service} resource"))),
        _ => {
            let body = response.text().await.unwrap_or_default();
            let detail = if body.is_empty() {
                format!("HTTP {status}")
            } else {
                format!("HTTP {status}: {body}")
            };
            Err(DomainError::Upstream {
                service,
                message: detail,
            })
        }
    }
}

/// Converts a transport error from `reqwest` into `DomainError::Upstream`.
pub fn map_reqwest_error(service: &'static str, err: reqwest::Error) -> DomainError {
    DomainError::Upstream {
        service,
        message: err.to_string(),
    }
}

/// Parses an `*arr` `HH:MM:SS` or `D.HH:MM:SS` duration string into whole seconds.
pub fn parse_arr_timeleft(raw: Option<&str>) -> Option<i64> {
    let value = raw?.trim();
    if value.is_empty() {
        return None;
    }

    let (days, rest) = match value.split_once('.') {
        Some((d, r)) => (d.parse::<i64>().ok()?, r),
        None => (0, value),
    };

    let mut parts = rest.split(':');
    let hours = parts.next()?.parse::<i64>().ok()?;
    let minutes = parts.next()?.parse::<i64>().ok()?;
    let seconds_raw = parts.next()?;
    let seconds = seconds_raw
        .split('.')
        .next()
        .unwrap_or(seconds_raw)
        .parse::<i64>()
        .ok()?;

    Some(days * 86_400 + hours * 3_600 + minutes * 60 + seconds)
}

/// Computes download progress percentage in `[0.0, 100.0]` from total and remaining bytes.
pub fn progress_percent(size: f64, sizeleft: f64) -> f32 {
    if size <= 0.0 {
        return 0.0;
    }
    let ratio = ((size - sizeleft) / size).clamp(0.0, 1.0);
    (ratio * 100.0) as f32
}
