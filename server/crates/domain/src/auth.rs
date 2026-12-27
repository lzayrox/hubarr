use serde::{Deserialize, Serialize};

/// Provider-agnostic identity exposed to application handlers and API clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthenticatedUser {
    pub provider: String,
    pub external_user_id: String,
    pub username: String,
    pub is_admin: bool,
}

/// Client device identity forwarded to upstream providers to isolate concurrent sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientDeviceInfo {
    pub device_id: String,
    pub device_name: String,
}

/// Active session persisted by the backend without leaking provider tokens to clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthSession {
    pub id: String,
    pub user: AuthenticatedUser,
    pub provider_access_token: Option<String>,
    pub created_at: String,
}

/// Identity and optional upstream token returned by an `AuthProvider` after login.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderAuthResult {
    pub user: AuthenticatedUser,
    pub access_token: Option<String>,
}

/// Provider-agnostic user summary returned to admin dashboards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedUser {
    pub external_user_id: String,
    pub username: String,
    pub is_admin: bool,
    pub is_disabled: bool,
    pub last_activity_date: Option<String>,
}

/// Input payload for provisioning a new user account upstream.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CreateUserInput {
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub is_admin: bool,
}
