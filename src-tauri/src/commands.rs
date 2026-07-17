use std::{
    collections::HashSet,
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io::BufWriter,
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

use rusqlite::{params, params_from_iter, types::Value};
use tauri::{ipc::Channel, State};
use walkdir::WalkDir;

use image::{codecs::jpeg::JpegEncoder, ExtendedColorType, ImageReader};

use crate::{
    database::{connect, AppState},
    indexer::{read_media, unix_timestamp, UPSERT_MEDIA_SQL},
    models::{LibraryRoot, LibraryStats, Photo, PhotoFilter, PhotoPage, ScanProgress, ScanSummary},
    watcher,
};

fn row_to_photo(row: &rusqlite::Row<'_>) -> rusqlite::Result<Photo> {
    Ok(Photo {
        id: row.get(0)?,
        path: row.get(1)?,
        name: row.get(2)?,
        directory: row.get(3)?,
        extension: row.get(4)?,
        size_bytes: row.get(5)?,
        width: row.get(6)?,
        height: row.get(7)?,
        modified_at: row.get(8)?,
        favorite: row.get(9)?,
        imported_at: row.get(10)?,
        media_type: row.get(11)?,
    })
}

#[tauri::command]
pub async fn list_photos(
    state: State<'_, AppState>,
    filter: PhotoFilter,
    offset: i64,
    limit: i64,
) -> Result<PhotoPage, String> {
    let database_path = state.database_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let connection = connect(&database_path).map_err(|error| error.to_string())?;
        let mut conditions = String::from(" WHERE 1 = 1");
        let mut values: Vec<Value> = Vec::new();

        if let Some(search) = filter.search.as_deref().filter(|value| !value.trim().is_empty()) {
            conditions.push_str(" AND (name LIKE ? OR directory LIKE ?)");
            let pattern = format!("%{}%", search.trim());
            values.push(Value::Text(pattern.clone()));
            values.push(Value::Text(pattern));
        }
        if filter.favorites_only.unwrap_or(false) {
            conditions.push_str(" AND favorite = 1");
        }
        if let Some(root) = filter.root.as_deref().filter(|value| !value.trim().is_empty()) {
            conditions.push_str(" AND path LIKE ?");
            values.push(Value::Text(format!("{}%", root)));
        }
        if let Some(media_type) = filter.media_type.as_deref() {
            if matches!(media_type, "image" | "video") {
                conditions.push_str(" AND media_type = ?");
                values.push(Value::Text(media_type.to_string()));
            }
        }

        let count_sql = format!("SELECT COUNT(*) FROM photos{conditions}");
        let total = connection
            .query_row(&count_sql, params_from_iter(values.clone()), |row| row.get(0))
            .map_err(|error| error.to_string())?;

        let mut sql = format!(
            "SELECT id, path, name, directory, extension, size_bytes, width, height, modified_at, favorite, imported_at, media_type FROM photos{conditions}"
        );
        sql.push_str(match filter.sort_by.as_deref() {
            Some("name") => " ORDER BY name COLLATE NOCASE ASC",
            Some("oldest") => " ORDER BY modified_at ASC",
            Some("size") => " ORDER BY size_bytes DESC",
            _ => " ORDER BY modified_at DESC",
        });
        sql.push_str(" LIMIT ? OFFSET ?");
        values.push(Value::Integer(limit.clamp(1, 500)));
        values.push(Value::Integer(offset.max(0)));

        let mut statement = connection.prepare(&sql).map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(params_from_iter(values), row_to_photo)
            .map_err(|error| error.to_string())?;
        let items = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())?;
        Ok(PhotoPage { items, total })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn list_library_roots(state: State<'_, AppState>) -> Result<Vec<LibraryRoot>, String> {
    let database_path = state.database_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let connection = connect(&database_path).map_err(|error| error.to_string())?;
        let mut statement = connection
            .prepare("SELECT path, name, added_at FROM library_roots ORDER BY added_at DESC")
            .map_err(|error| error.to_string())?;
        let roots = statement
            .query_map([], |row| {
                let path: String = row.get(0)?;
                let count: i64 = connection.query_row(
                    "SELECT COUNT(*) FROM photos WHERE path LIKE ?",
                    [format!("{}%", path)],
                    |count_row| count_row.get(0),
                )?;
                Ok(LibraryRoot {
                    path,
                    name: row.get(1)?,
                    added_at: row.get(2)?,
                    photo_count: count,
                })
            })
            .map_err(|error| error.to_string())?;
        roots
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn library_stats(state: State<'_, AppState>) -> Result<LibraryStats, String> {
    let database_path = state.database_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let connection = connect(&database_path).map_err(|error| error.to_string())?;
        connection
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(size_bytes), 0), COALESCE(SUM(favorite), 0), COUNT(DISTINCT directory), COALESCE(MAX(imported_at), 0) FROM photos",
                [],
                |row| {
                    Ok(LibraryStats {
                        total_count: row.get(0)?,
                        total_size_bytes: row.get(1)?,
                        favorite_count: row.get(2)?,
                        folder_count: row.get(3)?,
                        last_indexed_at: row.get(4)?,
                    })
                },
            )
            .map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn scan_directory(
    state: State<'_, AppState>,
    directory: String,
    on_progress: Channel<ScanProgress>,
) -> Result<ScanSummary, String> {
    let database_path = state.database_path.clone();
    let media_watcher = state.media_watcher.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&directory)
            .canonicalize()
            .map_err(|error| format!("无法访问所选文件夹：{error}"))?;
        if !root.is_dir() {
            return Err("所选路径不是文件夹".to_string());
        }

        let mut photos = Vec::new();
        let mut skipped_count = 0;
        let mut last_scan_progress = Instant::now();
        let _ = on_progress.send(ScanProgress::Scanning { discovered: 0 });
        for entry in WalkDir::new(&root).follow_links(false).into_iter() {
            match entry {
                Ok(entry) if entry.file_type().is_file() => {
                    if let Some(media) = read_media(entry.path()) {
                        photos.push(media);
                        if photos.len() == 1
                            || photos.len() % 100 == 0
                            || last_scan_progress.elapsed().as_millis() >= 150
                        {
                            let _ = on_progress.send(ScanProgress::Scanning {
                                discovered: photos.len(),
                            });
                            last_scan_progress = Instant::now();
                        }
                    }
                }
                Err(_) => skipped_count += 1,
                _ => {}
            }
        }
        let _ = on_progress.send(ScanProgress::Scanning {
            discovered: photos.len(),
        });

        let seen_paths: HashSet<&str> = photos.iter().map(|photo| photo.path.as_str()).collect();
        let root_text = root.to_string_lossy().to_string();
        let root_name = root
            .file_name()
            .unwrap_or(root.as_os_str())
            .to_string_lossy()
            .to_string();
        let now = unix_timestamp(SystemTime::now());
        let mut connection = connect(&database_path).map_err(|error| error.to_string())?;
        let existing_paths: Vec<String> = {
            let mut statement = connection
                .prepare("SELECT path FROM photos WHERE path LIKE ?")
                .map_err(|error| error.to_string())?;
            let paths = statement
                .query_map([format!("{}%", root_text)], |row| row.get(0))
                .map_err(|error| error.to_string())?
                .filter_map(Result::ok)
                .filter(|path: &String| Path::new(path).starts_with(&root))
                .collect();
            paths
        };

        let transaction = connection.transaction().map_err(|error| error.to_string())?;
        transaction
            .execute(
                "INSERT INTO library_roots(path, name, added_at) VALUES(?1, ?2, ?3) ON CONFLICT(path) DO UPDATE SET name = excluded.name",
                params![root_text, root_name, now],
            )
            .map_err(|error| error.to_string())?;

        let mut removed_count = 0;
        if skipped_count == 0 {
            for path in existing_paths {
                if !seen_paths.contains(path.as_str()) {
                    removed_count += transaction
                        .execute("DELETE FROM photos WHERE path = ?", [&path])
                        .map_err(|error| error.to_string())?;
                }
            }
        }

        {
            let mut statement = transaction
                .prepare(UPSERT_MEDIA_SQL)
                .map_err(|error| error.to_string())?;
            let total = photos.len();
            let mut last_index_progress = Instant::now();
            let _ = on_progress.send(ScanProgress::Indexing {
                processed: 0,
                total,
            });
            for (index, photo) in photos.iter().enumerate() {
                statement
                    .execute(params![
                        photo.path,
                        photo.name,
                        photo.directory,
                        photo.extension,
                        photo.size_bytes,
                        photo.width,
                        photo.height,
                        photo.modified_at,
                        now,
                        photo.media_type,
                    ])
                    .map_err(|error| error.to_string())?;
                let processed = index + 1;
                if processed == total
                    || processed % 100 == 0
                    || last_index_progress.elapsed().as_millis() >= 100
                {
                    let _ = on_progress.send(ScanProgress::Indexing { processed, total });
                    last_index_progress = Instant::now();
                }
            }
        }
        transaction.commit().map_err(|error| error.to_string())?;
        watcher::watch_root(&media_watcher, &root);

        Ok(ScanSummary {
            indexed_count: photos.len(),
            removed_count,
            skipped_count,
            root: root_text,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn set_favorite(
    state: State<'_, AppState>,
    id: i64,
    favorite: bool,
) -> Result<(), String> {
    let database_path = state.database_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let connection = connect(&database_path).map_err(|error| error.to_string())?;
        connection
            .execute(
                "UPDATE photos SET favorite = ?1 WHERE id = ?2",
                params![favorite, id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn remove_from_library(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let database_path = state.database_path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let connection = connect(&database_path).map_err(|error| error.to_string())?;
        connection
            .execute("DELETE FROM photos WHERE id = ?", [id])
            .map_err(|error| error.to_string())?;
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_thumbnail(
    state: State<'_, AppState>,
    path: String,
    modified_at: i64,
) -> Result<String, String> {
    let thumbnail_dir = state.thumbnail_dir.clone();
    let limiter = state.thumbnail_limiter.clone();
    let permit = limiter
        .acquire_owned()
        .await
        .map_err(|error| error.to_string())?;

    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let mut hasher = DefaultHasher::new();
        path.hash(&mut hasher);
        modified_at.hash(&mut hasher);
        let thumbnail_path = thumbnail_dir.join(format!("{:016x}.jpg", hasher.finish()));
        if thumbnail_path.is_file() {
            return Ok(thumbnail_path.to_string_lossy().to_string());
        }

        let source = PathBuf::from(&path);
        if !source.is_file() {
            return Err("原始照片不存在".to_string());
        }
        let image = ImageReader::open(&source)
            .map_err(|error| error.to_string())?
            .with_guessed_format()
            .map_err(|error| error.to_string())?
            .decode()
            .map_err(|error| error.to_string())?;
        let thumbnail = image.thumbnail(640, 640).to_rgb8();
        let temporary_path = thumbnail_path.with_extension("tmp");
        {
            let file = File::create(&temporary_path).map_err(|error| error.to_string())?;
            let mut encoder = JpegEncoder::new_with_quality(BufWriter::new(file), 82);
            encoder
                .encode(
                    thumbnail.as_raw(),
                    thumbnail.width(),
                    thumbnail.height(),
                    ExtendedColorType::Rgb8,
                )
                .map_err(|error| error.to_string())?;
        }
        if let Err(error) = std::fs::rename(&temporary_path, &thumbnail_path) {
            if !thumbnail_path.is_file() {
                return Err(error.to_string());
            }
            let _ = std::fs::remove_file(&temporary_path);
        }
        Ok(thumbnail_path.to_string_lossy().to_string())
    })
    .await
    .map_err(|error| error.to_string())?
}
