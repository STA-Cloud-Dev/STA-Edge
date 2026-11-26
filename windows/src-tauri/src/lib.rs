#[cfg(target_os = "android")]
#[path = "android_updates.rs"]
mod android_updates;
mod app_lock;
mod caddy_parser;
mod certbot;
mod certificate_delete;
mod commands;
mod configuration;
mod database;
mod health;
mod management;
mod models;
mod packages;
mod remote;
#[cfg(test)]
mod remote_tests;
mod security;
mod ssh;
mod tasks;
mod updates;
mod workspace;
use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    let builder = tauri::Builder::default();
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(tauri_plugin_sta_mobile::init());
    builder
        .manage(updates::UpdateStore(tokio::sync::Mutex::new(None)))
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let Some(state) = window.try_state::<database::AppState>() else {
                    return;
                };
                let blocked = state
                    .editor_dirty
                    .load(std::sync::atomic::Ordering::Relaxed)
                    || state.workspace.try_lock().map(|w| w.dirty).unwrap_or(true);
                if blocked {
                    api.prevent_close();
                    let _ = window.emit("workspace-close-blocked", ());
                }
            }
        })
        .setup(|app| {
            let path = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&path)?;
            let local_path = path.join("sta-proxy-manager.db");
            let db = rusqlite::Connection::open(&local_path)?;
            let mut state = database::AppState::new(db)?;
            state.local_path = local_path;
            app_lock::initialize(&state)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(move |invoke| {
            let command = invoke.message.command();
            if !["lock_status", "unlock_app", "app_info"].contains(&command) {
                let webview = invoke.message.webview();
                let state = webview.state::<database::AppState>();
                if let Err(error) = app_lock::ensure_unlocked(&state) {
                    invoke.resolver.reject(error);
                    return true;
                }
            }
            let handler: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
                commands::list_nodes,
                commands::save_node,
                commands::delete_node,
                commands::trust_host,
                commands::inspect_node,
                commands::list_keys,
                commands::import_key,
                commands::delete_key,
                commands::pick_key_file,
                commands::list_activity,
                commands::get_settings,
                commands::save_setting,
                workspace::workspace_status,
                workspace::connect_workspace,
                workspace::use_local_workspace,
                workspace::sync_workspace,
                workspace::push_workspace,
                workspace::list_workspace_profiles,
                workspace::connect_saved_workspace,
                management::load_configuration,
                management::prepare_change,
                management::apply_change,
                management::service_action,
                management::list_certificates,
                management::renew_certificates,
                management::issue_certificate,
                management::delete_certificate,
                management::list_remote_tasks,
                management::recover_task,
                management::list_backups,
                management::prepare_restore,
                management::format_configuration,
                updates::check_update,
                updates::install_update,
                management::set_editor_dirty,
                management::app_info,
                health::check_domain_health,
                packages::plan_package,
                packages::apply_package,
                app_lock::lock_status,
                app_lock::unlock_app,
                app_lock::configure_lock,
                app_lock::lock_app,
                app_lock::app_activity
            ];
            handler(invoke)
        })
        .run(tauri::generate_context!())
        .expect("Could not start STA Proxy Manager");
}
