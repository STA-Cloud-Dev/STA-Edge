use crate::{certbot, configuration, database::AppState, models::*, remote::Remote, tasks};
use tauri::State;
#[tauri::command]
pub fn app_info() -> serde_json::Value {
    serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"platform":std::env::consts::OS})
}

fn confirmed(value: bool) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(AppError::new(
            "This action requires explicit user confirmation.",
        ))
    }
}
#[tauri::command]
pub fn set_editor_dirty(state: State<'_, AppState>, dirty: bool) {
    state
        .editor_dirty
        .store(dirty, std::sync::atomic::Ordering::Relaxed);
}

#[tauri::command]
pub async fn load_configuration(
    state: State<'_, AppState>,
    id: String,
) -> Result<configuration::ConfigGraph> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    configuration::load(&remote, &node).await
}
#[tauri::command]
pub async fn prepare_change(
    state: State<'_, AppState>,
    id: String,
    request: configuration::ChangeRequest,
) -> Result<configuration::Preview> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    configuration::prepare(&state, &node, request).await
}
#[tauri::command]
pub async fn apply_change(
    state: State<'_, AppState>,
    token: String,
    mode: String,
    confirm: bool,
) -> Result<tasks::TaskInfo> {
    confirmed(confirm)?;
    let _workspace = state.workspace.lock().await;
    let plan = state
        .plans
        .lock()
        .map_err(|_| AppError::new("Configuration plans busy."))?
        .remove(&token)
        .ok_or_else(|| AppError::new("Preview expired or already used. Generate a new diff."))?;
    if plan.created.elapsed().as_secs() > 900 {
        return Err(AppError::new(
            "Configuration preview expired (15 minutes). Prepare a new diff.",
        ));
    }
    let node = state.node(&plan.node.id)?;
    if node.updated_at != plan.node.updated_at
        || node.host != plan.node.host
        || node.caddyfile != plan.node.caddyfile
        || node.service != plan.node.service
    {
        return Err(AppError::new(
            "Node settings changed after preview. Reload before applying.",
        ));
    }
    let remote = Remote::open(&state, &node).await?;
    let info = tasks::apply(&remote, &plan, &mode).await?;
    state.log(
        Some(&node),
        "configuration.task_started",
        "INFO",
        &format!(
            "Remote configuration task {} started; query Task Manager for its verified result.",
            info.id
        ),
    )?;
    Ok(info)
}
#[tauri::command]
pub async fn service_action(
    state: State<'_, AppState>,
    id: String,
    action: String,
    confirm: bool,
) -> Result<tasks::TaskInfo> {
    confirmed(confirm)?;
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    let info = tasks::service(&remote, &node, &action).await?;
    state.log(
        Some(&node),
        "service.task_started",
        "INFO",
        &format!("Caddy {action}: remote task {} started.", info.id),
    )?;
    Ok(info)
}
#[tauri::command]
pub async fn list_certificates(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<certbot::Certificate>> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    certbot::list(&remote).await
}
#[tauri::command]
pub async fn renew_certificates(
    state: State<'_, AppState>,
    id: String,
    request: certbot::Renewal,
    confirm: bool,
) -> Result<tasks::TaskInfo> {
    confirmed(confirm)?;
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    let info = certbot::renew(&remote, &node, &request).await?;
    state.log(Some(&node),"certbot.task_started","INFO",&format!("Remote renewal task {} started; certificate fingerprints will be compared before/after.",info.id))?;
    Ok(info)
}
#[tauri::command]
pub async fn issue_certificate(
    state: State<'_, AppState>,
    id: String,
    request: certbot::Issue,
    confirm: bool,
) -> Result<tasks::TaskInfo> {
    confirmed(confirm)?;
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    let info = certbot::issue(&remote, &node, &request).await?;
    state.log(
        Some(&node),
        "certbot.issue_started",
        "INFO",
        &format!("Remote issuance task {} started.", info.id),
    )?;
    Ok(info)
}
#[tauri::command]
pub async fn delete_certificate(
    state: State<'_, AppState>,
    id: String,
    certificate: String,
    confirm: bool,
) -> Result<tasks::TaskInfo> {
    confirmed(confirm)?;
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    let info = crate::certificate_delete::delete(&remote, &node, &certificate).await?;
    state.log(
        Some(&node),
        "certbot.delete_started",
        "WARNING",
        &format!(
            "Confirmed certificate deletion {certificate}; task {}.",
            info.id
        ),
    )?;
    Ok(info)
}
#[tauri::command]
pub async fn list_remote_tasks(
    state: State<'_, AppState>,
    id: String,
    task: Option<String>,
) -> Result<Vec<tasks::TaskView>> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    tasks::list(&remote, task.as_deref()).await
}
#[tauri::command]
pub async fn recover_task(
    state: State<'_, AppState>,
    id: String,
    task: String,
    confirm: bool,
) -> Result<Vec<tasks::TaskView>> {
    confirmed(confirm)?;
    tasks::valid_id(&task)?;
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    remote.checked(&format!("set -eu\nstate=$(systemctl show -p ActiveState --value sta-proxy-{task} 2>/dev/null || true)\ncase \"$state\" in active|activating|deactivating) exit 43;; esac\nexec 8>{root}/operation.lock\nflock -n 8 || exit 43\n/bin/sh {root}/tasks/{task}/recover.sh\n",root=tasks::ROOT)).await?;
    state.log(
        Some(&node),
        "task.recovery",
        "WARNING",
        &format!("Recovery requested for remote task {task}."),
    )?;
    tasks::list(&remote, Some(&task)).await
}
#[tauri::command]
pub async fn list_backups(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<serde_json::Value>> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    tasks::backups(&remote).await
}
#[tauri::command]
pub async fn prepare_restore(
    state: State<'_, AppState>,
    id: String,
    backup: String,
) -> Result<configuration::Preview> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    tasks::restore_preview(&state, &node, &backup).await
}
#[tauri::command]
pub async fn format_configuration(
    state: State<'_, AppState>,
    id: String,
    content: String,
) -> Result<String> {
    if content.len() > 1024 * 1024 {
        return Err(AppError::new("Caddyfile exceeds 1 MiB."));
    }
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    crate::caddy_parser::lex(&content)?;
    let result = remote
        .shell(&format!(
            "set -eu\nprintf '%s' '{}' | base64 -d | caddy fmt -\n",
            configuration::encode(&content)
        ))
        .await?;
    accept_formatted(result.stdout, result.exit)
}

fn accept_formatted(content: String, exit: u32) -> Result<String> {
    // caddy fmt exits 1 when formatting changes were found; this is a successful preview.
    if ![0, 1].contains(&exit) || content.is_empty() {
        return Err(AppError::new(
            "Caddy could not format the supplied stdin. No editor or remote file was changed.",
        ));
    }
    crate::caddy_parser::lex(&content)?;
    Ok(content)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caddy_fmt_exit_one_is_not_a_failure() {
        let text = "a.test {\n\trespond ok\n}\n";
        assert_eq!(accept_formatted(text.into(), 1).unwrap(), text);
        assert!(accept_formatted(String::new(), 1).is_err());
        assert!(accept_formatted("a.test {".into(), 0).is_err());
    }
}
