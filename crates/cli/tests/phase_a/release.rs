use super::{APPROVER, NOW, Running};
use api_types::contract::{
    Action, AddRequest, CaseKey, CaseReport, GroupRequest, HistoryAction, Outcome, ReviewedType,
    SignOffStage, StoredType, TypeKey, TypeState,
};
use serde_json::{Value, json};

fn request(f: &Running, name: &str, references: Vec<TypeKey>) -> AddRequest {
    let mut request = f.add_request(name, "1.0");
    request.definition.references = references;
    request.definition.required_cases = vec![CaseKey {
        repo: "consumer".into(),
        language: "rust".into(),
        suite: "wire".into(),
        case_id: "read".into(),
    }];
    request
}
async fn locked(f: &Running, cookie: &str, input: &AddRequest) -> StoredType {
    let pin = f.add(input);
    f.review(&pin, "first", "team");
    let (status, body) = f
        .group(cookie, Action::Lock, std::slice::from_ref(&pin))
        .await;
    assert!(status.is_success(), "lock: {body}");
    let result = f.show(&pin.key).await;
    assert_eq!(result.state, TypeState::Locked);
    result
}
fn submit(f: &Running, value: &Value, signer: Option<(&str, &str)>) -> std::process::Output {
    let path = f.write("accept-release-evidence.json", value);
    f.cli(
        &["add", "--evidence", path.to_str().expect("fixture path")],
        signer,
    )
}
fn report(f: &Running, row: &StoredType, outcome: Outcome, case: CaseKey) -> std::process::Output {
    let r = CaseReport {
        case,
        outcome,
        repo_url: "https://example.invalid/org/consumer.git".into(),
        commit: "1".repeat(40),
        command: "cargo test".into(),
        artifacts: vec![],
    };
    submit(
        f,
        &json!({"pin":row.pin,"lock_id":row.lock_id,"evidence":{"kind":"report","data":r}}),
        None,
    )
}
fn qa(
    f: &Running,
    row: &StoredType,
    reviewer: &str,
    outcome: Outcome,
    digest: &str,
) -> std::process::Output {
    submit(
        f,
        &json!({"pin":row.pin,"lock_id":row.lock_id,"evidence":{"kind":"qa","data":{"evidence_digest":digest,"outcome":outcome,"notes":"verified"}}}),
        Some((reviewer, "team")),
    )
}
fn success(output: &std::process::Output) {
    assert!(
        output.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
async fn post_group(
    f: &Running,
    cookie: &str,
    request: &GroupRequest,
) -> (reqwest::StatusCode, Value) {
    let response = f
        .http
        .post(format!("{}/trus/group", f.url()))
        .header("origin", f.url())
        .header("cookie", cookie)
        .json(request)
        .send()
        .await
        .expect("transition");
    (
        response.status(),
        response.json().await.expect("transition JSON"),
    )
}
fn select(row: &StoredType) -> ReviewedType {
    ReviewedType {
        pin: row.pin.clone(),
        review_token: row.review_token.clone(),
    }
}
async fn release(f: &Running, cookie: &str, rows: &[StoredType], expected: bool) {
    let request = GroupRequest {
        action: Action::Release,
        selection: rows.iter().map(select).collect(),
    };
    let (status, body) = post_group(f, cookie, &request).await;
    assert_eq!(status.is_success(), expected, "{body}");
}
async fn ready(f: &Running, cookie: &str, input: &AddRequest) -> StoredType {
    let row = locked(f, cookie, input).await;
    success(&report(
        f,
        &row,
        Outcome::Pass,
        row.definition.required_cases[0].clone(),
    ));
    let row = f.show(&row.pin.key).await;
    success(&qa(f, &row, "qa", Outcome::Pass, &row.evidence_digest));
    f.show(&row.pin.key).await
}

#[tokio::test]
async fn evidence_gates_reviews_and_rerun() {
    let f = Running::start().await;
    let cookie = f.login().await;
    let row = locked(&f, &cookie, &request(&f, "Evidence", vec![])).await;
    release(&f, &cookie, std::slice::from_ref(&row), false).await;
    let case = row.definition.required_cases[0].clone();
    for outcome in [Outcome::Fail, Outcome::Skip] {
        success(&report(&f, &row, outcome, case.clone()));
        let current = f.show(&row.pin.key).await;
        release(&f, &cookie, std::slice::from_ref(&current), false).await;
    }
    let mut wrong = case.clone();
    wrong.case_id = "other".into();
    success(&report(&f, &row, Outcome::Pass, wrong));
    let mismatch = f.show(&row.pin.key).await;
    release(&f, &cookie, std::slice::from_ref(&mismatch), false).await;
    let stale_digest = mismatch.evidence_digest.clone();
    success(&report(&f, &row, Outcome::Pass, case.clone()));
    let current = f.show(&row.pin.key).await;
    assert!(
        !qa(&f, &current, "first", Outcome::Pass, &stale_digest)
            .status
            .success()
    );
    success(&qa(
        &f,
        &current,
        "first",
        Outcome::Pass,
        &current.evidence_digest,
    ));
    let current = f.show(&row.pin.key).await;
    for outcome in [Outcome::Fail, Outcome::Skip] {
        success(&qa(
            &f,
            &current,
            "second",
            outcome,
            &current.evidence_digest,
        ));
        let blocked = f.show(&row.pin.key).await;
        release(&f, &cookie, std::slice::from_ref(&blocked), false).await;
        success(&qa(
            &f,
            &blocked,
            "second",
            Outcome::Pass,
            &blocked.evidence_digest,
        ));
        let fresh = f.show(&row.pin.key).await;
        release(&f, &cookie, std::slice::from_ref(&blocked), false).await;
        let review = f
            .http
            .post(format!("{}/trus/group/review", f.url()))
            .header("origin", f.url())
            .header("cookie", &cookie)
            .json(&GroupRequest {
                action: Action::Release,
                selection: vec![select(&fresh)],
            })
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap();
        assert_eq!(
            review["data"]["omitted"].as_array().unwrap().len(),
            0,
            "{review}"
        );
        assert_eq!(
            fresh
                .sign_offs
                .iter()
                .filter(|s| s.stage == SignOffStage::Qa)
                .count(),
            2
        );
    }
    let before = f.show(&row.pin.key).await;
    success(&report(&f, &before, Outcome::Pass, case));
    let rerun = f.show(&row.pin.key).await;
    assert!(!rerun.sign_offs.iter().any(|s| s.stage == SignOffStage::Qa));
    release(&f, &cookie, std::slice::from_ref(&rerun), false).await;
    success(&qa(
        &f,
        &rerun,
        "first",
        Outcome::Pass,
        &rerun.evidence_digest,
    ));
    let final_row = f.show(&row.pin.key).await;
    release(&f, &cookie, std::slice::from_ref(&final_row), true).await;
    assert_eq!(f.show(&row.pin.key).await.state, TypeState::Released);
    f.daemon.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn group_dependencies_atomic_release_and_immutable_readback() {
    let f = Running::start().await;
    let cookie = f.login().await;
    let base = ready(&f, &cookie, &request(&f, "Base", vec![])).await;
    release(&f, &cookie, std::slice::from_ref(&base), true).await;
    let a_key = TypeKey {
        name: "MutualA".into(),
        version: "1.0".into(),
    };
    let b_key = TypeKey {
        name: "MutualB".into(),
        version: "1.0".into(),
    };
    let _a = ready(
        &f,
        &cookie,
        &request(&f, "MutualA", vec![b_key.clone(), base.pin.key.clone()]),
    )
    .await;
    let _b = ready(&f, &cookie, &request(&f, "MutualB", vec![a_key.clone()])).await;
    let missing = ready(
        &f,
        &cookie,
        &request(
            &f,
            "Missing",
            vec![TypeKey {
                name: "Absent".into(),
                version: "1.0".into(),
            }],
        ),
    )
    .await;
    let no_evidence = locked(&f, &cookie, &request(&f, "NotReady", vec![])).await;
    let dependent = ready(
        &f,
        &cookie,
        &request(&f, "Dependent", vec![no_evidence.pin.key.clone()]),
    )
    .await;
    let no_evidence = f.show(&no_evidence.pin.key).await;
    let group = GroupRequest {
        action: Action::Release,
        selection: vec![select(&dependent), select(&no_evidence)],
    };
    let review = f
        .http
        .post(format!("{}/trus/group/review", f.url()))
        .header("origin", f.url())
        .header("cookie", &cookie)
        .json(&group)
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    assert_eq!(
        review["data"]["omitted"].as_array().unwrap().len(),
        2,
        "{review}"
    );
    assert!(!post_group(&f, &cookie, &group).await.0.is_success());
    assert_eq!(f.show(&dependent.pin.key).await, dependent);
    let a = f.show(&a_key).await;
    let b = f.show(&b_key).await;
    for blocked in [missing, no_evidence] {
        let group = GroupRequest {
            action: Action::Release,
            selection: vec![select(&a), select(&b), select(&blocked)],
        };
        let response = f
            .http
            .post(format!("{}/trus/group/review", f.url()))
            .header("origin", f.url())
            .header("cookie", &cookie)
            .json(&group)
            .send()
            .await
            .expect("review group")
            .json::<Value>()
            .await
            .expect("review JSON");
        assert_eq!(response["ok"], true, "{response}");
        let omitted = response["data"]["omitted"].as_array().expect("omissions");
        assert!(
            omitted
                .iter()
                .any(|o| o["key"]["name"] == blocked.pin.key.name)
        );
        let (status, body) = post_group(&f, &cookie, &group).await;
        assert!(!status.is_success(), "{body}");
        assert_eq!(f.show(&a_key).await, a);
        assert_eq!(f.show(&b_key).await, b);
        assert_eq!(f.show(&blocked.pin.key).await, blocked);
    }
    release(&f, &cookie, &[a.clone(), b.clone()], true).await;
    let released = f.show(&a_key).await;
    assert_eq!(released.state, TypeState::Released);
    assert_eq!(f.show(&b_key).await.state, TypeState::Released);
    let entry = released.history.last().expect("release audit");
    assert_eq!(
        (entry.action, entry.actor.as_str(), entry.at),
        (HistoryAction::Release, APPROVER, NOW)
    );
    assert_eq!(
        released.reports[0].repo_url,
        "https://example.invalid/org/consumer.git"
    );
    assert_eq!(released.reports[0].commit, "1".repeat(40));
    let input = request(&f, "MutualA", vec![b_key, base.pin.key]);
    let path = f.write(
        "released-replacement.json",
        &serde_json::to_value(input).unwrap(),
    );
    assert!(
        !f.cli(
            &["add", "MutualA", "--definition", path.to_str().unwrap()],
            None
        )
        .status
        .success()
    );
    let path = f.write(
        "released-review.json",
        &json!({"pin":released.pin,"outcome":"pass","notes":"refused"}),
    );
    assert!(
        !f.cli(
            &["add", "--review", path.to_str().unwrap()],
            Some(("reviewer", "team"))
        )
        .status
        .success()
    );
    assert!(
        !report(
            &f,
            &released,
            Outcome::Pass,
            released.definition.required_cases[0].clone()
        )
        .status
        .success()
    );
    assert!(
        !qa(
            &f,
            &released,
            "qa",
            Outcome::Pass,
            &released.evidence_digest
        )
        .status
        .success()
    );
    assert!(
        !f.cli(&["drop", "MutualA", "--version", "1.0"], None)
            .status
            .success()
    );
    assert_eq!(f.show(&a_key).await, released);
    f.daemon.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn replacing_each_blocking_reviewer_permits_release_after_refresh() {
    let f = Running::start().await;
    let cookie = f.login().await;
    for (name, outcome) in [("ReviewFail", Outcome::Fail), ("ReviewSkip", Outcome::Skip)] {
        let row = ready(&f, &cookie, &request(&f, name, vec![])).await;
        success(&qa(&f, &row, "second", outcome, &row.evidence_digest));
        let blocked = f.show(&row.pin.key).await;
        release(&f, &cookie, std::slice::from_ref(&blocked), false).await;
        success(&qa(
            &f,
            &blocked,
            "second",
            Outcome::Pass,
            &blocked.evidence_digest,
        ));
        let refreshed = f.show(&row.pin.key).await;
        assert_eq!(
            refreshed
                .sign_offs
                .iter()
                .filter(|s| s.stage == SignOffStage::Qa)
                .count(),
            2
        );
        release(&f, &cookie, std::slice::from_ref(&blocked), false).await;
        release(&f, &cookie, std::slice::from_ref(&refreshed), true).await;
        assert_eq!(f.show(&row.pin.key).await.state, TypeState::Released);
    }
    f.daemon.shutdown().await.expect("shutdown");
}

#[path = "../../../../fixtures/phase-a/pairs/byte_array.rs"]
mod byte_array;
#[path = "../../../../fixtures/phase-a/pairs/histogram8.rs"]
mod histogram8;

const ARRAY_DRAFTS: [&str; 2] = [
    include_str!("../../../../fixtures/phase-a/pairs/byte_array.json"),
    include_str!("../../../../fixtures/phase-a/pairs/histogram8.json"),
];

#[test]
fn array_fixtures_match_the_published_rust_renderings() {
    fn round_trip<T: serde::de::DeserializeOwned + serde::Serialize>(
        draft: &str,
        kind: &str,
        rust: &str,
    ) {
        let input: AddRequest = serde_json::from_str(draft).unwrap();
        assert_eq!(input.definition.kind, kind);
        assert_eq!(
            input.definition.renderings["rust"].as_bytes(),
            rust.as_bytes()
        );
        for sample in input.definition.samples {
            let decoded = serde_json::from_str::<T>(&sample.input);
            assert_eq!(decoded.is_ok(), sample.valid, "{}", sample.id);
            if let Ok(value) = decoded {
                assert_eq!(
                    serde_json::to_value(value).unwrap(),
                    serde_json::from_str::<Value>(sample.expected.as_deref().unwrap()).unwrap(),
                    "{}",
                    sample.id
                );
            }
        }
    }

    round_trip::<byte_array::ByteArray>(
        ARRAY_DRAFTS[0],
        "array",
        include_str!("../../../../fixtures/phase-a/pairs/byte_array.rs"),
    );
    round_trip::<histogram8::Histogram8>(
        ARRAY_DRAFTS[1],
        "struct",
        include_str!("../../../../fixtures/phase-a/pairs/histogram8.rs"),
    );
}

fn export_array(f: &Running, pin: &api_types::contract::Pin) -> Vec<u8> {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_trus"));
    command
        .env_clear()
        .env("HOME", f._temp.path())
        .current_dir(&f.root)
        .args([
            "--endpoint",
            &format!("tcp:{}", f.endpoint),
            "export",
            &pin.key.name,
            "--version",
            &pin.key.version,
            "--digest",
            &pin.digest,
        ]);
    let out = super::guarded_output(command);
    success(&out);
    assert!(out.stderr.is_empty());
    out.stdout
}

#[tokio::test]
async fn array_fixtures_release_with_both_consumers_and_export_exact_bytes() {
    use api_types::contract::{canonical_definition, sha256_hex};

    let f = Running::start().await;
    let cookie = f.login().await;
    for draft in ARRAY_DRAFTS {
        let input: AddRequest = serde_json::from_str(draft).unwrap();
        let row = locked(&f, &cookie, &input).await;
        assert_eq!(row.definition, input.definition);
        assert_eq!(
            sha256_hex(row.definition.model.as_bytes()),
            input.schema_match.model_hash
        );
        assert_eq!(
            sha256_hex(row.definition.schema.as_bytes()),
            input.schema_match.schema_hash
        );
        let before = export_array(&f, &row.pin);
        assert_eq!(before, canonical_definition(&input.definition).as_bytes());

        let mut reports = Vec::new();
        for case in &input.definition.required_cases {
            let (commit, command) = match case.language.as_str() {
                "python" => ("1".repeat(40), input.schema_match.command.clone()),
                "rust" => ("2".repeat(64), "cargo test --locked -p trus-cli --test phase_a array_fixtures_match_the_published_rust_renderings".into()),
                _ => panic!("unexpected fixture language"),
            };
            let report = CaseReport {
                case: case.clone(),
                outcome: Outcome::Pass,
                repo_url: "https://example.invalid/synthetic/array-consumer.git".into(),
                commit,
                command,
                artifacts: vec![],
            };
            success(&submit(
                &f,
                &json!({"pin":row.pin,"lock_id":row.lock_id,"evidence":{"kind":"report","data":report}}),
                None,
            ));
            reports.push(report);
            let current = f.show(&row.pin.key).await;
            success(&qa(
                &f,
                &current,
                "array-qa",
                Outcome::Pass,
                &current.evidence_digest,
            ));
            if reports.len() == 1 {
                let reviewed = f.show(&row.pin.key).await;
                let group = GroupRequest {
                    action: Action::Release,
                    selection: vec![select(&reviewed)],
                };
                let (status, body) = post_group(&f, &cookie, &group).await;
                assert_eq!(status, reqwest::StatusCode::CONFLICT, "{body}");
                assert_eq!(body["error"]["code"], "EVIDENCE_REQUIRED");
                assert_eq!(f.show(&row.pin.key).await, reviewed);
            }
        }
        assert_eq!(reports.len(), 2);
        let reviewed = f.show(&row.pin.key).await;
        release(&f, &cookie, std::slice::from_ref(&reviewed), true).await;
        let released = f.show(&row.pin.key).await;
        assert_eq!(released.state, TypeState::Released);
        assert_eq!(released.pin, row.pin);
        assert_eq!(released.reports, reports);
        assert!(
            released
                .sign_offs
                .iter()
                .any(|sign| sign.stage == SignOffStage::First && sign.reviewer == "first@team")
        );
        assert!(
            released
                .sign_offs
                .iter()
                .any(|sign| sign.stage == SignOffStage::Qa
                    && sign.reviewer == "array-qa@team"
                    && sign.evidence_digest.as_ref() == Some(&released.evidence_digest))
        );
        let event = released.history.last().expect("release audit record");
        assert_eq!(
            (event.action, event.actor.as_str(), event.at),
            (HistoryAction::Release, APPROVER, NOW)
        );
        assert_eq!(export_array(&f, &released.pin), before);
    }
    f.daemon.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn proposed_report_submitted_by_cli_survives_lock() {
    let f = Running::start().await;
    let cookie = f.login().await;
    let input = request(&f, "EarlyEvidence", vec![]);
    let pin = f.add(&input);
    f.review(&pin, "first", "team");
    let proposed = f.show(&pin.key).await;
    let case = input.definition.required_cases[0].clone();
    let manifest = json!({"pin":pin,"evidence":{"kind":"report","data":{
        "case":case,"outcome":"fail","repo_url":"https://example.invalid/org/consumer.git",
        "commit":"1".repeat(40),"command":"cargo test","artifacts":[]
    }}});
    success(&submit(&f, &manifest, None));
    let recorded = f.show(&pin.key).await;
    assert_eq!(recorded.reports[0].outcome, Outcome::Fail);
    assert_eq!(recorded.sign_offs, proposed.sign_offs);
    let (status, body) = f
        .group(&cookie, Action::Lock, std::slice::from_ref(&pin))
        .await;
    assert!(status.is_success(), "{body}");
    let locked = f.show(&pin.key).await;
    assert_eq!(locked.reports, recorded.reports);
    success(&qa(
        &f,
        &locked,
        "qa",
        Outcome::Pass,
        &locked.evidence_digest,
    ));
    release(&f, &cookie, &[f.show(&pin.key).await], false).await;
    f.daemon.shutdown().await.expect("shutdown");
}
