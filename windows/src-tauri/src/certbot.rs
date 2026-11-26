use crate::{
    models::*,
    remote::Remote,
    security::shell_quote as q,
    tasks::{self, TaskInfo},
};
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Certificate {
    pub name: String,
    pub domains: Vec<String>,
    pub expiration: String,
    pub certificate_path: String,
    pub private_key_path: String,
    pub authenticator: String,
}

pub fn parse_certificates(output: &str) -> Vec<Certificate> {
    let mut certificates = Vec::new();
    let mut current: Option<Certificate> = None;
    for line in output.lines() {
        let line = line.trim();
        if let Some(name) = line.strip_prefix("Certificate Name:") {
            if let Some(c) = current.take() {
                certificates.push(c);
            }
            current = Some(Certificate {
                name: name.trim().into(),
                ..Default::default()
            });
        } else if let Some(c) = current.as_mut() {
            if let Some(value) = line.strip_prefix("Domains:") {
                c.domains = value.split_whitespace().map(str::to_string).collect();
            }
            if let Some(value) = line.strip_prefix("Expiry Date:") {
                c.expiration = value.trim().into();
            }
            if let Some(value) = line.strip_prefix("Certificate Path:") {
                c.certificate_path = value.trim().into();
            }
            if let Some(value) = line.strip_prefix("Private Key Path:") {
                c.private_key_path = value.trim().into();
            }
        }
    }
    if let Some(c) = current {
        certificates.push(c);
    }
    certificates
}
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
pub async fn list(remote: &Remote) -> Result<Vec<Certificate>> {
    let output=remote.checked("set -eu\nexport LC_ALL=C\ncommand -v certbot >/dev/null || exit 47\ncertbot certificates\n").await?;
    let mut result = parse_certificates(&output);
    for cert in &mut result {
        if !valid_name(&cert.name) {
            continue;
        }
        let conf = format!("/etc/letsencrypt/renewal/{}.conf", cert.name);
        cert.authenticator=remote.checked(&format!("sed -n 's/^[[:space:]]*authenticator[[:space:]]*=[[:space:]]*//p' {} 2>/dev/null || true\n",q(&conf))).await?.trim().into();
    }
    Ok(result)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Renewal {
    pub certificate: Option<String>,
    pub mode: String,
    pub force: bool,
    pub dry_run: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub name: String,
    pub domains: Vec<String>,
    pub email: String,
    pub challenge: String,
    pub webroot: Option<String>,
    #[serde(default)]
    pub cloudflare_token: zeroize::Zeroizing<String>,
    #[serde(default = "default_propagation")]
    pub propagation_seconds: u32,
}
fn default_propagation() -> u32 {
    30
}

pub async fn renew(remote: &Remote, node: &Node, request: &Renewal) -> Result<TaskInfo> {
    if !["smart", "stop", "nostop"].contains(&request.mode.as_str()) {
        return Err(AppError::new("Unknown renewal mode."));
    }
    if request.force && request.dry_run {
        return Err(AppError::new("Force Renew and Dry Run cannot be combined."));
    }
    let certificates = list(remote).await?;
    if let Some(name) = &request.certificate {
        if !valid_name(name) || !certificates.iter().any(|c| &c.name == name) {
            return Err(AppError::new("Certificate does not exist on this Node."));
        }
    }
    if certificates.is_empty() {
        return Err(AppError::new("No Certbot certificates exist on this Node."));
    }
    let selected = certificates
        .iter()
        .filter(|c| {
            request
                .certificate
                .as_ref()
                .is_none_or(|name| &c.name == name)
        })
        .collect::<Vec<_>>();
    let mut commands = Vec::new();
    for cert in selected {
        if request.mode == "smart" && cert.authenticator.is_empty() {
            return Err(AppError::new("Cannot determine the renewal challenge. Review the renewal config or explicitly choose Stop / Without Stopping Caddy."));
        }
        let stop =
            request.mode == "stop" || request.mode == "smart" && cert.authenticator == "standalone";
        let flags = format!(
            "{}{}",
            if request.force {
                " --force-renewal"
            } else {
                ""
            },
            if request.dry_run { " --dry-run" } else { "" }
        );
        commands.push((
            cert.name.clone(),
            format!(
                "certbot renew --non-interactive --cert-name {}{flags}",
                q(&cert.name)
            ),
            stop,
        ));
    }
    launch(remote, node, commands, request.dry_run, "renew").await
}

pub async fn issue(remote: &Remote, node: &Node, request: &Issue) -> Result<TaskInfo> {
    remote.checked("certbot --version\n").await?;
    if !valid_name(&request.name)
        || request.domains.is_empty()
        || request.domains.len() > 50
        || request.domains.iter().any(|d| {
            !crate::caddy_parser::valid_domain(d)
                || d.contains('*') && request.challenge != "dns-cloudflare"
        })
    {
        return Err(AppError::new("Enter a valid certificate name and non-wildcard domains. Wildcards require an existing DNS-01 renewal configuration."));
    }
    if request.email.len() > 254
        || !request.email.contains('@')
        || request
            .email
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(AppError::new("Enter a valid ACME contact email."));
    }
    if list(remote).await?.iter().any(|c| c.name == request.name) {
        return Err(AppError::new(
            "Certificate name already exists. Use Renew instead.",
        ));
    }
    let challenge = match request.challenge.as_str() {
        "standalone" => "--standalone".into(),
        "webroot" => {
            let path = request.webroot.as_deref().unwrap_or("");
            if !path.starts_with('/')
                || path.split('/').any(|s| s == "..")
                || path.chars().any(char::is_control)
            {
                return Err(AppError::new("Provide a valid absolute Webroot path."));
            }
            format!("--webroot --webroot-path {}", q(path))
        }
        "dns-cloudflare" => {
            validate_cf_token(&request.cloudflare_token, request.propagation_seconds)?;
            let plugins = remote.checked("certbot plugins --text\n").await?;
            if !plugins.contains("dns-cloudflare") {
                return Err(AppError::new("Install python3-certbot-dns-cloudflare from Package Manager before DNS-01 issuance."));
            }
            format!("--dns-cloudflare --dns-cloudflare-credentials {} --dns-cloudflare-propagation-seconds {}",q(&format!("/run/sta-cloudflare/{}.ini",request.name)),request.propagation_seconds)
        }
        _ => {
            return Err(AppError::new(
                "Choose Standalone, Webroot or DNS-01 Cloudflare.",
            ))
        }
    };
    let domains = request
        .domains
        .iter()
        .map(|d| format!(" -d {}", q(d)))
        .collect::<String>();
    let command=format!("certbot certonly --non-interactive --agree-tos --email {} --cert-name {} {challenge}{domains}",q(&request.email),q(&request.name));
    let mut scripts = build_scripts(
        node,
        vec![(
            request.name.clone(),
            command,
            request.challenge == "standalone",
        )],
        false,
        "issue",
    )?;
    if request.challenge == "dns-cloudflare" {
        let path = format!("/run/sta-cloudflare/{}.ini", request.name);
        let token = zeroize::Zeroizing::new(format!(
            "dns_cloudflare_api_token = {}\n",
            request.cloudflare_token.as_str()
        ));
        let setup = zeroize::Zeroizing::new(cloudflare_setup(&path, &token));
        // Encrypt from the SSH stdin stream; do not leave the token in a task script.
        scripts.extra.push_str(&format!(
            "exec 8>{}/operation.lock\nflock -n 8 || exit 43\n{}\nflock -u 8\n",
            tasks::ROOT,
            setup.as_str()
        ));
        scripts.body = scripts.body.replacen(
            "command -v certbot >/dev/null || exit 47",
            "command -v certbot >/dev/null || exit 47\n/bin/sh /etc/letsencrypt/renewal-hooks/pre/00-sta-cloudflare-decrypt",
            1,
        );
        scripts
            .recovery
            .push_str(&format!("rm -f -- {}\n", q(&path)));
    }
    scripts.recovery.push_str("rm -f -- \"$TASK/run.sh\"\n");
    let result = tasks::launch(
        remote,
        &scripts.info,
        &scripts.body,
        &scripts.recovery,
        &scripts.extra,
    )
    .await;
    zeroize::Zeroize::zeroize(&mut scripts.body);
    zeroize::Zeroize::zeroize(&mut scripts.extra);
    result
}
pub(crate) fn cloudflare_setup(path: &str, credentials: &str) -> String {
    let base = "/etc/letsencrypt/sta-cloudflare";
    let filename = path.rsplit('/').next().unwrap();
    let encrypted = format!("{base}/{filename}.enc");
    let pre = format!(
        r#"#!/bin/sh
set -eu
umask 077
case "$(stat -f -c %T /run)" in tmpfs|ramfs) :;; *) echo '/run must be a volatile filesystem for DNS credentials' >&2; exit 1;; esac
mkdir -p /run/sta-cloudflare
chmod 700 /run/sta-cloudflare
for encrypted in {base}/*.ini.enc; do
  test -f "$encrypted" || continue
  target=/run/sta-cloudflare/$(basename "${{encrypted%.enc}}")
  openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass file:{base}/credentials.key -in "$encrypted" -out "$target.tmp"
  chmod 600 "$target.tmp"
  mv -f "$target.tmp" "$target"
done
"#
    );
    let post = format!(
        r#"#!/bin/sh
set -eu
for encrypted in {base}/*.ini.enc; do
  test -f "$encrypted" || continue
  target=/run/sta-cloudflare/$(basename "${{encrypted%.enc}}")
  rm -f -- "$target" "$target.tmp"
done
"#
    );
    let pre_path = "/etc/letsencrypt/renewal-hooks/pre/00-sta-cloudflare-decrypt";
    let post_path = "/etc/letsencrypt/renewal-hooks/post/zz-sta-cloudflare-cleanup";
    format!("mkdir -p {base} /etc/letsencrypt/renewal-hooks/pre /etc/letsencrypt/renewal-hooks/post\nchmod 700 {base}\nif test ! -f {base}/credentials.key; then openssl rand -hex 32 > {base}/credentials.key.tmp; chmod 600 {base}/credentials.key.tmp; mv {base}/credentials.key.tmp {base}/credentials.key; fi\nchmod 600 {base}/credentials.key\nprintf '%s' '{}' | base64 -d | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass file:{base}/credentials.key -out {}\nactual=$(openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass file:{base}/credentials.key -in {} | sha256sum | cut -d ' ' -f1)\ntest \"$actual\" = '{}' || exit 48\nchmod 600 {}\nmv -f {} {}\n{}{}chmod 700 {} {}\n",crate::configuration::encode(credentials),q(&format!("{encrypted}.pending")),q(&format!("{encrypted}.pending")),crate::configuration::digest(credentials),q(&format!("{encrypted}.pending")),q(&format!("{encrypted}.pending")),q(&encrypted),tasks::write_file(pre_path,&pre),tasks::write_file(post_path,&post),q(pre_path),q(post_path))
}
pub fn validate_cf_token(token: &str, seconds: u32) -> Result<()> {
    if token.len() < 20
        || token.len() > 256
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        || !(10..=600).contains(&seconds)
    {
        return Err(AppError::new(
            "Enter a valid Cloudflare API Token and propagation delay 10–600 seconds.",
        ));
    }
    Ok(())
}

async fn launch(
    remote: &Remote,
    node: &Node,
    commands: Vec<(String, String, bool)>,
    dry_run: bool,
    kind: &str,
) -> Result<TaskInfo> {
    let scripts = build_scripts(node, commands, dry_run, kind)?;
    tasks::launch(
        remote,
        &scripts.info,
        &scripts.body,
        &scripts.recovery,
        &scripts.extra,
    )
    .await
}
pub(crate) fn build_scripts(
    node: &Node,
    commands: Vec<(String, String, bool)>,
    dry_run: bool,
    kind: &str,
) -> Result<tasks::TaskScripts> {
    let info = TaskInfo {
        id: uuid::Uuid::new_v4().to_string(),
        kind: format!("certbot.{kind}"),
        summary: format!(
            "Certbot {kind} · {} certificate(s){}",
            commands.len(),
            if dry_run { " · dry run" } else { "" }
        ),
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
    let recovery = format!(
        r#"{header}
if test -f "$TASK/initial-active" && test -f "$TASK/stopped-by-task"; then
    if ! systemctl is-active --quiet -- "$SERVICE"; then
        printf starting_caddy > "$TASK/status"
        if ! caddy validate --config "$MAIN" --adapter caddyfile || ! systemctl start -- "$SERVICE" || ! systemctl is-active --quiet -- "$SERVICE"; then
            printf critical > "$TASK/status"; touch "$TASK/recovery-failed"; exit 1
        fi
    fi
fi
if test -f "$TASK/reload-failed" && test -f "$TASK/initial-active"; then
    if ! caddy validate --config "$MAIN" --adapter caddyfile || ! systemctl reload -- "$SERVICE"; then printf critical > "$TASK/status"; exit 1; fi
    rm -f "$TASK/reload-failed"
fi
if test -f "$TASK/recovery-failed"; then rm -f "$TASK/recovery-failed"; printf recovered > "$TASK/status"; fi
if test "${{1:-}}" != hook; then
    if test ! -f "$TASK/committed" && test "$(cat "$TASK/status")" != recovered; then printf failed > "$TASK/status"; fi
    rm -f -- /etc/letsencrypt/renewal-hooks/pre/sta-proxy-@ID@ /etc/letsencrypt/renewal-hooks/post/sta-proxy-@ID@ /etc/letsencrypt/renewal-hooks/deploy/sta-proxy-@ID@
fi
"#
    );
    let recovery = recovery.replace("@ID@", &info.id);
    let pre = format!(
        r#"{header}
if test -f "$TASK/initial-active"; then
    if ! caddy validate --config "$MAIN" --adapter caddyfile; then touch "$TASK/pre-failed"; exit 1; fi
    touch "$TASK/stopped-by-task"
    if systemctl is-active --quiet -- "$SERVICE"; then
        printf stopping_caddy > "$TASK/status"
        if ! systemctl stop -- "$SERVICE"; then touch "$TASK/pre-failed"; exit 1; fi
    fi
    if systemctl is-active --quiet -- "$SERVICE"; then touch "$TASK/pre-failed"; exit 1; fi
fi
if test -n "$(ss -H -ltn 'sport = :80')"; then echo 'Port 80 is still occupied'; touch "$TASK/pre-failed"; exit 1; fi
"#
    );
    let post = format!("{header}\n/bin/sh \"$TASK/recover.sh\" hook\n");
    let deploy = format!(
        r#"{header}
if test -f "$TASK/initial-active" && systemctl is-active --quiet -- "$SERVICE"; then
    if ! caddy validate --config "$MAIN" --adapter caddyfile || ! systemctl reload -- "$SERVICE"; then touch "$TASK/reload-failed"; exit 1; fi
fi
"#
    );
    let mut extra = tasks::write_file(&format!("{dir}/pre.sh"), &pre);
    extra.push_str(&tasks::write_file(&format!("{dir}/post.sh"), &post));
    extra.push_str(&tasks::write_file(&format!("{dir}/deploy.sh"), &deploy));
    extra.push_str("mkdir -p /etc/letsencrypt/renewal-hooks/pre /etc/letsencrypt/renewal-hooks/post /etc/letsencrypt/renewal-hooks/deploy\n");
    for hook in ["pre", "post", "deploy"] {
        let stop_guard = if hook == "pre" {
            "test \"${STA_PROXY_STOP:-0}\" = 1 || exit 0\n"
        } else {
            ""
        };
        let wrapper=format!("#!/bin/sh\ntest \"${{STA_PROXY_TASK:-}}\" = {} || exit 0\n{stop_guard}exec /bin/sh {}\n",q(&dir),q(&format!("{dir}/{hook}.sh")));
        let hook_path = format!(
            "/etc/letsencrypt/renewal-hooks/{hook}/sta-proxy-{}",
            info.id
        );
        extra.push_str(&tasks::write_file(&hook_path, &wrapper));
        extra.push_str(&format!("chmod 700 {}\n", q(&hook_path)));
    }
    let mut body = format!(
        r#"{header}
exec 9>{root}/operation.lock
if ! flock -n 9; then printf busy > "$TASK/status"; touch "$TASK/committed"; exit 43; fi
export STA_PROXY_TASK="$TASK"
printf running > "$TASK/status"
trap '/bin/sh "$TASK/recover.sh"' EXIT
trap 'exit 130' HUP INT TERM
command -v certbot >/dev/null || exit 47
command -v openssl >/dev/null || exit 47
command -v ss >/dev/null || exit 47
if systemctl is-active --quiet -- "$SERVICE"; then touch "$TASK/initial-active"; fi
changed=0
failed=0
total=0
fingerprint() {{
    test -f "$1" && openssl x509 -in "$1" -noout -fingerprint -sha256 2>/dev/null || true
}}
"#,
        root = tasks::ROOT
    );
    for (name, command, stop) in commands {
        let cert = format!("/etc/letsencrypt/live/{name}/cert.pem");
        let stop_flag = if stop { "1" } else { "0" };
        if kind == "issue" && stop {
            // Before Certbot 3.2 directory hooks do not run for certonly. An issuance
            // always attempts ACME, so invoke our pre-step directly without persisting
            // CLI hook paths into the certificate's future renewal configuration.
            body.push_str("/bin/sh \"$TASK/pre.sh\"\n");
        }
        body.push_str(&format!("echo {}\nbefore=$(fingerprint {})\nrm -f \"$TASK/pre-failed\"\nprintf renewing_ssl > \"$TASK/status\"\nrc=0\nSTA_PROXY_STOP={stop_flag} {command} || rc=$?\nafter=$(fingerprint {})\ntotal=$((total+1))\nif test \"$before\" != \"$after\" && test -n \"$after\"; then changed=$((changed+1)); fi\nif test \"$rc\" != 0 || test -z \"$after\" || test -f \"$TASK/pre-failed\"; then failed=$((failed+1)); fi\nprintf '%s|%s|%s|%s\\n' {} \"$rc\" \"$before\" \"$after\" >> \"$TASK/renewal-history\"\n/bin/sh \"$TASK/recover.sh\" hook || exit 1\ntest ! -f \"$TASK/recovery-failed\" || exit 1\n",q(&format!("Certificate: {name}")),q(&cert),q(&cert),q(&name)));
    }
    body.push_str("if test -f \"$TASK/recovery-failed\" || test -f \"$TASK/reload-failed\"; then printf critical > \"$TASK/status\"; touch \"$TASK/committed\"; exit 1; fi\n");
    if dry_run {
        body.push_str(
            "if test \"$failed\" = 0; then result=dry_run_succeeded; else result=failed; fi\n",
        );
    } else {
        body.push_str("if test \"$failed\" != 0; then if test \"$changed\" != 0; then result=partial; else result=failed; fi; elif test \"$changed\" != 0; then result=succeeded; else result=no_change; fi\n");
    }
    body.push_str("printf 'Checked: %s; Changed certificates: %s; Failures: %s\\n' \"$total\" \"$changed\" \"$failed\"\nprintf '%s' \"$result\" > \"$TASK/status\"\ntouch \"$TASK/committed\"\n");
    Ok(tasks::TaskScripts {
        info,
        body,
        recovery,
        extra,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloudflare_token_and_propagation_are_validated() {
        assert!(validate_cf_token("fixture_token_abcdefghijklmnop", 30).is_ok());
        assert!(validate_cf_token("token\nother_key=secret", 30).is_err());
        assert!(validate_cf_token("fixture_token_abcdefghijklmnop", 0).is_err());
    }
    #[test]
    fn parses_real_certbot_list_shape() {
        let c=parse_certificates("Found the following certs:\n  Certificate Name: portal.test\n    Domains: portal.test www.portal.test\n    Expiry Date: 2027-01-01 00:00:00+00:00 (VALID: 40 days)\n    Certificate Path: /etc/letsencrypt/live/portal.test/fullchain.pem\n    Private Key Path: /etc/letsencrypt/live/portal.test/privkey.pem\n");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].domains.len(), 2);
        assert!(!valid_name("x;reboot"));
    }
}
