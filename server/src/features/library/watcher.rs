use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use notify::{event::EventKind, Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use sqlx::{PgPool, Postgres, Transaction};
use tokio::sync::{broadcast, mpsc};
use tracing::{info, warn};

use crate::features::events::domain::ServerEvent;
use crate::shared::time::unix_timestamp;

use super::{
    application::{read_media, scan},
    domain::DiscoveredMedia,
};

type SharedWatcher = Arc<Mutex<RecommendedWatcher>>;

pub fn create(
    pool: PgPool,
    event_bus: broadcast::Sender<ServerEvent>,
) -> notify::Result<RecommendedWatcher> {
    let (sender, mut receiver) = mpsc::unbounded_channel::<notify::Result<Event>>();
    let watcher = RecommendedWatcher::new(
        move |event| {
            let _ = sender.send(event);
        },
        Config::default(),
    )?;
    tokio::spawn(async move {
        while let Some(first) = receiver.recv().await {
            let mut file_events = HashMap::<PathBuf, EventKind>::new();
            collect(first, &mut file_events);
            tokio::time::sleep(Duration::from_millis(350)).await;
            while let Ok(event) = receiver.try_recv() {
                collect(event, &mut file_events);
            }
            match apply_events(&pool, file_events).await {
                Ok(changed) if changed > 0 => {
                    let _ = event_bus.send(ServerEvent::library("library.index.updated"));
                }
                Ok(_) => {}
                Err(error) => warn!(%error, "failed to apply incremental media events"),
            }
        }
    });
    Ok(watcher)
}

pub async fn watch_existing_roots(pool: &PgPool, watcher: &SharedWatcher) {
    let roots = load_roots(pool).await;
    for (_, root) in roots {
        watch_root(watcher, &root);
    }
}

pub fn watch_root(watcher: &SharedWatcher, path: &Path) {
    let Ok(path) = path.canonicalize() else {
        return;
    };
    if let Ok(mut watcher) = watcher.lock() {
        if let Err(error) = watcher.watch(&path, RecursiveMode::Recursive) {
            warn!(path = %path.display(), %error, "unable to watch library root");
        } else {
            info!(path = %path.display(), "watching library root");
        }
    }
}

pub fn start_periodic_reconciliation(
    pool: PgPool,
    event_bus: broadcast::Sender<ServerEvent>,
    interval_duration: Duration,
) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(interval_duration);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        interval.tick().await;
        loop {
            interval.tick().await;
            let mut changed = 0_u64;
            for (root_id, path) in load_roots(&pool).await {
                match reconcile_root(&pool, root_id, &path).await {
                    Ok(count) => changed += count,
                    Err(error) => {
                        warn!(root_id, path = %path.display(), %error, "library reconciliation failed");
                    }
                }
            }
            if changed > 0 {
                let _ = event_bus.send(ServerEvent::library("library.reconciled"));
            }
        }
    });
}

fn collect(result: notify::Result<Event>, events: &mut HashMap<PathBuf, EventKind>) {
    if let Ok(event) = result {
        for path in event.paths {
            events.insert(path, event.kind);
        }
    }
}

async fn load_roots(pool: &PgPool) -> Vec<(i64, PathBuf)> {
    sqlx::query_as::<_, (i64, String)>("SELECT id, path FROM library_roots")
        .fetch_all(pool)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(id, path)| (id, PathBuf::from(path)))
        .collect()
}

async fn apply_events(
    pool: &PgPool,
    events: HashMap<PathBuf, EventKind>,
) -> Result<usize, sqlx::Error> {
    let roots = load_roots(pool).await;
    let mut transaction = pool.begin().await?;
    let now = unix_timestamp();
    let mut changed = 0_u64;
    for (path, kind) in events {
        let Some((root_id, root)) = roots
            .iter()
            .filter(|(_, root)| path.starts_with(root))
            .max_by_key(|(_, root)| root.as_os_str().len())
        else {
            continue;
        };
        if path.is_file() {
            if let Some(media) = read_media(&path) {
                changed += upsert(&mut transaction, *root_id, &media, now).await?;
            }
        } else if path.is_dir() && matches!(kind, EventKind::Create(_)) {
            let (media, _) = scan(&path);
            for item in media {
                changed += upsert(&mut transaction, *root_id, &item, now).await?;
            }
        } else if !path.exists() {
            if path == *root {
                changed += sqlx::query(
                    "UPDATE library_roots SET online = FALSE, updated_at = $1 WHERE id = $2 AND online IS DISTINCT FROM FALSE",
                )
                .bind(now)
                .bind(*root_id)
                .execute(&mut *transaction)
                .await?
                .rows_affected();
            } else {
                changed += soft_delete_path(&mut transaction, *root_id, &path, now).await?;
            }
        }
    }
    transaction.commit().await?;
    Ok(changed as usize)
}

async fn reconcile_root(pool: &PgPool, root_id: i64, root: &Path) -> Result<u64, sqlx::Error> {
    if !root.is_dir() {
        let result = sqlx::query(
            "UPDATE library_roots SET online = FALSE, updated_at = $1 WHERE id = $2 AND online IS DISTINCT FROM FALSE",
        )
            .bind(unix_timestamp())
            .bind(root_id)
            .execute(pool)
            .await?;
        return Ok(result.rows_affected());
    }
    let root = root.to_path_buf();
    let (media, skipped_count) = tokio::task::spawn_blocking(move || scan(&root))
        .await
        .unwrap_or_default();
    let seen = media
        .iter()
        .map(|item| item.path.clone())
        .collect::<HashSet<_>>();
    let now = unix_timestamp();
    let mut transaction = pool.begin().await?;
    let was_offline: bool =
        sqlx::query_scalar("SELECT NOT online FROM library_roots WHERE id = $1 FOR UPDATE")
            .bind(root_id)
            .fetch_one(&mut *transaction)
            .await?;
    let mut changed = u64::from(was_offline);
    for item in media {
        changed += upsert(&mut transaction, root_id, &item, now).await?;
    }
    if skipped_count > 0 {
        warn!(
            root_id,
            skipped_count, "partial library scan; missing files were not marked deleted"
        );
    } else if seen.is_empty() {
        changed += sqlx::query(
            "UPDATE media SET deleted_at = $1, version = version + 1 WHERE root_id = $2 AND deleted_at IS NULL",
        )
        .bind(now)
        .bind(root_id)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    } else {
        let paths = seen.into_iter().collect::<Vec<_>>();
        changed += sqlx::query(
            r#"UPDATE media SET deleted_at = $1, version = version + 1
               WHERE root_id = $2 AND deleted_at IS NULL AND NOT (path = ANY($3))"#,
        )
        .bind(now)
        .bind(root_id)
        .bind(paths)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    }
    sqlx::query(
        "UPDATE library_roots SET online = TRUE, last_scan_at = $1, updated_at = $1 WHERE id = $2",
    )
    .bind(now)
    .bind(root_id)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(changed)
}

async fn upsert(
    transaction: &mut Transaction<'_, Postgres>,
    root_id: i64,
    item: &DiscoveredMedia,
    now: i64,
) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        r#"INSERT INTO media(
          root_id, path, name, directory, extension, media_type,
          size_bytes, width, height, modified_at, indexed_at
        ) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
        ON CONFLICT(path) DO UPDATE SET
          root_id = excluded.root_id, name = excluded.name,
          directory = excluded.directory, extension = excluded.extension,
          media_type = excluded.media_type, size_bytes = excluded.size_bytes,
          width = excluded.width, height = excluded.height,
          modified_at = excluded.modified_at, indexed_at = excluded.indexed_at,
          deleted_at = NULL, version = media.version + 1
        WHERE
          media.root_id IS DISTINCT FROM excluded.root_id OR
          media.name IS DISTINCT FROM excluded.name OR
          media.directory IS DISTINCT FROM excluded.directory OR
          media.extension IS DISTINCT FROM excluded.extension OR
          media.media_type IS DISTINCT FROM excluded.media_type OR
          media.size_bytes IS DISTINCT FROM excluded.size_bytes OR
          media.width IS DISTINCT FROM excluded.width OR
          media.height IS DISTINCT FROM excluded.height OR
          media.modified_at IS DISTINCT FROM excluded.modified_at OR
          media.deleted_at IS NOT NULL"#,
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
    Ok(result.rows_affected())
}

async fn soft_delete_path(
    transaction: &mut Transaction<'_, Postgres>,
    root_id: i64,
    path: &Path,
    now: i64,
) -> Result<u64, sqlx::Error> {
    let path = path.to_string_lossy().to_string();
    let result = sqlx::query(
        r#"UPDATE media SET deleted_at = $1, version = version + 1
           WHERE root_id = $2 AND deleted_at IS NULL AND (
             path = $3 OR (
               left(path, length($3)) = $3
               AND substring(path from length($3) + 1 for 1) IN ('\', '/')
             )
           )"#,
    )
    .bind(now)
    .bind(root_id)
    .bind(path)
    .execute(&mut **transaction)
    .await?;
    Ok(result.rows_affected())
}
