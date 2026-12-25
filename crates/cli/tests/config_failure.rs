//! Configuration failures are reported before contacting a daemon.

use std::process::Command;

#[test]
fn malformed_config_is_stderr_and_missing_config_uses_default_transport() {
    let invalid = tempfile::tempdir().expect("temporary cwd");
    std::fs::create_dir(invalid.path().join("config")).expect("config dir");
    std::fs::write(invalid.path().join("config/default.json"), "{").expect("malformed config");
    let run = |cwd: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_trus"))
            .current_dir(cwd)
            .env_clear()
            .args([
                "--endpoint",
                "invalid-endpoint",
                "export",
                "Rust::Type",
                "--version",
                "0.10",
                "--digest",
                "07d779758015b25dff5853ad988cbd62fd8538ee7d577b07fad67efd3d5868a6",
            ])
            .output()
            .expect("run CLI")
    };
    let result = run(invalid.path());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).starts_with("CFG.PARSE "));

    std::fs::remove_file(invalid.path().join("config/default.json")).unwrap();
    std::fs::write(invalid.path().join("config/local.json"), "{").unwrap();
    let result = run(invalid.path());
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).starts_with("CFG.PARSE "));

    let empty = tempfile::tempdir().expect("empty cwd");
    let result = run(empty.path());
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("TRANSPORT.INVALID_ENDPOINT"));
}

async fn packaged_export_sources(
    local: Option<&str>,
    project_env: Option<&str>,
    sc_env: Option<&str>,
    flag: Option<&str>,
) {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

    let root = tempfile::tempdir().unwrap();
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let endpoint = format!("tcp:{}", listener.local_addr().unwrap());
    let source = |value: &str| {
        if value == "listener" {
            endpoint.clone()
        } else {
            value.to_owned()
        }
    };
    if let Some(local) = local {
        std::fs::create_dir(root.path().join("config")).unwrap();
        let config = serde_json::json!({"endpoint": source(local)});
        std::fs::write(root.path().join("config/local.json"), config.to_string()).unwrap();
    }
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap();
    let digest = fixture["export_query"]["digest"].as_str().unwrap();
    let body = fixture["export_response"].to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_trus"));
    child.current_dir(root.path()).env_clear().args([
        "--json",
        "export",
        "Rust::Type",
        "--version",
        "0.10",
        "--digest",
        digest,
    ]);
    for (name, value) in [("TRUS__ENDPOINT", project_env), ("SC_ENDPOINT", sc_env)] {
        if let Some(value) = value {
            child.env(name, source(value));
        }
    }
    if let Some(flag) = flag {
        child.args(["--endpoint", &source(flag)]);
    }
    let process = tokio::task::spawn_blocking(move || child.output().unwrap());
    tokio::pin!(process);
    let serve = async {
        let (socket, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(socket);
        let mut line = String::new();
        stream.read_line(&mut line).await.unwrap();
        assert!(line.starts_with("GET /trus/export?"), "{line}");
        loop {
            line.clear();
            assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
            if line == "\r\n" {
                break;
            }
        }
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
    };
    let output = tokio::time::timeout(std::time::Duration::from_secs(120), async {
        tokio::select! {
            biased;
            () = serve => process.await.unwrap(),
            output = &mut process => panic!("CLI did not reach configured endpoint: {:?}", output.unwrap()),
        }
    }).await.expect("CLI integration hang guard");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(actual, fixture["export_response"]);
}

#[tokio::test]
async fn packaged_cli_honors_local_config_endpoint() {
    packaged_export_sources(Some("listener"), None, None, None).await;
}

#[tokio::test]
async fn packaged_cli_honors_project_environment_endpoint() {
    packaged_export_sources(None, Some("listener"), None, None).await;
}

#[tokio::test]
async fn packaged_cli_preserves_endpoint_precedence() {
    packaged_export_sources(Some("invalid-local"), Some("listener"), None, None).await;
    packaged_export_sources(
        Some("invalid-local"),
        Some("invalid-project-env"),
        Some("listener"),
        None,
    )
    .await;
    packaged_export_sources(
        Some("invalid-local"),
        Some("invalid-project-env"),
        Some("invalid-sc-endpoint"),
        Some("listener"),
    )
    .await;
}
