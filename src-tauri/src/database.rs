use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use notify::RecommendedWatcher;
use rusqlite::{Connection, Result};

#[derive(Clone)]
pub struct AppState {
    pub database_path: PathBuf,
    pub thumbnail_dir: PathBuf,
    pub thumbnail_limiter: Arc<tokio::sync::Semaphore>,
    pub media_watcher: Arc<std::sync::Mutex<RecommendedWatcher>>,
}

pub fn connect(path: &Path) -> Result<Connection> {
    let connection = Connection::open(path)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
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
            imported_at INTEGER NOT NULL,
            media_type TEXT NOT NULL DEFAULT 'image',
            deleted_at INTEGER
        );

        CREATE TABLE IF NOT EXISTS excluded_media_paths (
            path TEXT PRIMARY KEY NOT NULL,
            excluded_at INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_photos_name ON photos(name);
        CREATE INDEX IF NOT EXISTS idx_photos_directory ON photos(directory);
        CREATE INDEX IF NOT EXISTS idx_photos_modified ON photos(modified_at DESC);
        CREATE INDEX IF NOT EXISTS idx_photos_favorite ON photos(favorite);
        CREATE INDEX IF NOT EXISTS idx_excluded_media_paths_time
            ON excluded_media_paths(excluded_at);
        "#,
    )?;
    let has_media_type: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('photos') WHERE name = 'media_type')",
        [],
        |row| row.get(0),
    )?;
    if !has_media_type {
        connection.execute(
            "ALTER TABLE photos ADD COLUMN media_type TEXT NOT NULL DEFAULT 'image'",
            [],
        )?;
    }
    let has_deleted_at: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('photos') WHERE name = 'deleted_at')",
        [],
        |row| row.get(0),
    )?;
    if !has_deleted_at {
        connection.execute("ALTER TABLE photos ADD COLUMN deleted_at INTEGER", [])?;
    }
    connection.execute(
        "CREATE INDEX IF NOT EXISTS idx_photos_media_type ON photos(media_type)",
        [],
    )?;
    connection.execute(
        "CREATE INDEX IF NOT EXISTS idx_photos_active_modified ON photos(modified_at DESC) WHERE deleted_at IS NULL",
        [],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn migrates_an_existing_photo_database_to_media() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("photoviewer-migration-{unique}.sqlite3"));
        {
            let connection = Connection::open(&path).expect("create legacy database");
            connection
                .execute_batch(
                    r#"
                    CREATE TABLE photos (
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
                    "#,
                )
                .expect("create legacy schema");
        }

        initialize_database(&path).expect("migrate database");
        let connection = Connection::open(&path).expect("open migrated database");
        let has_media_type: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('photos') WHERE name = 'media_type')",
                [],
                |row| row.get(0),
            )
            .expect("query migrated schema");
        assert!(has_media_type);
        let has_deleted_at: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('photos') WHERE name = 'deleted_at')",
                [],
                |row| row.get(0),
            )
            .expect("query soft-delete schema");
        let has_exclusions: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'excluded_media_paths')",
                [],
                |row| row.get(0),
            )
            .expect("query exclusion schema");
        assert!(has_deleted_at);
        assert!(has_exclusions);
        drop(connection);

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("sqlite3-shm"));
        let _ = std::fs::remove_file(path.with_extension("sqlite3-wal"));
    }
}
