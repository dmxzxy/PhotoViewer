use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use rusqlite::{Connection, Result};

#[derive(Clone)]
pub struct AppState {
    pub database_path: PathBuf,
    pub thumbnail_dir: PathBuf,
    pub thumbnail_limiter: Arc<tokio::sync::Semaphore>,
}

pub fn connect(path: &Path) -> Result<Connection> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(connection)
}

pub fn initialize_database(path: &Path) -> Result<()> {
    let connection = connect(path)?;
    connection.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS library_roots (
            path TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            added_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS photos (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            path TEXT UNIQUE NOT NULL,
            name TEXT NOT NULL,
            directory TEXT NOT NULL,
            extension TEXT NOT NULL,
            size_bytes INTEGER NOT NULL,
            width INTEGER,
            height INTEGER,
            modified_at INTEGER NOT NULL,
            favorite INTEGER NOT NULL DEFAULT 0,
            imported_at INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_photos_name ON photos(name);
        CREATE INDEX IF NOT EXISTS idx_photos_directory ON photos(directory);
        CREATE INDEX IF NOT EXISTS idx_photos_modified ON photos(modified_at DESC);
        CREATE INDEX IF NOT EXISTS idx_photos_favorite ON photos(favorite);
        "#,
    )?;
    Ok(())
}
