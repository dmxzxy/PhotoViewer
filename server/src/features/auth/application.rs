use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;

use crate::shared::{error::AppError, time::unix_timestamp};

use super::domain::{AuthUser, LoginResponse, Role, UserRecord};

pub async fn ensure_bootstrap_admin(
    pool: &PgPool,
    username: &str,
    password: &str,
) -> Result<(), AppError> {
    if password.len() < 12 {
        return Err(AppError::BadRequest(
            "PHOTOVIEWER_ADMIN_PASSWORD must contain at least 12 characters".into(),
        ));
    }
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users)")
        .fetch_one(pool)
        .await?;
    if exists {
        return Ok(());
    }
    let password = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || hash_password(&password))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))??;
    let now = unix_timestamp();
    sqlx::query(
        "INSERT INTO users(username, password_hash, role, created_at, updated_at) VALUES($1,$2,'admin',$3,$3)",
    )
    .bind(username.trim())
    .bind(hash)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn login(
    pool: &PgPool,
    username: &str,
    password: &str,
    ttl_seconds: i64,
) -> Result<LoginResponse, AppError> {
    let record = sqlx::query_as::<_, UserRecord>(
        "SELECT id, username, password_hash, role, active FROM users WHERE lower(username) = lower($1)",
    )
    .bind(username.trim())
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::Unauthorized)?;
    if !record.active {
        return Err(AppError::Unauthorized);
    }
    let hash = record.password_hash.clone();
    let password = password.to_owned();
    let valid = tokio::task::spawn_blocking(move || verify_password(&hash, &password))
        .await
        .map_err(|error| AppError::Internal(error.to_string()))?;
    if !valid {
        return Err(AppError::Unauthorized);
    }
    let role = Role::parse(&record.role)
        .ok_or_else(|| AppError::Internal("invalid stored role".into()))?;
    let token = generate_token();
    let token_hash = hash_token(&token);
    let now = unix_timestamp();
    let expires_at = now + ttl_seconds.clamp(300, 2_592_000);
    sqlx::query(
        "INSERT INTO sessions(token_hash, user_id, expires_at, created_at, last_seen_at) VALUES($1,$2,$3,$4,$4)",
    )
    .bind(token_hash)
    .bind(record.id)
    .bind(expires_at)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(LoginResponse {
        token,
        expires_at,
        user: AuthUser {
            id: record.id,
            username: record.username,
            role,
        },
    })
}

pub async fn authenticate(pool: &PgPool, token: &str) -> Result<AuthUser, AppError> {
    let now = unix_timestamp();
    let row = sqlx::query_as::<_, (i64, String, String)>(
        r#"SELECT u.id, u.username, u.role
           FROM sessions s JOIN users u ON u.id = s.user_id
           WHERE s.token_hash = $1 AND s.revoked_at IS NULL
             AND s.expires_at > $2 AND u.active = TRUE"#,
    )
    .bind(hash_token(token))
    .bind(now)
    .fetch_optional(pool)
    .await?
    .ok_or(AppError::Unauthorized)?;
    let role =
        Role::parse(&row.2).ok_or_else(|| AppError::Internal("invalid stored role".into()))?;
    Ok(AuthUser {
        id: row.0,
        username: row.1,
        role,
    })
}

pub async fn logout(pool: &PgPool, token: &str) -> Result<(), AppError> {
    sqlx::query("UPDATE sessions SET revoked_at = $1 WHERE token_hash = $2 AND revoked_at IS NULL")
        .bind(unix_timestamp())
        .bind(hash_token(token))
        .execute(pool)
        .await?;
    Ok(())
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn verify_password(hash: &str, password: &str) -> bool {
    let Ok(hash) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &hash)
        .is_ok()
}

fn generate_token() -> String {
    let mut bytes = [0_u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
