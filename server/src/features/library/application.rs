use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Instant,
    time::UNIX_EPOCH,
};

use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::mpsc::UnboundedSender;
use walkdir::WalkDir;

use crate::{
    features::audit,
    shared::{error::AppError, time::unix_timestamp},
};

use super::domain::{DiscoveredMedia, ImportProgress, ImportStreamEvent, ImportSummary};

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"];
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "ogv"];

pub async fn import_root(
    pool: &PgPool,
    path: String,
    actor_id: &str,
    request_id: Option<&str>,
) -> Result<ImportSummary, AppError> {
    import_root_with_progress(pool, path, actor_id, request_id, None).await
}

pub async fn import_root_with_progress(
    pool: &PgPool,
    path: String,
    actor_id: &str,
    request_id: Option<&str>,
    progress: Option<UnboundedSender<ImportStreamEvent>>,
) -> Result<ImportSummary, AppError> {
    let root = tokio::task::spawn_blocking(move || PathBuf::from(path).canonicalize())
        .await
        .map_err(|error| AppError::Internal(error.to_string()))??;
    if !root.is_dir() {
        return Err(AppError::BadRequest(
            "path is not an accessible directory".into(),
        ));
    }
    let root_for_scan = root.clone();
    send_progress(&progress, ImportProgress::Scanning { discovered: 0 });
    let scan_progress = progress.clone();
    let (media, skipped_count) = tokio::task::spawn_blocking(move || {
        scan_with_progress(&root_for_scan, |discovered| {
            send_progress(&scan_progress, ImportProgress::Scanning { discovered });
        })
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?;
    let now = unix_timestamp();
    let root_text = root.to_string_lossy().to_string();
    let name = root
        .file_name()
        .unwrap_or(root.as_os_str())
        .to_string_lossy()
        .to_string();
    let mut transaction = pool.begin().await?;
    let root_id: i64 = sqlx::query_scalar(
        r#"INSERT INTO library_roots(path, name, online, last_scan_at, created_at, updated_at)
           VALUES($1, $2, TRUE, $3, $3, $3)
           ON CONFLICT(path) DO UPDATE SET
             name = excluded.name, online = TRUE,
             last_scan_at = excluded.last_scan_at, updated_at = excluded.updated_at
           RETURNING id"#,
    )
    .bind(&root_text)
    .bind(&name)
    .bind(now)
    .fetch_one(&mut *transaction)
    .await?;
    let seen = media
        .iter()
        .map(|item| item.path.clone())
        .collect::<HashSet<_>>();
    let existing = sqlx::query_as::<_, (i64, String, bool)>(
        "SELECT id, path, deleted_at IS NOT NULL FROM media WHERE root_id = $1 FOR UPDATE",
    )
    .bind(root_id)
    .fetch_all(&mut *transaction)
    .await?;
    let restored_count = existing
        .iter()
        .filter(|(_, path, deleted)| *deleted && seen.contains(path))
        .count() as u64;
    send_progress(
        &progress,
        ImportProgress::Indexing {
            processed: 0,
            total: media.len(),
        },
    );
    for (index, item) in media.iter().enumerate() {
        upsert_media(&mut transaction, root_id, item, now).await?;
        let processed = index + 1;
        if processed == media.len() || processed % 100 == 0 {
            send_progress(
                &progress,
                ImportProgress::Indexing {
                    processed,
                    total: media.len(),
                },
            );
        }
    }
    let missing_ids = if skipped_count == 0 {
        existing
            .iter()
            .filter(|(_, path, deleted)| !*deleted && !seen.contains(path))
            .map(|(id, _, _)| *id)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let missing_count = if missing_ids.is_empty() {
        0
    } else {
        sqlx::query("UPDATE media SET deleted_at = $1, version = version + 1 WHERE id = ANY($2)")
            .bind(now)
            .bind(&missing_ids)
            .execute(&mut *transaction)
            .await?
            .rows_affected()
    };
    audit::application::append(
        &mut transaction,
        actor_id,
        "library.root.import",
        "library_root",
        Some(root_id),
        None,
        Some(json!({
            "path": root_text,
            "indexedCount": media.len(),
            "missingCount": missing_count
        })),
        request_id,
    )
    .await?;
    transaction.commit().await?;
    Ok(ImportSummary {
        root_id,
        indexed_count: media.len(),
        restored_count,
        missing_count,
        skipped_count,
    })
}

fn send_progress(progress: &Option<UnboundedSender<ImportStreamEvent>>, value: ImportProgress) {
    if let Some(progress) = progress {
        let _ = progress.send(ImportStreamEvent::Progress { progress: value });
    }
}

async fn upsert_media(
    transaction: &mut Transaction<'_, Postgres>,
    root_id: i64,
    item: &DiscoveredMedia,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO media(
          root_id, path, name, directory, extension, media_type,
          size_bytes, width, height, modified_at, indexed_at
        ) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
        ON CONFLICT(path) DO UPDATE SET
          root_id = excluded.root_id,
          name = excluded.name,
          directory = excluded.directory,
          extension = excluded.extension,
          media_type = excluded.media_type,
          size_bytes = excluded.size_bytes,
          width = excluded.width,
          height = excluded.height,
          modified_at = excluded.modified_at,
          indexed_at = excluded.indexed_at,
          deleted_at = NULL,
          version = CASE WHEN
            media.size_bytes IS DISTINCT FROM excluded.size_bytes OR
            media.modified_at IS DISTINCT FROM excluded.modified_at OR
            media.deleted_at IS NOT NULL
          THEN media.version + 1 ELSE media.version END"#,
    )
    .bind(root_id)
    .bind(&item.path)
    .bind(&item.name)
    .bind(&item.directory)
    .bind(&item.extension)
    .bind(item.media_type)
    .bind(item.size_bytes)
    .bind(item.width)
    .bind(item.height)
    .bind(item.modified_at)
    .bind(now)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

pub(crate) fn scan(root: &Path) -> (Vec<DiscoveredMedia>, usize) {
    scan_with_progress(root, |_| {})
}

fn scan_with_progress(
    root: &Path,
    mut on_progress: impl FnMut(usize),
) -> (Vec<DiscoveredMedia>, usize) {
    let mut media = Vec::new();
    let mut skipped = 0;
    let mut last_progress = Instant::now();
    for entry in WalkDir::new(root).follow_links(false) {
        match entry {
            Ok(entry) if entry.file_type().is_file() => {
                if let Some(item) = read_media(entry.path()) {
                    media.push(item);
                    if media.len() == 1
                        || media.len() % 100 == 0
                        || last_progress.elapsed().as_millis() >= 150
                    {
                        on_progress(media.len());
                        last_progress = Instant::now();
                    }
                }
            }
            Err(_) => skipped += 1,
            _ => {}
        }
    }
    on_progress(media.len());
    (media, skipped)
}

pub(crate) fn read_media(path: &Path) -> Option<DiscoveredMedia> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    let media_type = if IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        "image"
    } else if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
        "video"
    } else {
        return None;
    };
    let metadata = path.metadata().ok()?;
    let dimensions = (media_type == "image")
        .then(|| imagesize::size(path).ok())
        .flatten();
    Some(DiscoveredMedia {
        path: path.to_string_lossy().to_string(),
        name: path.file_name()?.to_string_lossy().to_string(),
        directory: path.parent()?.to_string_lossy().to_string(),
        extension,
        media_type,
        size_bytes: metadata.len() as i64,
        width: dimensions.map(|value| value.width as i64),
        height: dimensions.map(|value| value.height as i64),
        modified_at: metadata
            .modified()
            .ok()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_micros()
            .min(i64::MAX as u128) as i64,
    })
}
