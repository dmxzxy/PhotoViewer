use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use sqlx::{Postgres, QueryBuilder};

use crate::{features::auth::domain::AuthUser, shared::error::AppError, state::AppState};

use super::domain::{AuditEvent, AuditFilter};

pub fn routes() -> Router<AppState> {
    Router::new().route("/audit", get(list))
}

async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<AuditFilter>,
) -> Result<Json<Vec<AuditEvent>>, AppError> {
    user.require_admin()?;
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT id, actor_id, action, entity_type, entity_id, before_state, after_state, request_id, created_at FROM audit_events WHERE TRUE",
    );
    if let Some(actor) = filter.actor_id {
        query.push(" AND actor_id = ").push_bind(actor);
    }
    if let Some(entity_type) = filter.entity_type {
        query.push(" AND entity_type = ").push_bind(entity_type);
    }
    if let Some(entity_id) = filter.entity_id {
        query.push(" AND entity_id = ").push_bind(entity_id);
    }
    query
        .push(" ORDER BY created_at DESC, id DESC LIMIT ")
        .push_bind(filter.limit.unwrap_or(100).clamp(1, 500))
        .push(" OFFSET ")
        .push_bind(filter.offset.unwrap_or(0).max(0));
    Ok(Json(query.build_query_as().fetch_all(&state.pool).await?))
}
