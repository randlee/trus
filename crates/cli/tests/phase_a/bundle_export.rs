use super::{Action, Command, Running, guarded_output};
use serde_json::{Value, json};
use std::process::Output;

fn json_success(result: &Output) {
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(result.stderr.is_empty());
    assert_eq!(
        serde_json::from_slice::<Value>(&result.stdout).unwrap(),
        json!({"ok":true,"data":null})
    );
}

fn json_failure(result: &Output, diagnostic: &str) {
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let fault: Value = serde_json::from_slice(&result.stderr).unwrap();
    assert_eq!(fault["ok"], false);
    assert_eq!(fault["error"]["code"], "UNAVAILABLE");
    assert!(
        fault["error"]["message"]
            .as_str()
            .unwrap()
            .contains(diagnostic)
    );
}

#[tokio::test]
async fn export_then_verify_without_daemon() {
    let f = Running::start().await;
    let cookie = f.login().await;
    let pin = f.add(&f.add_request("Bundle::Fixture", "1.0"));
    f.review(&pin, "first", "team");
    let (status, body) = f
        .group(&cookie, Action::Lock, std::slice::from_ref(&pin))
        .await;
    assert!(status.is_success(), "{body}");
    let draft = f.add(&f.add_request("DraftFixture", "1.0"));
    let single = f.cli(
        &[
            "export",
            &pin.key.name,
            "--version",
            &pin.key.version,
            "--digest",
            &pin.digest,
        ],
        None,
    );
    assert!(
        single.status.success(),
        "{}",
        String::from_utf8_lossy(&single.stderr)
    );
    let single: serde_json::Value = serde_json::from_slice(&single.stdout).unwrap();
    let out = f._temp.path().join("bundle");
    let result = f.cli(
        &[
            "export",
            "--all",
            "--state",
            "locked",
            "--out",
            out.to_str().unwrap(),
        ],
        None,
    );
    json_success(&result);
    let empty = f._temp.path().join("empty");
    let failed = f.cli(
        &[
            "export",
            "--all",
            "--state",
            "released",
            "--out",
            empty.to_str().unwrap(),
        ],
        None,
    );
    json_failure(&failed, "no released types to export");
    assert!(!empty.exists());
    let plain_bundle = f._temp.path().join("plain-bundle");
    let plain_export = |state, path: &std::path::Path| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command.current_dir(&f.root).env_clear().args([
            "--endpoint",
            &format!("tcp:{}", f.endpoint),
            "export",
            "--all",
            "--state",
            state,
            "--out",
            path.to_str().unwrap(),
        ]);
        guarded_output(command)
    };
    let plain = plain_export("locked", &plain_bundle);
    assert!(plain.status.success());
    assert!(plain.stdout.is_empty() && plain.stderr.is_empty());
    let failed = plain_export("released", &empty);
    assert_eq!(failed.status.code(), Some(1));
    assert!(failed.stdout.is_empty());
    assert_eq!(failed.stderr, b"no released types to export\n");
    assert!(!empty.exists());

    let index: serde_json::Value =
        serde_json::from_slice(&std::fs::read(out.join("index.json")).unwrap()).unwrap();
    assert_eq!(index["types"].as_array().unwrap().len(), 1);
    assert_eq!(
        index["types"][0]["pin"],
        serde_json::to_value(&pin).unwrap()
    );
    assert_ne!(
        index["types"][0]["pin"],
        serde_json::to_value(&draft).unwrap()
    );
    assert_eq!(
        std::fs::read(out.join("types/000001.json")).unwrap(),
        single["data"]["definition_json"]
            .as_str()
            .unwrap()
            .as_bytes()
    );
    let root = f.root.clone();
    f.daemon.shutdown().await.expect("shutdown");
    let verify = |json| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command.current_dir(&root).env_clear().args([
            "--endpoint",
            "not-an-endpoint",
            "verify",
            out.to_str().unwrap(),
        ]);
        if json {
            command.arg("--json");
        }
        guarded_output(command)
    };
    let verified = verify(false);
    assert!(verified.status.success());
    assert!(verified.stdout.is_empty() && verified.stderr.is_empty());
    json_success(&verify(true));
    let member = out.join("types/000001.json");
    std::fs::write(&member, "changed").unwrap();
    let changed = verify(false);
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("000001.json"));
    json_failure(&verify(true), "000001.json");
    std::fs::remove_file(&member).unwrap();
    let missing = verify(false);
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("000001.json"));
    json_failure(&verify(true), "000001.json");
}
