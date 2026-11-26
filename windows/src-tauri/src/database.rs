use crate::{models::*, security};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use zeroize::Zeroizing;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub pending_hosts: Mutex<HashMap<String, HostKeyPrompt>>,
    pub node_locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pub workspace: tokio::sync::Mutex<crate::workspace::Workspace>,
    pub local_path: PathBuf,
    pub plans: Mutex<HashMap<String, crate::configuration::Plan>>,
    pub editor_dirty: std::sync::atomic::AtomicBool,
    pub app_lock: Mutex<crate::app_lock::LockState>,
    pub lock_auth: tokio::sync::Mutex<()>,
}
impl AppState {
    pub fn new(db: Connection) -> Result<Self> {
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA busy_timeout=5000;")?;
        db.execute_batch(include_str!("../migrations/001_initial.sql"))?;
        db.execute_batch(include_str!("../migrations/002_workspace_profiles.sql"))?;
        Ok(Self {
            db: Mutex::new(db),
            pending_hosts: Mutex::new(HashMap::new()),
            node_locks: Mutex::new(HashMap::new()),
            workspace: tokio::sync::Mutex::new(crate::workspace::Workspace::default()),
            local_path: PathBuf::new(),
            plans: Mutex::new(HashMap::new()),
            editor_dirty: std::sync::atomic::AtomicBool::new(false),
            app_lock: Mutex::new(crate::app_lock::LockState::default()),
            lock_auth: tokio::sync::Mutex::new(()),
        })
    }
    pub fn node(&self, id: &str) -> Result<Node> {
        self.nodes()?
            .into_iter()
            .find(|n| n.id == id)
            .ok_or_else(|| AppError::new("Node does not exist."))
    }
    pub fn nodes(&self) -> Result<Vec<Node>> {
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::new("Database busy."))?;
        let mut stmt = db.prepare("SELECT id,name,host,port,username,auth,key_id,caddyfile,service,description,tags,enabled,timeout,updated_at FROM nodes ORDER BY name COLLATE NOCASE")?;
        let rows = stmt.query_map([], |r| {
            Ok(Node {
                id: r.get(0)?,
                name: r.get(1)?,
                host: r.get(2)?,
                port: r.get(3)?,
                username: r.get(4)?,
                auth: r.get(5)?,
                key_id: r.get(6)?,
                caddyfile: r.get(7)?,
                service: r.get(8)?,
                description: r.get(9)?,
                tags: r.get(10)?,
                enabled: r.get(11)?,
                timeout: r.get(12)?,
                updated_at: r.get(13)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }
    pub fn credentials(&self, id: &str) -> Result<Credentials> {
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::new("Database busy."))?;
        let blob: Vec<u8> = db
            .query_row("SELECT ciphertext FROM secrets WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(|| {
                AppError::new("No saved credential. Edit the Node or import an SSH key.")
            })?;
        let plain = Zeroizing::new(security::protect(&blob, true)?);
        serde_json::from_slice(&plain).map_err(|_| AppError::new("Could not decode credential."))
    }
    pub fn fingerprint(&self, host: &str, port: u16) -> Result<Option<String>> {
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::new("Database busy."))?;
        Ok(db
            .query_row(
                "SELECT fingerprint FROM known_hosts WHERE host=?1 AND port=?2",
                params![host, port],
                |r| r.get(0),
            )
            .optional()?)
    }
    pub fn log(&self, node: Option<&Node>, action: &str, level: &str, message: &str) -> Result<()> {
        let db = self
            .db
            .lock()
            .map_err(|_| AppError::new("Database busy."))?;
        db.execute(
            "INSERT INTO activity_logs VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                uuid::Uuid::new_v4().to_string(),
                node.map(|n| &n.id),
                node.map(|n| n.name.as_str()).unwrap_or("Local"),
                action,
                level,
                message,
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        db.execute("DELETE FROM activity_logs WHERE id NOT IN (SELECT id FROM activity_logs ORDER BY created_at DESC LIMIT 2000)", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_is_repeatable() {
        let s = AppState::new(Connection::open_in_memory().unwrap()).unwrap();
        s.db.lock()
            .unwrap()
            .execute_batch(include_str!("../migrations/001_initial.sql"))
            .unwrap();
        assert!(s.nodes().unwrap().is_empty());
        assert_eq!(
            s.db.lock()
                .unwrap()
                .query_row("SELECT COUNT(*) FROM schema_version", [], |r| r
                    .get::<_, i32>(0))
                .unwrap(),
            2
        );
    }
}
