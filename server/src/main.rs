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

use crate::{config::Config, state::AppState};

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
    let pool = PgPoolOptions::new()
        .max_connections(12)
        .connect(&config.database_url)
        .await?;
    sqlx::migrate!().run(&pool).await?;
    features::auth::application::ensure_bootstrap_admin(
        &pool,
        &config.admin_username,
        &config.admin_password,
    )
    .await?;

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
    axum::serve(listener, app).await?;
    Ok(())
}
