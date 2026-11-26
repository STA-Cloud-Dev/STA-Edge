use crate::{database::AppState, models::*};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::State;
use zeroize::Zeroizing;
pub struct LockState {
    pub enabled: bool,
    pub locked: bool,
    pub idle_minutes: u64,
    pub last_activity: Instant,
    pub attempts: u32,
    pub retry_after: Option<Instant>,
}
impl Default for LockState {
    fn default() -> Self {
        Self {
            enabled: false,
            locked: false,
            idle_minutes: 5,
            last_activity: Instant::now(),
            attempts: 0,
            retry_after: None,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    pub enabled: bool,
    pub locked: bool,
    pub idle_minutes: u64,
    pub retry_seconds: u64,
}
pub fn initialize(state: &AppState) -> Result<()> {
    let db = rusqlite::Connection::open(&state.local_path)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS device_lock (id INTEGER PRIMARY KEY CHECK(id=1), hash TEXT NOT NULL, idle_minutes INTEGER NOT NULL);")?;
    let saved = db.query_row("SELECT idle_minutes FROM device_lock WHERE id=1", [], |r| {
        r.get::<_, i64>(0)
    });
    let mut lock = state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?;
    if let Ok(minutes) = saved {
        lock.enabled = true;
        lock.locked = true;
        lock.idle_minutes = minutes.clamp(1, 120) as u64;
    }
    Ok(())
}
pub fn ensure_unlocked(state: &AppState) -> Result<()> {
    let mut lock = state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?;
    if lock.enabled && lock.last_activity.elapsed() >= Duration::from_secs(lock.idle_minutes * 60) {
        lock.locked = true;
    }
    if lock.locked {
        return Err(AppError::coded(
            "APP_LOCKED",
            "Unlock the application to continue.",
        ));
    }
    Ok(())
}
fn hash_password(secret: &str) -> Result<String> {
    let salt = SaltString::encode_b64(uuid::Uuid::new_v4().as_bytes())
        .map_err(|_| AppError::new("Cannot generate App Lock salt."))?;
    Argon2::default()
        .hash_password(secret.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| AppError::new("Cannot derive App Lock verifier."))
}
fn verify(hash: &str, secret: &str) -> bool {
    PasswordHash::new(hash).ok().is_some_and(|h| {
        Argon2::default()
            .verify_password(secret.as_bytes(), &h)
            .is_ok()
    })
}
#[tauri::command]
pub fn lock_status(state: State<AppState>) -> Result<LockStatus> {
    let _ = ensure_unlocked(&state);
    let lock = state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?;
    Ok(LockStatus {
        enabled: lock.enabled,
        locked: lock.locked,
        idle_minutes: lock.idle_minutes,
        retry_seconds: lock
            .retry_after
            .map(|t| t.saturating_duration_since(Instant::now()).as_secs())
            .unwrap_or(0),
    })
}
#[tauri::command]
pub fn app_activity(state: State<AppState>) -> Result<()> {
    ensure_unlocked(&state)?;
    state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?
        .last_activity = Instant::now();
    Ok(())
}
#[tauri::command]
pub fn lock_app(state: State<AppState>) -> Result<()> {
    let mut lock = state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?;
    if lock.enabled {
        lock.locked = true;
    }
    Ok(())
}
#[tauri::command]
pub async fn unlock_app(state: State<'_, AppState>, password: Zeroizing<String>) -> Result<()> {
    let _auth = state.lock_auth.lock().await;
    {
        let lock = state
            .app_lock
            .lock()
            .map_err(|_| AppError::new("Lock state busy."))?;
        if lock.retry_after.is_some_and(|t| t > Instant::now()) {
            return Err(AppError::new(
                "Too many attempts. Wait before trying again.",
            ));
        }
    }
    let db = rusqlite::Connection::open(&state.local_path)?;
    let saved: String =
        db.query_row("SELECT hash FROM device_lock WHERE id=1", [], |r| r.get(0))?;
    let matched = tauri::async_runtime::spawn_blocking(move || verify(&saved, &password))
        .await
        .map_err(|_| AppError::new("Unlock verification failed."))?;
    let mut lock = state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?;
    if !matched {
        lock.attempts += 1;
        if lock.attempts >= 5 {
            lock.retry_after = Some(Instant::now() + Duration::from_secs(30));
        }
        return Err(AppError::new("Incorrect PIN/password."));
    }
    lock.locked = false;
    lock.last_activity = Instant::now();
    lock.attempts = 0;
    lock.retry_after = None;
    Ok(())
}
#[tauri::command]
pub async fn configure_lock(
    state: State<'_, AppState>,
    password: Zeroizing<String>,
    idle_minutes: u64,
    enabled: bool,
) -> Result<()> {
    ensure_unlocked(&state)?;
    if !(1..=120).contains(&idle_minutes) {
        return Err(AppError::new(
            "Choose an auto-lock interval of 1–120 minutes.",
        ));
    }
    let db = rusqlite::Connection::open(&state.local_path)?;
    if enabled {
        if password.chars().count() < 6 || password.len() > 256 {
            return Err(AppError::new(
                "Use at least 6 characters/digits (maximum 256).",
            ));
        }
        let hash = tauri::async_runtime::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(|_| AppError::new("Cannot configure App Lock."))??;
        db.execute(
            "INSERT OR REPLACE INTO device_lock VALUES(1,?1,?2)",
            rusqlite::params![hash, idle_minutes as i64],
        )?;
    } else {
        let saved: String =
            db.query_row("SELECT hash FROM device_lock WHERE id=1", [], |r| r.get(0))?;
        let matched = tauri::async_runtime::spawn_blocking(move || verify(&saved, &password))
            .await
            .map_err(|_| AppError::new("Lock verification failed."))?;
        if !matched {
            return Err(AppError::new(
                "Current PIN/password is required to disable App Lock.",
            ));
        }
        db.execute("DELETE FROM device_lock", [])?;
    }
    let mut lock = state
        .app_lock
        .lock()
        .map_err(|_| AppError::new("Lock state busy."))?;
    lock.enabled = enabled;
    lock.locked = false;
    lock.idle_minutes = idle_minutes;
    lock.last_activity = Instant::now();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_lock_hash_does_not_store_plaintext() {
        let hash = hash_password("654321").unwrap();
        assert!(verify(&hash, "654321"));
        assert!(!verify(&hash, "123456"));
        assert!(!hash.contains("654321"));
    }
    #[test]
    fn idle_lock_blocks_backend_commands() {
        let state = AppState::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        {
            let mut lock = state.app_lock.lock().unwrap();
            lock.enabled = true;
            lock.idle_minutes = 1;
            lock.last_activity = Instant::now() - Duration::from_secs(61);
        }
        assert_eq!(ensure_unlocked(&state).unwrap_err().code, "APP_LOCKED");
    }
}
