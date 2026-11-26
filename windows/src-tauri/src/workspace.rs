use crate::{database::AppState, models::*, security};
use rusqlite::{params, types::Value as SqlValue, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{
    mysql::{MySqlConnectOptions, MySqlPoolOptions, MySqlSslMode},
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
    MySqlPool, PgPool, Row,
};
use std::{collections::BTreeMap, time::Duration};
use tauri::State;
use zeroize::Zeroizing;

const MAX_PAYLOAD: usize = 16 * 1024 * 1024;
const TABLES: &[&str] = &[
    "nodes",
    "ssh_keys",
    "known_hosts",
    "activity_logs",
    "app_settings",
];

#[derive(Default)]
pub struct Workspace {
    pub cloud: Option<Cloud>,
    pub dirty: bool,
}
pub struct Cloud {
    pool: Pool,
    id: String,
    label: String,
    revision: i64,
    engine: String,
}
enum Pool {
    Mysql(MySqlPool),
    Postgres(PgPool),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStatus {
    mode: String,
    name: String,
    engine: String,
    revision: i64,
    pending: bool,
}
impl Workspace {
    fn status(&self) -> WorkspaceStatus {
        match &self.cloud {
            Some(c) => WorkspaceStatus {
                mode: "cloud".into(),
                name: c.label.clone(),
                engine: c.engine.clone(),
                revision: c.revision,
                pending: self.dirty,
            },
            None => WorkspaceStatus {
                mode: "local".into(),
                name: "Local Workspace".into(),
                engine: "SQLite".into(),
                revision: 0,
                pending: false,
            },
        }
    }
    pub async fn before_write(&self) -> Result<()> {
        if let Some(c) = &self.cloud {
            if self.dirty {
                return Err(AppError::new("A Cloud save is pending. Retry Save Cloud or explicitly discard it before editing."));
            }
            if c.read().await?.0 != c.revision {
                return Err(AppError::new(
                    "Cloud Workspace changed on another device. Click Sync before editing.",
                ));
            }
        }
        Ok(())
    }
    pub async fn after_write(&mut self, state: &AppState) -> Result<()> {
        if self.cloud.is_some() {
            self.dirty = true;
            self.push(state).await?;
        }
        Ok(())
    }
    async fn push(&mut self, state: &AppState) -> Result<()> {
        if let Some(c) = &mut self.cloud {
            let payload = export_payload(state)?;
            c.write(&payload).await?;
            self.dirty = false;
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudConfig {
    name: String,
    engine: String,
    host: String,
    port: u16,
    database: String,
    username: String,
    password: Zeroizing<String>,
    workspace_id: String,
    tls: bool,
}

impl Cloud {
    async fn read(&self) -> Result<(i64, String)> {
        let result: std::result::Result<(i64, String), sqlx::Error> = match &self.pool {
            Pool::Mysql(p) => sqlx::query(
                "SELECT revision,payload FROM sta_proxy_workspaces WHERE workspace_id=?",
            )
            .bind(&self.id)
            .fetch_one(p)
            .await
            .map(|r| (r.get(0), r.get(1))),
            Pool::Postgres(p) => sqlx::query(
                "SELECT revision,payload FROM sta_proxy_workspaces WHERE workspace_id=$1",
            )
            .bind(&self.id)
            .fetch_one(p)
            .await
            .map(|r| (r.get(0), r.get(1))),
        };
        result.map_err(|_| {
            AppError::new(
                "Cannot read Cloud Workspace. Check database connectivity and permissions.",
            )
        })
    }
    async fn write(&mut self, payload: &str) -> Result<()> {
        if payload.len() > MAX_PAYLOAD {
            return Err(AppError::new("Workspace exceeds 16 MiB limit."));
        }
        let updated = chrono::Utc::now().to_rfc3339();
        let result = match &self.pool {
            Pool::Mysql(p) => sqlx::query("UPDATE sta_proxy_workspaces SET revision=revision+1,payload=?,updated_at=? WHERE workspace_id=? AND revision=?").bind(payload).bind(&updated).bind(&self.id).bind(self.revision).execute(p).await.map(|r|r.rows_affected()),
            Pool::Postgres(p) => sqlx::query("UPDATE sta_proxy_workspaces SET revision=revision+1,payload=$1,updated_at=$2 WHERE workspace_id=$3 AND revision=$4").bind(payload).bind(&updated).bind(&self.id).bind(self.revision).execute(p).await.map(|r|r.rows_affected()),
        }.map_err(|_|AppError::new("Save Cloud failed. Changes remain in RAM; retry Save Cloud before closing the application."))?;
        if result != 1 {
            return Err(AppError::new("Cloud revision conflict. Changes remain in RAM. Sync with discard to use the other device's version."));
        }
        self.revision += 1;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Payload {
    format: u32,
    tables: BTreeMap<String, Vec<Vec<Value>>>,
    secrets: BTreeMap<String, Credentials>,
}

fn export_payload(state: &AppState) -> Result<Zeroizing<String>> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let mut tables = BTreeMap::new();
    for table in TABLES {
        let mut stmt = db.prepare(&format!("SELECT * FROM {table}"))?;
        let count = stmt.column_count();
        let rows = stmt.query_map([], |r| {
            (0..count)
                .map(|i| match r.get::<_, SqlValue>(i)? {
                    SqlValue::Null => Ok(Value::Null),
                    SqlValue::Integer(n) => Ok(Value::from(n)),
                    SqlValue::Real(n) => Ok(Value::from(n)),
                    SqlValue::Text(s) => Ok(Value::String(s)),
                    SqlValue::Blob(_) => Err(rusqlite::Error::InvalidQuery),
                })
                .collect::<std::result::Result<Vec<_>, _>>()
        })?;
        tables.insert(
            table.to_string(),
            rows.collect::<std::result::Result<_, _>>()?,
        );
    }
    let mut secrets = BTreeMap::new();
    let mut stmt = db.prepare("SELECT id,ciphertext FROM secrets")?;
    let rows = stmt.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
    })?;
    for r in rows {
        let (id, blob) = r?;
        let plain = Zeroizing::new(security::protect(&blob, true)?);
        let credential = serde_json::from_slice(&plain)
            .map_err(|_| AppError::new("Cannot decode stored credential for Cloud save."))?;
        secrets.insert(id, credential);
    }
    serde_json::to_string(&Payload {
        format: 2,
        tables,
        secrets,
    })
    .map(Zeroizing::new)
    .map_err(|_| AppError::new("Cannot encode Workspace."))
}

fn import_payload(payload: &str) -> Result<Connection> {
    if payload.len() > MAX_PAYLOAD {
        return Err(AppError::new("Workspace exceeds 16 MiB limit."));
    }
    let parsed: Payload = serde_json::from_str(payload)
        .map_err(|_| AppError::new("Cloud data is not a valid STA Workspace."))?;
    if ![1, 2].contains(&parsed.format)
        || parsed.tables.keys().any(|t| !TABLES.contains(&t.as_str()))
    {
        return Err(AppError::new("Unsupported Workspace format."));
    }
    let mut db = Connection::open_in_memory()?;
    db.execute_batch(include_str!("../migrations/001_initial.sql"))?;
    let tx = db.transaction()?;
    for table in TABLES {
        let rows = parsed
            .tables
            .get(*table)
            .ok_or_else(|| AppError::new("Workspace is missing required tables."))?;
        let columns = tx
            .prepare(&format!("SELECT * FROM {table} LIMIT 0"))?
            .column_count();
        let placeholders = vec!["?"; columns].join(",");
        let sql = format!("INSERT INTO {table} VALUES({placeholders})");
        for row in rows {
            if row.len() != columns {
                return Err(AppError::new("Workspace schema mismatch."));
            }
            let values = row
                .iter()
                .map(|v| match v {
                    Value::Null => Ok(SqlValue::Null),
                    Value::String(s) => Ok(SqlValue::Text(s.clone())),
                    Value::Number(n) => n
                        .as_i64()
                        .map(SqlValue::Integer)
                        .ok_or_else(|| AppError::new("Invalid numeric value in Workspace.")),
                    _ => Err(AppError::new("Invalid value in Workspace.")),
                })
                .collect::<Result<Vec<_>>>()?;
            tx.execute(&sql, rusqlite::params_from_iter(values))?;
        }
    }
    for (id, credential) in &parsed.secrets {
        let plain = Zeroizing::new(
            serde_json::to_vec(credential)
                .map_err(|_| AppError::new("Invalid Workspace secret."))?,
        );
        tx.execute(
            "INSERT INTO secrets VALUES(?1,?2)",
            params![id, security::protect(&plain, false)?],
        )?;
    }
    tx.commit()?;
    Ok(db)
}

fn replace_db(state: &AppState, db: Connection) -> Result<()> {
    state
        .plans
        .lock()
        .map_err(|_| AppError::new("Configuration plans busy."))?
        .clear();
    // Validate every remote Node before exposing it to any SSH command.
    let candidate = AppState::new(db)?;
    for node in candidate.nodes()? {
        security::validate_node(&node)?;
    }
    let db = candidate
        .db
        .into_inner()
        .map_err(|_| AppError::new("Database busy."))?;
    *state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))? = db;
    state
        .pending_hosts
        .lock()
        .map_err(|_| AppError::new("Host verification busy."))?
        .clear();
    Ok(())
}

#[tauri::command]
pub async fn workspace_status(state: State<'_, AppState>) -> Result<WorkspaceStatus> {
    Ok(state.workspace.lock().await.status())
}

#[tauri::command]
pub async fn connect_workspace(
    state: State<'_, AppState>,
    config: CloudConfig,
    discard: bool,
    remember: bool,
) -> Result<WorkspaceStatus> {
    let mut workspace = state.workspace.lock().await;
    if workspace.dirty && !discard {
        return Err(AppError::new(
            "Save or discard pending Cloud changes before switching Workspace.",
        ));
    }
    if config.name.trim().is_empty()
        || config.name.len() > 100
        || config.host.is_empty()
        || config.port == 0
        || config.database.is_empty()
        || config.username.is_empty()
        || config.workspace_id.is_empty()
        || config.workspace_id.len() > 64
        || !config
            .workspace_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return Err(AppError::new("Check database fields. Workspace ID must use 1–64 letters, digits, underscores or hyphens."));
    }
    let empty = r#"{"format":1,"tables":{"nodes":[],"ssh_keys":[],"known_hosts":[],"activity_logs":[],"app_settings":[]},"secrets":{}}"#;
    let now = chrono::Utc::now().to_rfc3339();
    let pool = if config.engine == "mysql" || config.engine == "mariadb" {
        let options = MySqlConnectOptions::new()
            .host(&config.host)
            .port(config.port)
            .username(&config.username)
            .password(&config.password)
            .database(&config.database)
            .ssl_mode(if config.tls {
                MySqlSslMode::VerifyIdentity
            } else {
                MySqlSslMode::Disabled
            });
        let p = MySqlPoolOptions::new().max_connections(2).acquire_timeout(Duration::from_secs(15)).connect_with(options).await.map_err(|_|AppError::new("Cannot connect to MySQL/MariaDB. Check remote access, credentials, TLS and database name."))?;
        sqlx::query("CREATE TABLE IF NOT EXISTS sta_proxy_workspaces (workspace_id VARCHAR(64) PRIMARY KEY,revision BIGINT NOT NULL,payload LONGTEXT NOT NULL,updated_at VARCHAR(40) NOT NULL)").execute(&p).await.map_err(|_|AppError::new("Database account needs CREATE, SELECT, INSERT and UPDATE on sta_proxy_workspaces."))?;
        sqlx::query("INSERT IGNORE INTO sta_proxy_workspaces VALUES(?,0,?,?)")
            .bind(&config.workspace_id)
            .bind(empty)
            .bind(&now)
            .execute(&p)
            .await
            .map_err(|_| AppError::new("Cannot initialize Cloud Workspace."))?;
        Pool::Mysql(p)
    } else if config.engine == "postgres" {
        let options = PgConnectOptions::new()
            .host(&config.host)
            .port(config.port)
            .username(&config.username)
            .password(&config.password)
            .database(&config.database)
            .ssl_mode(if config.tls {
                PgSslMode::VerifyFull
            } else {
                PgSslMode::Disable
            });
        let p = PgPoolOptions::new().max_connections(2).acquire_timeout(Duration::from_secs(15)).connect_with(options).await.map_err(|_|AppError::new("Cannot connect to PostgreSQL. Check remote access, credentials, TLS and database name."))?;
        sqlx::query("CREATE TABLE IF NOT EXISTS sta_proxy_workspaces (workspace_id VARCHAR(64) PRIMARY KEY,revision BIGINT NOT NULL,payload TEXT NOT NULL,updated_at VARCHAR(40) NOT NULL)").execute(&p).await.map_err(|_|AppError::new("Database account needs CREATE, SELECT, INSERT and UPDATE on sta_proxy_workspaces."))?;
        sqlx::query("INSERT INTO sta_proxy_workspaces VALUES($1,0,$2,$3) ON CONFLICT (workspace_id) DO NOTHING").bind(&config.workspace_id).bind(empty).bind(&now).execute(&p).await.map_err(|_|AppError::new("Cannot initialize Cloud Workspace."))?;
        Pool::Postgres(p)
    } else {
        return Err(AppError::new("Choose MySQL, MariaDB or PostgreSQL."));
    };
    let mut cloud = Cloud {
        pool,
        id: config.workspace_id.clone(),
        label: config.name.clone(),
        revision: 0,
        engine: config.engine.clone(),
    };
    let (revision, payload) = cloud.read().await?;
    let payload = Zeroizing::new(payload);
    if remember {
        save_profile(&state, &config)?;
    }
    replace_db(&state, import_payload(&payload)?)?;
    cloud.revision = revision;
    workspace.cloud = Some(cloud);
    workspace.dirty = false;
    Ok(workspace.status())
}

#[tauri::command]
pub async fn use_local_workspace(
    state: State<'_, AppState>,
    discard: bool,
) -> Result<WorkspaceStatus> {
    let mut workspace = state.workspace.lock().await;
    if workspace.dirty && !discard {
        return Err(AppError::new(
            "Cloud changes are pending. Save them before switching or explicitly discard.",
        ));
    }
    replace_db(&state, Connection::open(&state.local_path)?)?;
    workspace.cloud = None;
    workspace.dirty = false;
    Ok(workspace.status())
}

#[tauri::command]
pub async fn sync_workspace(state: State<'_, AppState>, discard: bool) -> Result<WorkspaceStatus> {
    let mut workspace = state.workspace.lock().await;
    if workspace.dirty && !discard {
        return Err(AppError::new(
            "Pending Cloud changes will be lost. Confirm discard to download the remote version.",
        ));
    }
    let c = workspace
        .cloud
        .as_mut()
        .ok_or_else(|| AppError::new("Select a Cloud Workspace first."))?;
    let (revision, payload) = c.read().await?;
    let payload = Zeroizing::new(payload);
    replace_db(&state, import_payload(&payload)?)?;
    c.revision = revision;
    workspace.dirty = false;
    Ok(workspace.status())
}

#[tauri::command]
pub async fn push_workspace(state: State<'_, AppState>) -> Result<WorkspaceStatus> {
    let mut workspace = state.workspace.lock().await;
    if workspace.cloud.is_none() {
        return Err(AppError::new("Select a Cloud Workspace first."));
    }
    workspace.push(&state).await?;
    Ok(workspace.status())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileInfo {
    id: String,
    name: String,
    engine: String,
    location: String,
    workspace_id: String,
}

fn save_profile(state: &AppState, config: &CloudConfig) -> Result<()> {
    let db = Connection::open(&state.local_path)?;
    let identity = serde_json::json!([
        config.engine,
        config.host,
        config.port,
        config.database,
        config.username,
        config.workspace_id
    ])
    .to_string();
    let plain = Zeroizing::new(
        serde_json::to_vec(config)
            .map_err(|_| AppError::new("Cannot save Workspace connection profile."))?,
    );
    let encrypted = security::protect(&plain, false)?;
    db.execute("INSERT INTO cloud_profiles VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(identity) DO UPDATE SET name=excluded.name,connection=excluded.connection",params![uuid::Uuid::new_v4().to_string(),config.name,config.engine,format!("{}:{}/{}",config.host,config.port,config.database),config.workspace_id,identity,encrypted])?;
    Ok(())
}

#[tauri::command]
pub async fn list_workspace_profiles(state: State<'_, AppState>) -> Result<Vec<ProfileInfo>> {
    let db = Connection::open(&state.local_path)?;
    let mut statement=db.prepare("SELECT id,name,engine,location,workspace_id FROM cloud_profiles ORDER BY name COLLATE NOCASE")?;
    let rows = statement.query_map([], |r| {
        Ok(ProfileInfo {
            id: r.get(0)?,
            name: r.get(1)?,
            engine: r.get(2)?,
            location: r.get(3)?,
            workspace_id: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[tauri::command]
pub async fn connect_saved_workspace(
    state: State<'_, AppState>,
    id: String,
    discard: bool,
) -> Result<WorkspaceStatus> {
    let config = {
        let db = Connection::open(&state.local_path)?;
        let encrypted: Vec<u8> = db.query_row(
            "SELECT connection FROM cloud_profiles WHERE id=?1",
            [id],
            |r| r.get(0),
        )?;
        let plain = Zeroizing::new(security::protect(&encrypted, true)?);
        serde_json::from_slice(&plain)
            .map_err(|_| AppError::new("Cannot decode saved Workspace profile."))?
    };
    connect_workspace(state, config, discard, false).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_unrecognized_tables_and_bad_formats() {
        assert!(import_payload(r#"{"format":3,"tables":{},"secrets":{}}"#).is_err());
        assert!(import_payload(
            r#"{"format":1,"tables":{"nodes; DROP TABLE nodes":[]},"secrets":{}}"#
        )
        .is_err());
    }
    #[test]
    fn roundtrips_empty_workspace() {
        let state = AppState::new(Connection::open_in_memory().unwrap()).unwrap();
        let payload = export_payload(&state).unwrap();
        let db = import_payload(&payload).unwrap();
        assert!(AppState::new(db).unwrap().nodes().unwrap().is_empty());
    }

    #[test]
    fn saved_cloud_profiles_are_encrypted_and_not_synced() {
        let path = std::env::temp_dir().join(format!("sta-workspace-{}.db", uuid::Uuid::new_v4()));
        let mut state = AppState::new(Connection::open(&path).unwrap()).unwrap();
        state.local_path = path.clone();
        let mut config = CloudConfig {
            name: "QA".into(),
            engine: "mysql".into(),
            host: "127.0.0.1".into(),
            port: 3306,
            database: "qa".into(),
            username: "qa".into(),
            password: Zeroizing::new("synthetic-profile-password".into()),
            workspace_id: "default".into(),
            tls: true,
        };
        save_profile(&state, &config).unwrap();
        config.name = "QA renamed".into();
        save_profile(&state, &config).unwrap();
        let db = state.db.lock().unwrap();
        let (count, encrypted): (i32, Vec<u8>) = db
            .query_row("SELECT COUNT(*),connection FROM cloud_profiles", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(count, 1);
        assert!(!encrypted
            .windows(26)
            .any(|w| w == b"synthetic-profile-password"));
        let plain = Zeroizing::new(security::protect(&encrypted, true).unwrap());
        let saved: CloudConfig = serde_json::from_slice(&plain).unwrap();
        assert_eq!(saved.name, "QA renamed");
        drop(db);
        assert!(!export_payload(&state)
            .unwrap()
            .contains("synthetic-profile-password"));
        drop(state);
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    #[ignore = "Requires an isolated PostgreSQL fixture via STA_TEST_PG_URL"]
    async fn postgres_cloud_sync_and_conflict() {
        let url = std::env::var("STA_TEST_PG_URL")
            .expect("Set STA_TEST_PG_URL to an isolated test database");
        let pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE IF NOT EXISTS sta_proxy_workspaces (workspace_id VARCHAR(64) PRIMARY KEY,revision BIGINT NOT NULL,payload TEXT NOT NULL,updated_at VARCHAR(40) NOT NULL)").execute(&pool).await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO sta_proxy_workspaces VALUES($1,0,'{}','test')")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
        let first = Cloud {
            pool: Pool::Postgres(pool.clone()),
            id: id.clone(),
            label: "QA".into(),
            revision: 0,
            engine: "postgres".into(),
        };
        let second = Cloud {
            pool: Pool::Postgres(pool.clone()),
            id: id.clone(),
            label: "QA device 2".into(),
            revision: 0,
            engine: "postgres".into(),
        };
        exercise_two_devices(first, second).await;
        sqlx::query("DELETE FROM sta_proxy_workspaces WHERE workspace_id=$1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    #[tokio::test]
    #[ignore = "Requires an isolated MySQL/MariaDB fixture via STA_TEST_MYSQL_URL"]
    async fn mysql_cloud_sync_and_conflict() {
        let url = std::env::var("STA_TEST_MYSQL_URL")
            .expect("Set STA_TEST_MYSQL_URL to an isolated test database");
        let pool = MySqlPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE IF NOT EXISTS sta_proxy_workspaces (workspace_id VARCHAR(64) PRIMARY KEY,revision BIGINT NOT NULL,payload LONGTEXT NOT NULL,updated_at VARCHAR(40) NOT NULL)").execute(&pool).await.unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO sta_proxy_workspaces VALUES(?,0,'{}','test')")
            .bind(&id)
            .execute(&pool)
            .await
            .unwrap();
        let first = Cloud {
            pool: Pool::Mysql(pool.clone()),
            id: id.clone(),
            label: "QA".into(),
            revision: 0,
            engine: "mysql".into(),
        };
        let second = Cloud {
            pool: Pool::Mysql(pool.clone()),
            id: id.clone(),
            label: "QA device 2".into(),
            revision: 0,
            engine: "mysql".into(),
        };
        exercise_two_devices(first, second).await;
        sqlx::query("DELETE FROM sta_proxy_workspaces WHERE workspace_id=?")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
    }
    async fn exercise_two_devices(mut first: Cloud, mut second: Cloud) {
        let state = AppState::new(Connection::open_in_memory().unwrap()).unwrap();
        state
            .db
            .lock()
            .unwrap()
            .execute("INSERT INTO app_settings VALUES('theme','light')", [])
            .unwrap();
        let credential = Credentials {
            password: "synthetic-qa-credential".into(),
            private_key: String::new(),
            passphrase: String::new(),
            sudo_password: String::new(),
        };
        let plain = Zeroizing::new(serde_json::to_vec(&credential).unwrap());
        state
            .db
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO secrets VALUES('qa',?1)",
                [security::protect(&plain, false).unwrap()],
            )
            .unwrap();
        let payload = export_payload(&state).unwrap();
        first.write(&payload).await.unwrap();
        let (revision, remote) = second.read().await.unwrap();
        assert_eq!(revision, 1);
        let second_state = AppState::new(import_payload(&remote).unwrap()).unwrap();
        assert_eq!(
            second_state.credentials("qa").unwrap().password,
            "synthetic-qa-credential"
        );
        assert!(second.write("stale-write").await.is_err());
        assert_eq!(first.read().await.unwrap().1, *payload);
        second.revision = revision;
        second.write(&payload).await.unwrap();
        let mut workspace = Workspace {
            cloud: Some(first),
            dirty: false,
        };
        assert!(workspace.before_write().await.is_err());
        workspace.dirty = true;
        assert!(workspace.push(&state).await.is_err());
        assert!(workspace.dirty);
    }
}
