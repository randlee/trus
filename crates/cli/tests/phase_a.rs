use std::{path::PathBuf, process::Command, sync::Arc};

use api_types::contract::{
    Action, Actor, AddRequest, CaseReport, Clock, ContractApplication, EvidenceInput,
    EvidenceRequest, FirstReview, GroupRequest, GroupReview, Json, Outcome, QaReview, ReviewedType,
    TrusRequest, TypeState, evidence_digest,
};
use cli::APP_NAME;
use sc_runtime::{DaemonConfig, testing::DaemonFixture};
use sc_transport::AppName;
use serde_json::Value;

#[derive(Clone)]
struct FixedClock(u64);
impl Clock for FixedClock {
    fn now_seconds(&self) -> u64 {
        self.0
    }
}

#[tokio::test]
async fn locked_definition_exports_identical_cli_rust_and_python_bytes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let database = tempfile::tempdir().expect("database directory");
    let stores = service::Stores::open(database.path().join("phase-a.db"))
        .await
        .map_err(daemon::map_store_open)
        .expect("open SQLite");
    let clock: Arc<dyn Clock> = Arc::new(FixedClock(1_900_000_123));
    let contracts = service::Contracts::new(stores.contract_store(), clock.clone());
    let pairs = root.join("fixtures/phase-a/pairs");
    let mut first_batch = Vec::new();
    for stem in ["pin", "status", "case_report", "qa_review"] {
        let request: AddRequest = serde_json::from_slice(
            &std::fs::read(pairs.join(format!("{stem}.json"))).expect("first-batch fixture"),
        )
        .expect("first-batch request");
        let pin = contracts
            .submit(request)
            .await
            .expect("submit first-batch draft");
        let draft: Json = contracts
            .handle(TrusRequest::Show(pin.key.clone()), None)
            .await
            .expect("show first-batch draft");
        let draft: api_types::contract::StoredType =
            serde_json::from_value(draft).expect("first-batch state");
        assert_eq!(draft.state, TypeState::Draft);
        first_batch.push(pin);
    }
    let mut mismatched: AddRequest =
        serde_json::from_slice(&std::fs::read(pairs.join("pin.json")).expect("pin fixture"))
            .expect("pin request");
    mismatched.key.name = "Mismatched::Schema".into();
    mismatched.schema_match.model_hash = "0".repeat(64);
    assert!(contracts.submit(mismatched).await.is_err());
    let after_mismatch: Json = contracts
        .handle(TrusRequest::List(None), None)
        .await
        .expect("list after mismatched hash");
    let after_mismatch: Vec<api_types::contract::TypeSummary> =
        serde_json::from_value(after_mismatch).expect("summary rows");
    assert_eq!(after_mismatch.len(), 4);

    let mut ineligible = Vec::new();
    for (name, outcome, empty_cases) in [
        ("Fail::Comparison", Outcome::Fail, false),
        ("Skip::Comparison", Outcome::Skip, false),
        ("Empty::Cases", Outcome::Pass, true),
    ] {
        let mut request: AddRequest =
            serde_json::from_slice(&std::fs::read(pairs.join("pin.json")).expect("pin fixture"))
                .expect("comparison draft");
        request.key.name = name.into();
        request.schema_match.outcome = outcome;
        if empty_cases {
            request.definition.required_cases.clear();
        }
        ineligible.push(
            contracts
                .submit(request)
                .await
                .expect("save ineligible draft"),
        );
    }
    let failed = FirstReview {
        pin: ineligible[0].clone(),
        reviewer: "first@example.test".into(),
        outcome: Outcome::Fail,
        notes: "comparison failed".into(),
    };
    contracts
        .first_review(failed)
        .await
        .expect("record failed review");
    let failed_state: Json = contracts
        .handle(TrusRequest::Show(ineligible[0].key.clone()), None)
        .await
        .expect("show failed-review draft");
    let failed_state: api_types::contract::StoredType =
        serde_json::from_value(failed_state).expect("failed-review state");
    assert_eq!(failed_state.state, TypeState::Draft);
    for pin in &ineligible {
        let attempt = contracts
            .first_review(FirstReview {
                pin: pin.clone(),
                reviewer: "first@example.test".into(),
                outcome: Outcome::Pass,
                notes: "attempted promotion".into(),
            })
            .await;
        assert!(
            attempt.is_err(),
            "ineligible draft {:?} was promoted",
            pin.key
        );
    }
    for pin in first_batch {
        contracts
            .first_review(FirstReview {
                pin,
                reviewer: "first@example.test".into(),
                outcome: Outcome::Pass,
                notes: "first-batch review".into(),
            })
            .await
            .expect("promote eligible first-batch draft");
    }
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(root.join("ui/test/contract-wire.json")).expect("wire fixture"),
    )
    .expect("wire JSON");
    let add: AddRequest =
        serde_json::from_value(fixture["add_request"].clone()).expect("add request");
    let pin = contracts.submit(add).await.expect("submit draft");
    contracts
        .first_review(FirstReview {
            pin: pin.clone(),
            reviewer: "first@example.test".into(),
            outcome: api_types::contract::Outcome::Pass,
            notes: "fixed acceptance fixture".into(),
        })
        .await
        .expect("promote draft");
    let stored: Json = contracts
        .handle(TrusRequest::Show(pin.key.clone()), None)
        .await
        .expect("show proposed type");
    let stored: api_types::contract::StoredType =
        serde_json::from_value(stored).expect("stored type");
    let group = GroupRequest {
        action: Action::Lock,
        selection: vec![ReviewedType {
            pin: pin.clone(),
            review_token: stored.review_token,
        }],
    };
    let review: Json = contracts
        .handle(TrusRequest::Review(group), None)
        .await
        .expect("review lock");
    let review: GroupReview = serde_json::from_value(review).expect("review result");
    let group = review.group;
    contracts
        .transition(
            group.clone(),
            Actor {
                name: "approver@example.test".into(),
            },
        )
        .await
        .expect("lock type");
    let locked: Json = contracts
        .handle(TrusRequest::Show(pin.key.clone()), None)
        .await
        .expect("show lock");
    let locked: api_types::contract::StoredType =
        serde_json::from_value(locked).expect("locked type");
    let lock_id = locked.lock_id.clone().expect("lock id");
    let missing = contracts
        .handle(
            TrusRequest::Review(GroupRequest {
                action: Action::Release,
                selection: vec![ReviewedType {
                    pin: pin.clone(),
                    review_token: locked.review_token.clone(),
                }],
            }),
            None,
        )
        .await
        .expect("release review");
    let missing: GroupReview = serde_json::from_value(missing).expect("release review result");
    assert_eq!(missing.omitted.len(), 1);
    assert_eq!(
        missing.omitted[0].code,
        api_types::contract::ErrorCode::EvidenceRequired
    );

    let report = CaseReport {
        case: api_types::contract::CaseKey {
            repo: "consumer".into(),
            language: "rust".into(),
            suite: "wire".into(),
            case_id: "read".into(),
        },
        outcome: api_types::contract::Outcome::Pass,
        repo_url: "https://example.invalid/org/consumer.git".into(),
        commit: "1".repeat(40),
        command: "cargo test".into(),
        artifacts: vec![],
    };
    contracts
        .evidence(EvidenceRequest {
            pin: pin.clone(),
            lock_id: lock_id.clone(),
            evidence: EvidenceInput::Report(report.clone()),
        })
        .await
        .expect("attach case report");
    let evidence = evidence_digest(&pin, &lock_id, &[report]);
    for (reviewer, outcome) in [
        ("qa-one@example.test", api_types::contract::Outcome::Fail),
        ("qa-two@example.test", api_types::contract::Outcome::Pass),
    ] {
        contracts
            .evidence(EvidenceRequest {
                pin: pin.clone(),
                lock_id: lock_id.clone(),
                evidence: EvidenceInput::Qa(QaReview {
                    reviewer: reviewer.into(),
                    evidence_digest: evidence.clone(),
                    outcome,
                    notes: "fixed proof input".into(),
                }),
            })
            .await
            .expect("attach QA review");
    }
    let after_failed_qa: Json = contracts
        .handle(TrusRequest::Show(pin.key.clone()), None)
        .await
        .expect("show failed QA");
    let after_failed_qa: api_types::contract::StoredType =
        serde_json::from_value(after_failed_qa).expect("stored after failed QA");
    let failed_release: Json = contracts
        .handle(
            TrusRequest::Review(GroupRequest {
                action: Action::Release,
                selection: vec![ReviewedType {
                    pin: pin.clone(),
                    review_token: after_failed_qa.review_token,
                }],
            }),
            None,
        )
        .await
        .expect("failed QA release review");
    let failed_release: GroupReview =
        serde_json::from_value(failed_release).expect("failed QA review result");
    assert_eq!(failed_release.omitted.len(), 1);

    contracts
        .evidence(EvidenceRequest {
            pin: pin.clone(),
            lock_id,
            evidence: EvidenceInput::Qa(QaReview {
                reviewer: "qa-one@example.test".into(),
                evidence_digest: evidence,
                outcome: api_types::contract::Outcome::Pass,
                notes: "rechecked".into(),
            }),
        })
        .await
        .expect("replace failed QA with pass");
    let ready: Json = contracts
        .handle(TrusRequest::Show(pin.key.clone()), None)
        .await
        .expect("show ready type");
    let ready: api_types::contract::StoredType = serde_json::from_value(ready).expect("ready type");
    let release: Json = contracts
        .handle(
            TrusRequest::Review(GroupRequest {
                action: Action::Release,
                selection: vec![ReviewedType {
                    pin: pin.clone(),
                    review_token: ready.review_token,
                }],
            }),
            None,
        )
        .await
        .expect("review refreshed release");
    let release: GroupReview = serde_json::from_value(release).expect("release review");
    assert!(release.omitted.is_empty());
    let release_group = release.group;
    contracts
        .transition(
            release_group.clone(),
            Actor {
                name: "approver@example.test".into(),
            },
        )
        .await
        .expect("release type");

    let stores = stores;
    let runtime = daemon::composition::RuntimeStores::new_with_contracts(
        stores,
        clock,
        None,
        #[cfg(feature = "cron")]
        None,
    )
    .expect("runtime composition");
    let app = AppName::new(APP_NAME).expect("app name");
    let mut config = DaemonConfig::default();
    config.endpoint_flag = Some("tcp:127.0.0.1:0".into());
    let daemon = DaemonFixture::start_with(
        daemon::composition::wire(
            sc_runtime::Daemon::builder(&app, &config).stores(move || async move { Ok(runtime) }),
        ),
        || async {},
    )
    .await
    .expect("daemon fixture");
    let endpoint = match daemon.endpoint() {
        sc_transport::Endpoint::Tcp(address) => address.to_string(),
        _ => panic!("fixture must bind TCP"),
    };
    for action in [Action::Lock, Action::Unlock, Action::Release] {
        let mut unauthorized = release_group.clone();
        unauthorized.action = action;
        let response = reqwest::Client::new()
            .post(format!("http://{endpoint}/trus/group"))
            .json(&unauthorized)
            .send()
            .await
            .expect("anonymous transition response");
        assert_eq!(response.status(), reqwest::StatusCode::UNAUTHORIZED);
        let body: Value = response.json().await.expect("session error");
        assert_eq!(body["error"]["code"], "SESSION_REQUIRED");
    }
    let digest = pin.digest;
    let args = [
        "--endpoint",
        &format!("tcp:{endpoint}"),
        "export",
        "Rust::Type",
        "--version",
        "0.10",
        "--digest",
        &digest,
    ];
    let result = Command::new(env!("CARGO_BIN_EXE_trus"))
        .current_dir(&root)
        .args(args)
        .output()
        .expect("run CLI export");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let expected = fixture["export_response"]["data"]["definition_json"]
        .as_str()
        .expect("definition fixture")
        .as_bytes()
        .to_vec();
    assert_eq!(result.stdout, expected);
    assert!(result.stderr.is_empty());

    let json_result = Command::new(env!("CARGO_BIN_EXE_trus"))
        .current_dir(&root)
        .args([
            "--json",
            "--endpoint",
            &format!("tcp:{endpoint}"),
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &digest,
        ])
        .output()
        .expect("run JSON CLI export");
    assert!(json_result.status.success());
    let envelope: Value = serde_json::from_slice(&json_result.stdout).expect("JSON envelope");
    assert_eq!(envelope["ok"], true);
    assert_eq!(
        envelope["data"]["definition_json"],
        String::from_utf8(expected.clone()).unwrap()
    );

    let wrong_digest = "0".repeat(64);
    let rejected = Command::new(env!("CARGO_BIN_EXE_trus"))
        .current_dir(&root)
        .args([
            "--endpoint",
            &format!("tcp:{endpoint}"),
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &wrong_digest,
        ])
        .output()
        .expect("run wrong-pin CLI export");
    assert!(!rejected.status.success());
    assert!(rejected.stdout.is_empty());

    let state: Value = daemon
        .client()
        .get("/trus/type?name=Rust%3A%3AType&version=0.10")
        .await
        .expect("read locked type");
    assert_eq!(
        state["data"]["reports"][0]["repo_url"],
        "https://example.invalid/org/consumer.git"
    );
    assert_eq!(state["data"]["reports"][0]["commit"], "1".repeat(40));
    assert!(
        state["data"]["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| {
                entry["action"] == "lock"
                    && entry["actor"] == "approver@example.test"
                    && entry["at"] == 1_900_000_123
            })
    );
    assert!(
        state["data"]["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| {
                entry["action"] == "release"
                    && entry["actor"] == "approver@example.test"
                    && entry["at"] == 1_900_000_123
            })
    );

    let http = reqwest::Client::new();
    let malformed = http
        .post(format!("http://{endpoint}/trus/types"))
        .header("content-type", "application/json")
        .body("{")
        .send()
        .await
        .expect("malformed request");
    assert_eq!(malformed.status(), reqwest::StatusCode::BAD_REQUEST);
    let missing_query = http
        .get(format!(
            "http://{endpoint}/trus/export?name=Rust%3A%3AType&version=0.10"
        ))
        .send()
        .await
        .expect("missing export query");
    assert_eq!(missing_query.status(), reqwest::StatusCode::BAD_REQUEST);
    let still_locked: Value = daemon
        .client()
        .get("/trus/type?name=Rust%3A%3AType&version=0.10")
        .await
        .expect("verify state after invalid requests");
    assert_eq!(still_locked["data"]["state"], "released");

    let probe = Command::new("python3")
        .current_dir(&root)
        .args([
            "fixtures/phase-a/export_probe.py",
            "--origin",
            &format!("http://{endpoint}"),
            "--name",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            &digest,
            "--expected",
            "ui/test/contract-wire.json",
        ])
        .output()
        .expect("run Python export probe");
    assert!(
        probe.status.success(),
        "{}",
        String::from_utf8_lossy(&probe.stderr)
    );
    daemon.shutdown().await.expect("fixture shutdown");
}
