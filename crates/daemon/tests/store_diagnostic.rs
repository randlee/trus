#![cfg(unix)]

use api_types::contract::{AddRequest, ContractStore, ErrorCode, Fault, TrusResponse};
use sc_observability_types::LogEvent;
use sc_runtime_db_sqlite::SqlWriter;
use sc_storage::Transactional;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

#[path = "support/hang_guard.rs"]
mod hang_guard;

#[tokio::test]
async fn shipped_daemon_drains_one_private_store_diagnostic() {
    let root = tempfile::tempdir().expect("private daemon directory");
    let store = store_sqlite::open(&store_sqlite::OpenConfig::sqlite(
        root.path().join("trus.db"),
    ))
    .await
    .expect("migrate private database");
    let draft: AddRequest =
        serde_json::from_str(include_str!("../../../fixtures/phase-a/pairs/pin.json"))
            .expect("fixture draft");
    store.put_draft(draft, 1, None).await.expect("seed draft");
    store
        .database()
        .transaction(|tx| {
            Box::pin(async {
                tx.execute(
                    "INSERT INTO history (name, version, sequence, data) VALUES ('Pin', '0.1', 'corrupt', '{}')",
                    &[],
                )
                .await
            })
        })
        .await
        .expect("seed invalid history sequence");
    let db = store.database();
    drop(store);

    let config = root.path().join("config");
    std::fs::create_dir(&config).unwrap();
    std::fs::write(
        config.join("default.json"),
        serde_json::json!({
            "database": "trus.db",
            "instance_root": root.path(),
            "allowed_hosts": ["127.0.0.1"],
            "logging": {"enableFileSink": true, "enableConsoleSink": false}
        })
        .to_string(),
    )
    .unwrap();
    let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_trus-daemon"))
        .current_dir(root.path())
        .env_clear()
        .args(["--endpoint", "tcp:127.0.0.1:0"])
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("start shipped daemon");
    let mut stdout = BufReader::new(child.stdout.take().expect("readiness pipe"));
    let mut line = String::new();
    tokio::time::timeout(hang_guard::HANG_GUARD, stdout.read_line(&mut line))
        .await
        .expect("readiness signal")
        .expect("read readiness");
    let address = line
        .trim()
        .strip_prefix("listening on http://")
        .expect("TCP readiness")
        .parse()
        .expect("bound address");
    let client = sc_transport::Client::new(sc_transport::Endpoint::Tcp(address)).unwrap();
    let response: TrusResponse<serde_json::Value> = client
        .get("/trus/type?name=Pin&version=0.1")
        .await
        .expect("contract response");
    assert_eq!(
        response,
        TrusResponse::Error(Fault {
            code: ErrorCode::Unavailable,
            message: "storage unavailable".into(),
        })
    );

    db.apply_schema("ALTER TABLE contract_types RENAME TO contract_types_unavailable")
        .expect("break readiness schema");
    let response = tokio::time::timeout(hang_guard::HANG_GUARD, async {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream
            .write_all(b"GET /ready HTTP/1.0\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    })
    .await
    .expect("readiness response watchdog");
    let (headers, body) = response.split_once("\r\n\r\n").expect("HTTP response");
    assert!(headers.starts_with("HTTP/1.0 500 "), "{headers}");
    let body: serde_json::Value = serde_json::from_str(body).expect("JSON response");
    assert_eq!(body["error"]["schema"], "sc-error/1");
    assert_eq!(body["error"]["code"], "STORE.QUERY");
    assert!(!body.to_string().contains("contract_types"));
    drop(db);

    assert!(
        tokio::process::Command::new("kill")
            .args(["-TERM", &child.id().expect("daemon pid").to_string()])
            .status()
            .await
            .expect("request graceful shutdown")
            .success()
    );
    assert!(
        tokio::time::timeout(hang_guard::HANG_GUARD, child.wait())
            .await
            .expect("daemon drains and exits")
            .expect("wait for daemon")
            .success()
    );

    let log = std::fs::read_to_string(root.path().join("logs/trus.log.jsonl")).expect("real JSONL");
    let diagnostics: Vec<LogEvent> = log
        .lines()
        .map(|line| serde_json::from_str::<LogEvent>(line).expect("canonical log event"))
        .filter(|event| {
            event
                .message
                .as_deref()
                .is_some_and(|text| text.contains("unexpected sqlite transaction failure"))
        })
        .collect();
    assert_eq!(
        diagnostics.len(),
        1,
        "expected exactly one private Store diagnostic"
    );
    let readiness: Vec<LogEvent> = log
        .lines()
        .map(|line| serde_json::from_str::<LogEvent>(line).expect("canonical log event"))
        .filter(|event| {
            event
                .message
                .as_deref()
                .is_some_and(|message| message.contains("sqlite readiness probe failure"))
        })
        .collect();
    assert_eq!(
        readiness.len(),
        1,
        "expected one private readiness diagnostic"
    );
    assert_eq!(readiness[0].target.as_str(), "trus_store_sqlite");
    let message = readiness[0].message.as_deref().expect("diagnostic message");
    assert!(message.contains("DBSQ.SQLITE"), "{message}");
    assert!(
        message.contains("no such table: contract_types"),
        "{message}"
    );
    assert!(
        message.contains("Compare the registered row columns"),
        "{message}"
    );
    assert_eq!(diagnostics[0].target.as_str(), "trus_store_sqlite.contract");
    assert!(
        diagnostics[0]
            .message
            .as_deref()
            .unwrap()
            .contains("invalid stored number")
    );
}
