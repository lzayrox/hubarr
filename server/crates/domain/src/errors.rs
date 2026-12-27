use thiserror::Error;

/// Errors raised by domain ports and application use cases.
#[derive(Debug, Error)]
pub enum DomainError {
    #[error("resource not found: {0}")]
    NotFound(String),
    #[error("upstream authentication failed for {service}")]
    Unauthorized { service: &'static str },
    #[error("upstream service '{service}' is unavailable: {message}")]
    Upstream {
        service: &'static str,
        message: String,
    },
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("invalid username or password")]
    InvalidCredentials,
    #[error("forbidden: {0}")]
    Forbidden(&'static str),
    #[error("operation not configured: {0}")]
    NotConfigured(&'static str),
}
