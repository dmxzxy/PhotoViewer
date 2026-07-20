use serde_json::Value;
use sqlx::{Postgres, Transaction};

use crate::shared::time::unix_timestamp;

#[allow(clippy::too_many_arguments)]
pub async fn append(
    transaction: &mut Transaction<'_, Postgres>,
    actor_id: &str,
    action: &str,
    entity_type: &str,
    entity_id: Option<i64>,
    before: Option<Value>,
    after: Option<Value>,
    request_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"INSERT INTO audit_events(
            actor_id, action, entity_type, entity_id,
            before_state, after_state, request_id, created_at
        ) VALUES($1, $2, $3, $4, $5, $6, $7, $8)"#,
    )
    .bind(actor_id)
    .bind(action)
    .bind(entity_type)
    .bind(entity_id)
    .bind(before)
    .bind(after)
    .bind(request_id)
    .bind(unix_timestamp())
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
