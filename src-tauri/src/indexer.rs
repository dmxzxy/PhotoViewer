use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub const UPSERT_MEDIA_SQL: &str = r#"INSERT INTO photos(path, name, directory, extension, size_bytes, width, height, modified_at, imported_at, media_type)
    SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10
    WHERE NOT EXISTS (SELECT 1 FROM excluded_media_paths WHERE path = ?1)
    ON CONFLICT(path) DO UPDATE SET
      name = excluded.name,
      directory = excluded.directory,
      extension = excluded.extension,
      size_bytes = excluded.size_bytes,
      width = excluded.width,
      height = excluded.height,
      modified_at = excluded.modified_at,
      media_type = excluded.media_type,
      deleted_at = NULL
    WHERE photos.name IS NOT excluded.name
       OR photos.directory IS NOT excluded.directory
       OR photos.extension IS NOT excluded.extension
       OR photos.size_bytes IS NOT excluded.size_bytes
       OR photos.width IS NOT excluded.width
       OR photos.height IS NOT excluded.height
       OR photos.modified_at IS NOT excluded.modified_at
       OR photos.media_type IS NOT excluded.media_type
       OR photos.deleted_at IS NOT NULL"#;

const IMAGE_EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "gif", "bmp", "tif", "tiff"];
const VIDEO_EXTENSIONS: &[&str] = &["mp4", "m4v", "mov", "webm", "ogv"];

#[derive(Debug)]
pub struct IndexedMedia {
    pub path: String,
    pub name: String,
    pub directory: String,
    pub extension: String,
    pub size_bytes: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub modified_at: i64,
    pub media_type: &'static str,
}

pub fn unix_timestamp(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn media_modified_timestamp(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_micros()
        .min(i64::MAX as u128) as i64
}

pub fn read_media(path: &Path) -> Option<IndexedMedia> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    let media_type = if IMAGE_EXTENSIONS.contains(&extension.as_str()) {
        "image"
    } else if VIDEO_EXTENSIONS.contains(&extension.as_str()) {
        "video"
    } else {
        return None;
    };
    let metadata = path.metadata().ok()?;
    let size = (media_type == "image")
        .then(|| imagesize::size(path).ok())
        .flatten();
    Some(IndexedMedia {
        path: path.to_string_lossy().to_string(),
        name: path.file_name()?.to_string_lossy().to_string(),
        directory: path.parent()?.to_string_lossy().to_string(),
        extension,
        size_bytes: metadata.len() as i64,
        width: size.map(|value| value.width as u32),
        height: size.map(|value| value.height as u32),
        modified_at: metadata
            .modified()
            .map(media_modified_timestamp)
            .unwrap_or_default(),
        media_type,
    })
}
