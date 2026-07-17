use serde_json::json;
use sqlx::PgPool;

use crate::{features::audit, shared::error::AppError};

use super::{
    domain::{CreateEdit, Media, MediaEdit, MediaFilter, MediaPage},
    infrastructure,
};

pub async fn list(pool: &PgPool, filter: MediaFilter) -> Result<MediaPage, AppError> {
    let (items, total) = infrastructure::list(pool, &filter).await?;
    Ok(MediaPage {
        items: items.into_iter().map(Into::into).collect(),
        total,
    })
}

pub async fn set_favorite(
    pool: &PgPool,
    id: i64,
    favorite: bool,
    expected_version: i64,
    actor_id: &str,
    request_id: Option<&str>,
) -> Result<Media, AppError> {
    let mut transaction = pool.begin().await?;
    let before = sqlx::query_as::<_, Media>(
        r#"SELECT id, root_id, path, name, directory, extension, media_type,
           size_bytes, width, height, modified_at, favorite, version, indexed_at
           FROM media WHERE id = $1 AND deleted_at IS NULL AND trashed_at IS NULL FOR UPDATE"#,
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(AppError::NotFound)?;
    if before.version != expected_version {
        return Err(AppError::Conflict);
    }
    let after = sqlx::query_as::<_, Media>(
        r#"UPDATE media SET favorite = $1, version = version + 1
           WHERE id = $2 RETURNING
           id, root_id, path, name, directory, extension, media_type,
           size_bytes, width, height, modified_at, favorite, version, indexed_at"#,
    )
    .bind(favorite)
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    audit::application::append(
        &mut transaction,
        actor_id,
        "media.favorite.set",
        "media",
        Some(id),
        Some(json!({ "favorite": before.favorite, "version": before.version })),
        Some(json!({ "favorite": after.favorite, "version": after.version })),
        request_id,
    )
    .await?;
    transaction.commit().await?;
    Ok(after)
}

pub async fn move_to_trash(
    pool: &PgPool,
    id: i64,
    expected_version: i64,
    actor_id: &str,
    request_id: Option<&str>,
) -> Result<Media, AppError> {
    set_trash_state(pool, id, expected_version, actor_id, request_id, true).await
}

pub async fn restore_from_trash(
    pool: &PgPool,
    id: i64,
    expected_version: i64,
    actor_id: &str,
    request_id: Option<&str>,
) -> Result<Media, AppError> {
    set_trash_state(pool, id, expected_version, actor_id, request_id, false).await
}

async fn set_trash_state(
    pool: &PgPool,
    id: i64,
    expected_version: i64,
    actor_id: &str,
    request_id: Option<&str>,
    trash: bool,
) -> Result<Media, AppError> {
    let mut transaction = pool.begin().await?;
    let select = if trash {
        r#"SELECT id, root_id, path, name, directory, extension, media_type,
           size_bytes, width, height, modified_at, favorite, version, indexed_at
           FROM media WHERE id = $1 AND deleted_at IS NULL AND trashed_at IS NULL FOR UPDATE"#
    } else {
        r#"SELECT id, root_id, path, name, directory, extension, media_type,
           size_bytes, width, height, modified_at, favorite, version, indexed_at
           FROM media WHERE id = $1 AND deleted_at IS NULL AND trashed_at IS NOT NULL FOR UPDATE"#
    };
    let before = sqlx::query_as::<_, Media>(select)
        .bind(id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(AppError::NotFound)?;
    if before.version != expected_version {
        return Err(AppError::Conflict);
    }
    let now = crate::shared::time::unix_timestamp();
    let after = sqlx::query_as::<_, Media>(
        r#"UPDATE media SET trashed_at = $1, trashed_by = $2, version = version + 1
           WHERE id = $3 RETURNING
           id, root_id, path, name, directory, extension, media_type,
           size_bytes, width, height, modified_at, favorite, version, indexed_at"#,
    )
    .bind(trash.then_some(now))
    .bind(trash.then_some(actor_id))
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    audit::application::append(
        &mut transaction,
        actor_id,
        if trash {
            "media.trash"
        } else {
            "media.restore"
        },
        "media",
        Some(id),
        Some(json!({ "version": before.version, "trashed": !trash })),
        Some(json!({ "version": after.version, "trashed": trash })),
        request_id,
    )
    .await?;
    transaction.commit().await?;
    Ok(after)
}

pub async fn create_edit(
    pool: &PgPool,
    id: i64,
    input: CreateEdit,
    user_id: i64,
    actor_id: &str,
    request_id: Option<&str>,
) -> Result<MediaEdit, AppError> {
    input.operations.validate()?;
    let mut transaction = pool.begin().await?;
    let media = sqlx::query_as::<_, Media>(
        r#"SELECT id, root_id, path, name, directory, extension, media_type,
           size_bytes, width, height, modified_at, favorite, version, indexed_at
           FROM media WHERE id = $1 AND deleted_at IS NULL AND trashed_at IS NULL FOR UPDATE"#,
    )
    .bind(id)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(AppError::NotFound)?;
    if media.version != input.expected_version {
        return Err(AppError::Conflict);
    }
    let revision: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(revision), 0) + 1 FROM media_edits WHERE media_id = $1",
    )
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    let new_version: i64 = sqlx::query_scalar(
        "UPDATE media SET version = version + 1 WHERE id = $1 RETURNING version",
    )
    .bind(id)
    .fetch_one(&mut *transaction)
    .await?;
    let operations = serde_json::to_value(&input.operations)
        .map_err(|error| AppError::Internal(error.to_string()))?;
    let edit = sqlx::query_as::<_, MediaEdit>(
        r#"INSERT INTO media_edits(
           media_id, revision, media_version, operations, note, created_by, created_at
           ) VALUES($1,$2,$3,$4,$5,$6,$7)
           RETURNING id, media_id, revision, media_version, operations, note, created_by, created_at"#,
    )
    .bind(id)
    .bind(revision)
    .bind(new_version)
    .bind(&operations)
    .bind(input.note)
    .bind(user_id)
    .bind(crate::shared::time::unix_timestamp())
    .fetch_one(&mut *transaction)
    .await?;
    audit::application::append(
        &mut transaction,
        actor_id,
        "media.edit.create",
        "media",
        Some(id),
        Some(json!({ "version": media.version })),
        Some(json!({
            "version": new_version,
            "revision": revision,
            "operations": operations
        })),
        request_id,
    )
    .await?;
    transaction.commit().await?;
    Ok(edit)
}

pub async fn list_edits(pool: &PgPool, id: i64) -> Result<Vec<MediaEdit>, AppError> {
    Ok(sqlx::query_as::<_, MediaEdit>(
        r#"SELECT id, media_id, revision, media_version, operations, note, created_by, created_at
           FROM media_edits WHERE media_id = $1 ORDER BY revision DESC"#,
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}
