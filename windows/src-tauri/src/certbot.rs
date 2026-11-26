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
    let version = remote.checked("certbot --version\n").await?;
    let version = version
        .split_whitespace()
        .find_map(|s| semver::Version::parse(s).ok())
        .ok_or_else(|| AppError::new("Cannot determine Certbot version."))?;
    if version < semver::Version::new(3, 2, 0) {
        return Err(AppError::new("Safe issuance without persisting temporary hooks requires Certbot 3.2+. Existing certificates can still be renewed."));
    }
    if !valid_name(&request.name)
        || request.domains.is_empty()
        || request.domains.len() > 50
        || request
            .domains
            .iter()
            .any(|d| !crate::caddy_parser::valid_domain(d) || d.contains('*'))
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
    let challenge=match request.challenge.as_str(){"standalone"=>"--standalone".into(),"webroot"=>{let path=request.webroot.as_deref().unwrap_or("");if !path.starts_with('/')||path.split('/').any(|s|s=="..")||path.chars().any(char::is_control){return Err(AppError::new("Provide a valid absolute Webroot path."));}format!("--webroot --webroot-path {}",q(path))},_=>return Err(AppError::new("Use Standalone or Webroot. Existing DNS-01 certificates can be renewed using their installed provider plugin."))};
    let domains = request
        .domains
        .iter()
        .map(|d| format!(" -d {}", q(d)))
        .collect::<String>();
    let command=format!("certbot certonly --non-interactive --agree-tos --email {} --cert-name {} {challenge}{domains}",q(&request.email),q(&request.name));
    launch(
        remote,
        node,
        vec![(
            request.name.clone(),
            command,
            request.challenge == "standalone",
        )],
        false,
        "issue",
    )
    .await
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
    fn parses_real_certbot_list_shape() {
        let c=parse_certificates("Found the following certs:\n  Certificate Name: portal.test\n    Domains: portal.test www.portal.test\n    Expiry Date: 2027-01-01 00:00:00+00:00 (VALID: 40 days)\n    Certificate Path: /etc/letsencrypt/live/portal.test/fullchain.pem\n    Private Key Path: /etc/letsencrypt/live/portal.test/privkey.pem\n");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].domains.len(), 2);
        assert!(!valid_name("x;reboot"));
    }
}
