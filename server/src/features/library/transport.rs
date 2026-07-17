use std::convert::Infallible;

use axum::{
    body::{Body, Bytes},
    extract::State,
    http::{header, HeaderMap},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};

use crate::{features::auth::domain::AuthUser, shared::error::AppError, state::AppState};

use super::{
    application,
    domain::{ImportRoot, ImportStreamEvent},
    infrastructure, watcher,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/library/roots", get(roots).post(import_root))
        .route("/library/roots/import-stream", post(import_root_stream))
        .route("/library/stats", get(stats))
}

async fn import_root_stream(
    State(state): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<ImportRoot>,
) -> Result<Response, AppError> {
    user.require_admin()?;
    let request_id = headers
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let actor = user.username;
    let path = input.path;
    let task_path = path.clone();
    let task_state = state.clone();
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        match application::import_root_with_progress(
            &task_state.pool,
            task_path.clone(),
            &actor,
            request_id.as_deref(),
            Some(sender.clone()),
        )
        .await
        {
            Ok(summary) => {
                watcher::watch_root(&task_state.media_watcher, std::path::Path::new(&task_path));
                let _ =
                    task_state
                        .events
                        .send(crate::features::events::domain::ServerEvent::library(
                            "library.root.imported",
                        ));
                let _ = sender.send(ImportStreamEvent::Completed { summary });
            }
            Err(error) => {
                let _ = sender.send(ImportStreamEvent::Error {
                    message: error.to_string(),
                });
            }
        }
    });
    let stream = async_stream::stream! {
        while let Some(event) = receiver.recv().await {
            if let Ok(mut line) = serde_json::to_vec(&event) {
                line.push(b'\n');
                yield Ok::<Bytes, Infallible>(Bytes::from(line));
            }
        }
    };
    Response::builder()
        .header(header::CONTENT_TYPE, "application/x-ndjson")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from_stream(stream))
        .map_err(|error| AppError::Internal(error.to_string()))
}

async fn roots(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    Ok(Json(infrastructure::roots(&state.pool).await?))
}

async fn stats(
    State(state): State<AppState>,
    _user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    Ok(Json(infrastructure::stats(&state.pool).await?))
}

async fn import_root(
    State(state): State<AppState>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<ImportRoot>,
) -> Result<impl IntoResponse, AppError> {
    user.require_admin()?;
    let request_id = headers
        .get("x-request-id")
        .and_then(|value| value.to_str().ok());
    let path = input.path;
    let summary =
        application::import_root(&state.pool, path.clone(), &user.username, request_id).await?;
    watcher::watch_root(&state.media_watcher, std::path::Path::new(&path));
    let _ = state
        .events
        .send(crate::features::events::domain::ServerEvent::library(
            "library.root.imported",
        ));
    Ok(Json(summary))
}
