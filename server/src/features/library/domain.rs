use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRoot {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub online: bool,
    pub last_scan_at: i64,
    pub photo_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportRoot {
    pub path: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub root_id: i64,
    pub indexed_count: usize,
    pub restored_count: u64,
    pub missing_count: u64,
    pub skipped_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum ImportProgress {
    Scanning { discovered: usize },
    Indexing { processed: usize, total: usize },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ImportStreamEvent {
    Progress { progress: ImportProgress },
    Completed { summary: ImportSummary },
    Error { message: String },
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStats {
    pub total_count: i64,
    pub total_size_bytes: i64,
    pub favorite_count: i64,
    pub folder_count: i64,
    pub last_indexed_at: i64,
}

#[derive(Debug)]
pub struct DiscoveredMedia {
    pub path: String,
    pub name: String,
    pub directory: String,
    pub extension: String,
    pub media_type: &'static str,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub modified_at: i64,
}
