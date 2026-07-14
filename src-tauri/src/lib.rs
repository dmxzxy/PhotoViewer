mod commands;
mod database;
mod models;

use database::{initialize_database, AppState};
use std::sync::Arc;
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
            initialize_database(&database_path)?;
            app.manage(AppState {
                database_path,
                thumbnail_dir,
                thumbnail_limiter: Arc::new(tokio::sync::Semaphore::new(2)),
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
