use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, SystemTime},
};

use notify::{event::EventKind, Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use rusqlite::params;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

use crate::{
    database::connect,
    indexer::{read_media, unix_timestamp, IndexedMedia, UPSERT_MEDIA_SQL},
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryChanged {
    changed_count: usize,
}

enum IndexAction {
    Upsert(IndexedMedia),
    Remove(PathBuf),
}

pub fn create_watcher(
    app: AppHandle,
    database_path: PathBuf,
) -> notify::Result<RecommendedWatcher> {
    let (sender, receiver) = mpsc::channel::<notify::Result<Event>>();
    let watcher = RecommendedWatcher::new(
        move |result| {
            let _ = sender.send(result);
        },
        Config::default(),
    )?;

    thread::spawn(move || watch_worker(receiver, app, database_path));
    Ok(watcher)
}

pub fn watch_existing_roots(watcher: &Arc<Mutex<RecommendedWatcher>>, database_path: &Path) {
    let Ok(connection) = connect(database_path) else {
        return;
    };
    let Ok(mut statement) = connection.prepare("SELECT path FROM library_roots") else {
        return;
    };
    let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else {
        return;
    };
    for root in rows.filter_map(Result::ok) {
        watch_root(watcher, Path::new(&root));
    }
}

pub fn watch_root(watcher: &Arc<Mutex<RecommendedWatcher>>, root: &Path) {
    if let Ok(mut watcher) = watcher.lock() {
        let _ = watcher.watch(root, RecursiveMode::Recursive);
    }
}

pub fn start_reconciliation_loop(
    app: AppHandle,
    database_path: PathBuf,
    watcher: Arc<Mutex<RecommendedWatcher>>,
) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(2));
        let mut cycle = 0_u64;
        loop {
            let roots = load_root_paths(&database_path);
            for root in &roots {
                if root.is_dir() {
                    watch_root(&watcher, root);
                }
            }
            if cycle % 10 == 0 {
                let changed_count = roots
                    .iter()
                    .map(|root| reconcile_root(&database_path, root))
                    .sum();
                if changed_count > 0 {
                    let _ = app.emit("library-changed", LibraryChanged { changed_count });
                }
            }
            cycle = cycle.wrapping_add(1);
            thread::sleep(Duration::from_secs(60));
        }
    });
}

fn watch_worker(
    receiver: mpsc::Receiver<notify::Result<Event>>,
    app: AppHandle,
    database_path: PathBuf,
) {
    while let Ok(first) = receiver.recv() {
        let mut events = HashMap::<PathBuf, EventKind>::new();
        collect_event(first, &mut events);
        loop {
            match receiver.recv_timeout(Duration::from_millis(350)) {
                Ok(event) => collect_event(event, &mut events),
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
        let changed_count = apply_events(&database_path, events);
        if changed_count > 0 {
            let _ = app.emit("library-changed", LibraryChanged { changed_count });
        }
    }
}

fn collect_event(result: notify::Result<Event>, events: &mut HashMap<PathBuf, EventKind>) {
    if let Ok(event) = result {
        for path in event.paths {
            events.insert(path, event.kind);
        }
    }
}

fn apply_events(database_path: &Path, events: HashMap<PathBuf, EventKind>) -> usize {
    let mut actions = Vec::new();
    let roots = load_root_paths(database_path);
    for (path, kind) in events {
        if path.is_file() {
            if let Some(media) = read_media(&path) {
                actions.push(IndexAction::Upsert(media));
            }
        } else if path.is_dir() {
            if matches!(kind, EventKind::Create(_)) {
                for entry in WalkDir::new(&path)
                    .follow_links(false)
                    .into_iter()
                    .flatten()
                {
                    if entry.file_type().is_file() {
                        if let Some(media) = read_media(entry.path()) {
                            actions.push(IndexAction::Upsert(media));
                        }
                    }
                }
            }
        } else if !roots.iter().any(|root| root == &path) {
            actions.push(IndexAction::Remove(path));
        }
    }

    if actions.is_empty() {
        return 0;
    }
    let Ok(mut connection) = connect(database_path) else {
        return 0;
    };
    let Ok(transaction) = connection.transaction() else {
        return 0;
    };
    let now = unix_timestamp(SystemTime::now());
    let mut changed_count = 0;
    for action in actions {
        let result = match action {
            IndexAction::Upsert(media) => transaction.execute(
                UPSERT_MEDIA_SQL,
                params![
                    media.path,
                    media.name,
                    media.directory,
                    media.extension,
                    media.size_bytes,
                    media.width,
                    media.height,
                    media.modified_at,
                    now,
                    media.media_type,
                ],
            ),
            IndexAction::Remove(path) => {
                let path = path.to_string_lossy().to_string();
                transaction.execute(
                    r#"DELETE FROM photos
                       WHERE path = ?1 OR (
                         substr(path, 1, length(?1)) = ?1
                         AND substr(path, length(?1) + 1, 1) IN ('\', '/')
                       )"#,
                    [&path],
                )
            }
        };
        if let Ok(changed) = result {
            changed_count += changed;
        }
    }
    if transaction.commit().is_err() {
        return 0;
    }
    changed_count
}

fn load_root_paths(database_path: &Path) -> Vec<PathBuf> {
    let Ok(connection) = connect(database_path) else {
        return Vec::new();
    };
    let Ok(mut statement) = connection.prepare("SELECT path FROM library_roots") else {
        return Vec::new();
    };
    let Ok(rows) = statement.query_map([], |row| row.get::<_, String>(0)) else {
        return Vec::new();
    };
    rows.filter_map(Result::ok).map(PathBuf::from).collect()
}

fn reconcile_root(database_path: &Path, root: &Path) -> usize {
    if !root.is_dir() {
        return 0;
    }
    let mut media = Vec::new();
    let mut skipped_count = 0;
    for entry in WalkDir::new(root).follow_links(false) {
        match entry {
            Ok(entry) if entry.file_type().is_file() => {
                if let Some(item) = read_media(entry.path()) {
                    media.push(item);
                }
            }
            Err(_) => skipped_count += 1,
            _ => {}
        }
    }
    let seen = media
        .iter()
        .map(|item| item.path.clone())
        .collect::<HashSet<_>>();
    let Ok(mut connection) = connect(database_path) else {
        return 0;
    };
    let root_text = root.to_string_lossy().to_string();
    let existing_paths = {
        let Ok(mut statement) = connection.prepare("SELECT path FROM photos WHERE path LIKE ?")
        else {
            return 0;
        };
        let Ok(rows) =
            statement.query_map([format!("{}%", root_text)], |row| row.get::<_, String>(0))
        else {
            return 0;
        };
        rows.filter_map(Result::ok)
            .filter(|path| Path::new(path).starts_with(root))
            .collect::<Vec<_>>()
    };
    let Ok(transaction) = connection.transaction() else {
        return 0;
    };
    let now = unix_timestamp(SystemTime::now());
    let mut changed_count = 0;
    for item in media {
        if let Ok(changed) = transaction.execute(
            UPSERT_MEDIA_SQL,
            params![
                item.path,
                item.name,
                item.directory,
                item.extension,
                item.size_bytes,
                item.width,
                item.height,
                item.modified_at,
                now,
                item.media_type,
            ],
        ) {
            changed_count += changed;
        }
    }
    if skipped_count == 0 {
        for path in existing_paths {
            if !seen.contains(path.as_str()) {
                if let Ok(changed) =
                    transaction.execute("DELETE FROM photos WHERE path = ?", [&path])
                {
                    changed_count += changed;
                }
            }
        }
    }
    if transaction.commit().is_err() {
        return 0;
    }
    changed_count
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use notify::event::{CreateKind, ModifyKind, RemoveKind};

    use super::*;
    use crate::database::initialize_database;

    #[test]
    fn applies_create_modify_and_delete_events_incrementally() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!("photoviewer-watcher-{unique}"));
        std::fs::create_dir_all(&directory).expect("create test directory");
        let database_path = directory.join("library.sqlite3");
        let media_path = directory.join("sample.jpg");
        initialize_database(&database_path).expect("initialize database");

        std::fs::write(&media_path, [1_u8, 2, 3]).expect("create media");
        let created = apply_events(
            &database_path,
            HashMap::from([(media_path.clone(), EventKind::Create(CreateKind::File))]),
        );
        assert_eq!(created, 1);
        let connection = connect(&database_path).expect("open database");
        connection
            .execute("UPDATE photos SET favorite = 1", [])
            .expect("favorite media");
        drop(connection);

        std::fs::write(&media_path, [1_u8, 2, 3, 4, 5]).expect("modify media");
        let modified = apply_events(
            &database_path,
            HashMap::from([(media_path.clone(), EventKind::Modify(ModifyKind::Any))]),
        );
        assert_eq!(modified, 1);
        let connection = connect(&database_path).expect("open modified database");
        let (size, favorite): (i64, bool) = connection
            .query_row("SELECT size_bytes, favorite FROM photos", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .expect("query modified media");
        assert_eq!(size, 5);
        assert!(favorite);
        drop(connection);

        std::fs::remove_file(&media_path).expect("remove media");
        let removed = apply_events(
            &database_path,
            HashMap::from([(media_path, EventKind::Remove(RemoveKind::File))]),
        );
        assert_eq!(removed, 1);
        let connection = connect(&database_path).expect("open final database");
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM photos", [], |row| row.get(0))
            .expect("count media");
        assert_eq!(count, 0);
        drop(connection);

        std::fs::remove_dir_all(directory).expect("remove test directory");
    }
}
