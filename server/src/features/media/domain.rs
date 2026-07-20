use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub id: i64,
    pub root_id: i64,
    pub path: String,
    pub name: String,
    pub directory: String,
    pub extension: String,
    pub media_type: String,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub modified_at: i64,
    pub favorite: bool,
    pub version: i64,
    pub indexed_at: i64,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaFilter {
    pub search: Option<String>,
    pub favorites_only: Option<bool>,
    pub sort_by: Option<String>,
    pub root: Option<String>,
    pub media_type: Option<String>,
    pub trashed_only: Option<bool>,
    pub offset: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaPage {
    pub items: Vec<MediaDto>,
    pub total: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaDto {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub directory: String,
    pub extension: String,
    pub media_type: String,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub modified_at: i64,
    pub favorite: bool,
    pub imported_at: i64,
    pub version: i64,
    pub content_url: String,
    pub thumbnail_url: Option<String>,
}

impl From<Media> for MediaDto {
    fn from(media: Media) -> Self {
        let id = media.id;
        Self {
            id,
            path: media.path,
            name: media.name,
            directory: media.directory,
            extension: media.extension,
            media_type: media.media_type.clone(),
            size_bytes: media.size_bytes,
            width: media.width,
            height: media.height,
            modified_at: media.modified_at,
            favorite: media.favorite,
            imported_at: media.indexed_at,
            version: media.version,
            content_url: format!("/api/v1/media/{id}/content"),
            thumbnail_url: matches!(media.media_type.as_str(), "image" | "video").then(|| {
                format!(
                    "/api/v1/media/{id}/thumbnail?v={}-{}",
                    media.modified_at, media.size_bytes
                )
            }),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetFavorite {
    pub favorite: bool,
    pub expected_version: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionCommand {
    pub expected_version: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditOperations {
    pub rotation: Option<i16>,
    pub flip_horizontal: Option<bool>,
    pub flip_vertical: Option<bool>,
    pub crop: Option<Crop>,
}

impl EditOperations {
    pub fn validate(&self) -> Result<(), crate::shared::error::AppError> {
        if let Some(rotation) = self.rotation {
            if !matches!(rotation, 0 | 90 | 180 | 270) {
                return Err(crate::shared::error::AppError::BadRequest(
                    "rotation must be 0, 90, 180 or 270".into(),
                ));
            }
        }
        if let Some(crop) = &self.crop {
            let valid = crop.x >= 0.0
                && crop.y >= 0.0
                && crop.width > 0.0
                && crop.height > 0.0
                && crop.x + crop.width <= 1.0
                && crop.y + crop.height <= 1.0;
            if !valid {
                return Err(crate::shared::error::AppError::BadRequest(
                    "crop must be normalized inside the media bounds".into(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateEdit {
    pub expected_version: i64,
    pub operations: EditOperations,
    pub note: Option<String>,
}

#[derive(Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaEdit {
    pub id: i64,
    pub media_id: i64,
    pub revision: i64,
    pub media_version: i64,
    pub operations: Value,
    pub note: Option<String>,
    pub created_by: i64,
    pub created_at: i64,
}
