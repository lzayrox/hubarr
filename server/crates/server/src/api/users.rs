use axum::{
    Json,
    extract::{Extension, Path, State},
    http::StatusCode,
    response::IntoResponse,
};

use crate::{AppState, api::domain_error_response};
use domain::{
    auth::{AuthSession, CreateUserInput},
    errors::DomainError,
};

/// Lists all accounts provisioned in the active identity provider.
pub async fn list_users(State(state): State<AppState>) -> impl IntoResponse {
    let user_admin = state.provider_set().await.user_admin;
    match user_admin.list_users().await {
        Ok(users) => (StatusCode::OK, Json(users)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

/// Creates a new user account in the active identity provider.
pub async fn create_user(
    State(state): State<AppState>,
    Json(payload): Json<CreateUserInput>,
) -> impl IntoResponse {
    let username = payload.username.trim();
    if username.is_empty() || payload.password.is_empty() {
        return domain_error_response(DomainError::InvalidInput(
            "username and password are required".to_string(),
        ))
        .into_response();
    }

    let user_admin = state.provider_set().await.user_admin;
    match user_admin
        .create_user(CreateUserInput {
            username: username.to_string(),
            password: payload.password,
            is_admin: payload.is_admin,
        })
        .await
    {
        Ok(user) => (StatusCode::CREATED, Json(user)).into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}

/// Deletes an upstream user account while preventing admins from deleting their active session user.
pub async fn delete_user(
    State(state): State<AppState>,
    Extension(session): Extension<AuthSession>,
    Path(external_user_id): Path<String>,
) -> impl IntoResponse {
    let target = external_user_id.trim();
    if target.is_empty()
        || !target
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return domain_error_response(DomainError::InvalidInput("invalid user id".to_string()))
            .into_response();
    }

    if session.user.external_user_id == target {
        return domain_error_response(DomainError::InvalidInput(
            "cannot delete the currently signed-in account".to_string(),
        ))
        .into_response();
    }

    let user_admin = state.provider_set().await.user_admin;
    match user_admin.delete_user(target).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => domain_error_response(err).into_response(),
    }
}
