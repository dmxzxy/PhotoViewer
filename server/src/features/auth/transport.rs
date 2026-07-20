use axum::{
    extract::{ConnectInfo, FromRequestParts, State},
    http::request::Parts,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use std::net::SocketAddr;

use crate::{config::AuthMode, shared::error::AppError, state::AppState};

use super::{
    application,
    domain::{AuthUser, LoginRequest, LoginResponse},
    extractor::raw_bearer,
};

pub fn public_routes() -> Router<AppState> {
    Router::new()
        .route("/auth/config", get(auth_config))
        .route("/auth/login", post(login))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthConfig {
    auth_mode: &'static str,
    user: Option<AuthUser>,
}

async fn auth_config(State(state): State<AppState>) -> Json<AuthConfig> {
    Json(AuthConfig {
        auth_mode: state.auth_mode.as_str(),
        user: state.trusted_user,
    })
}

pub fn session_routes() -> Router<AppState> {
    Router::new()
        .route("/auth/me", get(me))
        .route("/auth/logout", post(logout))
}

async fn login(
    State(state): State<AppState>,
    ConnectInfo(connection): ConnectInfo<SocketAddr>,
    Json(input): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, AppError> {
    if state.auth_mode == AuthMode::Trusted {
        return Err(AppError::BadRequest(
            "account login is disabled in trusted home mode".into(),
        ));
    }
    if input.username.trim().is_empty()
        || input.username.len() > 64
        || input.password.is_empty()
        || input.password.len() > 1_024
    {
        return Err(AppError::BadRequest(
            "invalid username or password length".into(),
        ));
    }
    let peer = connection.ip().to_string();
    let key = format!("{peer}:{}", input.username.trim().to_lowercase());
    if !state.login_limiter.check(&key) {
        return Err(AppError::TooManyRequests);
    }
    match application::login(
        &state.pool,
        &input.username,
        &input.password,
        state.session_ttl_seconds,
    )
    .await
    {
        Ok(response) => {
            state.login_limiter.clear(&key);
            Ok(Json(response))
        }
        Err(error) => {
            if matches!(error, AppError::Unauthorized) {
                state.login_limiter.record_failure(key);
            }
            Err(error)
        }
    }
}

async fn me(user: AuthUser) -> Json<AuthUser> {
    Json(user)
}

struct RawToken(String);

impl FromRequestParts<AppState> for RawToken {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        if state.auth_mode == AuthMode::Trusted {
            return Ok(Self(String::new()));
        }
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
