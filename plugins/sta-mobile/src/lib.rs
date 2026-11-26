use serde::Serialize;
use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};
static HANDLE: std::sync::OnceLock<tauri::plugin::PluginHandle<tauri::Wry>> =
    std::sync::OnceLock::new();
pub struct Mobile<R: Runtime>(tauri::plugin::PluginHandle<R>);
pub fn call<R: Runtime, T: Serialize>(
    app: &tauri::AppHandle<R>,
    command: &str,
    payload: T,
) -> std::result::Result<serde_json::Value, String> {
    app.state::<Mobile<R>>()
        .0
        .run_mobile_plugin(command, payload)
        .map_err(|e| e.to_string())
}
pub fn protect(data: &[u8], decrypt: bool) -> std::result::Result<Vec<u8>, String> {
    use base64::Engine;
    let handle = HANDLE
        .get()
        .ok_or("Android secure storage not initialized")?;
    let result:serde_json::Value=handle.run_mobile_plugin("protect",serde_json::json!({"data":base64::engine::general_purpose::STANDARD.encode(data),"decrypt":decrypt})).map_err(|e|e.to_string())?;
    base64::engine::general_purpose::STANDARD
        .decode(result["data"].as_str().ok_or("Missing Keystore result")?)
        .map_err(|e| e.to_string())
}
pub fn init() -> TauriPlugin<tauri::Wry> {
    Builder::new("sta-mobile")
        .setup(|app, api| {
            let handle = api.register_android_plugin("vn.stacloud.mobile", "StaMobilePlugin")?;
            HANDLE
                .set(handle.clone())
                .map_err(|_| "Mobile plugin already initialized")?;
            app.manage(Mobile(handle));
            Ok(())
        })
        .build()
}
