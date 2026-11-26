use crate::{database::AppState, models::*};
#[cfg(windows)]
use serde::Deserialize;
use serde::Serialize;
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use tauri::Emitter;
use tauri::State;
#[cfg(windows)]
use tauri_plugin_updater::{Update, UpdaterExt};
#[cfg(windows)]
pub struct UpdateStore(pub tokio::sync::Mutex<Option<(String, Update)>>);
#[cfg(target_os = "android")]
pub use crate::android_updates::UpdateStore;
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn check_update(store: State<'_, UpdateStore>) -> Result<UpdateInfo> {
    crate::android_updates::check_update(store).await
}
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    store: State<'_, UpdateStore>,
    token: String,
    confirm: bool,
) -> Result<()> {
    crate::android_updates::install_update(app, state, store, token, confirm).await
}
#[cfg(windows)]
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    draft: bool,
    prerelease: bool,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub available: bool,
    pub current: String,
    pub version: Option<String>,
    pub notes: String,
    pub token: Option<String>,
    pub message: String,
}

pub fn newer(tag: &str, current: &str) -> Result<bool> {
    let version = semver::Version::parse(tag.trim_start_matches('v'))
        .map_err(|_| AppError::new("Release tag must be a semantic version such as v0.2.0."))?;
    let current = semver::Version::parse(current)
        .map_err(|_| AppError::new("Invalid application version."))?;
    Ok(version > current && version.pre.is_empty())
}
#[cfg(windows)]
pub fn trusted_download(url: &reqwest::Url) -> bool {
    let Some(relative) = url
        .path()
        .strip_prefix("/STA-Cloud-Dev/STA-Edge/releases/download/")
    else {
        return false;
    };
    let Some((tag, filename)) = relative.split_once('/') else {
        return false;
    };
    let Ok(version) = semver::Version::parse(tag.strip_prefix('v').unwrap_or(tag)) else {
        return false;
    };
    if !version.pre.is_empty() || !version.build.is_empty() {
        return false;
    }
    let expected = format!(
        "STA-Proxy-Manager-Windows-x64-Setup-V{}-{}-{}.exe",
        version.major, version.minor, version.patch
    );
    url.scheme() == "https"
        && url.host_str() == Some("github.com")
        && url
            .path()
            .starts_with("/STA-Cloud-Dev/STA-Edge/releases/download/")
        && filename == expected
        && url.username().is_empty()
        && url.password().is_none()
}

#[cfg(windows)]
#[tauri::command]
pub async fn check_update(
    app: tauri::AppHandle,
    store: State<'_, UpdateStore>,
) -> Result<UpdateInfo> {
    let mut cache = store.0.lock().await;
    *cache = None;
    let current = env!("CARGO_PKG_VERSION").to_string();
    let mut result = UpdateInfo {
        available: false,
        current: current.clone(),
        version: None,
        notes: String::new(),
        token: None,
        message: "You are using the latest published version.".into(),
    };
    let client = reqwest::Client::builder()
        .user_agent("STA-Proxy-Manager")
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| AppError::new("Cannot initialize update connection."))?;
    let response = client
        .get("https://api.github.com/repos/STA-Cloud-Dev/STA-Edge/releases/latest")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| {
            AppError::new("Cannot reach GitHub Releases. Check the network and try again.")
        })?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        result.message = "No public stable release has been published yet.".into();
        return Ok(result);
    }
    let release: Release = response
        .error_for_status()
        .map_err(|_| {
            AppError::new("GitHub rejected the update check (rate limit or repository access).")
        })?
        .json()
        .await
        .map_err(|_| AppError::new("Invalid GitHub release response."))?;
    if release.draft || release.prerelease {
        return Ok(result);
    }
    result.version = Some(release.tag_name.clone());
    result.notes = release.body.unwrap_or_default();
    if !newer(&release.tag_name, &current)? {
        return Ok(result);
    }
    let endpoint = reqwest::Url::parse(&format!(
        "https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/{}/latest.json",
        release.tag_name
    ))
    .map_err(|_| AppError::new("Invalid release URL."))?;
    let update=app.updater_builder().endpoints(vec![endpoint]).map_err(|_|AppError::new("Invalid updater endpoint."))?.timeout(Duration::from_secs(180)).build().map_err(|_|AppError::new("Cannot initialize signed updater."))?.check().await.map_err(|_|AppError::new("This release has no valid signed Windows update manifest. Publish latest.json, the Setup EXE and its .sig from the build output."))?.ok_or_else(||AppError::new("The release manifest does not announce a newer compatible Windows version."))?;
    if !trusted_download(&update.download_url)
        || semver::Version::parse(&update.version).ok()
            != semver::Version::parse(release.tag_name.trim_start_matches('v')).ok()
    {
        return Err(AppError::new(
            "Update manifest points outside the trusted release or announces a different version.",
        ));
    }
    let token = uuid::Uuid::new_v4().to_string();
    result.available = true;
    result.version = Some(update.version.clone());
    result.token = Some(token.clone());
    result.message = "A signed Windows update is available. Download and install it?".into();
    *cache = Some((token, update));
    Ok(result)
}

#[cfg(windows)]
#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    store: State<'_, UpdateStore>,
    token: String,
    confirm: bool,
) -> Result<()> {
    if !confirm {
        return Err(AppError::new(
            "Update installation requires user confirmation.",
        ));
    }
    if state
        .editor_dirty
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return Err(AppError::new(
            "Save or discard Caddyfile edits before updating.",
        ));
    }
    let workspace = state
        .workspace
        .try_lock()
        .map_err(|_| AppError::new("Finish the current Workspace operation before updating."))?;
    if workspace.dirty {
        return Err(AppError::new(
            "Save Cloud or discard pending changes before updating.",
        ));
    }
    let mut cache = store.0.lock().await;
    let (expected, update) = cache
        .as_ref()
        .ok_or_else(|| AppError::new("Check for updates again before installing."))?;
    if expected != &token {
        return Err(AppError::new("Update confirmation expired. Check again."));
    }
    let update = update.clone();
    *cache = None;
    let mut downloaded = 0u64;
    update.download_and_install(|chunk,total|{downloaded+=chunk as u64;let _=app.emit("update-progress",serde_json::json!({"phase":"download","downloaded":downloaded,"total":total}));},||{let _=app.emit("update-progress",serde_json::json!({"phase":"install"}));}).await.map_err(|_|AppError::new("Update download, signature verification or installer launch failed. The current application is unchanged; check again to retry."))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires STA_TEST_INSTALLER pointing to a signed build output"]
    fn release_signature_matches_embedded_public_key() {
        use base64::Engine;
        let path = std::env::var("STA_TEST_INSTALLER").expect("Set STA_TEST_INSTALLER");
        let bytes = std::fs::read(&path).unwrap();
        let signature = std::fs::read_to_string(format!("{path}.sig")).unwrap();
        let key = base64::engine::general_purpose::STANDARD
            .decode(include_str!("../updater.pub").trim())
            .unwrap();
        let signature = base64::engine::general_purpose::STANDARD
            .decode(signature.trim())
            .unwrap();
        let key = minisign_verify::PublicKey::decode(std::str::from_utf8(&key).unwrap()).unwrap();
        let signature =
            minisign_verify::Signature::decode(std::str::from_utf8(&signature).unwrap()).unwrap();
        key.verify(&bytes, &signature, true).unwrap();
        let mut tampered = bytes;
        tampered[0] ^= 1;
        assert!(key.verify(&tampered, &signature, true).is_err());
    }
    #[test]
    fn versions_do_not_downgrade_or_offer_prereleases() {
        assert!(newer("v0.3.0", "0.2.0").unwrap());
        assert!(!newer("v0.1.0", "0.2.0").unwrap());
        assert!(!newer("v0.3.0-beta.1", "0.2.0").unwrap());
        assert!(newer("../../bad", "0.2.0").is_err());
    }
    #[test]
    fn rejects_untrusted_or_plaintext_installer_urls() {
        assert!(trusted_download(&reqwest::Url::parse("https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/v0.3.0/STA-Proxy-Manager-Windows-x64-Setup-V0-3-0.exe").unwrap()));
        for name in [
            "STA-Proxy-Manager-Windows-x64-Setup.exe",
            "STA-Proxy-Manager-Windows-x64-Setup-V0-2-0.exe",
            "extra/STA-Proxy-Manager-Windows-x64-Setup-V0-3-0.exe",
        ] {
            assert!(!trusted_download(
                &reqwest::Url::parse(&format!(
                    "https://github.com/STA-Cloud-Dev/STA-Edge/releases/download/v0.3.0/{name}"
                ))
                .unwrap()
            ));
        }
        for url in ["https://evil.test/STA-Proxy-Manager-Windows-x64-Setup.exe","http://github.com/STA-Cloud-Dev/STA-Edge/releases/download/v0.3.0/STA-Proxy-Manager-Windows-x64-Setup.exe","https://github.com/other/repo/releases/download/v0.3.0/STA-Proxy-Manager-Windows-x64-Setup.exe"]{assert!(!trusted_download(&reqwest::Url::parse(url).unwrap()));}
    }
}
