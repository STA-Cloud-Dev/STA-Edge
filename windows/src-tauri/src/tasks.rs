use crate::{
    configuration::{self, ConfigGraph, Plan},
    database::AppState,
    models::*,
    remote::Remote,
    security::shell_quote as q,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub const ROOT: &str = "/var/lib/sta-proxy-manager";

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInfo {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub created_at: String,
    pub service: String,
    pub caddyfile: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskView {
    pub info: TaskInfo,
    pub status: String,
    pub log: Option<String>,
}
pub struct TaskScripts {
    pub info: TaskInfo,
    pub body: String,
    pub recovery: String,
    pub extra: String,
}

pub fn valid_id(id: &str) -> Result<()> {
    uuid::Uuid::parse_str(id)
        .map(|_| ())
        .map_err(|_| AppError::new("Invalid task/backup ID."))
}
fn info(node: &Node, kind: &str, summary: &str) -> TaskInfo {
    TaskInfo {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.into(),
        summary: summary.into(),
        created_at: chrono::Utc::now().to_rfc3339(),
        service: node.service.clone(),
        caddyfile: node.caddyfile.clone(),
    }
}
pub fn write_file(path: &str, text: &str) -> String {
    format!(
        "printf '%s' '{}' | base64 -d > {}\n",
        configuration::encode(text),
        q(path)
    )
}
fn sibling_temp(path: &str, id: &str, kind: &str) -> String {
    let (dir, name) = path.rsplit_once('/').unwrap();
    format!("{dir}/.sta-{kind}-{id}-{name}")
}
pub fn status(value: &str) -> String {
    format!(
        "printf '%s' '{}' > \"$TASK/status.tmp\"; mv \"$TASK/status.tmp\" \"$TASK/status\"\n",
        value
    )
}

const PRELUDE: &str = r#"set -eu
umask 077
command -v systemd-run >/dev/null || exit 44
test -d /run/systemd/system || exit 44
for tool in flock base64 sha256sum openssl; do command -v "$tool" >/dev/null || exit 47; done
test "$(id -u)" = 0 || exit 46
mkdir -p /var/lib/sta-proxy-manager/tasks /var/lib/sta-proxy-manager/backups
chmod 700 /var/lib/sta-proxy-manager /var/lib/sta-proxy-manager/tasks /var/lib/sta-proxy-manager/backups
"#;

pub async fn launch(
    remote: &Remote,
    info: &TaskInfo,
    body: &str,
    recovery: &str,
    extra: &str,
) -> Result<TaskInfo> {
    remote
        .checked(&launch_script(info, body, recovery, extra)?)
        .await?;
    Ok(info.clone())
}
pub(crate) fn launch_script(
    info: &TaskInfo,
    body: &str,
    recovery: &str,
    extra: &str,
) -> Result<String> {
    let directory = format!("{ROOT}/tasks/{}", info.id);
    let unit = format!("sta-proxy-{}", info.id);
    let mut install = String::from(PRELUDE);
    install.push_str(&format!("mkdir {}\n", q(&directory)));
    install.push_str(&write_file(
        &format!("{directory}/info.json"),
        &serde_json::to_string(info).map_err(|_| AppError::new("Cannot encode remote task."))?,
    ));
    install.push_str(&write_file(&format!("{directory}/run.sh"), body));
    install.push_str(&write_file(&format!("{directory}/recover.sh"), recovery));
    install.push_str(extra);
    install.push_str(&format!("printf '%s' pending > {directory}/status\nchmod 700 {directory}/*.sh\nsystemd-run --quiet --unit={unit} --property=Type=oneshot --property=TimeoutStartSec=45min --property=KillMode=control-group --property='ExecStopPost=/bin/sh {directory}/recover.sh' --property='StandardOutput=append:{directory}/task.log' --property='StandardError=append:{directory}/task.log' /bin/sh {directory}/run.sh\n"));
    Ok(install)
}

fn common(info: &TaskInfo) -> String {
    let directory = format!("{ROOT}/tasks/{}", info.id);
    format!("#!/bin/sh\nset -eu\numask 077\nTASK={}\nSERVICE={}\nMAIN={}\nexec 9>{ROOT}/operation.lock\nif ! flock -n 9; then {}exit 43; fi\n{}\n",q(&directory),q(&info.service),q(&info.caddyfile),status("busy"),status("running"))
}

pub async fn apply(remote: &Remote, plan: &Plan, mode: &str) -> Result<TaskInfo> {
    let scripts = build_apply(plan, mode)?;
    launch(
        remote,
        &scripts.info,
        &scripts.body,
        &scripts.recovery,
        &scripts.extra,
    )
    .await
}
pub fn build_apply(plan: &Plan, mode: &str) -> Result<TaskScripts> {
    if !["save", "reload", "restart"].contains(&mode) {
        return Err(AppError::new("Unknown apply mode."));
    }
    let info = info(
        &plan.node,
        "configuration",
        &format!("{} · {mode}", plan.summary),
    );
    let dir = format!("{ROOT}/tasks/{}", info.id);
    let backup = format!("{ROOT}/backups/{}", info.id);
    let mut recovery = format!(
        "#!/bin/sh\nset -eu\nTASK={}\nSERVICE={}\nMAIN={}\n",
        q(&dir),
        q(&info.service),
        q(&info.caddyfile)
    );
    recovery.push_str("cleanup() {\nrm -rf -- \"$TASK/stage\"\nrm -f -- \"$TASK/backup.json\" \"$TASK/backup-check.json\" \"$TASK/run.sh\"\nif test -f \"$TASK/committed\" || test -f \"$TASK/recovered\" || test ! -f \"$TASK/applied\"; then rm -rf -- \"$TASK/rollback\"; fi\n");
    for path in plan.changes.keys() {
        recovery.push_str(&format!(
            "rm -f -- {}\n",
            q(&sibling_temp(path, &info.id, "pending"))
        ));
    }
    recovery.push_str("}\ntrap cleanup EXIT\ntest -f \"$TASK/committed\" && exit 0\ntest -f \"$TASK/recovered\" && exit 0\ntest -f \"$TASK/applied\" || { test -f \"$TASK/status\" && test \"$(cat \"$TASK/status\")\" = busy && exit 0; printf failed > \"$TASK/status\"; exit 0; }\nfailed=0\n");
    for path in plan.changes.keys() {
        let relative = path.strip_prefix(&format!("{}/", plan.graph.root)).unwrap();
        recovery.push_str(&format!(
            "cp -p -- {} {} && mv -f -- {} {} || failed=1\n",
            q(&format!("{dir}/rollback/{relative}")),
            q(&sibling_temp(path, &info.id, "restore")),
            q(&sibling_temp(path, &info.id, "restore")),
            q(path)
        ));
    }
    recovery.push_str("if ! caddy validate --config \"$MAIN\" --adapter caddyfile; then failed=1; fi\nif test -f \"$TASK/initial-active\" && test \"$failed\" = 0; then if systemctl is-active --quiet -- \"$SERVICE\"; then systemctl reload -- \"$SERVICE\" || failed=1; else systemctl start -- \"$SERVICE\" || failed=1; fi; systemctl is-active --quiet -- \"$SERVICE\" || failed=1; fi\nif test \"$failed\" = 0; then touch \"$TASK/recovered\"; printf rolled_back > \"$TASK/status\"; else printf critical > \"$TASK/status\"; fi\n");
    let mut script = common(&info);
    script.push_str("trap '/bin/sh \"$TASK/recover.sh\"' EXIT\ntrap 'exit 130' HUP INT TERM\n");
    script.push_str(&configuration::checksum_guard(&plan.graph));
    script.push_str(
        "if systemctl is-active --quiet -- \"$SERVICE\"; then touch \"$TASK/initial-active\"; fi\n",
    );
    if mode == "reload" {
        script.push_str("test -f \"$TASK/initial-active\" || { echo 'Caddy is stopped. Choose Save or explicitly Start/Restart it.'; exit 1; }\n");
    }
    let (stage, main) =
        configuration::staging(&plan.graph, &plan.changes, &format!("{dir}/stage"))?;
    script.push_str(&status("validating"));
    script.push_str(&stage);
    script.push_str(&format!(
        "caddy validate --config {} --adapter caddyfile || exit 42\n",
        q(&main)
    ));
    script.push_str(&format!("mkdir -p {}\ntest -f {ROOT}/backup.key || openssl rand -hex 32 > {ROOT}/backup.key\nchmod 600 {ROOT}/backup.key\n",q(&backup)));
    script.push_str(&status("backing_up"));
    let manifest =
        serde_json::to_string(&plan.graph).map_err(|_| AppError::new("Cannot encode backup."))?;
    script.push_str(&write_file(&format!("{dir}/backup.json"), &manifest));
    script.push_str(&format!("openssl enc -aes-256-cbc -pbkdf2 -iter 200000 -salt -pass file:{ROOT}/backup.key -in {dir}/backup.json -out {backup}/graph.enc\n"));
    script.push_str(&format!("test -s {backup}/graph.enc || exit 48\nopenssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass file:{ROOT}/backup.key -in {backup}/graph.enc -out {dir}/backup-check.json || exit 48\nif ! cmp -s {dir}/backup.json {dir}/backup-check.json; then exit 48; fi\nrm -f -- {dir}/backup-check.json\n"));
    let backup_info = serde_json::json!({"id":info.id,"createdAt":info.created_at,"summary":plan.summary,"main":plan.graph.main,"checksum":configuration::digest(&manifest)});
    script.push_str(&write_file(
        &format!("{backup}/info.json"),
        &backup_info.to_string(),
    ));
    for (path, new) in &plan.changes {
        let relative = path.strip_prefix(&format!("{}/", plan.graph.root)).unwrap();
        let original = format!("{dir}/rollback/{relative}");
        let parent = original.rsplit_once('/').unwrap().0;
        script.push_str(&format!(
            "test -f {0} && test ! -L {0} || exit 45\nmkdir -p {1}\ncp -p -- {0} {2}\n",
            q(path),
            q(parent),
            q(&original)
        ));
        let temp = sibling_temp(path, &info.id, "pending");
        script.push_str(&format!("cp -p -- {} {}\n", q(path), q(&temp)));
        script.push_str(&write_file(&temp, new));
    }
    script.push_str(&configuration::checksum_guard(&plan.graph));
    script.push_str("touch \"$TASK/applied\"\n");
    script.push_str(&status("applying"));
    for path in plan.changes.keys() {
        script.push_str(&format!(
            "mv -f -- {} {}\n",
            q(&sibling_temp(path, &info.id, "pending")),
            q(path)
        ));
    }
    script.push_str("caddy validate --config \"$MAIN\" --adapter caddyfile || exit 42\n");
    if mode != "save" {
        script.push_str(&status(if mode == "reload" {
            "reloading"
        } else {
            "restarting"
        }));
        script.push_str(&format!(
            "systemctl {mode} -- \"$SERVICE\"\nsystemctl is-active --quiet -- \"$SERVICE\"\n"
        ));
    }
    script.push_str("touch \"$TASK/committed\"\n");
    script.push_str(&status("succeeded"));
    script.push_str("rm -rf -- \"$TASK/stage\" \"$TASK/rollback\"\nrm -f -- \"$TASK/backup.json\" \"$TASK/backup-check.json\" \"$TASK/run.sh\"\n");
    Ok(TaskScripts {
        info,
        body: script,
        recovery,
        extra: String::new(),
    })
}

pub async fn service(remote: &Remote, node: &Node, action: &str) -> Result<TaskInfo> {
    if ![
        "start", "stop", "restart", "reload", "enable", "disable", "validate",
    ]
    .contains(&action)
    {
        return Err(AppError::new("Unsupported service action."));
    }
    let info = info(node, "service", &format!("Caddy {action}"));
    let dir = format!("{ROOT}/tasks/{}", info.id);
    let recovery = format!(
        "#!/bin/sh\nTASK={}\nif test ! -f \"$TASK/committed\"; then case \"$(cat \"$TASK/status\" 2>/dev/null)\" in pending|running) printf failed > \"$TASK/status\";; esac; fi\n",
        q(&dir)
    );
    let mut script = common(&info);
    script.push_str("trap '/bin/sh \"$TASK/recover.sh\"' EXIT\n");
    if ["start", "restart", "reload", "validate"].contains(&action) {
        script.push_str("caddy validate --config \"$MAIN\" --adapter caddyfile || exit 42\n");
    }
    if action != "validate" {
        script.push_str(&format!("systemctl {action} -- \"$SERVICE\"\n"));
    }
    if ["start", "restart", "reload"].contains(&action) {
        script.push_str("systemctl is-active --quiet -- \"$SERVICE\"\n");
    }
    if action == "stop" {
        script.push_str("if systemctl is-active --quiet -- \"$SERVICE\"; then exit 1; fi\n");
    }
    script.push_str("touch \"$TASK/committed\"\n");
    script.push_str(&status("succeeded"));
    launch(remote, &info, &script, &recovery, "").await
}

pub async fn list(remote: &Remote, id: Option<&str>) -> Result<Vec<TaskView>> {
    let selection = if let Some(id) = id {
        valid_id(id)?;
        format!("printf '%s\\n' {ROOT}/tasks/{id}")
    } else {
        format!("find {ROOT}/tasks -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\\n' 2>/dev/null | sort -nr | head -50 | cut -d ' ' -f2-")
    };
    let log = if id.is_some() {
        "tail -c 32000 \"$dir/task.log\" 2>/dev/null | base64 -w0 || true"
    } else {
        "true"
    };
    let script=format!("set -eu\nif test ! -d {ROOT}/tasks; then exit 0; fi\n{selection} | while IFS= read -r dir; do\ntest -f \"$dir/info.json\" || continue\nbase64 -w0 \"$dir/info.json\"\nprintf '\\t'\ncat \"$dir/status\" 2>/dev/null || printf pending\nprintf '\\t'\n{log}\nprintf '\\n'\ndone\n");
    let output = remote.checked(&script).await?;
    let mut result = Vec::new();
    for line in output.lines() {
        let fields = line.splitn(3, '\t').collect::<Vec<_>>();
        if fields.len() < 3 {
            continue;
        }
        let metadata = decode(fields[0])?;
        let info: TaskInfo = serde_json::from_str(&metadata)
            .map_err(|_| AppError::new("Invalid remote task metadata."))?;
        valid_id(&info.id)?;
        result.push(TaskView {
            info,
            status: fields[1].into(),
            log: if fields[2].is_empty() {
                None
            } else {
                Some(decode(fields[2])?)
            },
        });
    }
    Ok(result)
}
fn decode(value: &str) -> Result<String> {
    use base64::Engine;
    String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(value)
            .map_err(|_| AppError::new("Invalid remote base64 data."))?,
    )
    .map_err(|_| AppError::new("Remote data is not UTF-8."))
}

pub async fn backups(remote: &Remote) -> Result<Vec<serde_json::Value>> {
    let output=remote.checked(&format!("set -eu\nfor file in {ROOT}/backups/*/info.json; do test -f \"$file\" || continue; base64 -w0 \"$file\"; printf '\\n'; done\n")).await?;
    output
        .lines()
        .map(|line| {
            serde_json::from_str(&decode(line)?)
                .map_err(|_| AppError::new("Invalid backup metadata."))
        })
        .collect()
}
pub async fn restore_preview(
    state: &AppState,
    node: &Node,
    id: &str,
) -> Result<configuration::Preview> {
    valid_id(id)?;
    let remote = Remote::open(state, node).await?;
    let base = format!("{ROOT}/backups/{id}");
    let meta: serde_json::Value =
        serde_json::from_str(&remote.read(&format!("{base}/info.json")).await?)
            .map_err(|_| AppError::new("Invalid backup metadata."))?;
    let original=remote.checked(&format!("set -eu\nopenssl enc -d -aes-256-cbc -pbkdf2 -iter 200000 -pass file:{ROOT}/backup.key -in {base}/graph.enc\n")).await?;
    if meta["checksum"].as_str() != Some(&configuration::digest(&original)) {
        return Err(AppError::new("Backup checksum mismatch."));
    }
    let backup: ConfigGraph =
        serde_json::from_str(&original).map_err(|_| AppError::new("Invalid backup graph."))?;
    if backup.main != node.caddyfile {
        return Err(AppError::new("Backup belongs to a different Caddyfile."));
    }
    let mut current = configuration::load(&remote, node).await?;
    let mut changes = BTreeMap::new();
    let mut diff = String::new();
    for document in &backup.documents {
        if !document.path.starts_with(&format!("{}/", current.root)) {
            return Err(AppError::new(
                "Backup references a path outside the current Caddyfile directory.",
            ));
        }
        if !current.documents.iter().any(|d| d.path == document.path) {
            let text = remote.read(&document.path).await?;
            current.documents.push(configuration::Document {
                path: document.path.clone(),
                checksum: configuration::digest(&text),
                content: text,
            });
        }
        let live = current
            .documents
            .iter()
            .find(|d| d.path == document.path)
            .unwrap();
        changes.insert(document.path.clone(), document.content.clone());
        diff.push_str(
            &similar::TextDiff::from_lines(&live.content, &document.content)
                .unified_diff()
                .header(&document.path, "backup")
                .to_string(),
        );
    }
    let token = uuid::Uuid::new_v4().to_string();
    let plan = Plan {
        node: node.clone(),
        graph: current,
        changes,
        summary: format!("Restore backup {id}"),
        created: std::time::Instant::now(),
    };
    let dir = format!("/tmp/sta-restore-preview-{token}");
    let (stage, main) = configuration::staging(&plan.graph, &plan.changes, &dir)?;
    let validation=remote.checked(&format!("set -eu\numask 077\ntrap 'rm -rf -- {dir}' EXIT\n{stage}\ncaddy validate --config {} --adapter caddyfile 2>&1 || exit 42\n",q(&main))).await?;
    state
        .plans
        .lock()
        .map_err(|_| AppError::new("Plan storage busy."))?
        .insert(token.clone(), plan);
    Ok(configuration::Preview {
        token,
        summary: format!("Restore {id}"),
        diff,
        validation,
    })
}
