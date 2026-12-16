use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::header::COOKIE;
use axum::http::request::Parts;
use axum::http::HeaderMap;
use chrono::{Duration as ChronoDuration, Utc};
use mongodb::bson::doc;
use rand::RngCore;

use crate::config::Config;
use crate::db;
use crate::error::{db_error, AppError, AppResult};
use crate::models::{Admin, Session, Store};
use crate::AppState;

pub const COOKIE_NAME: &str = "ec_session";

pub fn hash_password(password: &str) -> AppResult<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Db(e.to_string()))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn validate_password(password: &str) -> AppResult<()> {
    if password.len() < 8 {
        return Err(AppError::InvalidData(
            "La contraseña necesita al menos 8 caracteres.".to_string(),
        ));
    }
    if password.len() > 200 {
        return Err(AppError::InvalidData(
            "La contraseña es demasiado larga.".to_string(),
        ));
    }
    Ok(())
}

pub fn normalize_email(email: &str) -> AppResult<String> {
    let email = email.trim().to_lowercase();
    if email.len() < 5
        || email.len() > 254
        || !email.contains('@')
        || email.starts_with('@')
        || email.ends_with('@')
        || email.contains(char::is_whitespace)
    {
        return Err(AppError::InvalidData(
            "Escribe un correo electrónico válido.".to_string(),
        ));
    }
    Ok(email)
}

pub fn new_token(prefix: &str) -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("{prefix}_{}", hex::encode(bytes))
}

pub fn cookie_session(token: &str, max_age_secs: i64, secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!(
        "{COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age_secs}{secure_flag}"
    )
}

pub fn clear_cookie(secure: bool) -> String {
    let secure_flag = if secure { "; Secure" } else { "" };
    format!("{COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure_flag}")
}

/// Comparación de tokens en tiempo constante (misma longitud + XOR acumulado).
pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Clave simple de cliente para límites en memoria (detrás de proxy usa X-Forwarded-For).
pub fn client_key(headers: &HeaderMap) -> String {
    if let Some(v) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = v.split(',').next().map(|s| s.trim()).filter(|s| !s.is_empty()) {
            return first.chars().take(64).collect();
        }
    }
    if let Some(v) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let v = v.trim();
        if !v.is_empty() {
            return v.chars().take(64).collect();
        }
    }
    "local".to_string()
}

pub fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    for value in headers.get_all(COOKIE) {
        let Ok(raw) = value.to_str() else { continue };
        for part in raw.split(';') {
            let part = part.trim();
            if let Some((k, v)) = part.split_once('=') {
                if k.trim() == name {
                    let v = v.trim();
                    if !v.is_empty() {
                        return Some(v.to_string());
                    }
                }
            }
        }
    }
    None
}

pub async fn create_session(database: &mongodb::Database, config: &Config, admin: &Admin) -> AppResult<String> {
    let token = new_token("s");
    let now = Utc::now();
    let expires = now + ChronoDuration::hours(config.session_ttl_hours);
    let session = Session {
        id: db::new_id(),
        token: token.clone(),
        admin_id: admin.id.clone(),
        store_id: admin.store_id.clone(),
        expires_at: expires.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        created_at: now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
    };
    database
        .collection::<Session>(db::SESSIONS)
        .insert_one(&session)
        .await
        .map_err(db_error)?;
    Ok(token)
}

pub async fn load_store_by_slug(database: &mongodb::Database, slug: &str) -> AppResult<Store> {
    database
        .collection::<Store>(db::STORES)
        .find_one(doc! { "slug": slug, "active": true })
        .await
        .map_err(db_error)?
        .ok_or(AppError::NotFound)
}

pub fn query_param(uri: &axum::http::Uri, key: &str) -> Option<String> {
    let query = uri.query()?;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        if k == key {
            let decoded = urlencoding::decode(v).ok()?.into_owned();
            if !decoded.is_empty() {
                return Some(decoded);
            }
        }
    }
    None
}

pub fn store_slug_from_parts(parts: &Parts, default_slug: &str) -> String {
    if let Some(v) = parts
        .headers
        .get("x-store")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
    {
        return v;
    }
    if let Some(v) = query_param(&parts.uri, "store") {
        return v;
    }
    default_slug.to_string()
}

/// Extractor de tienda pública: `X-Store` o `?store=`, si no `DEFAULT_STORE_SLUG`.
#[derive(Clone, Debug)]
pub struct TenantStore(pub Store);

impl FromRequestParts<AppState> for TenantStore {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let slug = store_slug_from_parts(parts, &state.config.default_store_slug);
        let store = load_store_by_slug(&state.db, &slug).await?;
        Ok(TenantStore(store))
    }
}

#[derive(Clone, Debug)]
pub struct AdminSession {
    pub session_id: String,
    pub admin_id: String,
    pub store_id: String,
    pub email: String,
    pub name: String,
    pub role: String,
}

impl FromRequestParts<AppState> for AdminSession {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = cookie_value(&parts.headers, COOKIE_NAME).ok_or(AppError::Unauthorized)?;
        let session = state
            .db
            .collection::<Session>(db::SESSIONS)
            .find_one(doc! { "token": &token })
            .await
            .map_err(db_error)?
            .ok_or(AppError::Unauthorized)?;
        let expires = chrono::DateTime::parse_from_rfc3339(&session.expires_at)
            .map(|d| d.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now() - ChronoDuration::seconds(1));
        if expires <= Utc::now() {
            let _ = state
                .db
                .collection::<Session>(db::SESSIONS)
                .delete_one(doc! { "token": &token })
                .await;
            return Err(AppError::Unauthorized);
        }
        let admin = state
            .db
            .collection::<Admin>(db::ADMINS)
            .find_one(doc! { "id": &session.admin_id, "active": true })
            .await
            .map_err(db_error)?
            .ok_or(AppError::Unauthorized)?;
        if admin.store_id != session.store_id {
            return Err(AppError::Unauthorized);
        }
        Ok(AdminSession {
            session_id: session.id,
            admin_id: admin.id,
            store_id: admin.store_id,
            email: admin.email,
            name: admin.name,
            role: admin.role,
        })
    }
}

/// Límite simple de intentos fallidos de login (memoria del proceso).
#[derive(Clone, Default)]
pub struct LoginLimiter {
    attempts: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

impl LoginLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_blocked(&self, email: &str) -> bool {
        let map = self.attempts.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((count, first)) = map.get(email) {
            first.elapsed() < Duration::from_secs(300) && *count >= 10
        } else {
            false
        }
    }

    pub fn record_failure(&self, email: &str) {
        let mut map = self.attempts.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > 2000 {
            map.retain(|_, (_, first)| first.elapsed() < Duration::from_secs(300));
        }
        let entry = map.entry(email.to_string()).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= Duration::from_secs(300) {
            *entry = (1, Instant::now());
        } else {
            entry.0 += 1;
        }
    }

    pub fn clear(&self, email: &str) {
        let mut map = self.attempts.lock().unwrap_or_else(|e| e.into_inner());
        map.remove(email);
    }
}


/// Límite simple por clave y ventana para rutas públicas (memoria del proceso).
#[derive(Clone, Default)]
pub struct ActionLimiter {
    hits: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

impl ActionLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Devuelve `true` si la acción está permitida en esta ventana.
    pub fn allow(&self, key: &str, max: u32, window_secs: u64) -> bool {
        let mut map = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() > 5000 {
            map.retain(|_, (_, first)| first.elapsed() < Duration::from_secs(window_secs.max(600)));
        }
        let entry = map.entry(key.to_string()).or_insert((0, Instant::now()));
        if entry.1.elapsed() >= Duration::from_secs(window_secs) {
            *entry = (1, Instant::now());
            true
        } else {
            entry.0 += 1;
            entry.0 <= max
        }
    }
}
