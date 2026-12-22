use axum::http::HeaderMap;
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::Sha256;
use tech_control_shared::UserDto;

use crate::error::ApiError;

#[derive(Debug, Clone)]
pub struct UserRow {
    pub id: String,
    pub name: String,
    pub role: String,
    pub phone: String,
    pub avatar: String,
    pub password_hash: String,
    pub created_at: String,
}

impl UserRow {
    pub fn sanitize(&self) -> UserDto {
        UserDto {
            id: self.id.clone(),
            name: self.name.clone(),
            role: self.role.clone(),
            phone: self.phone.clone(),
            avatar: self.avatar.clone(),
            created_at: self.created_at.clone(),
            has_password: !self.password_hash.is_empty(),
        }
    }
}

pub fn hash_password(password: &str) -> String {
    let mut salt_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut salt_bytes);
    // Match server.py exactly: salt is lowercase 32-char hex string, hashed as UTF-8 bytes
    let salt_hex = hex::encode(salt_bytes);
    let mut dk = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt_hex.as_bytes(), 100_000, &mut dk);
    format!("{}${}", salt_hex, hex::encode(dk))
}

pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    if stored_hash.is_empty() {
        return false;
    }
    let Some((salt, dk_hex)) = stored_hash.split_once('$') else {
        return false;
    };
    let Ok(expected) = hex::decode(dk_hex.trim()) else {
        return false;
    };
    if expected.len() != 32 {
        return false;
    }
    let mut computed = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt.as_bytes(), 100_000, &mut computed);
    constant_time_eq(&computed, &expected)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn generate_token() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn extract_token(headers: &HeaderMap) -> Option<String> {
    if let Some(val) = headers.get("x-auth-token").and_then(|v| v.to_str().ok()) {
        let trimmed = val.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(val) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        let trimmed = val.trim();
        if let Some(rest) = trimmed.strip_prefix("Bearer ").or_else(|| trimmed.strip_prefix("bearer ")) {
            let t = rest.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    None
}

pub fn resolve_session_user(conn: &Connection, token: Option<&str>) -> Result<Option<UserRow>, ApiError> {
    let Some(tok) = token else {
        return Ok(None);
    };
    if tok.is_empty() {
        return Ok(None);
    }
    let row = conn
        .query_row(
            "SELECT u.id, u.name, u.role, COALESCE(u.phone,''), COALESCE(u.avatar,'👤'), COALESCE(u.password_hash,''), COALESCE(u.created_at,''), COALESCE(s.expires_at,'')
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token = ?1",
            params![tok],
            |r| {
                Ok((
                    UserRow {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        role: r.get(2)?,
                        phone: r.get(3)?,
                        avatar: r.get(4)?,
                        password_hash: r.get(5)?,
                        created_at: r.get(6)?,
                    },
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .optional()?;
    let Some((user, expires_at)) = row else {
        return Ok(None);
    };
    let exp = expires_at.trim();
    if !exp.is_empty() {
        let now = chrono::Utc::now();
        let expired = match chrono::DateTime::parse_from_rfc3339(exp) {
            Ok(dt) => dt.with_timezone(&chrono::Utc) <= now,
            Err(_) => exp <= now.to_rfc3339().as_str(),
        };
        if expired {
            let _ = conn.execute("DELETE FROM sessions WHERE token = ?1", params![tok]);
            return Ok(None);
        }
    }
    Ok(Some(user))
}

pub fn require_auth(conn: &Connection, headers: &HeaderMap) -> Result<UserRow, ApiError> {
    let token = extract_token(headers);
    resolve_session_user(conn, token.as_deref())?
        .ok_or_else(|| ApiError::Unauthorized("Sessiya tapılmadı — zəhmət olmasa şifrə ilə daxil olun".to_string()))
}

pub fn require_admin(conn: &Connection, headers: &HeaderMap) -> Result<UserRow, ApiError> {
    let user = require_auth(conn, headers)?;
    if user.role != "ADMIN" {
        return Err(ApiError::Forbidden(
            "Bu əməliyyat üçün yalnız ADMIN icazəsi tələb olunur".to_string(),
        ));
    }
    Ok(user)
}
