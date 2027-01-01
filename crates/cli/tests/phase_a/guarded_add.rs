use std::process::Output;

use api_types::contract::{AddRequest, Outcome, Pin, StoredType, TypeKey, TypeState};
use serde_json::{Value, json};

use super::Running;

fn definition(f: &Running, name: &str, version: &str, source: &str) -> AddRequest {
    let mut request = f.add_request(name, version);
    request.definition.samples[0].source = source.into();
    request
}

fn guarded_add(f: &Running, request: &AddRequest, digest: &str) -> Output {
    let mut authored = request.clone();
    authored.if_draft_digest = None;
    let path = f.write(
        "guarded-add.json",
        &serde_json::to_value(authored).expect("guarded definition JSON"),
    );
    f.cli(
        &[
            "add",
            &request.key.name,
            "--definition",
            path.to_str().expect("definition path"),
            "--if-draft-digest",
            digest,
        ],
        None,
    )
}

fn reviewed(f: &Running, pin: &Pin, outcome: Outcome) {
    let path = f.write(
        "guarded-review.json",
        &json!({"pin":pin,"outcome":outcome,"notes":"controlled review"}),
    );
    let output = f.cli(
        &["add", "--review", path.to_str().expect("review path")],
        Some(("reviewer", "trus")),
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn pin_from(output: Output) -> Pin {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let body: Value = serde_json::from_slice(&output.stdout).expect("CLI add envelope");
    serde_json::from_value(body["data"].clone()).expect("CLI pin")
}

fn assert_refused(output: Output, message: &str) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let fault: Value = serde_json::from_slice(&output.stderr).expect("CLI fault envelope");
    assert_eq!(fault["ok"], false);
    assert_eq!(fault["error"]["message"], message);
}

async fn assert_unchanged(f: &Running, before: &StoredType) {
    assert_eq!(f.show(&before.pin.key).await, *before);
}

fn cli_show(f: &Running, key: &TypeKey) -> Value {
    let output = f.cli(&["show", &key.name, "--version", &key.version], None);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("CLI show envelope")
}

#[tokio::test]
async fn guarded_add_orders_reviews_checks_full_state_and_preserves_legacy_add() {
    let f = Running::start().await;
    let missing = definition(&f, "Rust::GuardInsert", "1.0", "inserted source");
    let inserted = pin_from(guarded_add(&f, &missing, &"0".repeat(64)));
    let inserted_state = f.show(&inserted.key).await;
    assert_eq!(inserted_state.pin, inserted);
    assert_eq!(inserted_state.state, TypeState::Draft);
    assert!(inserted_state.sign_offs.is_empty());
    assert!(inserted_state.history.is_empty());

    let first = f.add(&f.add_request("Rust::GuardPass", "1.0"));
    reviewed(&f, &first, Outcome::Pass);
    let before_pass_replace = f.show(&first.key).await;
    assert_eq!(before_pass_replace.state, TypeState::Proposed);
    let exact = cli_show(&f, &first.key);
    assert_eq!(exact["data"]["state"], "proposed");
    assert_eq!(exact["data"]["pin"], json!(first));
    assert_eq!(
        exact["data"]["sign_offs"]
            .as_array()
            .map(|items| items.len()),
        Some(1)
    );
    assert_eq!(exact["data"]["sign_offs"][0]["stage"], "first");
    assert_eq!(exact["data"]["sign_offs"][0]["reviewer"], "reviewer@trus");
    assert_eq!(exact["data"]["sign_offs"][0]["outcome"], "pass");
    let replacement = definition(
        &f,
        &first.key.name,
        &first.key.version,
        "changed after pass",
    );
    assert_refused(
        guarded_add(&f, &replacement, &first.digest),
        "type is not an unreviewed draft",
    );
    assert_unchanged(&f, &before_pass_replace).await;

    let draft = f.add(&f.add_request("Rust::GuardReplace", "1.0"));
    let replacement = definition(
        &f,
        &draft.key.name,
        &draft.key.version,
        "matching replacement",
    );
    let replaced = pin_from(guarded_add(&f, &replacement, &draft.digest));
    assert_ne!(replaced.digest, draft.digest);
    let replacement_state = f.show(&replaced.key).await;
    assert_eq!(replacement_state.pin, replaced);
    assert_eq!(replacement_state.state, TypeState::Draft);
    assert!(replacement_state.sign_offs.is_empty());
    assert!(replacement_state.history.is_empty());

    for (name, outcome) in [
        ("Rust::GuardFail", Outcome::Fail),
        ("Rust::GuardSkip", Outcome::Skip),
    ] {
        let pin = f.add(&f.add_request(name, "1.0"));
        reviewed(&f, &pin, outcome);
        let before = f.show(&pin.key).await;
        assert_eq!(before.state, TypeState::Draft);
        assert_eq!(before.sign_offs.len(), 1);
        assert_eq!(before.sign_offs[0].outcome, outcome);
        let replacement = definition(&f, name, "1.0", "must remain unchanged");
        assert_refused(
            guarded_add(&f, &replacement, &pin.digest),
            "type is not an unreviewed draft",
        );
        assert_unchanged(&f, &before).await;
    }

    let stale = f.add(&f.add_request("Rust::GuardStale", "1.0"));
    let before_stale = f.show(&stale.key).await;
    let replacement = definition(&f, &stale.key.name, &stale.key.version, "stale replacement");
    assert_refused(
        guarded_add(&f, &replacement, &"f".repeat(64)),
        "pin does not match",
    );
    assert_unchanged(&f, &before_stale).await;

    let legacy = f.add(&f.add_request("Rust::LegacyReplace", "1.0"));
    reviewed(&f, &legacy, Outcome::Pass);
    let legacy_replacement = definition(&f, &legacy.key.name, &legacy.key.version, "legacy path");
    let legacy_pin = f.add(&legacy_replacement);
    let legacy_state = f.show(&legacy_pin.key).await;
    assert_eq!(legacy_state.pin, legacy_pin);
    assert_eq!(legacy_state.state, TypeState::Draft);
    assert!(legacy_state.sign_offs.is_empty());

    let listed = f.cli(&["list"], None);
    assert!(listed.status.success());
    let catalogue: Value = serde_json::from_slice(&listed.stdout).expect("CLI list envelope");
    assert!(
        catalogue["data"]
            .as_array()
            .is_some_and(|items| { items.iter().any(|item| item["pin"] == json!(legacy_pin)) })
    );
    f.daemon.shutdown().await.expect("daemon shutdown");
}
