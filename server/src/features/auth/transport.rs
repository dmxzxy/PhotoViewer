use axum::{
    extract::{FromRequestParts, State},
    http::request::Parts,
    routing::{get, post},
    Json, Router,
};

use crate::{shared::error::AppError, state::AppState};

use super::{
    application,
    domain::{AuthUser, LoginRequest, LoginResponse},
    extractor::raw_bearer,
};

pub fn public_routes() -> Router<AppState> {
    Router::new().route("/auth/login", post(login))
}

pub fn session_routes() -> Router<AppState> {
    Router::new()
        .route("/auth/me", get(me))
        .route("/auth/logout", post(logout))
}

async fn login(
    State(state): State<AppState>,
    Json(input): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    Ok(Json(
        application::login(
            &state.pool,
            &input.username,
            &input.password,
            state.session_ttl_seconds,
        )
        .await?,
    ))
}

async fn me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

struct RawToken(String);

impl FromRequestParts<AppState> for RawToken {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &AppState) -> Result<Self, AppError> {
        raw_bearer(parts)
            .map(|value| Self(value.to_owned()))
            .ok_or(AppError::Unauthorized)
    }
}

async fn logout(
    State(state): State<AppState>,
    _user: AuthUser,
    RawToken(token): RawToken,
) -> Result<Json<serde_json::Value>, AppError> {
    application::logout(&state.pool, &token).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
