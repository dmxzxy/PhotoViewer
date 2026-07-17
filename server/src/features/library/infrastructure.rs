use sqlx::PgPool;

use super::domain::{LibraryRoot, LibraryStats};

pub async fn roots(pool: &PgPool) -> Result<Vec<LibraryRoot>, sqlx::Error> {
    sqlx::query_as::<_, LibraryRoot>(
        r#"SELECT r.id, r.path, r.name, r.online, r.last_scan_at,
           COUNT(m.id) FILTER (WHERE m.deleted_at IS NULL AND m.trashed_at IS NULL) AS photo_count
           FROM library_roots r
           LEFT JOIN media m ON m.root_id = r.id
           GROUP BY r.id ORDER BY r.created_at DESC"#,
    )
    .fetch_all(pool)
    .await
}

pub async fn stats(pool: &PgPool) -> Result<LibraryStats, sqlx::Error> {
    sqlx::query_as::<_, LibraryStats>(
        r#"SELECT
           COUNT(*)::BIGINT AS total_count,
           COALESCE(SUM(size_bytes), 0)::BIGINT AS total_size_bytes,
           COUNT(*) FILTER (WHERE favorite)::BIGINT AS favorite_count,
           COUNT(DISTINCT directory)::BIGINT AS folder_count,
           COALESCE(MAX(indexed_at), 0)::BIGINT AS last_indexed_at
           FROM media WHERE deleted_at IS NULL AND trashed_at IS NULL"#,
    )
    .fetch_one(pool)
    .await
}
