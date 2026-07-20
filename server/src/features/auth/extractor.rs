use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
};

use crate::{config::AuthMode, shared::error::AppError, state::AppState};

use super::{application, domain::AuthUser};

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if state.auth_mode == AuthMode::Trusted {
            return state
                .trusted_user
                .clone()
                .ok_or_else(|| AppError::Internal("trusted user is not initialized".into()));
        }
        let bearer = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "));
        let query_token = parts.uri.query().and_then(|query| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix("access_token="))
        });
        let token = bearer.or(query_token).ok_or(AppError::Unauthorized)?;
        application::authenticate(&state.pool, token).await
    }
}

pub fn raw_bearer(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}
