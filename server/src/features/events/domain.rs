use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerEvent {
    pub kind: String,
    pub entity_type: String,
    pub entity_id: Option<i64>,
    pub version: Option<i64>,
}

impl ServerEvent {
    pub fn media(kind: &str, id: i64, version: i64) -> Self {
        Self {
            kind: kind.into(),
            entity_type: "media".into(),
            entity_id: Some(id),
            version: Some(version),
        }
    }

    pub fn library(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            entity_type: "library".into(),
            entity_id: None,
            version: None,
        }
    }
}
