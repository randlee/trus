use super::{NOW, Running};
use api_types::contract::{Pin, TypeState};
use serde_json::{Value, json};

#[tokio::test]
async fn comments_and_rejection_history_follow_exact_pins_through_correction() {
    let f = Running::start().await;
    let pin = f.add(&f.add_request("Rust::Discussion", "1.0"));
    let comment = "Keep this input note; punctuation is exact.";
    let path = f._temp.path().join("comment.txt");
    std::fs::write(&path, comment).expect("comment text");
    let output = f.cli(
        &[
            "comment",
            &pin.key.name,
            "--version",
            &pin.key.version,
            "--digest",
            &pin.digest,
            "--file",
            path.to_str().expect("comment path"),
        ],
        Some(("build-agent", "trus")),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let shown = f.cli(
        &["show", &pin.key.name, "--version", &pin.key.version],
        None,
    );
    let shown: Value = serde_json::from_slice(&shown.stdout).expect("show response");
    let saved_comment = &shown["data"]["discussion"][0];
    assert_eq!(saved_comment["text"], comment);
    assert_eq!(saved_comment["pin"]["digest"], pin.digest);
    assert_eq!(saved_comment["author"]["name"], "build-agent@trus");
    assert_eq!(saved_comment["author"]["attribution"], "submitted");
    assert_eq!(saved_comment["at"], NOW);

    let mut correction = f.add_request(&pin.key.name, &pin.key.version);
    correction.definition.samples[0].source = "corrected-sample.json".into();
    correction.if_draft_digest = None;
    let definition = f.write(
        "correction.json",
        &serde_json::to_value(correction).expect("correction"),
    );
    let corrected = f.cli(
        &[
            "add",
            &pin.key.name,
            "--definition",
            definition.to_str().expect("definition path"),
            "--if-draft-digest",
            &pin.digest,
        ],
        None,
    );
    assert!(
        corrected.status.success(),
        "{}",
        String::from_utf8_lossy(&corrected.stderr)
    );
    let corrected: Value =
        serde_json::from_slice(&corrected.stdout).expect("corrected pin response");
    let corrected_pin: Pin =
        serde_json::from_value(corrected["data"].clone()).expect("corrected pin");
    assert_ne!(corrected_pin.digest, pin.digest);
    f.review(&corrected_pin, "reviewer", "trus");

    let cookie = f.login().await;
    let proposed = f.show(&pin.key).await;
    assert_eq!(proposed.state, TypeState::Proposed);
    let reason = "Reject this result; correct the sample.";
    let reject = f
        .http
        .post(format!("{}/trus/types/reject", f.url()))
        .header("origin", f.url())
        .header("cookie", &cookie)
        .json(&json!({"target":{"pin":corrected_pin,"review_token":proposed.review_token},"action":"reject","reason":reason}))
        .send()
        .await
        .expect("reject request");
    assert!(reject.status().is_success());
    let rejected = f.show(&pin.key).await;
    assert_eq!(rejected.state, TypeState::Draft);
    let withdrawal_reason = "Correction is ready; restore review.";
    let withdraw = f
        .http
        .post(format!("{}/trus/types/reject", f.url()))
        .header("origin", f.url())
        .header("cookie", &cookie)
        .json(&json!({"target":{"pin":corrected_pin,"review_token":rejected.review_token},"action":"withdraw","reason":withdrawal_reason}))
        .send()
        .await
        .expect("withdraw request");
    assert!(withdraw.status().is_success());
    let withdrawn = f.show(&pin.key).await;
    assert_eq!(withdrawn.state, TypeState::Draft);
    assert_eq!(withdrawn.discussion.len(), 3);
    let summaries: Value = f
        .http
        .get(format!("{}/trus/types", f.url()))
        .send()
        .await
        .expect("catalogue request")
        .json()
        .await
        .expect("catalogue response");
    assert!(
        summaries["data"]
            .as_array()
            .expect("types")
            .iter()
            .any(|row| {
                row["pin"]["digest"] == corrected_pin.digest && row["current_rejection"].is_null()
            })
    );

    let withdrawn = f.show(&pin.key).await;
    assert_eq!(withdrawn.pin, corrected_pin);
    assert_eq!(withdrawn.state, TypeState::Draft);
    assert_eq!(withdrawn.discussion.len(), 3);
    let earlier = withdrawn
        .discussion
        .iter()
        .find(|entry| entry.text == comment)
        .expect("earlier-pin comment retained");
    assert_eq!(earlier.pin.digest, pin.digest);
    assert_eq!(earlier.author.name, "build-agent@trus");
    assert_eq!(
        earlier.author.attribution,
        api_types::contract::AuthorAttribution::Submitted
    );
    assert!(
        withdrawn
            .discussion
            .iter()
            .any(|entry| entry.text == reason)
    );
    assert!(
        withdrawn
            .discussion
            .iter()
            .any(|entry| entry.text == withdrawal_reason)
    );
    assert_eq!(
        withdrawn.discussion.last().expect("withdrawal entry").at,
        NOW
    );
    f.daemon.shutdown().await.expect("daemon shutdown");
}

#[tokio::test]
async fn history_records_attributed_cli_writes_and_survives_upgrade_and_restart() {
    use api_types::contract::Action;

    use api_types::contract::{ActivityAction, ActivityPage};

    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("phase-a.sqlite");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let python = super::python_executable();
    let seed = super::guarded_output({
        let mut cmd = std::process::Command::new(&python);
        cmd.current_dir(&root).args(["-c", r#"
import hashlib, json, pathlib, sqlite3, sys
with sqlite3.connect(sys.argv[1]) as db:
    db.execute('''CREATE TABLE _sqlx_migrations (
        version BIGINT PRIMARY KEY, description TEXT NOT NULL,
        installed_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
        success BOOLEAN NOT NULL, checksum BLOB NOT NULL, execution_time BIGINT NOT NULL
    )''')
    for path in sorted(pathlib.Path('crates/store-sqlite/migrations').glob('000[1-4]_*.sql')):
        version, name = path.stem.split('_', 1)
        source = path.read_bytes()
        db.executescript(source.decode())
        db.execute('INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (?, ?, 1, ?, 0)',
                   (int(version), name.replace('_', ' '), hashlib.sha384(source).digest()))
    fixture = json.loads(pathlib.Path('ui/test/contract-wire.json').read_text())['add_request']
    db.execute("INSERT INTO contract_types VALUES ('Legacy','1','draft','legacy-pin',?,?,'','','')",
               (json.dumps(fixture['definition']), json.dumps(fixture['schema_match'])))
"#]).arg(&db);
        cmd
    });
    assert!(
        seed.status.success(),
        "{}",
        String::from_utf8_lossy(&seed.stderr)
    );

    async fn page(f: &Running) -> ActivityPage {
        let response: Value = f
            .http
            .get(format!("{}/trus/history", f.url()))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(response["ok"], true);
        serde_json::from_value(response["data"].clone()).unwrap()
    }

    let f = Running::start_in(temp).await;
    assert!(page(&f).await.events.is_empty());

    let mut draft = f.add_request("Rust::Tracked", "1");
    let path = f.write("definition.json", &serde_json::to_value(&draft).unwrap());
    let signer = Some(("build-agent", "trus"));
    let submit = |signer| {
        f.cli(
            &[
                "add",
                &draft.key.name,
                "--definition",
                path.to_str().unwrap(),
            ],
            signer,
        )
    };
    assert_eq!(submit(Some(("bad name", "trus"))).status.code(), Some(2));
    let first = submit(signer);
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let first_pin = f.show(&draft.key).await.pin;
    draft.definition.model.push_str("\n// corrected");
    draft.schema_match.model_hash =
        api_types::contract::sha256_hex(draft.definition.model.as_bytes());
    f.write("definition.json", &serde_json::to_value(&draft).unwrap());
    let replaced = f.cli(
        &[
            "add",
            &draft.key.name,
            "--definition",
            path.to_str().unwrap(),
            "--if-draft-digest",
            &first_pin.digest,
        ],
        signer,
    );
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    let current = f.show(&draft.key).await.pin;
    assert_ne!(current, first_pin);
    f.review(&current, "reviewer", "trus");

    let fixture: Value =
        serde_json::from_str(include_str!("../../../../ui/test/contract-wire.json")).unwrap();
    let mut report = fixture["report_request"].clone();
    report["pin"] = serde_json::to_value(&current).unwrap();
    report.as_object_mut().unwrap().remove("lock_id");
    report["evidence"]["data"]["case"] =
        serde_json::to_value(&draft.definition.required_cases[0]).unwrap();
    report["evidence"]["data"]["command"] = json!("private report contents");
    report["evidence"]["data"]["outcome"] = json!("fail");
    let report_file = f.write("report.json", &report);
    let report_result = f.cli(
        &["add", "--evidence", report_file.to_str().unwrap()],
        signer,
    );
    assert!(
        report_result.status.success(),
        "{}",
        String::from_utf8_lossy(&report_result.stderr)
    );

    let blocker = super::guarded_output({
        let mut cmd = std::process::Command::new(&python);
        cmd.args([
            "-c",
            r#"
import sqlite3, sys
with sqlite3.connect(sys.argv[1]) as db:
    db.execute("""CREATE TRIGGER fixture_refuse_activity BEFORE INSERT ON contract_activity
    WHEN NEW.data LIKE '%Rust::Rollback%'
    BEGIN SELECT RAISE(ABORT, 'fixture refuses activity'); END""")
"#,
        ])
        .arg(&db);
        cmd
    });
    assert!(
        blocker.status.success(),
        "{}",
        String::from_utf8_lossy(&blocker.stderr)
    );
    let before_rollback = page(&f).await;
    let rollback = f
        .http
        .post(format!("{}/trus/types", f.url()))
        .json(&f.add_request("Rust::Rollback", "1"))
        .send()
        .await
        .unwrap();
    assert_eq!(rollback.status(), 500);
    let missing = f
        .http
        .get(format!(
            "{}/trus/type?name=Rust::Rollback&version=1",
            f.url()
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);
    assert_eq!(page(&f).await, before_rollback);

    let anonymous = f.add(&f.add_request("Rust::Anonymous", "1"));
    let bad = f
        .http
        .post(format!("{}/trus/types/drop", f.url()))
        .json(&json!({
            "name":anonymous.key.name,"version":anonymous.key.version,"submitted_actor":"no-team"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 400);
    let forged = f
        .http
        .post(format!("{}/trus/types/reject", f.url()))
        .header("origin", f.url())
        .json(&json!({
            "target":{"pin":current,"review_token":f.show(&draft.key).await.review_token},
            "action":"reject","reason":"must fail","submitted_actor":"build-agent@trus"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(forged.status(), 401);

    let cookie = f.login().await;
    let (status, body) = f
        .group(&cookie, Action::Lock, std::slice::from_ref(&current))
        .await;
    assert!(status.is_success(), "{body}");
    let locked = f.show(&draft.key).await;
    assert!(
        locked
            .reports
            .iter()
            .any(|entry| entry.command == "private report contents")
    );
    let dropped = f.cli(
        &[
            "drop",
            &anonymous.key.name,
            "--version",
            &anonymous.key.version,
        ],
        signer,
    );
    assert!(
        dropped.status.success(),
        "{}",
        String::from_utf8_lossy(&dropped.stderr)
    );

    let recorded = page(&f).await;
    assert_eq!(
        recorded
            .events
            .iter()
            .map(|event| &event.action)
            .collect::<Vec<_>>(),
        [
            &ActivityAction::Drop,
            &ActivityAction::Lock,
            &ActivityAction::Add,
            &ActivityAction::Report,
            &ActivityAction::Propose,
            &ActivityAction::Replace,
            &ActivityAction::Add
        ]
    );
    for i in [0, 3, 5, 6] {
        let actor = recorded.events[i].actor.as_ref().unwrap();
        assert_eq!(actor.name, "build-agent@trus");
        assert_eq!(
            actor.attribution,
            api_types::contract::AuthorAttribution::Submitted
        );
        assert_eq!(recorded.events[i].at, NOW);
    }
    assert_eq!(
        recorded.events[1].actor.as_ref().unwrap().attribution,
        api_types::contract::AuthorAttribution::Session
    );
    assert!(recorded.events[2].actor.is_none());
    assert_eq!(
        recorded.events[3].outcome,
        Some(api_types::contract::Outcome::Fail)
    );
    assert!(recorded.events[3].repository.is_some());
    assert!(!recorded.events[0].targets[0].available);
    assert!(!recorded.events[6].targets[0].available);
    assert!(
        !serde_json::to_string(&recorded)
            .unwrap()
            .contains("private report contents")
    );
    f.daemon.shutdown().await.unwrap();

    let reopened = Running::start_in(f._temp).await;
    assert_eq!(page(&reopened).await, recorded);
    assert_eq!(reopened.show(&draft.key).await, locked);
    let legacy = reopened
        .http
        .get(format!(
            "{}/trus/type?name=Legacy&version=1",
            reopened.url()
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(legacy.status(), 200);
}
