use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io::Cursor,
    path::{Path as FsPath, PathBuf},
    time::Duration,
};

use axum::{
    body::Body,
    extract::{Path, Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use image::{codecs::jpeg::JpegEncoder, ExtendedColorType, ImageReader};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::process::Command;
use tokio_util::io::ReaderStream;

use crate::{features::auth::domain::AuthUser, shared::error::AppError, state::AppState};

use super::{
    application,
    domain::{CreateEdit, MediaFilter, SetFavorite, VersionCommand},
    infrastructure,
};

const MAX_STREAM_CHUNK: u64 = 8 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/media", get(list))
        .route("/media/{id}/favorite", patch(set_favorite))
        .route("/media/{id}/trash", post(move_to_trash))
        .route("/media/{id}/restore", post(restore_from_trash))
        .route("/media/{id}/edits", get(list_edits).post(create_edit))
        .route("/media/{id}/content", get(content))
        .route("/media/{id}/thumbnail", get(thumbnail))
}

async fn move_to_trash(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<VersionCommand>,
) -> Result<impl IntoResponse, AppError> {
    user.require_editor()?;
    let request_id = request_id(&headers);
    let media = application::move_to_trash(
        &state.pool,
        id,
        input.expected_version,
        &user.username,
        request_id,
    )
    .await?;
    let _ = state
        .events
        .send(crate::features::events::domain::ServerEvent::media(
            "media.trashed",
            media.id,
            media.version,
        ));
    Ok(Json(super::domain::MediaDto::from(media)))
}

async fn restore_from_trash(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<VersionCommand>,
) -> Result<impl IntoResponse, AppError> {
    user.require_editor()?;
    let request_id = request_id(&headers);
    let media = application::restore_from_trash(
        &state.pool,
        id,
        input.expected_version,
        &user.username,
        request_id,
    )
    .await?;
    let _ = state
        .events
        .send(crate::features::events::domain::ServerEvent::media(
            "media.restored",
            media.id,
            media.version,
        ));
    Ok(Json(super::domain::MediaDto::from(media)))
}

fn request_id(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
}

async fn list(
    State(state): State<AppState>,
    user: AuthUser,
    Query(filter): Query<MediaFilter>,
) -> Result<impl IntoResponse, AppError> {
    if filter.trashed_only.unwrap_or(false) {
        user.require_editor()?;
    }
    Ok(Json(application::list(&state.pool, filter).await?))
}

async fn set_favorite(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<SetFavorite>,
) -> Result<impl IntoResponse, AppError> {
    user.require_editor()?;
    let request_id = request_id(&headers);
    let media = application::set_favorite(
        &state.pool,
        id,
        input.favorite,
        input.expected_version,
        &user.username,
        request_id,
    )
    .await?;
    let _ = state
        .events
        .send(crate::features::events::domain::ServerEvent::media(
            "media.favorite.changed",
            media.id,
            media.version,
        ));
    Ok(Json(super::domain::MediaDto::from(media)))
}

async fn create_edit(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    user: AuthUser,
    headers: HeaderMap,
    Json(input): Json<CreateEdit>,
) -> Result<impl IntoResponse, AppError> {
    user.require_editor()?;
    let edit = application::create_edit(
        &state.pool,
        id,
        input,
        user.id,
        &user.username,
        request_id(&headers),
    )
    .await?;
    let _ = state
        .events
        .send(crate::features::events::domain::ServerEvent::media(
            "media.edit.created",
            id,
            edit.media_version,
        ));
    Ok(Json(edit))
}

async fn list_edits(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    _user: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    Ok(Json(application::list_edits(&state.pool, id).await?))
}

async fn content(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    _user: AuthUser,
    request: Request,
) -> Result<Response, AppError> {
    let media = infrastructure::get(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound)?;
    stream_file(PathBuf::from(media.path), request.headers()).await
}

async fn stream_file(path: PathBuf, headers: &HeaderMap) -> Result<Response, AppError> {
    let mut file = tokio::fs::File::open(&path).await?;
    let size = file.metadata().await?.len();
    if size == 0 {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let content_type = mime_guess::from_path(&path).first_or_octet_stream();
    let Some(range_value) = headers.get(header::RANGE) else {
        let mut response = Response::new(Body::from_stream(ReaderStream::new(file)));
        let response_headers = response.headers_mut();
        response_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        response_headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(content_type.as_ref())
                .unwrap_or(HeaderValue::from_static("application/octet-stream")),
        );
        response_headers.insert(header::CONTENT_LENGTH, HeaderValue::from(size));
        return Ok(response);
    };
    let requested = range_value
        .to_str()
        .ok()
        .and_then(|value| value.strip_prefix("bytes="))
        .filter(|value| !value.contains(','))
        .and_then(|value| parse_range(value, size));
    let Some((start, requested_end)) = requested else {
        let mut response = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
        response.headers_mut().insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes */{size}"))
                .map_err(|error| AppError::Internal(error.to_string()))?,
        );
        return Ok(response);
    };
    if start >= size {
        return Ok(StatusCode::RANGE_NOT_SATISFIABLE.into_response());
    }
    let end = requested_end
        .unwrap_or(size - 1)
        .min(size - 1)
        .min(start.saturating_add(MAX_STREAM_CHUNK - 1));
    let length = end - start + 1;
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let mut bytes = vec![0_u8; length as usize];
    file.read_exact(&mut bytes).await?;
    let mut response = Response::new(Body::from(bytes));
    *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    let response_headers = response.headers_mut();
    response_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response_headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(content_type.as_ref())
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    response_headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    response_headers.insert(
        header::CONTENT_RANGE,
        HeaderValue::from_str(&format!("bytes {start}-{end}/{size}"))
            .map_err(|error| AppError::Internal(error.to_string()))?,
    );
    Ok(response)
}

fn parse_range(value: &str, size: u64) -> Option<(u64, Option<u64>)> {
    let (start, end) = value.split_once('-')?;
    if start.is_empty() {
        let suffix = end.parse::<u64>().ok()?.min(size);
        return (suffix > 0).then_some((size - suffix, Some(size - 1)));
    }
    let start = start.parse::<u64>().ok()?;
    let end = (!end.is_empty()).then(|| end.parse::<u64>().ok()).flatten();
    if end.is_some_and(|end| end < start) {
        return None;
    }
    Some((start, end))
}

async fn thumbnail(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    _user: AuthUser,
) -> Result<Response, AppError> {
    let media = infrastructure::get(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound)?;
    if !matches!(media.media_type.as_str(), "image" | "video") {
        return Err(AppError::BadRequest(
            "unsupported media type for thumbnail".into(),
        ));
    }
    let mut hasher = DefaultHasher::new();
    media.path.hash(&mut hasher);
    media.modified_at.hash(&mut hasher);
    media.size_bytes.hash(&mut hasher);
    let cache_path = state
        .thumbnail_dir
        .join(format!("{:016x}.jpg", hasher.finish()));
    if !valid_cached_thumbnail(&cache_path).await {
        let _ = tokio::fs::remove_file(&cache_path).await;
        let _permit = state
            .thumbnail_limiter
            .acquire()
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?;
        if !valid_cached_thumbnail(&cache_path).await {
            let _ = tokio::fs::remove_file(&cache_path).await;
            let source = media.path.clone();
            let target = cache_path.clone();
            let temporary =
                target.with_file_name(format!(".thumbnail-{:016x}.jpg", rand::random::<u64>()));
            let generated = if media.media_type == "image" {
                let source = source.clone();
                let temporary = temporary.clone();
                tokio::task::spawn_blocking(move || generate_image_thumbnail(&source, &temporary))
                    .await
                    .map_err(|error| AppError::Internal(error.to_string()))?
            } else {
                generate_video_thumbnail(&state.ffmpeg_path, &source, &temporary).await
            };
            if let Err(error) = generated {
                let _ = tokio::fs::remove_file(&temporary).await;
                return Err(error);
            }
            if let Err(error) = tokio::fs::rename(&temporary, &target).await {
                if !valid_cached_thumbnail(&target).await {
                    let _ = tokio::fs::remove_file(&temporary).await;
                    return Err(error.into());
                }
                let _ = tokio::fs::remove_file(&temporary).await;
            }
            if !valid_cached_thumbnail(&target).await {
                let _ = tokio::fs::remove_file(&target).await;
                return Err(AppError::Internal(
                    "thumbnail generator produced an invalid file".into(),
                ));
            }
        }
    }
    let bytes = tokio::fs::read(cache_path).await?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
        ],
        bytes,
    )
        .into_response())
}

async fn valid_cached_thumbnail(path: &FsPath) -> bool {
    let Ok(metadata) = tokio::fs::metadata(path).await else {
        return false;
    };
    if !metadata.is_file() || metadata.len() < 256 {
        return false;
    }
    let Ok(mut file) = tokio::fs::File::open(path).await else {
        return false;
    };
    let mut signature = [0_u8; 3];
    if file.read_exact(&mut signature).await.is_err() || signature != [0xff, 0xd8, 0xff] {
        return false;
    }
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        imagesize::size(path)
            .map(|size| size.width > 0 && size.height > 0)
            .unwrap_or(false)
    })
    .await
    .unwrap_or(false)
}

fn generate_image_thumbnail(source: &str, target: &PathBuf) -> Result<(), AppError> {
    if let Ok(size) = imagesize::size(source) {
        if size.width.saturating_mul(size.height) > 250_000_000 {
            return Err(AppError::BadRequest(
                "image is too large to generate a thumbnail safely".into(),
            ));
        }
    }
    let image = ImageReader::open(source)
        .map_err(|error| AppError::Internal(error.to_string()))?
        .with_guessed_format()
        .map_err(|error| AppError::Internal(error.to_string()))?
        .decode()
        .map_err(|error| AppError::Internal(error.to_string()))?;
    let thumbnail = image.thumbnail(640, 640).to_rgb8();
    let mut output = Vec::new();
    JpegEncoder::new_with_quality(Cursor::new(&mut output), 82)
        .encode(
            thumbnail.as_raw(),
            thumbnail.width(),
            thumbnail.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|error| AppError::Internal(error.to_string()))?;
    std::fs::write(target, output)?;
    Ok(())
}

async fn generate_video_thumbnail(
    ffmpeg_path: &FsPath,
    source: &str,
    target: &FsPath,
) -> Result<(), AppError> {
    if run_ffmpeg_thumbnail(ffmpeg_path, source, target, Some("1")).await? {
        return Ok(());
    }
    if run_ffmpeg_thumbnail(ffmpeg_path, source, target, None).await? {
        return Ok(());
    }
    Err(AppError::Internal(
        "ffmpeg could not decode a frame from the video".into(),
    ))
}

async fn run_ffmpeg_thumbnail(
    ffmpeg_path: &FsPath,
    source: &str,
    target: &FsPath,
    seek_seconds: Option<&str>,
) -> Result<bool, AppError> {
    let mut command = Command::new(ffmpeg_path);
    command.kill_on_drop(true);
    command.args(["-hide_banner", "-loglevel", "error"]);
    if let Some(seconds) = seek_seconds {
        command.args(["-ss", seconds]);
    }
    let status = tokio::time::timeout(
        Duration::from_secs(30),
        command
            .arg("-i")
            .arg(source)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=640:640:force_original_aspect_ratio=decrease",
                "-q:v",
                "3",
                "-y",
            ])
            .arg(target)
            .status(),
    )
    .await
    .map_err(|_| AppError::Internal("ffmpeg thumbnail generation timed out".into()))?
    .map_err(|error| AppError::Internal(format!("unable to start ffmpeg: {error}")))?;
    Ok(status.success() && target.is_file())
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{generate_image_thumbnail, parse_range, valid_cached_thumbnail};

    #[test]
    fn parses_open_closed_and_suffix_ranges() {
        assert_eq!(parse_range("0-31", 100), Some((0, Some(31))));
        assert_eq!(parse_range("32-", 100), Some((32, None)));
        assert_eq!(parse_range("-20", 100), Some((80, Some(99))));
        assert_eq!(parse_range("90-80", 100), None);
        assert_eq!(parse_range("-0", 100), None);
    }

    #[tokio::test]
    async fn generated_thumbnail_is_valid_and_corrupt_cache_is_rejected() {
        let directory = std::env::temp_dir().join(format!(
            "photoviewer-server-thumbnail-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&directory).expect("create thumbnail test directory");
        let source = directory.join("source.jpg");
        let target = directory.join("target.jpg");
        image::RgbImage::from_pixel(64, 48, image::Rgb([80, 40, 20]))
            .save(&source)
            .expect("write source image");

        generate_image_thumbnail(source.to_string_lossy().as_ref(), &target)
            .expect("generate thumbnail");
        assert!(valid_cached_thumbnail(&target).await);

        std::fs::write(&target, vec![0_u8; 512]).expect("write corrupt cache");
        assert!(!valid_cached_thumbnail(&target).await);
        std::fs::remove_dir_all(directory).expect("remove thumbnail test directory");
    }
}
