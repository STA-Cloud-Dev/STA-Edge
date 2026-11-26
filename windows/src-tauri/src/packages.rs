use crate::{
    database::AppState,
    models::*,
    remote::Remote,
    security::shell_quote as q,
    tasks::{self, TaskInfo},
};
use serde::Serialize;
use tauri::State;
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackagePlan {
    pub package: String,
    pub action: String,
    pub distribution: String,
    pub current_version: String,
    pub source: String,
    pub warning: String,
}
fn allowed(package: &str, action: &str) -> Result<()> {
    if !["caddy", "certbot", "python3-certbot-dns-cloudflare"].contains(&package)
        || !["install", "update"].contains(&action)
    {
        return Err(AppError::new("Unsupported package/action."));
    }
    Ok(())
}
pub async fn inspect(remote: &Remote, package: &str, action: &str) -> Result<PackagePlan> {
    allowed(package, action)?;
    if package != "caddy" {
        let probe=remote.checked("if command -v certbot >/dev/null; then dpkg-query -S \"$(command -v certbot)\" 2>/dev/null || printf unmanaged; fi\n").await?;
        if probe.contains("unmanaged") {
            return Err(AppError::new("Certbot is installed outside apt (for example snap/pip). Refusing to mix apt packages/plugins with this installation. Use its existing package channel."));
        }
    }
    let distro=remote.checked("set -eu\n. /etc/os-release\ncase \"$ID\" in debian|ubuntu) printf '%s %s' \"$ID\" \"$VERSION_ID\";; *) echo 'Only Debian/Ubuntu apt packages are supported.' >&2; exit 1;; esac\ncommand -v apt-get >/dev/null || exit 47\n").await?;
    let current = remote
        .checked(&format!(
            "dpkg-query -W -f='${{Version}}' {} 2>/dev/null || true\n",
            q(package)
        ))
        .await?;
    if action == "update" && current.is_empty() {
        return Err(AppError::new("Package is not installed through apt. Choose Install or review a manually installed binary."));
    }
    if package == "caddy" {
        let owner=remote.checked("if command -v caddy >/dev/null; then dpkg-query -S \"$(command -v caddy)\" 2>/dev/null || printf unmanaged; fi\n").await?;
        if owner.contains("unmanaged") {
            return Err(AppError::new("Caddy is a custom/unmanaged binary. Refusing to replace it with an apt package because installed DNS modules may be lost."));
        }
    }
    Ok(PackagePlan{package:package.into(),action:action.into(),distribution:distro,current_version:current,source:if package=="caddy"{"Official Caddy stable Cloudsmith apt repository"}else{"Configured signed Debian/Ubuntu apt repositories"}.into(),warning:"Package scripts may restart services. Existing config is retained and encrypted backup is taken first. This changes the VPS only after confirmation.".into()})
}
#[tauri::command]
pub async fn plan_package(
    state: State<'_, AppState>,
    id: String,
    package: String,
    action: String,
) -> Result<PackagePlan> {
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    inspect(&Remote::open(&state, &node).await?, &package, &action).await
}
pub(crate) fn scripts(node: &Node, package: &str, action: &str) -> Result<tasks::TaskScripts> {
    allowed(package, action)?;
    let info = TaskInfo {
        id: uuid::Uuid::new_v4().to_string(),
        kind: "package".into(),
        summary: format!("{action} {package}"),
        created_at: chrono::Utc::now().to_rfc3339(),
        service: node.service.clone(),
        caddyfile: node.caddyfile.clone(),
    };
    let dir = format!("{}/tasks/{}", tasks::ROOT, info.id);
    let header = format!(
        "#!/bin/sh\nset -eu\numask 077\nTASK={}\nSERVICE={}\nMAIN={}\n",
        q(&dir),
        q(&node.service),
        q(&node.caddyfile)
    );
    let recovery=format!("{header}\nif test -f \"$TASK/initial-active\" && ! systemctl is-active --quiet -- \"$SERVICE\"; then if ! caddy validate --config \"$MAIN\" --adapter caddyfile || ! systemctl start -- \"$SERVICE\"; then printf critical > \"$TASK/status\"; exit 1; fi; fi\nif test ! -f \"$TASK/committed\"; then printf failed > \"$TASK/status\"; fi\nrm -f \"$TASK/config-backup.tar\" \"$TASK/backup-verify.tar\"\nrm -rf -- \"$TASK/package-backup\"\n");
    let mut body=format!("{header}\nexec 9>{root}/operation.lock\nflock -n 9 || {{ printf busy > \"$TASK/status\"; touch \"$TASK/committed\"; exit 43; }}\nprintf backing_up > \"$TASK/status\"\ntrap '/bin/sh \"$TASK/recover.sh\"' EXIT\nif systemctl is-active --quiet -- \"$SERVICE\"; then touch \"$TASK/initial-active\"; fi\n. /etc/os-release\ncase \"$ID\" in debian|ubuntu) :;; *) exit 1;; esac\nif test -f \"$MAIN\" && command -v caddy >/dev/null; then caddy validate --config \"$MAIN\" --adapter caddyfile; fi\nmkdir -p \"$TASK/package-backup\"\nif test -d /etc/caddy; then cp -a /etc/caddy \"$TASK/package-backup/caddy\"; fi\nif test -d /etc/letsencrypt; then cp -a /etc/letsencrypt \"$TASK/package-backup/letsencrypt\"; fi\ntar -C \"$TASK/package-backup\" -cf \"$TASK/config-backup.tar\" .\ntest -f {root}/backup.key || openssl rand -hex 32 > {root}/backup.key\nchmod 600 {root}/backup.key\nopenssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass file:{root}/backup.key -in \"$TASK/config-backup.tar\" -out \"$TASK/package-backup.enc\"\ntest -s \"$TASK/package-backup.enc\"\nopenssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass file:{root}/backup.key -in \"$TASK/package-backup.enc\" -out \"$TASK/backup-verify.tar\"\ncmp -s \"$TASK/config-backup.tar\" \"$TASK/backup-verify.tar\"\nrm -f \"$TASK/backup-verify.tar\"\nrm -rf \"$TASK/package-backup\"\nrm -f \"$TASK/config-backup.tar\" \"$TASK/backup-verify.tar\"\nrm -rf -- \"$TASK/package-backup\"\nprintf installing_package > \"$TASK/status\"\nexport DEBIAN_FRONTEND=noninteractive\n",root=tasks::ROOT);
    if package == "caddy" {
        body.push_str("apt-get update\napt-get install -y --no-install-recommends ca-certificates curl gnupg debian-keyring debian-archive-keyring apt-transport-https\ncurl --fail --silent --show-error --proto '=https' --tlsv1.2 https://dl.cloudsmith.io/public/caddy/stable/gpg.key -o \"$TASK/caddy.gpg.asc\"\ngpg --batch --yes --dearmor -o \"$TASK/caddy-key.gpg\" \"$TASK/caddy.gpg.asc\"\ninstall -m 644 \"$TASK/caddy-key.gpg\" /usr/share/keyrings/caddy-stable-archive-keyring.gpg\ncurl --fail --silent --show-error --proto '=https' --tlsv1.2 https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt -o \"$TASK/caddy-stable.list\"\ninstall -m 644 \"$TASK/caddy-stable.list\" /etc/apt/sources.list.d/caddy-stable.list\n");
    }
    body.push_str(&format!(
        "apt-get update\napt-get -o Dpkg::Options::=--force-confold install -y {} -- {}\n",
        if action == "update" {
            "--only-upgrade"
        } else {
            ""
        },
        q(package)
    ));
    body.push_str("if test -f \"$MAIN\" && command -v caddy >/dev/null; then caddy validate --config \"$MAIN\" --adapter caddyfile; fi\nif test -f \"$TASK/initial-active\"; then systemctl is-active --quiet -- \"$SERVICE\" || systemctl start -- \"$SERVICE\"; fi\ntouch \"$TASK/committed\"\nprintf succeeded > \"$TASK/status\"\n");
    Ok(tasks::TaskScripts {
        info,
        body,
        recovery,
        extra: String::new(),
    })
}
#[tauri::command]
pub async fn apply_package(
    state: State<'_, AppState>,
    id: String,
    package: String,
    action: String,
    confirm: bool,
) -> Result<TaskInfo> {
    if !confirm {
        return Err(AppError::new(
            "Package installation/update requires confirmation.",
        ));
    }
    let _workspace = state.workspace.lock().await;
    let node = state.node(&id)?;
    let remote = Remote::open(&state, &node).await?;
    inspect(&remote, &package, &action).await?;
    let s = scripts(&node, &package, &action)?;
    let info = tasks::launch(&remote, &s.info, &s.body, &s.recovery, &s.extra).await?;
    state.log(
        Some(&node),
        "package.task_started",
        "WARNING",
        &format!("Confirmed {action} {package}; remote task {}", info.id),
    )?;
    Ok(info)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_allowlisted_packages_and_actions() {
        assert!(allowed("caddy;reboot", "install").is_err());
        assert!(allowed("caddy", "upgrade-all").is_err());
        assert!(allowed("python3-certbot-dns-cloudflare", "install").is_ok());
    }
}
