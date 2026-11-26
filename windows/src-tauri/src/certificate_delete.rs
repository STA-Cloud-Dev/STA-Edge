use crate::{
    certbot,
    models::*,
    remote::Remote,
    security::shell_quote as q,
    tasks::{self, TaskInfo, TaskScripts},
};

pub async fn delete(remote: &Remote, node: &Node, name: &str) -> Result<TaskInfo> {
    if !certbot::valid_name(name) || !certbot::list(remote).await?.iter().any(|c| c.name == name) {
        return Err(AppError::new("Certificate does not exist on this Node."));
    }
    let scripts = scripts(node, name)?;
    tasks::launch(
        remote,
        &scripts.info,
        &scripts.body,
        &scripts.recovery,
        &scripts.extra,
    )
    .await
}

pub(crate) fn scripts(node: &Node, name: &str) -> Result<TaskScripts> {
    if !certbot::valid_name(name) {
        return Err(AppError::new("Invalid certificate name."));
    }
    let info = TaskInfo {
        id: uuid::Uuid::new_v4().to_string(),
        kind: "certbot.delete".into(),
        summary: format!("Delete Certbot certificate · {name}"),
        created_at: chrono::Utc::now().to_rfc3339(),
        service: node.service.clone(),
        caddyfile: node.caddyfile.clone(),
    };
    let header = format!("#!/bin/sh\nset -eu\numask 077\nTASK={}\nSERVICE={}\nMAIN={}\nNAME={}\nLE=/etc/letsencrypt\nexport TASK NAME LE\n", q(&format!("{}/tasks/{}", tasks::ROOT, info.id)), q(&node.service), q(&node.caddyfile), q(name));
    let recovery = format!(
        r#"{header}
test ! -f "$TASK/committed" || exit 0
if test -f "$TASK/delete-started"; then
    if ! bash -o pipefail -c 'openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass "file:$TASK/backup.key" -in "$TASK/certificate.tar.enc" | tar -C "$LE" -xf -'; then
        printf critical > "$TASK/status"; exit 1
    fi
fi
if test -f "$TASK/initial-active" && test -f "$TASK/stopped-by-task"; then
    if ! systemctl is-active --quiet -- "$SERVICE"; then
        if ! caddy validate --config "$MAIN" --adapter caddyfile || ! systemctl start -- "$SERVICE" || ! systemctl is-active --quiet -- "$SERVICE"; then
            printf critical > "$TASK/status"; exit 1
        fi
    fi
fi
printf failed > "$TASK/status"
"#
    );
    let body = format!(
        r#"{header}
exec 9>{root}/operation.lock
flock -n 9 || {{ printf failed > "$TASK/status"; exit 43; }}
trap '/bin/sh "$TASK/recover.sh"' EXIT
trap 'exit 1' HUP INT TERM
for tool in bash certbot caddy tar openssl; do command -v "$tool" >/dev/null || exit 47; done
test -d "$LE/live/$NAME" && test ! -L "$LE/live/$NAME"
test -d "$LE/archive/$NAME" && test ! -L "$LE/archive/$NAME"
test -f "$LE/renewal/$NAME.conf"
caddy validate --config "$MAIN" --adapter caddyfile
caddy adapt --config "$MAIN" --adapter caddyfile > "$TASK/caddy.json"
reference_status=0
grep -F -e "$LE/live/$NAME/" -e "$LE/archive/$NAME/" "$TASK/caddy.json" || reference_status=$?
if test "$reference_status" = 0; then
    echo 'Certificate is referenced by Caddy. Remove its TLS references in Domain/Caddyfile before deleting.' >&2
    exit 48
fi
test "$reference_status" = 1 || exit "$reference_status"
printf backing_up > "$TASK/status"
openssl rand -hex 32 > "$TASK/backup.key"
bash -o pipefail -c 'tar -C "$LE" -cf - -- "live/$NAME" "archive/$NAME" "renewal/$NAME.conf" | openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass "file:$TASK/backup.key" -out "$TASK/certificate.tar.enc"'
bash -o pipefail -c 'openssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass "file:$TASK/backup.key" -in "$TASK/certificate.tar.enc" | tar -C "$LE" -df -'
if systemctl is-active --quiet -- "$SERVICE"; then
    touch "$TASK/initial-active" "$TASK/stopped-by-task"
    printf stopping_caddy > "$TASK/status"
    systemctl stop -- "$SERVICE"
    if systemctl is-active --quiet -- "$SERVICE"; then exit 49; fi
fi
touch "$TASK/delete-started"
printf deleting_certificate > "$TASK/status"
certbot delete --non-interactive --cert-name "$NAME"
test ! -e "$LE/live/$NAME" && test ! -e "$LE/archive/$NAME" && test ! -e "$LE/renewal/$NAME.conf"
caddy validate --config "$MAIN" --adapter caddyfile
if test -f "$TASK/initial-active"; then
    printf starting_caddy > "$TASK/status"
    systemctl start -- "$SERVICE"
    systemctl is-active --quiet -- "$SERVICE"
fi
touch "$TASK/committed"
printf succeeded > "$TASK/status"
echo 'Certificate deleted. Encrypted recovery backup is retained in the task directory.'
"#,
        root = tasks::ROOT
    );
    Ok(TaskScripts {
        info,
        body,
        recovery,
        extra: String::new(),
    })
}
