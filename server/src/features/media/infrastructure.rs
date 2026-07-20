use sqlx::{PgPool, Postgres, QueryBuilder};

use super::domain::{Media, MediaFilter};

const SELECT_MEDIA: &str = r#"SELECT
    id, root_id, path, name, directory, extension, media_type,
    size_bytes, width, height, modified_at, favorite, version, indexed_at
    FROM media"#;

pub async fn list(pool: &PgPool, filter: &MediaFilter) -> Result<(Vec<Media>, i64), sqlx::Error> {
    let visibility = if filter.trashed_only.unwrap_or(false) {
        " WHERE deleted_at IS NULL AND trashed_at IS NOT NULL"
    } else {
        " WHERE deleted_at IS NULL AND trashed_at IS NULL"
    };
    let mut count = QueryBuilder::<Postgres>::new("SELECT COUNT(*) FROM media");
    count.push(visibility);
    apply_filters(&mut count, filter);
    let total: i64 = count.build_query_scalar().fetch_one(pool).await?;

    let mut query = QueryBuilder::<Postgres>::new(SELECT_MEDIA);
    query.push(visibility);
    apply_filters(&mut query, filter);
    match filter.sort_by.as_deref() {
        Some("name") => query.push(" ORDER BY lower(name) ASC, id ASC"),
        Some("oldest") => query.push(" ORDER BY modified_at ASC, id ASC"),
        Some("size") => query.push(" ORDER BY size_bytes DESC, id DESC"),
        _ => query.push(" ORDER BY modified_at DESC, id DESC"),
    };
    query
        .push(" LIMIT ")
        .push_bind(filter.limit.unwrap_or(240).clamp(1, 500))
        .push(" OFFSET ")
        .push_bind(filter.offset.unwrap_or(0).max(0));
    let items = query.build_query_as::<Media>().fetch_all(pool).await?;
    Ok((items, total))
}

fn apply_filters<'a>(query: &mut QueryBuilder<'a, Postgres>, filter: &'a MediaFilter) {
    if let Some(search) = filter
        .search
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        let pattern = format!("%{}%", search.trim());
        query.push(" AND (name ILIKE ").push_bind(pattern.clone());
        query
            .push(" OR directory ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
    if filter.favorites_only.unwrap_or(false) {
        query.push(" AND favorite = TRUE");
    }
    if let Some(root) = filter
        .root
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        query.push(" AND left(path, length(").push_bind(root);
        query.push(")) = ").push_bind(root);
        query
            .push(" AND substring(path from length(")
            .push_bind(root)
            .push(") + 1 for 1) IN ('\\', '/')");
    }
    if let Some(media_type) = filter.media_type.as_deref() {
        if matches!(media_type, "image" | "video") {
            query.push(" AND media_type = ").push_bind(media_type);
        }
    }
}

pub async fn get(pool: &PgPool, id: i64) -> Result<Option<Media>, sqlx::Error> {
    sqlx::query_as::<_, Media>(&format!(
        "{SELECT_MEDIA} WHERE id = $1 AND deleted_at IS NULL AND trashed_at IS NULL"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
}
