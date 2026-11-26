use crate::{database::AppState, models::*, security};
use russh::{
    client,
    keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate},
    ChannelMsg,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

pub struct HostVerifier {
    expected: Option<String>,
    observed: Arc<Mutex<Option<String>>>,
}
impl client::Handler for HostVerifier {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, Self::Error> {
        let fingerprint = key.public_key().fingerprint(HashAlg::Sha256).to_string();
        if let Ok(mut seen) = self.observed.lock() {
            *seen = Some(fingerprint.clone());
        }
        Ok(self.expected.as_deref() == Some(fingerprint.as_str()))
    }
}

pub async fn connect(state: &AppState, node: &Node) -> Result<client::Handle<HostVerifier>> {
    if !node.enabled {
        return Err(AppError::new("Node is disabled."));
    }
    security::validate_node(node)?;
    let expected = state.fingerprint(&node.host, node.port)?;
    let observed = Arc::new(Mutex::new(None));
    let config = client::Config {
        inactivity_timeout: Some(Duration::from_secs(90)),
        keepalive_interval: Some(Duration::from_secs(20)),
        ..Default::default()
    };
    let handler = HostVerifier {
        expected: expected.clone(),
        observed: observed.clone(),
    };
    let result = tokio::time::timeout(
        Duration::from_secs(u64::from(node.timeout)),
        client::connect(Arc::new(config), (node.host.as_str(), node.port), handler),
    )
    .await
    .map_err(|_| {
        AppError::coded(
            "SSH_CONNECT_TIMEOUT",
            "SSH connection timed out before authentication.",
        )
    })?;
    let seen = observed
        .lock()
        .map_err(|_| AppError::new("Host verification failed."))?
        .clone();
    if let Some(fp) = seen {
        if expected.as_deref() != Some(&fp) {
            let prompt = HostKeyPrompt {
                node_id: node.id.clone(),
                host: node.host.clone(),
                port: node.port,
                fingerprint: fp,
                previous: expected,
            };
            state
                .pending_hosts
                .lock()
                .map_err(|_| AppError::new("Host verification busy."))?
                .insert(node.id.clone(), prompt.clone());
            return Err(AppError {
                message: if prompt.previous.is_some() {
                    "SSH host key changed. Verify the new fingerprint independently before trusting it.".into()
                } else {
                    "Verify and trust the SSH host fingerprint before authenticating.".into()
                },
                code: "HOST_KEY_REQUIRED".into(),
                host_key: serde_json::to_value(prompt).ok(),
            });
        }
    }
    let mut session = result.map_err(|error| {
        AppError::coded(
            "SSH_CONNECT",
            format!("SSH handshake/connection failed: {error}"),
        )
    })?;
    let credentials = state.credentials(if node.auth == "key" {
        node.key_id
            .as_deref()
            .ok_or_else(|| AppError::new("Select an SSH key."))?
    } else {
        &node.id
    })?;
    let authenticated = if node.auth == "password" {
        session
            .authenticate_password(&node.username, &credentials.password)
            .await
    } else {
        let pass = if credentials.passphrase.is_empty() {
            None
        } else {
            Some(credentials.passphrase.as_str())
        };
        let key = russh::keys::decode_secret_key(&credentials.private_key, pass)
            .map_err(|_| AppError::new("Invalid private key or passphrase."))?;
        let hash = if matches!(key.algorithm(), russh::keys::Algorithm::Rsa { .. }) {
            session
                .best_supported_rsa_hash()
                .await
                .map_err(|_| {
                    AppError::coded(
                        "SSH_KEY_ALGORITHM",
                        "Could not negotiate RSA key algorithm.",
                    )
                })?
                .flatten()
        } else {
            None
        };
        session
            .authenticate_publickey(
                &node.username,
                PrivateKeyWithHashAlg::new(Arc::new(key), hash),
            )
            .await
    }
    .map_err(|_| {
        AppError::coded(
            "SSH_AUTH",
            "SSH authentication failed (connection interrupted or unsupported authentication).",
        )
    })?;
    if !authenticated.success() {
        return Err(AppError::coded(
            "SSH_AUTH_REJECTED",
            "SSH authentication rejected. Check username and credential.",
        ));
    }
    Ok(session)
}

#[derive(Debug)]
pub struct RemoteOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit: u32,
}

pub async fn run(
    session: &client::Handle<HostVerifier>,
    command: &str,
    input: Option<&[u8]>,
) -> Result<RemoteOutput> {
    let mut channel = session.channel_open_session().await.map_err(|e| {
        AppError::coded(
            "SSH_CHANNEL",
            format!("Cannot open SSH session channel: {e}"),
        )
    })?;
    channel
        .exec(true, command)
        .await
        .map_err(|_| AppError::coded("SSH_EXEC", "Server rejected the remote command request."))?;
    if let Some(input) = input {
        channel
            .data(input)
            .await
            .map_err(|_| AppError::coded("SSH_STDIN", "Cannot send remote task input."))?;
    }
    channel
        .eof()
        .await
        .map_err(|_| AppError::coded("SSH_EOF", "Cannot finish remote task input."))?;
    let mut output = Vec::new();
    let mut stderr = Vec::new();
    let mut exit = None;
    while let Some(msg) = channel.wait().await {
        match msg {
            ChannelMsg::Data { data } => {
                if output.len() + data.len() > 16 * 1024 * 1024 {
                    return Err(AppError::new("Remote output exceeded 16 MiB safety limit."));
                }
                output.extend_from_slice(&data);
            }
            ChannelMsg::ExitStatus { exit_status } => exit = Some(exit_status),
            ChannelMsg::ExtendedData{data,..}=>{if stderr.len()+data.len()>256*1024{return Err(AppError::coded("SSH_OUTPUT_LIMIT","Remote stderr exceeded the safety limit."));}stderr.extend_from_slice(&data);},
            ChannelMsg::Failure=>return Err(AppError::coded("SSH_EXEC_REJECTED","Server refused command execution. Check whether this SSH account is restricted to SFTP or a forced command.")),
            ChannelMsg::ExitSignal{..}=>return Err(AppError::coded("SSH_EXEC_SIGNAL","Remote command was terminated by a signal.")),
            _ => {}
        }
    }
    Ok(RemoteOutput{stdout:String::from_utf8_lossy(&output).into_owned(),stderr:String::from_utf8_lossy(&stderr).into_owned(),exit:exit.ok_or_else(||AppError::coded("SSH_NO_EXIT_STATUS","SSH channel closed without an exit status. The server or login shell may have rejected command execution."))?})
}

async fn execute(session: &client::Handle<HostVerifier>, command: &str) -> Result<String> {
    let result = run(session, command, None).await?;
    if result.exit != 0 {
        return Err(AppError::coded(
            "SSH_COMMAND_EXIT",
            format!(
                "Remote inspection failed (exit {}). Check file access permissions.",
                result.exit
            ),
        ));
    }
    Ok(result.stdout)
}

// Each refresh uses one bounded, read-only command. No sudo or service changes.
const INSPECT: &str = r#"export LC_ALL=C
printf '\n__STA__hostname\n'; hostname
printf '\n__STA__os\n'; cat /etc/os-release 2>/dev/null || true
printf '\n__STA__kernel\n'; uname -srmo
printf '\n__STA__cpu\n'; getconf _NPROCESSORS_ONLN 2>/dev/null || true; head -c 300 /proc/loadavg 2>/dev/null || true
printf '\n__STA__memory\n'; free -m 2>/dev/null || true
printf '\n__STA__disk\n'; df -h / 2>/dev/null || true
printf '\n__STA__uptime\n'; uptime -p 2>/dev/null || uptime
printf '\n__STA__addresses\n'; hostname -I 2>/dev/null || true
printf '\n__STA__identity\n'; id
printf '\n__STA__systemd\n'; command -v systemctl || true
printf '\n__STA__caddyVersion\n'; caddy version 2>/dev/null || true
printf '\n__STA__certbotVersion\n'; certbot --version 2>/dev/null || true
printf '\n__STA__ports\n'; ss -lntup 2>/dev/null || true
printf '\n__STA__timers\n'; systemctl list-timers --all --no-pager 2>/dev/null | grep -i certbot || true
"#;

pub async fn inspect(state: &AppState, node: &Node, kind: &str) -> Result<Snapshot> {
    let lock = state
        .node_locks
        .lock()
        .map_err(|_| AppError::new("Node busy."))?
        .entry(node.id.clone())
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone();
    let _guard = lock
        .try_lock()
        .map_err(|_| AppError::new("A task is already running on this Node."))?;
    let task = async {
        let session = connect(state, node).await?;
        let command = match kind {
            "overview" => format!("{}\nprintf '\\n__STA__caddyStatus\\n'; systemctl is-active -- {} 2>/dev/null || true\nprintf '\\n__STA__caddyAutostart\\n'; systemctl is-enabled -- {} 2>/dev/null || true\n", INSPECT, security::shell_quote(&node.service), security::shell_quote(&node.service)),
            "config" => format!("test -f {0} && test -r {0} && head -c 1048577 -- {0}", security::shell_quote(&node.caddyfile)),
            "logs" => format!("journalctl --no-pager -n 150 -u {} 2>/dev/null", security::shell_quote(&node.service)),
            _ => return Err(AppError::new("Unknown inspection request.")),
        };
        let output = execute(&session, &command).await;
        let _ = session
            .disconnect(
                russh::Disconnect::ByApplication,
                "Inspection complete",
                "en",
            )
            .await;
        let output = output?;
        if kind == "config" && output.len() > 1048576 {
            return Err(AppError::new("Caddyfile exceeds 1 MiB editor limit."));
        }
        let sections = if kind == "overview" {
            parse_sections(&output)
        } else {
            BTreeMap::from([(kind.into(), output)])
        };
        if kind == "overview"
            && (!sections.contains_key("identity")
                || sections.get("hostname").is_none_or(|s| s.is_empty()))
        {
            return Err(AppError::coded("SSH_INVENTORY","The SSH server returned no recognizable Linux inventory. Check for a restricted account, forced command, or incompatible login shell."));
        }
        Ok(Snapshot {
            node_id: node.id.clone(),
            checked_at: chrono::Utc::now().to_rfc3339(),
            sections,
        })
    };
    tokio::time::timeout(Duration::from_secs(u64::from(node.timeout) + 45), task)
        .await
        .map_err(|_| {
            AppError::new("SSH operation timed out; remote configuration was not changed.")
        })?
}

fn parse_sections(raw: &str) -> BTreeMap<String, String> {
    raw.split("\n__STA__")
        .skip(1)
        .filter_map(|s| {
            s.split_once('\n')
                .map(|(k, v)| (k.to_string(), v.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "Read-only diagnosis of a user-selected saved Node; requires STA_DIAG_DB and STA_DIAG_NODE"]
    async fn diagnose_saved_node_read_only() {
        let path = std::env::var("STA_DIAG_DB").expect("Set STA_DIAG_DB");
        let name = std::env::var("STA_DIAG_NODE").expect("Set STA_DIAG_NODE");
        let source =
            rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                .unwrap();
        let memory = rusqlite::Connection::open_in_memory().unwrap();
        memory
            .execute_batch(include_str!("../migrations/001_initial.sql"))
            .unwrap();
        for table in ["nodes", "ssh_keys", "secrets", "known_hosts"] {
            let mut stmt = source.prepare(&format!("SELECT * FROM {table}")).unwrap();
            let count = stmt.column_count();
            let rows = stmt
                .query_map([], |r| {
                    (0..count)
                        .map(|i| r.get::<_, rusqlite::types::Value>(i))
                        .collect::<std::result::Result<Vec<_>, _>>()
                })
                .unwrap();
            let placeholders = vec!["?"; count].join(",");
            for row in rows {
                memory
                    .execute(
                        &format!("INSERT INTO {table} VALUES({placeholders})"),
                        rusqlite::params_from_iter(row.unwrap()),
                    )
                    .unwrap();
            }
        }
        let state = AppState::new(memory).unwrap();
        let node = state
            .nodes()
            .unwrap()
            .into_iter()
            .find(|n| n.name == name)
            .expect("Saved Node not found");
        match inspect(&state, &node, "overview").await {
            Ok(snapshot) => println!(
                "SSH diagnosis succeeded: {} sections read.",
                snapshot.sections.len()
            ),
            Err(error) => panic!("SSH diagnosis: {} [{}]", error.message, error.code),
        }
    }
    #[test]
    fn parses_empty_service_and_multiline_output() {
        let p = parse_sections("\n__STA__caddyVersion\n\n__STA__memory\na\nb\n");
        assert_eq!(p["caddyVersion"], "");
        assert_eq!(p["memory"], "a\nb");
    }

    #[tokio::test]
    async fn real_ssh_rejects_unknown_and_changed_keys_before_authentication() {
        use russh::server;
        use std::sync::atomic::{AtomicUsize, Ordering};
        #[derive(Clone)]
        struct Fixture(Arc<AtomicUsize>);
        impl server::Handler for Fixture {
            type Error = russh::Error;
            async fn auth_publickey(
                &mut self,
                user: &str,
                _key: server::VerifiedPublicKey<'_>,
            ) -> std::result::Result<server::Auth, Self::Error> {
                Ok(if user == "qa" {
                    server::Auth::Accept
                } else {
                    server::Auth::reject()
                })
            }
            async fn channel_open_session(
                &mut self,
                _channel: russh::Channel<server::Msg>,
                reply: server::ChannelOpenHandle,
                _session: &mut server::Session,
            ) -> std::result::Result<(), Self::Error> {
                reply.accept().await;
                Ok(())
            }
            async fn exec_request(
                &mut self,
                channel: russh::ChannelId,
                _data: &[u8],
                session: &mut server::Session,
            ) -> std::result::Result<(), Self::Error> {
                session.channel_success(channel)?;
                Ok(())
            }
            async fn channel_eof(
                &mut self,
                channel: russh::ChannelId,
                session: &mut server::Session,
            ) -> std::result::Result<(), Self::Error> {
                session.data(channel, b"fixture stdout".to_vec())?;
                session.extended_data(channel, 1, b"fixture stderr".to_vec())?;
                session.exit_status_request(channel, 17)?;
                session.close(channel)?;
                Ok(())
            }
            async fn auth_password(
                &mut self,
                user: &str,
                password: &str,
            ) -> std::result::Result<server::Auth, Self::Error> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(if user == "qa" && password == "synthetic-test-password" {
                    server::Auth::Accept
                } else {
                    server::Auth::reject()
                })
            }
        }
        let key =
            russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519)
                .unwrap();
        let fingerprint = key.public_key().fingerprint(HashAlg::Sha256).to_string();
        let config = Arc::new(server::Config {
            keys: vec![key],
            auth_rejection_time: Duration::from_millis(1),
            ..Default::default()
        });
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let auth_calls = Arc::new(AtomicUsize::new(0));
        let counter = auth_calls.clone();
        let server_task = tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let config = config.clone();
                let fixture = Fixture(counter.clone());
                tokio::spawn(async move {
                    if let Ok(session) = server::run_stream(config, stream, fixture).await {
                        let _ = session.await;
                    }
                });
            }
        });
        let state = AppState::new(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let node = Node {
            id: "qa".into(),
            name: "Loopback SSH fixture".into(),
            host: "127.0.0.1".into(),
            port,
            username: "qa".into(),
            auth: "password".into(),
            key_id: None,
            caddyfile: "/etc/caddy/Caddyfile".into(),
            service: "caddy".into(),
            description: "".into(),
            tags: "".into(),
            enabled: true,
            timeout: 5,
            updated_at: "".into(),
        };
        let credential = Credentials {
            password: "synthetic-test-password".into(),
            private_key: String::new(),
            passphrase: String::new(),
            sudo_password: String::new(),
        };
        let plain = zeroize::Zeroizing::new(serde_json::to_vec(&credential).unwrap());
        state
            .db
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO secrets VALUES('qa',?1)",
                [security::protect(&plain, false).unwrap()],
            )
            .unwrap();
        let error = connect(&state, &node).await.err().unwrap();
        assert_eq!(error.code, "HOST_KEY_REQUIRED");
        assert_eq!(auth_calls.load(Ordering::SeqCst), 0);
        state
            .db
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO known_hosts VALUES('127.0.0.1',?1,?2)",
                rusqlite::params![port, fingerprint],
            )
            .unwrap();
        let session = connect(&state, &node).await.unwrap();
        assert_eq!(auth_calls.load(Ordering::SeqCst), 1);
        let output = tokio::time::timeout(
            Duration::from_secs(3),
            run(&session, "fixture", Some(b"fixture stdin")),
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(output.stdout, "fixture stdout");
        assert_eq!(output.stderr, "fixture stderr");
        assert_eq!(output.exit, 17);
        session
            .disconnect(russh::Disconnect::ByApplication, "QA complete", "en")
            .await
            .unwrap();
        let private =
            russh::keys::PrivateKey::random(&mut rand::rng(), russh::keys::Algorithm::Ed25519)
                .unwrap()
                .encrypt(&mut rand::rng(), "fixture-passphrase")
                .unwrap();
        let private_text = private
            .to_openssh(russh::keys::ssh_key::LineEnding::LF)
            .unwrap();
        let credential = Credentials {
            password: String::new(),
            private_key: private_text.to_string(),
            passphrase: "fixture-passphrase".into(),
            sudo_password: String::new(),
        };
        let plain = zeroize::Zeroizing::new(serde_json::to_vec(&credential).unwrap());
        state
            .db
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO secrets VALUES('qa-key',?1)",
                [security::protect(&plain, false).unwrap()],
            )
            .unwrap();
        let mut key_node = node.clone();
        key_node.auth = "key".into();
        key_node.key_id = Some("qa-key".into());
        let key_session = connect(&state, &key_node).await.unwrap();
        key_session
            .disconnect(russh::Disconnect::ByApplication, "Key QA complete", "en")
            .await
            .unwrap();
        state
            .db
            .lock()
            .unwrap()
            .execute("UPDATE known_hosts SET fingerprint='SHA256:wrong'", [])
            .unwrap();
        let error = connect(&state, &node).await.err().unwrap();
        assert_eq!(error.code, "HOST_KEY_REQUIRED");
        assert_eq!(auth_calls.load(Ordering::SeqCst), 1);
        assert!(state.pending_hosts.lock().unwrap()["qa"].previous.is_some());
        server_task.abort();
    }
}
