use axum::{
    extract::{Path, State},
    routing::{get, patch},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;

use crate::{
    features::{
        audit,
        auth::{
            application::hash_password,
            domain::{AuthUser, Role},
        },
    },
    shared::{error::AppError, time::unix_timestamp},
    state::AppState,
};

#[derive(Deserialize)]
struct CreateUser {
    username: String,
    password: String,
    role: String,
}

#[derive(Deserialize)]
struct UpdateRole {
    role: String,
}

#[derive(Deserialize)]
struct UpdateActive {
    active: bool,
}

#[derive(FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
struct UserView {
    id: i64,
    username: String,
    role: String,
    active: bool,
    created_at: i64,
    updated_at: i64,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(list).post(create))
        .route("/users/{id}/role", patch(update_role))
        .route("/users/{id}/active", patch(update_active))
}

async fn list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<UserView>>, AppError> {
    user.require_admin()?;
    Ok(Json(
        sqlx::query_as::<_, UserView>(
            "SELECT id, username, role, active, created_at, updated_at FROM users WHERE system = FALSE ORDER BY username",
        )
        .fetch_all(&state.pool)
        .await?,
    ))
}

async fn create(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<CreateUser>,
) -> Result<Json<UserView>, AppError> {
    user.require_admin()?;
    if !(3..=64).contains(&input.username.trim().len())
        || !(12..=1_024).contains(&input.password.len())
    {
        return Err(AppError::BadRequest(
            "username must have 3 to 64 characters and password 12 to 1024 characters".into(),
        ));
    }
    let role =
        Role::parse(&input.role).ok_or_else(|| AppError::BadRequest("invalid role".into()))?;
    let password = input.password;
    let hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))??;
    let now = unix_timestamp();
    let mut transaction = state.pool.begin().await?;
    let created = sqlx::query_as::<_, UserView>(
        r#"INSERT INTO users(username, password_hash, role, created_at, updated_at)
           VALUES($1,$2,$3,$4,$4)
           RETURNING id, username, role, active, created_at, updated_at"#,
    )
    .bind(input.username.trim())
    .bind(hash)
    .bind(role.as_str())
    .bind(now)
    .fetch_one(&mut *transaction)
    .await
    .map_err(map_user_write_error)?;
    audit::application::append(
        &mut transaction,
        &user.username,
        "user.create",
        "user",
        Some(created.id),
        None,
        Some(json!({ "username": created.username, "role": created.role, "active": true })),
        None,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(created))
}

async fn update_role(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<UpdateRole>,
) -> Result<Json<UserView>, AppError> {
    user.require_admin()?;
    if user.id == id {
        return Err(AppError::BadRequest("cannot change your own role".into()));
    }
    let role =
        Role::parse(&input.role).ok_or_else(|| AppError::BadRequest("invalid role".into()))?;
    let mut transaction = state.pool.begin().await?;
    let before = sqlx::query_as::<_, UserView>(
        "SELECT id, username, role, active, created_at, updated_at FROM users WHERE id = $1 AND system = FALSE FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(AppError::NotFound)?;
    let updated = sqlx::query_as::<_, UserView>(
        r#"UPDATE users SET role = $1, updated_at = $2 WHERE id = $3
           RETURNING id, username, role, active, created_at, updated_at"#,
    )
    .bind(role.as_str())
    .bind(unix_timestamp())
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(AppError::NotFound)?;
    sqlx::query("UPDATE sessions SET revoked_at = $1 WHERE user_id = $2 AND revoked_at IS NULL")
        .bind(unix_timestamp())
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    audit::application::append(
        &mut transaction,
        &user.username,
        "user.role.update",
        "user",
        Some(id),
        Some(json!({ "role": before.role })),
        Some(json!({ "role": updated.role })),
        None,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(updated))
}

async fn update_active(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
    Json(input): Json<UpdateActive>,
) -> Result<Json<UserView>, AppError> {
    user.require_admin()?;
    if user.id == id && !input.active {
        return Err(AppError::BadRequest(
            "cannot deactivate your own account".into(),
        ));
    }
    let now = unix_timestamp();
    let mut transaction = state.pool.begin().await?;
    let before = sqlx::query_as::<_, UserView>(
        "SELECT id, username, role, active, created_at, updated_at FROM users WHERE id = $1 AND system = FALSE FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(AppError::NotFound)?;
    let updated = sqlx::query_as::<_, UserView>(
        r#"UPDATE users SET active = $1, updated_at = $2 WHERE id = $3
           RETURNING id, username, role, active, created_at, updated_at"#,
    )
    .bind(input.active)
    .bind(now)
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    if !input.active {
        sqlx::query(
            "UPDATE sessions SET revoked_at = $1 WHERE user_id = $2 AND revoked_at IS NULL",
        )
        .bind(now)
        .bind(id)
        .execute(&mut *transaction)
        .await?;
    }
    audit::application::append(
        &mut transaction,
        &user.username,
        "user.active.update",
        "user",
        Some(id),
        Some(json!({ "active": before.active })),
        Some(json!({ "active": updated.active })),
        None,
    )
    .await?;
    transaction.commit().await?;
    Ok(Json(updated))
}

fn map_user_write_error(error: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(database) = &error {
        if database.code().as_deref() == Some("23505") {
            return AppError::AlreadyExists;
        }
    }
    AppError::Database(error)
}
