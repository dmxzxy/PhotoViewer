use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub directory: String,
    pub extension: String,
    pub size_bytes: i64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub modified_at: i64,
    pub favorite: bool,
    pub imported_at: i64,
    pub media_type: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoPage {
    pub items: Vec<Photo>,
    pub total: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoFilter {
    pub search: Option<String>,
    pub favorites_only: Option<bool>,
    pub sort_by: Option<String>,
    pub root: Option<String>,
    pub media_type: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRoot {
    pub path: String,
    pub name: String,
    pub added_at: i64,
    pub photo_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub total_count: i64,
    pub total_size_bytes: i64,
    pub favorite_count: i64,
    pub folder_count: i64,
    pub last_indexed_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSummary {
    pub indexed_count: usize,
    pub removed_count: usize,
    pub skipped_count: usize,
    pub root: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "phase")]
pub enum ScanProgress {
    Scanning { discovered: usize },
    Indexing { processed: usize, total: usize },
}
