use super::{Action, Command, Running, guarded_output};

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
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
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
    let endpoint = f.endpoint.clone();
    let root = f.root.clone();
    f.daemon.shutdown().await.expect("shutdown");
    let verify = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command.current_dir(&root).env_clear().args([
            "--endpoint",
            &format!("tcp:{endpoint}"),
            "verify",
            out.to_str().unwrap(),
        ]);
        guarded_output(command)
    };
    assert!(verify().status.success());
    let member = out.join("types/000001.json");
    std::fs::write(&member, "changed").unwrap();
    let changed = verify();
    assert!(!changed.status.success());
    assert!(String::from_utf8_lossy(&changed.stderr).contains("000001.json"));
    std::fs::remove_file(&member).unwrap();
    let missing = verify();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("000001.json"));
}
