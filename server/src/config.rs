use std::{env, path::PathBuf};

use thiserror::Error;

#[derive(Clone)]
pub struct Config {
    pub bind: String,
    pub database_url: String,
    pub thumbnail_dir: PathBuf,
    pub ffmpeg_path: PathBuf,
    pub admin_username: String,
    pub admin_password: String,
    pub session_ttl_seconds: i64,
    pub reconciliation_seconds: u64,
    pub cors_origins: Vec<String>,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            bind: env::var("PHOTOVIEWER_BIND").unwrap_or_else(|_| "0.0.0.0:8787".into()),
            database_url: env::var("PHOTOVIEWER_DATABASE_URL")
                .map_err(|_| ConfigError::Missing("PHOTOVIEWER_DATABASE_URL"))?,
            thumbnail_dir: env::var_os("PHOTOVIEWER_THUMBNAIL_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("./data/thumbnails")),
            ffmpeg_path: env::var_os("PHOTOVIEWER_FFMPEG_PATH")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("ffmpeg")),
            admin_username: env::var("PHOTOVIEWER_ADMIN_USERNAME")
                .unwrap_or_else(|_| "admin".into()),
            admin_password: env::var("PHOTOVIEWER_ADMIN_PASSWORD")
                .map_err(|_| ConfigError::Missing("PHOTOVIEWER_ADMIN_PASSWORD"))?,
            session_ttl_seconds: env::var("PHOTOVIEWER_SESSION_TTL_SECONDS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(604_800),
            reconciliation_seconds: env::var("PHOTOVIEWER_RECONCILE_SECONDS")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(600)
                .clamp(2, 86_400),
            cors_origins: env::var("PHOTOVIEWER_CORS_ORIGINS")
                .unwrap_or_else(|_| {
                    "tauri://localhost,http://tauri.localhost,https://tauri.localhost,http://127.0.0.1:1420,http://localhost:1420".into()
                })
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect(),
        })
    }
}
