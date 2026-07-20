use axum::{
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
struct Health {
    status: &'static str,
    service: &'static str,
    database: &'static str,
    roots_online: i64,
    roots_offline: i64,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/health", get(health))
}

async fn health(State(state): State<AppState>) -> Response {
    let roots = sqlx::query_as::<_, (i64, i64)>(
        "SELECT COUNT(*) FILTER (WHERE online), COUNT(*) FILTER (WHERE NOT online) FROM library_roots",
    )
    .fetch_one(&state.pool)
    .await;
    match roots {
        Ok((roots_online, roots_offline)) => Json(Health {
            status: if roots_offline > 0 { "degraded" } else { "ok" },
            service: "photoviewer-server",
            database: "ok",
            roots_online,
            roots_offline,
        })
        .into_response(),
        Err(error) => {
            tracing::error!(%error, "health check database query failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(Health {
                    status: "unavailable",
                    service: "photoviewer-server",
                    database: "unavailable",
                    roots_online: 0,
                    roots_offline: 0,
                }),
            )
                .into_response()
        }
    }
}
