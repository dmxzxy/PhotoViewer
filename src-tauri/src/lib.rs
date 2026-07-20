mod commands;
mod database;
mod indexer;
mod models;
mod watcher;

use database::{initialize_database, AppState};
use std::sync::{Arc, Mutex};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let database_path = app_data_dir.join("photoviewer.sqlite3");
            let thumbnail_dir = app_data_dir.join("thumbnails");
            std::fs::create_dir_all(&thumbnail_dir)?;
            cleanup_thumbnail_cache(&thumbnail_dir);
            initialize_database(&database_path)?;
            let media_watcher = Arc::new(Mutex::new(watcher::create_watcher(
                app.handle().clone(),
                database_path.clone(),
            )?));
            watcher::watch_existing_roots(&media_watcher, &database_path);
            watcher::start_reconciliation_loop(
                app.handle().clone(),
                database_path.clone(),
                media_watcher.clone(),
            );
            app.manage(AppState {
                database_path,
                thumbnail_dir,
                thumbnail_limiter: Arc::new(tokio::sync::Semaphore::new(
                    std::thread::available_parallelism()
                        .map(usize::from)
                        .unwrap_or(2)
                        .clamp(2, 4),
                )),
                media_watcher,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_photos,
            commands::list_library_roots,
            commands::library_stats,
            commands::scan_directory,
            commands::set_favorite,
            commands::remove_from_library,
            commands::get_thumbnail,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PhotoViewer");
}

fn cleanup_thumbnail_cache(directory: &std::path::Path) {
    const MAX_AGE: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 60 * 60);
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let temporary = name.starts_with(".thumbnail-") || name.ends_with(".tmp");
        let expired_jpeg = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("jpg"))
            && entry
                .metadata()
                .ok()
                .and_then(|metadata| metadata.modified().ok())
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > MAX_AGE);
        if temporary || expired_jpeg {
            let _ = std::fs::remove_file(path);
        }
    }
}
