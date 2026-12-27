use serde::{Deserialize, Serialize};

/// Upstream integration whose connection settings can be overridden in SQLite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Jellyfin,
    Tmdb,
    Seerr,
    Radarr,
    Sonarr,
}

impl ProviderKind {
    pub const ALL: [Self; 5] = [
        Self::Jellyfin,
        Self::Tmdb,
        Self::Seerr,
        Self::Radarr,
        Self::Sonarr,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jellyfin => "jellyfin",
            Self::Tmdb => "tmdb",
            Self::Seerr => "seerr",
            Self::Radarr => "radarr",
            Self::Sonarr => "sonarr",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "jellyfin" => Some(Self::Jellyfin),
            "tmdb" => Some(Self::Tmdb),
            "seerr" => Some(Self::Seerr),
            "radarr" => Some(Self::Radarr),
            "sonarr" => Some(Self::Sonarr),
            _ => None,
        }
    }
}

/// Persisted override for an upstream provider, taking precedence over `.env` defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfigRecord {
    pub provider: ProviderKind,
    pub base_url: String,
    pub api_key: Option<String>,
    pub updated_at: String,
}
