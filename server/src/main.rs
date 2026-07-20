mod config;
mod features;
mod shared;
mod state;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::http::{header, HeaderName, HeaderValue, Method};
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tower_http::cors::CorsLayer;
use tracing::info;

use crate::{
    config::{AuthMode, Config},
    state::AppState,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "photoviewer_server=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;
    tokio::fs::create_dir_all(&config.thumbnail_dir).await?;
    cleanup_thumbnail_cache(&config.thumbnail_dir).await;
    let pool = PgPoolOptions::new()
        .max_connections(12)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!().run(&pool).await?;
    let trusted_user = match config.auth_mode {
        AuthMode::Trusted => Some(features::auth::application::ensure_trusted_user(&pool).await?),
        AuthMode::Accounts => {
            features::auth::application::ensure_bootstrap_admin(
                &pool,
                &config.admin_username,
                config
                    .admin_password
                    .as_deref()
                    .expect("validated account password"),
            )
            .await?;
            None
        }
    };
    features::auth::application::cleanup_sessions(&pool).await?;
    start_session_cleanup(pool.clone());

    let (events, _) = tokio::sync::broadcast::channel(512);
    let watcher = Arc::new(Mutex::new(features::library::watcher::create(
        pool.clone(),
        events.clone(),
    )?));
    features::library::watcher::watch_existing_roots(&pool, &watcher).await;
    features::library::watcher::start_periodic_reconciliation(
        pool.clone(),
        events.clone(),
        std::time::Duration::from_secs(config.reconciliation_seconds),
    );
    let state = AppState::new(
        pool,
        config.thumbnail_dir.clone(),
        config.ffmpeg_path.clone(),
        config.auth_mode,
        trusted_user,
        config.thumbnail_concurrency,
        watcher,
        config.session_ttl_seconds,
        events,
    );
    let origins = config
        .cors_origins
        .iter()
        .map(|origin| origin.parse::<HeaderValue>())
        .collect::<Result<Vec<_>, _>>()?;
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::OPTIONS])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::RANGE,
            HeaderName::from_static("x-request-id"),
        ])
        .expose_headers([
            header::ACCEPT_RANGES,
            header::CONTENT_LENGTH,
            header::CONTENT_RANGE,
            header::CONTENT_TYPE,
        ])
        .max_age(std::time::Duration::from_secs(600));
    let app = features::router(state).layer(cors);
    let address: SocketAddr = config.bind.parse()?;
    let listener = TcpListener::bind(address).await?;
    info!(%address, "PhotoViewer server listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

fn start_session_cleanup(pool: sqlx::PgPool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(6 * 60 * 60));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        interval.tick().await;
        loop {
            interval.tick().await;
            if let Err(error) = features::auth::application::cleanup_sessions(&pool).await {
                tracing::warn!(%error, "failed to clean expired sessions");
            }
        }
    });
}

async fn cleanup_thumbnail_cache(directory: &std::path::Path) {
    const MAX_AGE: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 60 * 60);
    let Ok(mut entries) = tokio::fs::read_dir(directory).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let Ok(metadata) = entry.metadata().await else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let temporary = name.starts_with(".thumbnail-") || name.ends_with(".tmp");
        let expired_jpeg = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("jpg"))
            && metadata
                .modified()
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > MAX_AGE);
        if temporary || expired_jpeg {
            let _ = tokio::fs::remove_file(path).await;
        }
    }
}
