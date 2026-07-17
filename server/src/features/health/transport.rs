use axum::{routing::get, Json, Router};
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
struct Health {
    status: &'static str,
    service: &'static str,
}

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/health",
        get(|| async {
            Json(Health {
                status: "ok",
                service: "photoviewer-server",
            })
        }),
    )
}
