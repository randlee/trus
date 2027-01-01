use std::{path::PathBuf, process::Command, sync::Arc};

use api_types::contract::{
    Action, AddRequest, Clock, GroupRequest, GroupReview, Outcome, Pin, ReviewedType, StoredType,
    TypeKey, TypeState,
};
use sc_runtime::{DaemonConfig, testing::DaemonFixture};
use sc_transport::AppName;
use serde_json::{Value, json};
use tempfile::TempDir;
use trus_cli::APP_NAME;

#[path = "phase_a/bundle_export.rs"]
mod bundle_export;
#[path = "phase_a/guarded_add.rs"]
mod guarded_add;
#[path = "phase_a/phase_f.rs"]
mod phase_f;
#[path = "phase_a/release.rs"]
mod release;

const NOW: u64 = 1_900_000_123;
const APPROVER: &str = "fixture-approver";

fn guarded_output(mut command: Command) -> std::process::Output {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = send.send(command.output());
    });
    receive
        .recv_timeout(std::time::Duration::from_secs(120))
        .expect("child process hang guard")
        .expect("child process")
}

fn python_executable() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").expect("PATH to resolve Python"))
        .map(|path| path.join("python3"))
        .find(|path| path.is_file())
        .expect("python3 executable")
        .canonicalize()
        .expect("absolute Python path")
}

struct FixedClock;
impl Clock for FixedClock {
    fn now_seconds(&self) -> u64 {
        NOW
    }
}

pub(crate) struct Running {
    pub(crate) _temp: TempDir,
    pub(crate) root: PathBuf,
    pub(crate) endpoint: String,
    pub(crate) daemon: DaemonFixture,
    pub(crate) http: reqwest::Client,
}

impl Running {
    pub(crate) async fn start() -> Self {
        Self::start_in(tempfile::tempdir().expect("fixture directory")).await
    }

    pub(crate) async fn start_in(temp: TempDir) -> Self {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let stores = service::Stores::open(temp.path().join("phase-a.sqlite"))
            .await
            .map_err(daemon::map_store_open)
            .expect("open contract store");
        let runtime = daemon::composition::RuntimeStores::new_with_contracts(
            stores, Arc::new(FixedClock), Some(daemon::composition::ApproverConfig {
                name: APPROVER.into(),
                password_hash: "$argon2id$v=19$m=19456,t=2,p=1$c3ludGhldGljLXRlc3Qtc2FsdA$T8e5IH87NFleE+z6egqxt6AlyovwRByyK9UCfrPyq1U".into(),
            }),
            #[cfg(feature = "cron")] None,
        ).expect("runtime composition");
        let app = AppName::new(APP_NAME).expect("app name");
        let mut config = DaemonConfig::default();
        config.endpoint_flag = Some("tcp:127.0.0.1:0".into());
        let daemon = DaemonFixture::start_with(
            daemon::composition::wire(
                sc_runtime::Daemon::builder(&app, &config)
                    .stores(move || async move { Ok(runtime) }),
            ),
            || async {},
        )
        .await
        .expect("start real daemon");
        let endpoint = match daemon.endpoint() {
            sc_transport::Endpoint::Tcp(address) => address.to_string(),
            _ => panic!("fixture must bind TCP"),
        };
        Self {
            _temp: temp,
            root,
            endpoint,
            daemon,
            http: reqwest::Client::new(),
        }
    }

    pub(crate) fn url(&self) -> String {
        format!("http://{}", self.endpoint)
    }

    pub(crate) fn cli(&self, args: &[&str], signer: Option<(&str, &str)>) -> std::process::Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command
            .current_dir(&self.root)
            .args(["--json", "--endpoint"])
            .arg(format!("tcp:{}", self.endpoint))
            .args(args);
        command.env_clear().env("HOME", self._temp.path());
        if let Some((identity, team)) = signer {
            command.env("ATM_IDENTITY", identity).env("ATM_TEAM", team);
        }
        guarded_output(command)
    }

    pub(crate) fn write(&self, name: &str, value: &Value) -> PathBuf {
        let path = self._temp.path().join(name);
        std::fs::write(&path, serde_json::to_vec(value).expect("encode fixture"))
            .expect("write fixture");
        path
    }

    pub(crate) fn add_request(&self, name: &str, version: &str) -> AddRequest {
        let mut request: AddRequest = serde_json::from_slice(
            &std::fs::read(self.root.join("fixtures/phase-a/pairs/pin.json"))
                .expect("definition fixture"),
        )
        .expect("parse definition");
        request.key.name = name.into();
        request.key.version = version.into();
        request
    }

    pub(crate) fn add(&self, request: &AddRequest) -> Pin {
        let path = self.write(
            "add.json",
            &serde_json::to_value(request).expect("add JSON"),
        );
        let out = self.cli(
            &[
                "add",
                &request.key.name,
                "--definition",
                path.to_str().expect("path"),
            ],
            None,
        );
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice::<Value>(&out.stdout).expect("CLI envelope")["data"]
            .as_object()
            .expect("pin");
        serde_json::from_value(
            serde_json::from_slice::<Value>(&out.stdout).expect("CLI envelope")["data"].clone(),
        )
        .expect("returned pin")
    }

    pub(crate) fn review(&self, pin: &Pin, identity: &str, team: &str) {
        let path = self.write(
            "review.json",
            &json!({"pin":pin,"outcome":"pass","notes":"verified"}),
        );
        let out = self.cli(
            &["add", "--review", path.to_str().expect("path")],
            Some((identity, team)),
        );
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    pub(crate) async fn show(&self, key: &TypeKey) -> StoredType {
        let response: Value = self
            .http
            .get(format!(
                "{}/trus/type?name={}&version={}",
                self.url(),
                key.name,
                key.version
            ))
            .send()
            .await
            .expect("show request")
            .json()
            .await
            .expect("show JSON");
        assert_eq!(response["ok"], true, "{response}");
        serde_json::from_value(response["data"].clone()).expect("stored type")
    }

    pub(crate) async fn login(&self) -> String {
        let origin = self.url();
        let response = self
            .http
            .post(format!("{}/trus/session", self.url()))
            .header("origin", origin)
            .json(&json!({"name":APPROVER,"password":"fixture-password"}))
            .send()
            .await
            .expect("login request");
        assert!(response.status().is_success());
        response
            .headers()
            .get("set-cookie")
            .expect("session cookie")
            .to_str()
            .expect("cookie text")
            .split(';')
            .next()
            .expect("cookie pair")
            .to_owned()
    }

    pub(crate) async fn group(
        &self,
        cookie: &str,
        action: Action,
        pins: &[Pin],
    ) -> (reqwest::StatusCode, Value) {
        let mut selection = Vec::new();
        for pin in pins {
            let item = self.show(&pin.key).await;
            selection.push(ReviewedType {
                pin: pin.clone(),
                review_token: item.review_token,
            });
        }
        let request = GroupRequest { action, selection };
        let origin = self.url();
        let review: Value = self
            .http
            .post(format!("{}/trus/group/review", self.url()))
            .header("origin", &origin)
            .header("cookie", cookie)
            .json(&request)
            .send()
            .await
            .expect("review group")
            .json()
            .await
            .expect("review response");
        assert_eq!(review["ok"], true, "{review}");
        let group: GroupReview =
            serde_json::from_value(review["data"].clone()).expect("group review");
        let origin = self.url();
        let response = self
            .http
            .post(format!("{}/trus/group", self.url()))
            .header("origin", origin)
            .header("cookie", cookie)
            .json(&group.group)
            .send()
            .await
            .expect("group transition");
        let status = response.status();
        (status, response.json().await.expect("transition JSON"))
    }
}

#[tokio::test]
async fn cli_submissions_reviews_and_drops_use_the_running_daemon() {
    let f = Running::start().await;
    let pairs = f.root.join("fixtures/phase-a/pairs");
    for stem in ["pin", "status", "case_report", "qa_review"] {
        let path = pairs.join(format!("{stem}.json"));
        let request: AddRequest =
            serde_json::from_slice(&std::fs::read(path).expect("first-batch definition fixture"))
                .expect("first-batch request");
        let pin = f.add(&request);
        assert_eq!(f.show(&pin.key).await.state, TypeState::Draft);
        f.review(&pin, "first", "trus");
        assert_eq!(f.show(&pin.key).await.state, TypeState::Proposed);
    }

    let failed_review = f.add(&f.add_request("Rust::FailedReview", "1.0"));
    let failed_review_file = f.write(
        "failed-review.json",
        &json!({"pin":failed_review,"outcome":"fail","notes":"not accepted"}),
    );
    let failed = f.cli(
        &[
            "add",
            "--review",
            failed_review_file.to_str().expect("path"),
        ],
        Some(("auditor", "trus")),
    );
    assert!(failed.status.success());
    assert_eq!(f.show(&failed_review.key).await.state, TypeState::Draft);

    for (name, outcome, empty_cases) in [
        ("Rust::FailSchema", Outcome::Fail, false),
        ("Rust::SkipSchema", Outcome::Skip, false),
        ("Rust::EmptyCases", Outcome::Pass, true),
    ] {
        let mut request = f.add_request(name, "1.0");
        request.schema_match.outcome = outcome;
        if empty_cases {
            request.definition.required_cases.clear();
        }
        let pin = f.add(&request);
        assert_eq!(f.show(&pin.key).await.state, TypeState::Draft);
        let path = f.write(
            "ineligible-review.json",
            &json!({"pin":pin,"outcome":"pass","notes":"must not promote"}),
        );
        let refused = f.cli(
            &["add", "--review", path.to_str().expect("path")],
            Some(("auditor", "trus")),
        );
        assert!(
            !refused.status.success(),
            "ineligible type promoted: {name}"
        );
        assert_eq!(f.show(&pin.key).await.state, TypeState::Draft);
    }

    let pin = f.add(&f.add_request("Rust::Promoted", "1.0"));
    f.review(&pin, "ada", "trus");
    let mut item = f.show(&pin.key).await;
    assert_eq!(item.state, TypeState::Proposed);
    assert_eq!(item.sign_offs[0].reviewer, "ada@trus");
    assert_eq!(item.sign_offs[0].at, NOW);
    let history_len = item.history.len();
    f.review(&pin, "grace", "trus");
    item = f.show(&pin.key).await;
    assert_eq!(item.sign_offs.len(), 2);
    assert_eq!(item.sign_offs[1].reviewer, "grace@trus");
    assert_eq!(item.sign_offs[1].at, NOW);
    assert_eq!(
        item.history.len(),
        history_len,
        "a second first-review must not add history"
    );

    let disposable = f.add(&f.add_request("Rust::Disposable", "1.0"));
    f.review(&disposable, "ada", "trus");
    let mut replacement = f.add_request("Rust::Disposable", "1.0");
    replacement.definition.samples[0].source = "replacement".into();
    let replacement_pin = f.add(&replacement);
    let reset = f.show(&replacement_pin.key).await;
    assert_eq!(reset.state, TypeState::Draft);
    assert!(reset.sign_offs.is_empty());

    let drop_draft = f.add(&f.add_request("Rust::DropDraft", "1.0"));
    let drop = f.cli(
        &[
            "drop",
            &drop_draft.key.name,
            "--version",
            &drop_draft.key.version,
        ],
        None,
    );
    assert!(
        drop.status.success(),
        "{}",
        String::from_utf8_lossy(&drop.stderr)
    );
    let proposal = f.add(&f.add_request("Rust::DropProposal", "1.0"));
    f.review(&proposal, "ada", "trus");
    let drop = f.cli(
        &[
            "drop",
            &proposal.key.name,
            "--version",
            &proposal.key.version,
        ],
        None,
    );
    assert!(
        drop.status.success(),
        "{}",
        String::from_utf8_lossy(&drop.stderr)
    );

    let mut mismatch = f.add_request("Rust::BadHash", "1.0");
    mismatch.schema_match.model_hash = "0".repeat(64);
    let before_mismatch: Value = f
        .http
        .get(format!("{}/trus/types", f.url()))
        .send()
        .await
        .expect("list before mismatch")
        .json()
        .await
        .expect("list before mismatch body");
    let path = f.write(
        "bad-hash.json",
        &serde_json::to_value(&mismatch).expect("mismatch"),
    );
    let rejected = f.cli(
        &[
            "add",
            &mismatch.key.name,
            "--definition",
            path.to_str().expect("path"),
        ],
        None,
    );
    assert!(!rejected.status.success());
    let after_mismatch: Value = f
        .http
        .get(format!("{}/trus/types", f.url()))
        .send()
        .await
        .expect("list after mismatch")
        .json()
        .await
        .expect("list after mismatch body");
    assert_eq!(after_mismatch["data"], before_mismatch["data"]);
    f.daemon.shutdown().await.expect("daemon shutdown");
}

#[tokio::test]
async fn web_group_transitions_and_locked_export_keep_fixed_audit_bytes() {
    let f = Running::start().await;
    let wire: Value = serde_json::from_slice(
        &std::fs::read(f.root.join("ui/test/contract-wire.json")).expect("wire fixture"),
    )
    .expect("wire JSON");
    let request: AddRequest =
        serde_json::from_value(wire["add_request"].clone()).expect("wire add request");
    let pin = f.add(&request);
    f.review(&pin, "ada", "trus");
    let cookie = f.login().await;
    let (status, body) = f
        .group(&cookie, Action::Lock, std::slice::from_ref(&pin))
        .await;
    assert!(status.is_success(), "{body}");
    let locked = f.show(&pin.key).await;
    let lock = locked.history.last().expect("lock history");
    assert_eq!(lock.action, api_types::contract::HistoryAction::Lock);
    assert_eq!(lock.actor, APPROVER);
    assert_eq!(lock.at, NOW);

    let locked_drop = f.cli(&["drop", "Rust::Type", "--version", "0.10"], None);
    assert!(!locked_drop.status.success());
    for action in [Action::Lock, Action::Unlock, Action::Release] {
        let group = GroupRequest {
            action,
            selection: vec![ReviewedType {
                pin: pin.clone(),
                review_token: locked.review_token.clone(),
            }],
        };
        let response = f
            .http
            .post(format!("{}/trus/group", f.url()))
            .header("origin", f.url())
            .json(&group)
            .send()
            .await
            .expect("anonymous transition");
        assert_eq!(response.status(), reqwest::StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.json::<Value>().await.expect("auth response")["error"]["code"],
            "SESSION_REQUIRED"
        );
    }

    let out = f.cli(
        &[
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &pin.digest,
        ],
        None,
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let envelope: Value = serde_json::from_slice(&out.stdout).expect("CLI export envelope");
    assert_eq!(
        envelope["data"]["definition_json"],
        wire["export_response"]["data"]["definition_json"]
    );
    assert!(
        !envelope["data"]["definition_json"]
            .as_str()
            .expect("definition bytes")
            .ends_with('\n')
    );
    let mut plain_command = Command::new(env!("CARGO_BIN_EXE_trus"));
    plain_command
        .env_clear()
        .env("HOME", f._temp.path())
        .current_dir(&f.root)
        .args([
            "--endpoint",
            &format!("tcp:{}", f.endpoint),
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &pin.digest,
        ]);
    let plain = guarded_output(plain_command);
    assert!(plain.status.success());
    assert_eq!(
        plain.stdout,
        wire["export_response"]["data"]["definition_json"]
            .as_str()
            .expect("expected definition")
            .as_bytes()
    );
    assert!(plain.stderr.is_empty());
    let key_json = serde_json::json!({"name": pin.key.name, "version": pin.key.version});
    let frame = format!(
        "[\"trus-definition-v1\",{},{}]",
        key_json,
        std::str::from_utf8(&plain.stdout).expect("UTF-8 definition")
    );
    assert_eq!(
        api_types::contract::sha256_hex(frame.as_bytes()),
        pin.digest
    );

    let wrong = f.cli(
        &[
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &"0".repeat(64),
        ],
        None,
    );
    assert!(!wrong.status.success());
    assert!(wrong.stdout.is_empty());
    let mut probe_command = Command::new(python_executable());
    probe_command
        .env_clear()
        .env("HOME", f._temp.path())
        .current_dir(&f.root)
        .args([
            "fixtures/phase-a/export_probe.py",
            "--origin",
            &f.url(),
            "--name",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &pin.digest,
            "--expected",
            "ui/test/contract-wire.json",
        ]);
    let probe = guarded_output(probe_command);
    assert!(
        probe.status.success(),
        "{}",
        String::from_utf8_lossy(&probe.stderr)
    );

    let (status, body) = f
        .group(&cookie, Action::Unlock, std::slice::from_ref(&pin))
        .await;
    assert!(status.is_success(), "{body}");
    let (status, body) = f
        .group(&cookie, Action::Lock, std::slice::from_ref(&pin))
        .await;
    assert!(status.is_success(), "{body}");
    let locked = f.show(&pin.key).await;
    assert_eq!(
        locked
            .history
            .iter()
            .filter(
                |entry| entry.action == api_types::contract::HistoryAction::Lock
                    || entry.action == api_types::contract::HistoryAction::Unlock
            )
            .map(|entry| (entry.action, entry.actor.as_str(), entry.at))
            .collect::<Vec<_>>(),
        [
            (api_types::contract::HistoryAction::Lock, APPROVER, NOW),
            (api_types::contract::HistoryAction::Unlock, APPROVER, NOW),
            (api_types::contract::HistoryAction::Lock, APPROVER, NOW)
        ]
    );

    let before_invalid = locked;
    let malformed = f
        .http
        .post(format!("{}/trus/types", f.url()))
        .header("content-type", "application/json")
        .body("{")
        .send()
        .await
        .expect("malformed");
    assert_eq!(malformed.status(), reqwest::StatusCode::BAD_REQUEST);
    assert_eq!(
        malformed.json::<Value>().await.expect("malformed body")["error"]["code"],
        "INPUT_INVALID"
    );
    let missing = f
        .http
        .get(format!(
            "{}/trus/export?name=Rust%3A%3AType&version=0.10",
            f.url()
        ))
        .send()
        .await
        .expect("missing query");
    assert_eq!(missing.status(), reqwest::StatusCode::BAD_REQUEST);
    assert_eq!(
        missing.json::<Value>().await.expect("missing query body")["error"]["code"],
        "INPUT_INVALID"
    );
    assert_eq!(f.show(&pin.key).await, before_invalid);
    f.daemon.shutdown().await.expect("daemon shutdown");
}
