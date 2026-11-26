use crate::{database::AppState, models::*, security::shell_quote, ssh};
use russh::client;
use std::time::Duration;
use zeroize::Zeroizing;

pub struct Remote {
    pub session: client::Handle<ssh::HostVerifier>,
    sudo: Option<Zeroizing<String>>,
}
impl Remote {
    pub async fn open(state: &AppState, node: &Node) -> Result<Self> {
        let session = tokio::time::timeout(
            Duration::from_secs(u64::from(node.timeout) + 20),
            ssh::connect(state, node),
        )
        .await
        .map_err(|_| AppError::coded("SSH_AUTH_TIMEOUT", "SSH authentication timed out."))??;
        let uid = ssh::run(&session, "id -u", None).await?;
        if uid.exit != 0 {
            return Err(AppError::coded(
                "SSH_IDENTITY",
                "Cannot determine remote user identity.",
            ));
        }
        let sudo = if uid.stdout.trim() == "0" {
            None
        } else {
            let password = state
                .credentials(&node.id)
                .map(|mut c| std::mem::take(&mut c.sudo_password))
                .unwrap_or_default();
            Some(Zeroizing::new(password))
        };
        Ok(Self { session, sudo })
    }
    pub async fn shell(&self, script: &str) -> Result<ssh::RemoteOutput> {
        if self
            .sudo
            .as_ref()
            .is_some_and(|p| p.contains(['\n', '\r', '\0']))
        {
            return Err(AppError::new(
                "Sudo password cannot contain CR/LF or NUL characters.",
            ));
        }
        let (command, input) = match &self.sudo {
            None => ("/bin/sh -s".to_string(), Zeroizing::new(script.to_owned())),
            Some(pass) if pass.is_empty() => (
                "sudo -n -p '' -- /bin/sh -s".to_string(),
                Zeroizing::new(script.to_owned()),
            ),
            Some(pass) => (
                "sudo -S -p '' -- /bin/sh -s".to_string(),
                Zeroizing::new(format!("{}\n{script}", pass.as_str())),
            ),
        };
        tokio::time::timeout(
            Duration::from_secs(60),
            ssh::run(&self.session, &command, Some(input.as_bytes())),
        )
        .await
        .map_err(|_| {
            AppError::coded(
                "SSH_COMMAND_TIMEOUT",
                "Remote command timed out. Reconnect and inspect the task before retrying.",
            )
        })?
    }
    pub async fn checked(&self, script: &str) -> Result<String> {
        let out = self.shell(script).await?;
        if out.exit != 0 {
            let reason = match out.exit {
                41 => "Remote configuration changed. Reload and prepare a fresh diff.",
                42 => "Configuration validation failed. Live files were not changed.",
                43 => "Another task holds the VPS lock. Wait for it to finish.",
                44 => "systemd/systemd-run is required for recoverable remote tasks.",
                45 => "A symlink or non-regular configuration file cannot be replaced safely.",
                46 => "Root access, a valid sudo password, or passwordless sudo is required.",
                47 => "Required tool is missing on the VPS.",
                48 => "Backup encryption/verification failed. Live configuration was not changed.",
                _ => "Remote operation failed.",
            };
            let mut diagnostic = if out.stderr.is_empty() && out.exit == 42 {
                out.stdout
            } else {
                out.stderr
            };
            if let Some(password) = &self.sudo {
                if !password.is_empty() {
                    diagnostic = diagnostic.replace(password.as_str(), "[REDACTED]");
                }
            }
            // A bounded interactive error, never persisted verbatim as an activity log.
            let diagnostic = diagnostic
                .chars()
                .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
                .take(3000)
                .collect::<String>();
            return Err(AppError::coded(
                &format!("REMOTE_{}", out.exit),
                format!("{reason} Exit {}. {}", out.exit, diagnostic.trim()),
            ));
        }
        Ok(out.stdout)
    }
    pub async fn read(&self, path: &str) -> Result<String> {
        let q = shell_quote(path);
        let out = self
            .checked(&format!(
                "set -eu\ntest -f {q}\ntest $(wc -c < {q}) -le 1048576\ncat -- {q}\n"
            ))
            .await?;
        Ok(out)
    }
}
impl Drop for Remote {
    fn drop(&mut self) { /* Dropping the Russh handle terminates this client session. */
    }
}
