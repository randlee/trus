//! Replay a copied database across the released and candidate executables.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

const TIMEOUT: Duration = Duration::from_secs(30);
const APPROVER: &str = "author";
const HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$c3ludGhldGljLXRlc3Qtc2FsdA$T8e5IH87NFleE+z6egqxt6AlyovwRByyK9UCfrPyq1U";
const NAME: &str = "Rust::Type";

fn binary(variable: &str) -> PathBuf {
    let path =
        PathBuf::from(std::env::var_os(variable).unwrap_or_else(|| panic!("set {variable}")));
    assert!(path.is_absolute() && path.is_file(), "{variable}: {path:?}");
    path
}

async fn run(command: &mut Command) -> Output {
    tokio::time::timeout(TIMEOUT, command.kill_on_drop(true).output())
        .await
        .expect("command watchdog")
        .expect("run command")
}

fn success(output: Output) -> Vec<u8> {
    assert!(
        output.status.success(),
        "exit={} stdout={} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    output.stdout
}

fn assert_state_conflict(output: Output) {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.starts_with("STATE_CONFLICT:"), "{stderr}");
}

fn document(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).expect("JSON document")
}

struct Instance {
    process: Child,
    root: PathBuf,
    origin: String,
}

impl Instance {
    async fn start(binary: &Path, root: &Path) -> Self {
        let mut process = Command::new(binary)
            .current_dir(root)
            .env_clear()
            .env("HOME", root.join("home"))
            .env("TRUS__INSTANCE_ROOT", root)
            .env("TRUS_APPROVER_NAME", APPROVER)
            .env("TRUS_APPROVER_PASSWORD_HASH", HASH)
            .args(["--endpoint", "tcp:127.0.0.1:0"])
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("daemon");
        let mut reader = BufReader::new(process.stdout.take().unwrap());
        let mut ready = String::new();
        tokio::time::timeout(TIMEOUT, reader.read_line(&mut ready))
            .await
            .expect("readiness watchdog")
            .expect("daemon readiness");
        let origin = ready
            .trim()
            .strip_prefix("listening on ")
            .expect(&ready)
            .to_owned();
        Self {
            process,
            root: root.into(),
            origin,
        }
    }

    async fn shutdown(mut self) {
        success(
            run(Command::new("/bin/kill").args([
                "-s",
                "INT",
                &self.process.id().unwrap().to_string(),
            ]))
            .await,
        );
        assert!(
            tokio::time::timeout(TIMEOUT, self.process.wait())
                .await
                .unwrap()
                .unwrap()
                .success()
        );
    }

    async fn cli(&self, binary: &Path, args: &[&str]) -> Output {
        run(Command::new(binary)
            .current_dir(&self.root)
            .env_clear()
            .env("HOME", self.root.join("home"))
            .env("TRUS__INSTANCE_ROOT", &self.root)
            .env("ATM_IDENTITY", "author")
            .env("ATM_TEAM", "replay")
            .args(["--endpoint", &self.origin.replace("http://", "tcp:")])
            .args(args))
        .await
    }

    async fn submit(&self, cli: &Path, option: &str, value: &Value) -> Value {
        let file = self.root.join("input.json");
        std::fs::write(&file, serde_json::to_vec(value).unwrap()).unwrap();
        let text = file.to_str().unwrap();
        let args = if option == "--definition" {
            vec!["add", NAME, option, text]
        } else {
            vec!["add", option, text]
        };
        document(&success(self.cli(cli, &args).await))
    }

    async fn request(&self, path: &str, post: Option<(&Value, &str)>) -> (Vec<u8>, u16) {
        let mut command = Command::new("/usr/bin/curl");
        command
            .current_dir(&self.root)
            .env_clear()
            .env("HOME", self.root.join("home"))
            .args([
                "-sS",
                "--max-time",
                "10",
                "--noproxy",
                "*",
                "-w",
                "\n%{http_code}",
            ])
            .arg(format!("{}{path}", self.origin));
        if let Some((body, cookie)) = post {
            command.args([
                "-H",
                &format!("Origin: {}", self.origin),
                "-H",
                "Content-Type: application/json",
            ]);
            if cookie.is_empty() {
                command.args(["--cookie-jar", "session.jar"]);
            } else {
                command.args(["--cookie", cookie]);
            }
            command.args(["--data", &body.to_string()]);
        }
        let mut result = success(run(&mut command).await);
        let split = result.iter().rposition(|byte| *byte == b'\n').unwrap();
        let status = std::str::from_utf8(&result[split + 1..])
            .unwrap()
            .parse()
            .unwrap();
        result.truncate(split);
        (result, status)
    }

    async fn show(&self, version: &str) -> Vec<u8> {
        let (body, status) = self
            .request(
                &format!("/trus/type?name=Rust%3A%3AType&version={version}"),
                None,
            )
            .await;
        assert_eq!(status, 200);
        body
    }

    async fn sign_in(&self, fixture: &Value) {
        let (body, status) = self.request("/trus/session", Some((fixture, ""))).await;
        assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
        assert_eq!(document(&body)["ok"], true);
    }

    async fn group(&self, action: &str, pin: &Value) -> (Vec<u8>, u16) {
        let version = pin["key"]["version"].as_str().unwrap();
        let token = document(&self.show(version).await)["data"]["review_token"].clone();
        let command = json!({"action":action,"selection":[{"pin":pin,"review_token":token}]});
        self.request("/trus/group", Some((&command, "session.jar")))
            .await
    }

    async fn export(&self, cli: &Path, pin: &Value) -> Output {
        self.cli(
            cli,
            &[
                "export",
                NAME,
                "--version",
                pin["key"]["version"].as_str().unwrap(),
                "--digest",
                pin["digest"].as_str().unwrap(),
            ],
        )
        .await
    }
}

#[tokio::test]
#[ignore = "requires absolute TRUS_REPLAY_OLD_CLI, TRUS_REPLAY_OLD_DAEMON, TRUS_REPLAY_CANDIDATE_CLI and TRUS_REPLAY_CANDIDATE_DAEMON paths"]
async fn replay_v011_database() {
    let old_cli = binary("TRUS_REPLAY_OLD_CLI");
    let old_daemon = binary("TRUS_REPLAY_OLD_DAEMON");
    let candidate_cli = binary("TRUS_REPLAY_CANDIDATE_CLI");
    let candidate_daemon = binary("TRUS_REPLAY_CANDIDATE_DAEMON");
    let temp = tempfile::tempdir().unwrap();
    let old_root = temp.path().join("old");
    let candidate_root = temp.path().join("candidate");
    for root in [&old_root, &candidate_root] {
        std::fs::create_dir_all(root.join("home")).unwrap();
    }
    let fixture = document(include_bytes!("../../../ui/test/contract-wire.json"));
    let old = Instance::start(&old_daemon, &old_root).await;
    old.sign_in(&fixture["sign_in_request"]).await;
    let mut before = Vec::new();
    for (version, state) in [("0.10", "released"), ("0.20", "locked"), ("0.30", "draft")] {
        let mut draft = fixture["add_request"].clone();
        draft["key"]["version"] = json!(version);
        let pin = old.submit(&old_cli, "--definition", &draft).await;
        assert_eq!(pin["key"], draft["key"]);
        assert!(!pin["digest"].as_str().unwrap().is_empty());
        if state != "draft" {
            let first = json!({"pin":pin,"outcome":"pass","notes":"verified synthetic replay"});
            old.submit(&old_cli, "--review", &first).await;
            let (body, status) = old.group("lock", &pin).await;
            assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
            let lock = document(&old.show(version).await)["data"]["lock_id"].clone();
            assert!(lock.is_string());
            let mut report = fixture["report_request"].clone();
            report["pin"] = pin.clone();
            report["lock_id"] = lock.clone();
            old.submit(&old_cli, "--evidence", &report).await;
            let mut qa = fixture["qa_request"].clone();
            qa["pin"] = pin.clone();
            qa["lock_id"] = lock;
            qa["evidence"]["data"]["evidence_digest"] =
                document(&old.show(version).await)["data"]["evidence_digest"].clone();
            let (body, status) = old
                .request("/trus/evidence", Some((&qa, "session.jar")))
                .await;
            assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
            if state == "released" {
                let (body, status) = old.group("release", &pin).await;
                assert_eq!(status, 200, "{}", String::from_utf8_lossy(&body));
            }
        }
        let row = old.show(version).await;
        let data = document(&row)["data"].clone();
        assert_eq!(data["state"], state);
        assert_eq!(data["pin"], pin);
        assert!(
            data["history"]
                .as_array()
                .unwrap()
                .iter()
                .all(|entry| entry["at"].is_u64())
        );
        if state != "draft" {
            assert_eq!(data["reports"].as_array().unwrap().len(), 1);
            assert!(
                data["sign_offs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|sign| sign["stage"] == "qa")
            );
        }
        let export = old.export(&old_cli, &pin).await;
        let export = if state == "draft" {
            assert_state_conflict(export);
            None
        } else {
            Some(success(export))
        };
        before.push((version, row, pin, export));
    }
    old.shutdown().await;
    let old_db = old_root.join("trus.db");
    let original = std::fs::read(&old_db).unwrap();
    let hash = api_types::contract::sha256_hex(&original);
    assert!(
        !old_root.join("trus.db-wal").exists(),
        "old DB must be quiesced before copying"
    );
    std::fs::copy(&old_db, candidate_root.join("trus.db")).unwrap();
    let candidate = Instance::start(&candidate_daemon, &candidate_root).await;
    candidate.sign_in(&fixture["sign_in_request"]).await;
    for (version, row, pin, export) in &before {
        assert_eq!(
            &candidate.show(version).await,
            row,
            "show/evidence/history {version}"
        );
        let observed = candidate.export(&candidate_cli, pin).await;
        match export {
            Some(expected) => assert_eq!(&success(observed), expected, "export {version}"),
            None => assert_state_conflict(observed),
        }
    }
    assert_state_conflict(
        candidate
            .cli(&candidate_cli, &["drop", NAME, "--version", "0.10"])
            .await,
    );
    let (body, status) = candidate.group("unlock", &before[0].2).await;
    assert_eq!(status, 409, "{}", String::from_utf8_lossy(&body));
    assert_eq!(document(&body)["error"]["code"], "STATE_CONFLICT");
    for (version, row, _, _) in &before {
        assert_eq!(
            &candidate.show(version).await,
            row,
            "failed mutations changed {version}"
        );
    }
    candidate.shutdown().await;
    assert_eq!(std::fs::read(&old_db).unwrap(), original);
    assert_eq!(
        api_types::contract::sha256_hex(&std::fs::read(&old_db).unwrap()),
        hash
    );
    println!("old quiesced database SHA-256 before/after: {hash}");
}
