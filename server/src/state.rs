use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use notify::RecommendedWatcher;
use sqlx::PgPool;
use tokio::sync::{broadcast, Semaphore};

use crate::features::events::domain::ServerEvent;
use crate::{config::AuthMode, features::auth::domain::AuthUser};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub thumbnail_dir: PathBuf,
    pub ffmpeg_path: PathBuf,
    pub auth_mode: AuthMode,
    pub trusted_user: Option<AuthUser>,
    pub thumbnail_limiter: Arc<Semaphore>,
    pub login_limiter: Arc<LoginRateLimiter>,
    pub media_watcher: Arc<Mutex<RecommendedWatcher>>,
    pub session_ttl_seconds: i64,
    pub events: broadcast::Sender<ServerEvent>,
}

impl AppState {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pool: PgPool,
        thumbnail_dir: PathBuf,
        ffmpeg_path: PathBuf,
        auth_mode: AuthMode,
        trusted_user: Option<AuthUser>,
        thumbnail_concurrency: usize,
        media_watcher: Arc<Mutex<RecommendedWatcher>>,
        session_ttl_seconds: i64,
        events: broadcast::Sender<ServerEvent>,
    ) -> Self {
        Self {
            pool,
            thumbnail_dir,
            ffmpeg_path,
            auth_mode,
            trusted_user,
            thumbnail_limiter: Arc::new(Semaphore::new(thumbnail_concurrency)),
            login_limiter: Arc::new(LoginRateLimiter::default()),
            media_watcher,
            session_ttl_seconds,
            events,
        }
    }
}

#[derive(Default)]
pub struct LoginRateLimiter {
    attempts: Mutex<HashMap<String, LoginAttempt>>,
}

struct LoginAttempt {
    failures: u8,
    window_started: Instant,
    blocked_until: Option<Instant>,
}

impl LoginRateLimiter {
    const WINDOW: Duration = Duration::from_secs(5 * 60);
    const BLOCK: Duration = Duration::from_secs(15 * 60);
    const MAX_FAILURES: u8 = 5;

    pub fn check(&self, key: &str) -> bool {
        let now = Instant::now();
        let Ok(mut attempts) = self.attempts.lock() else {
            return false;
        };
        attempts.retain(|_, attempt| {
            attempt.blocked_until.is_some_and(|until| until > now)
                || now.duration_since(attempt.window_started) <= Self::WINDOW
        });
        let Some(attempt) = attempts.get_mut(key) else {
            return true;
        };
        if attempt.blocked_until.is_some_and(|until| until > now) {
            return false;
        }
        if now.duration_since(attempt.window_started) > Self::WINDOW {
            attempts.remove(key);
        }
        true
    }

    pub fn record_failure(&self, key: String) {
        let now = Instant::now();
        let Ok(mut attempts) = self.attempts.lock() else {
            return;
        };
        if attempts.len() > 10_000 {
            attempts.retain(|_, attempt| {
                attempt.blocked_until.is_some_and(|until| until > now)
                    || now.duration_since(attempt.window_started) <= Self::WINDOW
            });
        }
        if attempts.len() >= 10_000 && !attempts.contains_key(&key) {
            return;
        }
        let attempt = attempts.entry(key).or_insert(LoginAttempt {
            failures: 0,
            window_started: now,
            blocked_until: None,
        });
        if now.duration_since(attempt.window_started) > Self::WINDOW {
            attempt.failures = 0;
            attempt.window_started = now;
            attempt.blocked_until = None;
        }
        attempt.failures = attempt.failures.saturating_add(1);
        if attempt.failures >= Self::MAX_FAILURES {
            attempt.blocked_until = Some(now + Self::BLOCK);
        }
    }

    pub fn clear(&self, key: &str) {
        if let Ok(mut attempts) = self.attempts.lock() {
            attempts.remove(key);
        }
    }
}
