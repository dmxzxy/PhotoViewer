use std::{path::PathBuf, sync::Arc};

use notify::RecommendedWatcher;
use sqlx::PgPool;
use std::sync::Mutex;
use tokio::sync::{broadcast, Semaphore};

use crate::features::events::domain::ServerEvent;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub thumbnail_dir: PathBuf,
    pub ffmpeg_path: PathBuf,
    pub thumbnail_limiter: Arc<Semaphore>,
    pub media_watcher: Arc<Mutex<RecommendedWatcher>>,
    pub session_ttl_seconds: i64,
    pub events: broadcast::Sender<ServerEvent>,
}

impl AppState {
    pub fn new(
        pool: PgPool,
        thumbnail_dir: PathBuf,
        ffmpeg_path: PathBuf,
        media_watcher: Arc<Mutex<RecommendedWatcher>>,
        session_ttl_seconds: i64,
        events: broadcast::Sender<ServerEvent>,
    ) -> Self {
        Self {
            pool,
            thumbnail_dir,
            ffmpeg_path,
            thumbnail_limiter: Arc::new(Semaphore::new(2)),
            media_watcher,
            session_ttl_seconds,
            events,
        }
    }
}
