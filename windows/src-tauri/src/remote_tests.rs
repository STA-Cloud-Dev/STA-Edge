//! Execute the generated POSIX scripts in isolated fixtures. Service/ACME commands are stubs;
//! no production VPS, service, certificate authority or systemd instance is contacted.
use crate::{
    configuration::{self, ConfigGraph, Document, Plan},
    models::Node,
    tasks::{self, TaskScripts},
};
use base64::Engine;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture {
    dir: PathBuf,
    shell: String,
    bash: PathBuf,
}

fn deletion_fixture() -> (Fixture, TaskScripts) {
    let fixture = Fixture::new();
    fixture.write("etc/letsencrypt/live/fixture/cert.pem", "certificate");
    fixture.write("etc/letsencrypt/archive/fixture/cert1.pem", "certificate");
    fixture.write(
        "etc/letsencrypt/renewal/fixture.conf",
        "authenticator = webroot\n",
    );
    fixture.write("bin/certbot", r#"#!/bin/sh
echo "$*" >> "$STA_TEST_ROOT/certbot-args"
test "$1" = delete || exit 1
rm -rf "$STA_TEST_ROOT/etc/letsencrypt/live/fixture" "$STA_TEST_ROOT/etc/letsencrypt/archive/fixture"
rm -f "$STA_TEST_ROOT/etc/letsencrypt/renewal/fixture.conf"
test ! -f "$STA_TEST_ROOT/fail-delete"
"#);
    fixture.write(
        "bin/caddy",
        r#"#!/bin/sh
if test "$1" = adapt; then cat "$STA_TEST_ROOT/etc/caddy/Caddyfile"; exit 0; fi
test ! -f "$STA_TEST_ROOT/fail-validation"
"#,
    );
    let scripts = crate::certificate_delete::scripts(&fixture.node(), "fixture").unwrap();
    (fixture, scripts)
}

#[test]
fn certificate_deletion_stops_then_restores_running_caddy() {
    let (fixture, scripts) = deletion_fixture();
    fixture.install(&scripts);
    let result = fixture.execute(&scripts);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fixture.task_status(&scripts), "succeeded");
    assert_eq!(fixture.read("state"), "active");
    let actions = fixture.read("service-actions");
    assert!(actions.find("stop\n").unwrap() < actions.find("start\n").unwrap());
    assert!(!fixture.dir.join("etc/letsencrypt/live/fixture").exists());
    assert!(fixture
        .read("certbot-args")
        .contains("delete --non-interactive --cert-name fixture"));
}

#[test]
fn certificate_deletion_failure_recovers_certificate_and_caddy() {
    let (fixture, scripts) = deletion_fixture();
    fixture.write("fail-delete", "");
    fixture.install(&scripts);
    assert!(!fixture.execute(&scripts).status.success());
    assert_eq!(fixture.task_status(&scripts), "failed");
    assert_eq!(
        fixture.read("etc/letsencrypt/live/fixture/cert.pem"),
        "certificate"
    );
    assert_eq!(
        fixture.read("etc/letsencrypt/archive/fixture/cert1.pem"),
        "certificate"
    );
    assert_eq!(fixture.read("state"), "active");
}

#[test]
fn certificate_deletion_refuses_in_use_certificate_before_stopping_caddy() {
    let (fixture, scripts) = deletion_fixture();
    fixture.write(
        "etc/caddy/Caddyfile",
        &fixture.rewrite("/etc/letsencrypt/live/fixture/fullchain.pem"),
    );
    fixture.install(&scripts);
    assert!(!fixture.execute(&scripts).status.success());
    assert!(!fixture.read("service-actions").contains("stop\n"));
    assert!(fixture.read("certbot-args").is_empty());
    assert_eq!(fixture.read("state"), "active");
}

#[test]
fn certificate_deletion_preserves_originally_stopped_caddy() {
    let (fixture, scripts) = deletion_fixture();
    fixture.write("state", "inactive");
    fixture.install(&scripts);
    assert!(fixture.execute(&scripts).status.success());
    assert_eq!(fixture.read("state"), "inactive");
    assert!(!fixture.read("service-actions").contains("start\n"));
}

#[test]
fn certificate_deletion_restart_failure_is_critical_and_keeps_recovery_backup() {
    let (fixture, scripts) = deletion_fixture();
    fixture.write("fail-start", "");
    fixture.install(&scripts);
    assert!(!fixture.execute(&scripts).status.success());
    assert_eq!(fixture.task_status(&scripts), "critical");
    assert_eq!(
        fixture.read("etc/letsencrypt/live/fixture/cert.pem"),
        "certificate"
    );
    assert_eq!(fixture.read("state"), "inactive");
}

#[test]
fn certificate_deletion_stop_failure_never_deletes_certificate() {
    let (fixture, scripts) = deletion_fixture();
    fixture.write("fail-stop", "");
    fixture.install(&scripts);
    assert!(!fixture.execute(&scripts).status.success());
    assert!(fixture.read("certbot-args").is_empty());
    assert_eq!(
        fixture.read("etc/letsencrypt/live/fixture/cert.pem"),
        "certificate"
    );
    assert_eq!(fixture.read("state"), "active");
}

#[test]
fn certificate_deletion_rejects_shell_injection() {
    let fixture = Fixture::new();
    assert!(crate::certificate_delete::scripts(&fixture.node(), "../other").is_err());
    assert!(crate::certificate_delete::scripts(&fixture.node(), "a;reboot").is_err());
}
impl Fixture {
    fn new() -> Self {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.tools/qa");
        std::fs::create_dir_all(&base).unwrap();
        let dir = base
            .canonicalize()
            .unwrap()
            .join(format!("sta-shell-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&dir).unwrap();
        let native = dir
            .to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches("//?/")
            .to_string();
        let shell = if native.as_bytes().get(1) == Some(&b':') {
            format!("/{}{}", native[..1].to_ascii_lowercase(), &native[2..])
        } else {
            native
        };
        let bash = if cfg!(windows) {
            PathBuf::from("C:/Program Files/Git/bin/bash.exe")
        } else {
            PathBuf::from("/bin/bash")
        };
        assert!(
            bash.exists(),
            "Install Git Bash to run generated-script tests on Windows"
        );
        let fixture = Self { dir, shell, bash };
        fixture.write("etc/caddy/Caddyfile", "old.test {\n respond old\n}\n");
        fixture.write("state", "active");
        std::fs::create_dir_all(fixture.dir.join("run/systemd/system")).unwrap();
        fixture.write("bin/id", "#!/bin/sh\nprintf 0\n");
        fixture.write(
            "bin/flock",
            "#!/bin/sh\ntest ! -f \"$STA_TEST_ROOT/lock-busy\"\n",
        );
        fixture.write(
            "bin/systemd-run",
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$STA_TEST_ROOT/systemd-args\"\n",
        );
        fixture.write("bin/systemctl",r#"#!/bin/sh
echo "$1" >> "$STA_TEST_ROOT/service-actions"
case "$1" in
is-active) test "$(cat "$STA_TEST_ROOT/state")" = active ;;
start|restart) test ! -f "$STA_TEST_ROOT/fail-start" || exit 1; printf active > "$STA_TEST_ROOT/state" ;;
stop) test ! -f "$STA_TEST_ROOT/fail-stop" || exit 1; printf inactive > "$STA_TEST_ROOT/state" ;;
reload) test "$(cat "$STA_TEST_ROOT/state")" = active || exit 1; if test -f "$STA_TEST_ROOT/fail-reload-once"; then rm "$STA_TEST_ROOT/fail-reload-once"; exit 1; fi; test ! -f "$STA_TEST_ROOT/fail-reload" ;;
enable|disable) exit 0 ;;
*) exit 1 ;;
esac
"#);
        fixture.write(
            "bin/caddy",
            r#"#!/bin/sh
while test "$#" -gt 0; do if test "$1" = --config; then shift; file=$1; break; fi; shift; done
test -n "${file:-}" && test -f "$file" || exit 1
if grep -q INVALID "$file"; then echo 'invalid Caddyfile' >&2; exit 1; fi
"#,
        );
        fixture.write(
            "bin/ss",
            "#!/bin/sh\nif test -f \"$STA_TEST_ROOT/port-busy\"; then echo listener; fi\n",
        );
        fixture.write("bin/openssl",r#"#!/bin/bash
if test "$1" = x509; then
    while test "$#" -gt 0; do if test "$1" = -in; then shift; file=$1; break; fi; shift; done
    test -f "$file" || exit 1
    printf 'SHA256 Fingerprint=%s\n' "$(cat "$file")"
else
    args=("$@")
    for i in "${!args[@]}"; do
        if [[ "${args[i]}" == file:/* ]] && command -v cygpath >/dev/null; then args[i]="file:$(cygpath -w "${args[i]#file:}")"; fi
    done
    exec "$STA_REAL_OPENSSL" "${args[@]}"
fi
"#);
        fixture.write("bin/certbot",r#"#!/bin/sh
echo "$*" >> "$STA_TEST_ROOT/certbot-args"
test ! -f "$STA_TEST_ROOT/not-due" || exit 0
for hook in "$STA_TEST_ROOT"/etc/letsencrypt/renewal-hooks/pre/*; do test ! -f "$hook" || /bin/sh "$hook"; done
rc=0
if test -f "$STA_TEST_ROOT/fail-renew"; then rc=1; else
    test -f "$STA_TEST_ROOT/dry-run" || printf new > "$STA_TEST_ROOT/etc/letsencrypt/live/fixture/cert.pem"
    for hook in "$STA_TEST_ROOT"/etc/letsencrypt/renewal-hooks/deploy/*; do test ! -f "$hook" || /bin/sh "$hook"; done
fi
for hook in "$STA_TEST_ROOT"/etc/letsencrypt/renewal-hooks/post/*; do test ! -f "$hook" || /bin/sh "$hook"; done
exit "$rc"
"#);
        fixture
    }
    fn write(&self, path: &str, value: &str) {
        let path = self.dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value).unwrap();
    }
    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.dir.join(path)).unwrap_or_default()
    }
    fn rewrite(&self, script: &str) -> String {
        script
            .lines()
            .map(|line| {
                let line = line
                    .replace(
                        tasks::ROOT,
                        &format!("{}/var/lib/sta-proxy-manager", self.shell),
                    )
                    .replace(
                        "/etc/letsencrypt",
                        &format!("{}/etc/letsencrypt", self.shell),
                    )
                    .replace(
                        "/run/systemd/system",
                        &format!("{}/run/systemd/system", self.shell),
                    )
                    .replace(
                        "/run/sta-cloudflare",
                        &format!("{}/run/sta-cloudflare", self.shell),
                    );
                if let Some((encoded, path)) = line
                    .strip_prefix("printf '%s' '")
                    .and_then(|s| s.split_once("' | base64 -d > "))
                {
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) {
                        if let Ok(text) = String::from_utf8(bytes) {
                            return format!(
                                "printf '%s' '{}' | base64 -d > {path}",
                                configuration::encode(&self.rewrite(&text))
                            );
                        }
                    }
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
            + if script.ends_with('\n') { "\n" } else { "" }
    }
    fn run(&self, script: &str) -> Output {
        self.write("execute.sh", script);
        let command=format!("export STA_REAL_OPENSSL=\"$(command -v openssl)\"; export STA_TEST_ROOT={0}; export PATH={1}:\"$PATH\"; chmod +x {2}/bin/*; /bin/sh {2}/execute.sh",crate::security::shell_quote(&self.shell),crate::security::shell_quote(&format!("{}/bin",self.shell)),crate::security::shell_quote(&self.shell));
        Command::new(&self.bash)
            .args(["--noprofile", "--norc", "-c", &command])
            .output()
            .unwrap()
    }
    fn install(&self, scripts: &TaskScripts) {
        let script = tasks::launch_script(
            &scripts.info,
            &scripts.body,
            &scripts.recovery,
            &scripts.extra,
        )
        .unwrap();
        let output = self.run(&self.rewrite(&script));
        assert!(
            output.status.success(),
            "install: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(self.read("systemd-args").contains("ExecStopPost="));
    }
    fn execute(&self, scripts: &TaskScripts) -> Output {
        self.run(&format!(
            "/bin/sh {}/var/lib/sta-proxy-manager/tasks/{}/run.sh",
            crate::security::shell_quote(&self.shell),
            scripts.info.id
        ))
    }
    fn task_status(&self, scripts: &TaskScripts) -> String {
        self.read(&format!(
            "var/lib/sta-proxy-manager/tasks/{}/status",
            scripts.info.id
        ))
    }
    fn node(&self) -> Node {
        Node {
            id: "fixture".into(),
            name: "Isolated fixture".into(),
            host: "127.0.0.1".into(),
            port: 22,
            username: "root".into(),
            auth: "password".into(),
            key_id: None,
            caddyfile: format!("{}/etc/caddy/Caddyfile", self.shell),
            service: "caddy".into(),
            description: String::new(),
            tags: String::new(),
            enabled: true,
            timeout: 15,
            updated_at: String::new(),
        }
    }
    fn plan(&self, new: &str) -> Plan {
        let node = self.node();
        let root = format!("{}/etc/caddy", self.shell);
        let content = self.read("etc/caddy/Caddyfile");
        let inventory = configuration::digest(&format!("{}\n", node.caddyfile));
        let graph = ConfigGraph {
            main: node.caddyfile.clone(),
            root,
            inventory,
            documents: vec![Document {
                path: node.caddyfile.clone(),
                checksum: configuration::digest(&content),
                content,
            }],
            sites: Vec::new(),
            checksum: String::new(),
        };
        Plan {
            changes: BTreeMap::from([(node.caddyfile.clone(), new.into())]),
            node,
            graph,
            summary: "Fixture edit".into(),
            created: std::time::Instant::now(),
        }
    }
    fn renew(&self, stop: bool, dry_run: bool) -> TaskScripts {
        self.write("etc/letsencrypt/live/fixture/cert.pem", "old");
        crate::certbot::build_scripts(
            &self.node(),
            vec![(
                "fixture".into(),
                "certbot renew --cert-name fixture".into(),
                stop,
            )],
            dry_run,
            "renew",
        )
        .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tools/qa")
            .canonicalize()
            .unwrap();
        let target = self.dir.canonicalize().unwrap();
        assert_eq!(target.parent(), Some(base.as_path()));
        assert!(target
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("sta-shell-"));
        std::fs::remove_dir_all(target).unwrap();
    }
}

#[test]
fn config_apply_is_atomic_and_creates_encrypted_backup() {
    let f = Fixture::new();
    let new = "new.test {\n respond new\n}\n";
    let scripts = tasks::build_apply(&f.plan(new), "reload").unwrap();
    f.install(&scripts);
    let output = f.execute(&scripts);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(f.task_status(&scripts), "succeeded");
    assert_eq!(f.read("etc/caddy/Caddyfile"), new);
    let backup = f.dir.join(format!(
        "var/lib/sta-proxy-manager/backups/{}/graph.enc",
        scripts.info.id
    ));
    assert!(
        backup.exists(),
        "backup missing: stdout={} stderr={} files={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&f.run(&format!("find {} -type f", f.shell)).stdout)
    );
    assert!(!String::from_utf8_lossy(&std::fs::read(backup).unwrap()).contains("old.test"));
}
#[test]
fn config_validation_failure_never_changes_live_file() {
    let f = Fixture::new();
    let original = f.read("etc/caddy/Caddyfile");
    let scripts = tasks::build_apply(&f.plan("new.test {\n INVALID\n}\n"), "reload").unwrap();
    f.install(&scripts);
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "failed");
    assert_eq!(f.read("etc/caddy/Caddyfile"), original);
    assert!(!f.read("service-actions").lines().any(|a| a == "restart"));
}
#[test]
fn config_concurrent_edits_are_not_overwritten() {
    let f = Fixture::new();
    let scripts = tasks::build_apply(&f.plan("new.test {\n respond new\n}\n"), "reload").unwrap();
    f.install(&scripts);
    f.write(
        "etc/caddy/Caddyfile",
        "external.test {\n respond changed\n}\n",
    );
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "failed");
    assert!(f.read("etc/caddy/Caddyfile").contains("external.test"));
}
#[test]
fn config_reload_failure_rolls_back_and_reloads_original() {
    let f = Fixture::new();
    let original = f.read("etc/caddy/Caddyfile");
    let scripts = tasks::build_apply(&f.plan("new.test {\n respond new\n}\n"), "reload").unwrap();
    f.install(&scripts);
    f.write("fail-reload-once", "");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "rolled_back");
    assert_eq!(f.read("etc/caddy/Caddyfile"), original);
    assert_eq!(f.read("state"), "active");
}
#[test]
fn renewal_failure_restores_initially_running_caddy() {
    let f = Fixture::new();
    let scripts = f.renew(true, false);
    f.install(&scripts);
    f.write("fail-renew", "");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "failed");
    assert_eq!(f.read("state"), "active");
    assert!(f.read("service-actions").lines().any(|a| a == "stop"));
    assert!(f.read("service-actions").lines().any(|a| a == "start"));
}
#[test]
fn renewal_not_due_does_not_stop_caddy_or_report_renewed() {
    let f = Fixture::new();
    let scripts = f.renew(true, false);
    f.install(&scripts);
    f.write("not-due", "");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "no_change");
    assert!(!f.read("service-actions").lines().any(|a| a == "stop"));
}
#[test]
fn renewal_does_not_start_originally_stopped_caddy() {
    let f = Fixture::new();
    let scripts = f.renew(true, false);
    f.install(&scripts);
    f.write("state", "inactive");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "succeeded");
    assert_eq!(f.read("state"), "inactive");
    assert!(!f.read("service-actions").lines().any(|a| a == "start"));
}
#[test]
fn dns_renewal_keeps_caddy_running_and_reloads_on_deploy() {
    let f = Fixture::new();
    let scripts = f.renew(false, false);
    f.install(&scripts);
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "succeeded");
    assert!(!f.read("service-actions").lines().any(|a| a == "stop"));
    assert!(f.read("service-actions").lines().any(|a| a == "reload"));
    assert!(!f.read("certbot-args").contains("--deploy-hook"));
}
#[test]
fn renewal_start_failure_is_critical_and_recovery_never_reruns_renewal() {
    let f = Fixture::new();
    let scripts = f.renew(true, false);
    f.install(&scripts);
    f.write("fail-start", "");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "critical");
    assert_eq!(f.read("certbot-args").lines().count(), 1);
    std::fs::remove_file(f.dir.join("fail-start")).unwrap();
    let recovery = format!(
        "/bin/sh {}/var/lib/sta-proxy-manager/tasks/{}/recover.sh",
        f.shell, scripts.info.id
    );
    let _ = f.run(&recovery);
    assert_eq!(f.read("state"), "active");
    assert_eq!(f.read("certbot-args").lines().count(), 1);
}
#[test]
fn dry_run_result_is_distinct_from_renewal_success() {
    let f = Fixture::new();
    let scripts = f.renew(true, true);
    f.install(&scripts);
    f.write("dry-run", "");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "dry_run_succeeded");
    assert_eq!(f.read("etc/letsencrypt/live/fixture/cert.pem"), "old");
}
#[test]
fn scripts_have_valid_posix_syntax() {
    let f = Fixture::new();
    let bundle = f.renew(true, false);
    for script in [&bundle.body, &bundle.recovery] {
        f.write("syntax.sh", script);
        let output = Command::new(&f.bash)
            .arg("-n")
            .arg(format!("{}/syntax.sh", f.shell))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn config_recovery_works_after_the_controller_has_disconnected() {
    let f = Fixture::new();
    let original = f.read("etc/caddy/Caddyfile");
    let scripts = tasks::build_apply(&f.plan("new.test {\n respond new\n}\n"), "restart").unwrap();
    f.install(&scripts);
    let base = format!("var/lib/sta-proxy-manager/tasks/{}", scripts.info.id);
    f.write(&format!("{base}/rollback/Caddyfile"), &original);
    f.write(&format!("{base}/initial-active"), "");
    f.write(&format!("{base}/applied"), "");
    f.write(&format!("{base}/status"), "applying");
    f.write("etc/caddy/Caddyfile", "new.test {\n respond new\n}\n");
    f.write("state", "inactive");
    let output = f.run(&format!("/bin/sh {}/{base}/recover.sh", f.shell));
    assert!(output.status.success());
    assert_eq!(f.task_status(&scripts), "rolled_back");
    assert_eq!(f.read("etc/caddy/Caddyfile"), original);
    assert_eq!(f.read("state"), "active");
}
#[test]
fn renewal_hooks_are_scoped_and_removed_without_changing_user_hooks() {
    let f = Fixture::new();
    let scripts = f.renew(true, false);
    f.write(
        "etc/letsencrypt/renewal-hooks/pre/user-hook",
        "#!/bin/sh\necho preserved >> \"$STA_TEST_ROOT/user-hook-ran\"\n",
    );
    f.install(&scripts);
    let before = f.read("etc/letsencrypt/renewal-hooks/pre/user-hook");
    let wrapper = format!(
        "/bin/sh {}/etc/letsencrypt/renewal-hooks/pre/sta-proxy-{}",
        f.shell, scripts.info.id
    );
    let _ = f.run(&wrapper);
    assert!(!f.read("service-actions").lines().any(|a| a == "stop"));
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "succeeded");
    assert_eq!(
        f.read("etc/letsencrypt/renewal-hooks/pre/user-hook"),
        before
    );
    assert!(f.read("user-hook-ran").contains("preserved"));
    assert!(!f
        .dir
        .join(format!(
            "etc/letsencrypt/renewal-hooks/pre/sta-proxy-{}",
            scripts.info.id
        ))
        .exists());
}
#[test]
fn busy_node_does_not_modify_configuration() {
    let f = Fixture::new();
    let original = f.read("etc/caddy/Caddyfile");
    let scripts = tasks::build_apply(&f.plan("new.test {\n respond new\n}\n"), "reload").unwrap();
    f.install(&scripts);
    f.write("lock-busy", "");
    let _ = f.execute(&scripts);
    let _ = f.run(&format!(
        "/bin/sh {}/var/lib/sta-proxy-manager/tasks/{}/recover.sh",
        f.shell, scripts.info.id
    ));
    assert_eq!(f.task_status(&scripts), "busy");
    assert_eq!(f.read("etc/caddy/Caddyfile"), original);
}

#[test]
fn missing_backup_is_detected_even_if_the_tool_returns_zero() {
    let f = Fixture::new();
    let original = f.read("etc/caddy/Caddyfile");
    let scripts = tasks::build_apply(&f.plan("new.test {\n respond new\n}\n"), "reload").unwrap();
    f.install(&scripts);
    f.write("bin/openssl", "#!/bin/sh\nexit 0\n");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "failed");
    assert_eq!(f.read("etc/caddy/Caddyfile"), original);
}
#[test]
fn cloudflare_credentials_are_encrypted_at_rest_and_materialized_only_for_certbot() {
    let f = Fixture::new();
    let credentials = "dns_cloudflare_api_token = fixture_token_abcdefghijklmnop\n";
    let setup = crate::certbot::cloudflare_setup("/run/sta-cloudflare/fixture.ini", credentials);
    f.write("bin/stat", "#!/bin/sh\nprintf tmpfs\n");
    let out = f.run(&f.rewrite(&setup));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!f.dir.join("run/sta-cloudflare/fixture.ini").exists());
    let encrypted =
        std::fs::read(f.dir.join("etc/letsencrypt/sta-cloudflare/fixture.ini.enc")).unwrap();
    assert!(!String::from_utf8_lossy(&encrypted).contains("fixture_token"));
    let out = f.run(&format!(
        "/bin/sh {}/etc/letsencrypt/renewal-hooks/pre/00-sta-cloudflare-decrypt",
        f.shell
    ));
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(f.read("run/sta-cloudflare/fixture.ini"), credentials);
    let out = f.run(&format!(
        "/bin/sh {}/etc/letsencrypt/renewal-hooks/post/zz-sta-cloudflare-cleanup",
        f.shell
    ));
    assert!(out.status.success());
    assert!(!f.dir.join("run/sta-cloudflare/fixture.ini").exists());
}

#[test]
fn issuance_restores_caddy_with_certbot_versions_that_do_not_run_directory_hooks() {
    let f = Fixture::new();
    f.write("etc/letsencrypt/live/fixture/cert.pem", "old");
    let scripts = crate::certbot::build_scripts(
        &f.node(),
        vec![(
            "fixture".into(),
            "certbot certonly --standalone --cert-name fixture".into(),
            true,
        )],
        false,
        "issue",
    )
    .unwrap();
    f.install(&scripts);
    f.write("bin/certbot","#!/bin/sh\necho \"$*\" >> \"$STA_TEST_ROOT/certbot-args\"\nprintf new > \"$STA_TEST_ROOT/etc/letsencrypt/live/fixture/cert.pem\"\n");
    let _ = f.execute(&scripts);
    assert_eq!(f.task_status(&scripts), "succeeded");
    assert_eq!(f.read("state"), "active");
    assert!(f.read("service-actions").lines().any(|a| a == "stop"));
    assert!(f.read("service-actions").lines().any(|a| a == "start"));
    assert!(!f.read("certbot-args").contains("--pre-hook"));
}

#[test]
fn package_worker_and_recovery_have_valid_shell_syntax() {
    let f = Fixture::new();
    let scripts = crate::packages::scripts(&f.node(), "caddy", "update").unwrap();
    for script in [&scripts.body, &scripts.recovery] {
        f.write("syntax.sh", script);
        let output = std::process::Command::new(&f.bash)
            .args(["-n", &format!("{}/syntax.sh", f.shell)])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
