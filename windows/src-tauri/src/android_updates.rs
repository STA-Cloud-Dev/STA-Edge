use crate::{
    database::AppState,
    models::*,
    updates::{newer, UpdateInfo},
};
use base64::Engine;
use serde::Deserialize;
use std::time::Duration;
use tauri::{Emitter, Manager, State};
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    version: String,
    url: String,
    signature: String,
    #[serde(default)]
    notes: String,
}
pub struct UpdateStore(pub tokio::sync::Mutex<Option<(String, Manifest)>>);
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}
fn trusted(manifest: &Manifest) -> bool {
    let Ok(v) = semver::Version::parse(&manifest.version) else {
        return false;
    };
    let expected=format!("https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/v{v}/STA-Proxy-Manager-Android-arm64-V{}-{}-{}.apk",v.major,v.minor,v.patch);
    manifest.url == expected && v.pre.is_empty() && v.build.is_empty()
}
fn verify(bytes: &[u8], signature: &str, version: &str) -> Result<()> {
    let key = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../updater.pub").trim())
        .map_err(|_| AppError::new("Invalid updater public key."))?;
    let signature = base64::engine::general_purpose::STANDARD
        .decode(signature.trim())
        .map_err(|_| AppError::new("Invalid APK update signature."))?;
    let key = minisign_verify::PublicKey::decode(
        std::str::from_utf8(&key).map_err(|_| AppError::new("Invalid updater key encoding."))?,
    )
    .map_err(|_| AppError::new("Invalid updater key."))?;
    let signature = minisign_verify::Signature::decode(
        std::str::from_utf8(&signature)
            .map_err(|_| AppError::new("Invalid signature encoding."))?,
    )
    .map_err(|_| AppError::new("Invalid APK signature."))?;
    if !signature
        .trusted_comment()
        .split_whitespace()
        .any(|field| field.strip_prefix("version:") == Some(version))
    {
        return Err(AppError::new(
            "APK signature is not bound to the announced release version.",
        ));
    }
    key.verify(bytes, &signature, true)
        .map_err(|_| AppError::new("APK signature verification failed. Nothing was installed."))
}
pub async fn check_update(store: State<'_, UpdateStore>) -> Result<UpdateInfo> {
    let mut cache = store.0.lock().await;
    *cache = None;
    let client = reqwest::Client::builder()
        .user_agent("STA-Proxy-Manager-Android")
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| AppError::new("Cannot initialize update client."))?;
    let response = client
        .get("https://api.github.com/repos/STA-Cloud-Dev/STA-Edge/releases/latest")
        .send()
        .await
        .map_err(|_| AppError::new("Cannot reach GitHub Releases."))?;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let mut info = UpdateInfo {
        available: false,
        current: current.clone(),
        version: None,
        notes: String::new(),
        token: None,
        message: "You are using the latest published version.".into(),
    };
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        info.message = "No stable public release is available yet.".into();
        return Ok(info);
    }
    let release: Release = response
        .error_for_status()
        .map_err(|_| AppError::new("GitHub release check failed."))?
        .json()
        .await
        .map_err(|_| AppError::new("Invalid release metadata."))?;
    if release.draft || release.prerelease || !newer(&release.tag_name, &current)? {
        return Ok(info);
    }
    let response = client
        .get(format!(
            "https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/{}/latest-android.json",
            release.tag_name
        ))
        .send()
        .await
        .map_err(|_| AppError::new("Cannot download Android update manifest."))?
        .error_for_status()
        .map_err(|_| {
            AppError::new(
                "This release does not include latest-android.json and a signed ARM64 APK.",
            )
        })?;
    let manifest: Manifest = response
        .json()
        .await
        .map_err(|_| AppError::new("Invalid Android update manifest."))?;
    if !trusted(&manifest) || release.tag_name.trim_start_matches('v') != manifest.version {
        return Err(AppError::new("Android update URL/version is not trusted."));
    }
    let token = uuid::Uuid::new_v4().to_string();
    info.available = true;
    info.version = Some(manifest.version.clone());
    info.notes = manifest.notes.clone();
    info.token = Some(token.clone());
    info.message="A signed APK update is available. Download it inside the app, then confirm installation with Android.".into();
    *cache = Some((token, manifest));
    Ok(info)
}
pub async fn install_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    store: State<'_, UpdateStore>,
    token: String,
    confirm: bool,
) -> Result<()> {
    if !confirm {
        return Err(AppError::new("Update confirmation is required."));
    }
    if state
        .editor_dirty
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return Err(AppError::new("Save/discard Caddyfile edits first."));
    }
    let workspace = state
        .workspace
        .try_lock()
        .map_err(|_| AppError::new("Finish the current task first."))?;
    if workspace.dirty {
        return Err(AppError::new("Save Cloud before installing an update."));
    }
    let cache = store.0.lock().await;
    let (expected, manifest) = cache
        .as_ref()
        .ok_or_else(|| AppError::new("Check for updates first."))?;
    if expected != &token {
        return Err(AppError::new("Update confirmation expired."));
    }
    let manifest = manifest.clone();
    drop(cache);
    let directory = app
        .path()
        .app_cache_dir()
        .map_err(|_| AppError::new("Cannot find app cache."))?
        .join("sta-updates");
    tokio::fs::create_dir_all(&directory)
        .await
        .map_err(|_| AppError::new("Cannot create update cache."))?;
    let path = directory.join(format!("sta-update-{}.apk", manifest.version));
    if path.exists() {
        let cached = tokio::fs::read(&path)
            .await
            .map_err(|_| AppError::new("Cannot read cached APK."))?;
        if verify(&cached, &manifest.signature, &manifest.version).is_err() {
            tokio::fs::remove_file(&path)
                .await
                .map_err(|_| AppError::new("Corrupt cached APK could not be cleared."))?;
        }
    }
    if !path.exists() {
        let client = reqwest::Client::builder()
            .user_agent("STA-Proxy-Manager-Android")
            .timeout(Duration::from_secs(300))
            .build()
            .map_err(|_| AppError::new("Cannot create download client."))?;
        let mut response = client
            .get(&manifest.url)
            .send()
            .await
            .map_err(|_| AppError::new("APK download failed."))?
            .error_for_status()
            .map_err(|_| AppError::new("APK download was rejected."))?;
        let total = response.content_length();
        if total.is_some_and(|s| s > 128 * 1024 * 1024) {
            return Err(AppError::new("APK exceeds download limit."));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| AppError::new("APK download interrupted."))?
        {
            if bytes.len() + chunk.len() > 128 * 1024 * 1024 {
                return Err(AppError::new("APK exceeds download limit."));
            }
            bytes.extend_from_slice(&chunk);
            let _ = app.emit(
                "update-progress",
                serde_json::json!({"phase":"download","downloaded":bytes.len(),"total":total}),
            );
        }
        verify(&bytes, &manifest.signature, &manifest.version)?;
        let partial = path.with_extension("apk.part");
        tokio::fs::write(&partial, bytes)
            .await
            .map_err(|_| AppError::new("Cannot save verified APK."))?;
        tokio::fs::rename(&partial, &path)
            .await
            .map_err(|_| AppError::new("Cannot finish verified APK cache."))?;
    }
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|_| AppError::new("Cannot read downloaded APK."))?;
    verify(&bytes, &manifest.signature, &manifest.version)?;
    let _ = app.emit("update-progress", serde_json::json!({"phase":"install"}));
    let payload = serde_json::json!({"path":path.to_string_lossy(),"version":manifest.version});
    tauri::async_runtime::spawn_blocking(move || {
        tauri_plugin_sta_mobile::call(&app, "installApk", payload)
    })
    .await
    .map_err(|_| AppError::new("Cannot open Android installer."))?
    .map_err(AppError::new)?;
    Ok(())
}
