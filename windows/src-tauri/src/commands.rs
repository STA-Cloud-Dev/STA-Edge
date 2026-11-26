use crate::{database::AppState, models::*, security};
use rusqlite::{params, OptionalExtension};
use tauri::State;
use zeroize::Zeroizing;

fn list_nodes_local(state: &AppState) -> Result<Vec<Node>> {
    state.nodes()
}

fn save_node_local(
    state: &AppState,
    mut node: Node,
    credentials: Option<Credentials>,
) -> Result<Node> {
    node.name = node.name.trim().into();
    node.host = node.host.trim().to_ascii_lowercase();
    security::validate_node(&node)?;
    if node.id.is_empty() {
        node.id = uuid::Uuid::new_v4().to_string();
    }
    node.updated_at = chrono::Utc::now().to_rfc3339();
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let tx = db.transaction()?;
    if node.auth == "key" {
        let key = node
            .key_id
            .as_deref()
            .ok_or_else(|| AppError::new("Select a key from SSH Keys first."))?;
        if tx
            .query_row("SELECT 1 FROM ssh_keys WHERE id=?1", [key], |_| Ok(true))
            .optional()?
            .is_none()
        {
            return Err(AppError::new("SSH key not found."));
        }
    }
    let previous: Option<Vec<u8>> = tx
        .query_row(
            "SELECT ciphertext FROM secrets WHERE id=?1",
            [&node.id],
            |r| r.get(0),
        )
        .optional()?;
    let mut stored = match previous {
        Some(blob) => {
            let plain = Zeroizing::new(security::protect(&blob, true)?);
            serde_json::from_slice::<Credentials>(&plain)
                .map_err(|_| AppError::new("Cannot decode saved Node credential."))?
        }
        None => Credentials::default(),
    };
    if let Some(ref incoming) = credentials {
        if !incoming.password.is_empty() {
            stored.password = incoming.password.clone();
        }
        if !incoming.sudo_password.is_empty() {
            stored.sudo_password = incoming.sudo_password.clone();
        }
    }
    if node.auth == "password" && stored.password.is_empty() {
        return Err(AppError::new("SSH password is required."));
    }
    if node.auth == "key" {
        stored.password.clear();
    }
    if node.auth == "password" || !stored.sudo_password.is_empty() {
        let plain = Zeroizing::new(
            serde_json::to_vec(&stored)
                .map_err(|_| AppError::new("Cannot encode Node credential."))?,
        );
        tx.execute(
            "INSERT OR REPLACE INTO secrets VALUES(?1,?2)",
            params![node.id, security::protect(&plain, false)?],
        )?;
    } else {
        tx.execute("DELETE FROM secrets WHERE id=?1", [&node.id])?;
    }
    tx.execute(
        "INSERT OR REPLACE INTO nodes VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
        params![
            node.id,
            node.name,
            node.host,
            node.port,
            node.username,
            node.auth,
            node.key_id,
            node.caddyfile,
            node.service,
            node.description,
            node.tags,
            node.enabled,
            node.timeout,
            node.updated_at
        ],
    )?;
    tx.commit()?;
    drop(db);
    state
        .pending_hosts
        .lock()
        .map_err(|_| AppError::new("Host verification busy."))?
        .remove(&node.id);
    state.log(
        Some(&node),
        "node.saved",
        "INFO",
        "Node metadata saved locally; VPS configuration unchanged.",
    )?;
    Ok(node)
}

fn delete_node_local(state: &AppState, id: String) -> Result<()> {
    let node = state.node(&id)?;
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let tx = db.transaction()?;
    tx.execute("DELETE FROM nodes WHERE id=?1", [&id])?;
    tx.execute("DELETE FROM secrets WHERE id=?1", [&id])?;
    tx.commit()?;
    drop(db);
    state.log(
        Some(&node),
        "node.deleted",
        "INFO",
        "Node removed locally. No remote files were deleted.",
    )
}

fn trust_host_local(state: &AppState, id: String, fingerprint: String) -> Result<()> {
    let node = state.node(&id)?;
    let mut pending = state
        .pending_hosts
        .lock()
        .map_err(|_| AppError::new("Host verification busy."))?;
    let p = pending
        .get(&id)
        .ok_or_else(|| AppError::new("Retry the connection to obtain a fresh host fingerprint."))?;
    if p.host != node.host || p.port != node.port || p.fingerprint != fingerprint {
        return Err(AppError::new(
            "Host verification request changed. Retry connection.",
        ));
    }
    state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?
        .execute(
            "INSERT OR REPLACE INTO known_hosts VALUES(?1,?2,?3)",
            params![node.host, node.port, fingerprint],
        )?;
    pending.remove(&id);
    drop(pending);
    state.log(
        Some(&node),
        "ssh.host_trusted",
        "WARNING",
        "User explicitly approved SSH host fingerprint.",
    )
}

#[tauri::command]
pub async fn inspect_node(
    state: State<'_, AppState>,
    id: String,
    kind: String,
) -> Result<Snapshot> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let result = crate::ssh::inspect(&state, &node, &kind).await;
    // Persist safe stage/category information, never raw remote output or credentials.
    let (level, message) = match &result {
        Ok(_) => ("SUCCESS", "Read-only SSH inspection completed.".into()),
        Err(e) => {
            let reason=match e.code.as_str(){"HOST_KEY_REQUIRED"=>"Host fingerprint approval is required before authentication.","SSH_CONNECT_TIMEOUT"=>"Connection timed out before authentication.","SSH_CONNECT"=>"SSH connection or handshake failed.","SSH_AUTH"|"SSH_AUTH_REJECTED"=>"SSH authentication failed. Check username and the assigned key/password.","SSH_CHANNEL"|"SSH_EXEC_REJECTED"=>"Server refused an SSH session or command execution.","SSH_NO_EXIT_STATUS"=>"Server closed the command channel without an exit status.","SSH_COMMAND_EXIT"=>"The remote inspection command failed. Check account permissions and the login shell.","SSH_INVENTORY"=>"The server returned no recognizable Linux inventory.",_=>"Inspection did not finish; the current error banner has additional details."};
            (
                if e.code == "HOST_KEY_REQUIRED" {
                    "WARNING"
                } else {
                    "ERROR"
                },
                format!("[{}] {reason}", e.code),
            )
        }
    };
    state.log(Some(&node), &format!("ssh.{kind}"), level, &message)?;
    result
}

#[tauri::command]
pub async fn list_nodes(state: State<'_, AppState>) -> Result<Vec<Node>> {
    let _workspace = state.workspace.lock().await;
    list_nodes_local(&state)
}
#[tauri::command]
pub async fn save_node(
    state: State<'_, AppState>,
    node: Node,
    credentials: Option<Credentials>,
) -> Result<Node> {
    let mut workspace = state.workspace.lock().await;
    workspace.before_write().await?;
    let value = save_node_local(&state, node, credentials)?;
    workspace.after_write(&state).await?;
    Ok(value)
}
#[tauri::command]
pub async fn delete_node(state: State<'_, AppState>, id: String) -> Result<()> {
    let mut workspace = state.workspace.lock().await;
    workspace.before_write().await?;
    delete_node_local(&state, id)?;
    workspace.after_write(&state).await
}
#[tauri::command]
pub async fn trust_host(state: State<'_, AppState>, id: String, fingerprint: String) -> Result<()> {
    let mut workspace = state.workspace.lock().await;
    workspace.before_write().await?;
    trust_host_local(&state, id, fingerprint)?;
    workspace.after_write(&state).await
}
#[tauri::command]
pub async fn list_keys(state: State<'_, AppState>) -> Result<Vec<KeyInfo>> {
    let _workspace = state.workspace.lock().await;
    list_keys_local(&state)
}
#[tauri::command]
pub async fn import_key(
    state: State<'_, AppState>,
    name: String,
    credentials: Credentials,
) -> Result<()> {
    let mut workspace = state.workspace.lock().await;
    workspace.before_write().await?;
    import_key_local(&state, name, credentials)?;
    workspace.after_write(&state).await
}
#[tauri::command]
pub async fn delete_key(state: State<'_, AppState>, id: String) -> Result<()> {
    let mut workspace = state.workspace.lock().await;
    workspace.before_write().await?;
    delete_key_local(&state, id)?;
    workspace.after_write(&state).await
}
#[tauri::command]
pub async fn list_activity(state: State<'_, AppState>) -> Result<Vec<Activity>> {
    let _workspace = state.workspace.lock().await;
    list_activity_local(&state)
}
#[tauri::command]
pub async fn get_settings(
    state: State<'_, AppState>,
) -> Result<std::collections::HashMap<String, String>> {
    let _workspace = state.workspace.lock().await;
    get_settings_local(&state)
}
#[tauri::command]
pub async fn save_setting(state: State<'_, AppState>, key: String, value: String) -> Result<()> {
    let mut workspace = state.workspace.lock().await;
    workspace.before_write().await?;
    save_setting_local(&state, key, value)?;
    workspace.after_write(&state).await
}

fn list_keys_local(state: &AppState) -> Result<Vec<KeyInfo>> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let mut stmt = db.prepare("SELECT id,name,fingerprint,public_key,algorithm,created_at FROM ssh_keys ORDER BY name COLLATE NOCASE")?;
    let rows = stmt.query_map([], |r| {
        Ok(KeyInfo {
            id: r.get(0)?,
            name: r.get(1)?,
            fingerprint: r.get(2)?,
            public_key: r.get(3)?,
            algorithm: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn import_key_local(state: &AppState, name: String, credentials: Credentials) -> Result<()> {
    if name.trim().is_empty() || name.len() > 100 || credentials.private_key.len() > 65536 {
        return Err(AppError::new("Invalid key name or key size."));
    }
    let pass = if credentials.passphrase.is_empty() {
        None
    } else {
        Some(credentials.passphrase.as_str())
    };
    let key = russh::keys::decode_secret_key(&credentials.private_key, pass).map_err(|_| {
        AppError::new("Private key format or passphrase is invalid. Use OpenSSH or PEM.")
    })?;
    let public = key.public_key();
    let id = uuid::Uuid::new_v4().to_string();
    let plain = Zeroizing::new(
        serde_json::to_vec(&credentials).map_err(|_| AppError::new("Cannot encode key."))?,
    );
    let cipher = security::protect(&plain, false)?;
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let tx = db.transaction()?;
    tx.execute(
        "INSERT INTO ssh_keys VALUES(?1,?2,?3,?4,?5,?6)",
        params![
            id,
            name.trim(),
            public.fingerprint(russh::keys::HashAlg::Sha256).to_string(),
            public
                .to_openssh()
                .map_err(|_| AppError::new("Cannot encode public key."))?,
            public.algorithm().to_string(),
            chrono::Utc::now().to_rfc3339()
        ],
    )?;
    tx.execute("INSERT INTO secrets VALUES(?1,?2)", params![id, cipher])?;
    tx.commit()?;
    drop(db);
    state.log(
        None,
        "key.imported",
        "SUCCESS",
        "Validated private key encrypted with platform secure storage.",
    )
}

fn delete_key_local(state: &AppState, id: String) -> Result<()> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let tx = db.transaction()?;
    let users: i64 = tx.query_row("SELECT COUNT(*) FROM nodes WHERE key_id=?1", [&id], |r| {
        r.get(0)
    })?;
    if users > 0 {
        return Err(AppError::new(format!(
            "This key is assigned to {users} Node(s). Replace or unassign it first."
        )));
    }
    tx.execute("DELETE FROM ssh_keys WHERE id=?1", [&id])?;
    tx.execute("DELETE FROM secrets WHERE id=?1", [&id])?;
    tx.commit()?;
    drop(db);
    state.log(
        None,
        "key.deleted",
        "INFO",
        "Key removed locally. Remote authorized_keys unchanged.",
    )
}

#[cfg(windows)]
#[tauri::command]
pub async fn pick_key_file() -> Result<Option<String>> {
    let file = rfd::AsyncFileDialog::new()
        .set_title("Import SSH private key")
        .pick_file()
        .await;
    match file {
        Some(f) => {
            let meta = tokio::fs::metadata(f.path())
                .await
                .map_err(|_| AppError::new("Cannot read key file."))?;
            if meta.len() > 65536 {
                return Err(AppError::new("SSH key file must be smaller than 64 KiB."));
            }
            let bytes = Zeroizing::new(f.read().await);
            String::from_utf8(bytes.to_vec())
                .map(Some)
                .map_err(|_| AppError::new("Key file must contain OpenSSH or PEM text."))
        }
        None => Ok(None),
    }
}
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn pick_key_file(app: tauri::AppHandle) -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        tauri_plugin_sta_mobile::call(&app, "pickKey", serde_json::json!({}))
    })
    .await
    .map_err(|_| AppError::new("File picker failed."))?
    .map_err(|_| AppError::new("Cannot read selected SSH key."))?
    .get("text")
    .and_then(serde_json::Value::as_str)
    .map(str::to_string)
    .map(Some)
    .ok_or_else(|| AppError::new("File selection cancelled or empty."))
}

fn list_activity_local(state: &AppState) -> Result<Vec<Activity>> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let mut stmt = db.prepare("SELECT id,node_name,action,level,message,created_at FROM activity_logs ORDER BY created_at DESC LIMIT 200")?;
    let rows = stmt.query_map([], |r| {
        Ok(Activity {
            id: r.get(0)?,
            node_name: r.get(1)?,
            action: r.get(2)?,
            level: r.get(3)?,
            message: r.get(4)?,
            created_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn get_settings_local(state: &AppState) -> Result<std::collections::HashMap<String, String>> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?;
    let mut stmt = db.prepare("SELECT key,value FROM app_settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
fn save_setting_local(state: &AppState, key: String, value: String) -> Result<()> {
    if !(key == "theme" && ["dark", "light", "system"].contains(&value.as_str())
        || key == "language" && ["vi", "en"].contains(&value.as_str()))
    {
        return Err(AppError::new("Invalid setting."));
    }
    state
        .db
        .lock()
        .map_err(|_| AppError::new("Database busy."))?
        .execute(
            "INSERT OR REPLACE INTO app_settings VALUES(?1,?2)",
            params![key, value],
        )?;
    Ok(())
}
