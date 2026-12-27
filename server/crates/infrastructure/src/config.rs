use std::{env, net::SocketAddr, path::PathBuf};
use thiserror::Error;

/// Application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub listen_addr: SocketAddr,
    pub database_url: String,
    pub storage_root: PathBuf,
    pub webhook_secret: Option<String>,
    pub reconcile_interval_secs: u64,
    pub jellyfin: ServiceEndpoint,
    pub seerr: ServiceEndpoint,
    pub tmdb: ServiceEndpoint,
    pub radarr: ServiceEndpoint,
    pub sonarr: ServiceEndpoint,
}

/// Connection settings for an upstream media or *arr service.
#[derive(Debug, Clone)]
pub struct ServiceEndpoint {
    pub base_url: String,
    pub api_key: Option<String>,
}

/// Errors raised when loading or validating runtime configuration.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    MissingVar(&'static str),
    #[error("invalid socket address '{0}': {1}")]
    InvalidAddr(String, std::net::AddrParseError),
}

impl AppConfig {
    /// Loads configuration from `.env` (if present) and process environment variables.
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();

        let host = env_or("HOST", "0.0.0.0");
        let port = env_or("PORT", "3000");
        let addr_raw = format!("{host}:{port}");
        let listen_addr = addr_raw
            .parse::<SocketAddr>()
            .map_err(|err| ConfigError::InvalidAddr(addr_raw, err))?;

        let database_url = env::var("DATABASE_URL")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .ok_or(ConfigError::MissingVar("DATABASE_URL"))?;

        let storage_root = PathBuf::from(env_or("STORAGE_ROOT", "/mnt/Storage"));
        let webhook_secret = env::var("WEBHOOK_SECRET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let reconcile_interval_secs = env::var("RECONCILE_INTERVAL_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&v| v >= 10)
            .unwrap_or(300);

        Ok(Self {
            listen_addr,
            database_url,
            storage_root,
            webhook_secret,
            reconcile_interval_secs,
            jellyfin: ServiceEndpoint::from_env("JELLYFIN", "http://jellyfin:8096"),
            seerr: ServiceEndpoint::from_env("SEERR", "http://seerr:5055"),
            tmdb: ServiceEndpoint::from_env("TMDB", "https://api.themoviedb.org/3"),
            radarr: ServiceEndpoint::from_env("RADARR", "http://radarr:7878"),
            sonarr: ServiceEndpoint::from_env("SONARR", "http://sonarr:8989"),
        })
    }
}

impl ServiceEndpoint {
    fn from_env(prefix: &str, default_url: &str) -> Self {
        let url_key = format!("{prefix}_URL");
        let api_key_name = format!("{prefix}_API_KEY");

        let base_url = env::var(&url_key)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| default_url.to_string())
            .trim_end_matches('/')
            .to_string();

        let api_key = env::var(&api_key_name)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        Self { base_url, api_key }
    }
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}
