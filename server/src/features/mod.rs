pub mod audit;
pub mod auth;
pub mod events;
pub mod health;
pub mod library;
pub mod media;
pub mod users;

use axum::Router;

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(health::transport::routes())
        .nest("/api/v1", auth::transport::public_routes())
        .nest(
            "/api/v1",
            library::transport::routes()
                .merge(media::transport::routes())
                .merge(audit::transport::routes())
                .merge(auth::transport::session_routes())
                .merge(events::transport::routes())
                .merge(users::transport::routes()),
        )
        .with_state(state)
}
