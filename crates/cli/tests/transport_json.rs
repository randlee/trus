//! Host-safe transport JSON vectors. Daemon-down mapping uses a missing UDS
//! on Unix; the private core unit test injects a mapped report on every host.

use std::process::Command;

use sc_command::Envelope;
use sc_transport::{AppName, Client, Endpoint, TransportError};
use serde::Serialize;
use serde_json::Value;
use trus_cli::APP_NAME;

#[test]
fn invalid_name_vector() {
    let error = AppName::new("my app").expect_err("name");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "APP.INVALID_NAME");
}

#[test]
fn invalid_endpoint_vector() {
    let error = "not-an-endpoint".parse::<Endpoint>().expect_err("endpoint");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.INVALID_ENDPOINT");
}

#[test]
#[cfg(windows)]
fn missing_tcp_port_vector() {
    let app = AppName::new(APP_NAME).expect("app");
    let error =
        sc_transport::resolve_endpoint(&app, None, None, &sc_transport::TransportConfig::default())
            .expect_err("port");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.MISSING_TCP_PORT");
}

#[test]
fn instance_root_unavailable_vector() {
    if std::env::var_os("WIDGET_VECTOR_CHILD").is_some() {
        assert!(std::env::var_os("WIDGET_UNDECLARED_ENV_CANARY").is_none());
        let app = AppName::new(APP_NAME).expect("app");
        let error = sc_transport::instance_root(&app).expect_err("base");
        assert_mapped(&error);
        assert_eq!(error.code().wire(), "TRANSPORT.INSTANCE_ROOT_UNAVAILABLE");
        return;
    }
    let mut child = Command::new(std::env::current_exe().expect("exe"));
    child.env("WIDGET_UNDECLARED_ENV_CANARY", "1");
    child.env_clear();
    for name in [
        "PATH",
        "SYSTEMROOT",
        "SystemRoot",
        "WINDIR",
        "TMP",
        "TEMP",
        "TMPDIR",
    ] {
        if let Some(value) = std::env::var_os(name) {
            child.env(name, value);
        }
    }
    let status = child
        .args(["instance_root_unavailable_vector", "--exact"])
        .env("WIDGET_VECTOR_CHILD", "1")
        .status()
        .expect("child");
    assert!(status.success());
}

#[cfg(unix)]
#[tokio::test]
async fn daemon_not_running_vector() {
    let dir = tempfile::tempdir().expect("temp");
    let endpoint = Endpoint::Uds(dir.path().join("missing.sock"));
    assert_not_running(endpoint).await;
}

// Windows report-only projection uses an injected CLI reply in the private unit test.
#[cfg(unix)]
async fn assert_not_running(endpoint: Endpoint) {
    let client = Client::new(endpoint).expect("client");
    let error = client.get::<Value>("/health").await.expect_err("down");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "DAEMON.NOT_RUNNING");
}

#[tokio::test]
async fn response_decode_vector() {
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("bind");
    let address = listener.local_addr().expect("addr");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let mut buf = [0_u8; 1024];
        let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
        let body = b"not-json";
        let header = format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        tokio::io::AsyncWriteExt::write_all(&mut stream, header.as_bytes())
            .await
            .expect("head");
        tokio::io::AsyncWriteExt::write_all(&mut stream, body)
            .await
            .expect("body");
    });
    let endpoint = Endpoint::Tcp(address);
    let client = Client::new_with_test_timeouts(
        endpoint,
        std::time::Duration::from_secs(60),
        std::time::Duration::from_secs(60),
    )
    .expect("client");
    let error = client.get::<Value>("/health").await.expect_err("decode");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.RESPONSE_DECODE");
    server.abort();
}

#[tokio::test]
async fn timed_out_vector() {
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .expect("bind");
    let address = listener.local_addr().expect("addr");
    let (reached, expiry) = tokio::sync::oneshot::channel();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let mut buf = [0_u8; 1024];
        let _ = tokio::io::AsyncReadExt::read(&mut stream, &mut buf).await;
        reached.send(()).expect("signal request reached server");
        std::future::pending::<()>().await;
        drop(stream);
    });
    let endpoint = Endpoint::Tcp(address);
    let client = Client::new_with_test_timeouts(
        endpoint,
        std::time::Duration::from_secs(60),
        std::time::Duration::from_secs(60),
    )
    .expect("client");
    let error = client
        .get_with_test_expiry::<Value>("/health", async { expiry.await.expect("server signal") })
        .await
        .expect_err("timeout");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.TIMED_OUT");
    server.abort();
}

#[tokio::test]
async fn request_vector() {
    // Serialization fails before any connection is attempted; this is metadata only.
    let endpoint = Endpoint::Tcp(([127, 0, 0, 1], 0).into());
    let client = Client::new(endpoint).expect("client");
    let error = client
        .post::<Value, _>("/health", &Boom)
        .await
        .expect_err("request");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.REQUEST");
    assert_eq!(sc_transport::cause_text(&error), "builder error");
}

#[tokio::test]
async fn bind_vector() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("missing-parent").join("app.sock");
    let endpoint = Endpoint::Uds(path);
    let error = sc_transport::bind(&endpoint).await.expect_err("bind");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.BIND");
}

#[tokio::test]
#[cfg(unix)]
async fn endpoint_busy_vector() {
    let dir = tempfile::tempdir().expect("temp");
    let endpoint = Endpoint::Uds(dir.path().join("app.sock"));
    let held = sc_transport::bind(&endpoint).await.expect("first");
    let error = sc_transport::bind(&endpoint).await.expect_err("busy");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.ENDPOINT_BUSY");
    drop(held);
}

#[tokio::test]
#[cfg(unix)]
async fn not_a_socket_vector() {
    let dir = tempfile::tempdir().expect("temp");
    let path = dir.path().join("not.sock");
    std::fs::write(&path, b"regular").expect("file");
    let endpoint = Endpoint::Uds(path);
    let error = sc_transport::bind(&endpoint).await.expect_err("file");
    assert_mapped(&error);
    assert_eq!(error.code().wire(), "TRANSPORT.NOT_A_SOCKET");
}

fn assert_mapped(error: &sc_error::Error) {
    let operation = trus_cli::map_transport(error);
    let fields = error.fields();
    let details = fields
        .details
        .into_iter()
        .map(|(key, field)| {
            (
                key.to_owned(),
                serde_json::from_str(&field.to_json()).expect("detail JSON"),
            )
        })
        .collect::<serde_json::Map<_, _>>();
    let mut hints = fields.hints;
    if matches!(
        TransportError::of(error),
        Some(TransportError::DaemonNotRunning { .. })
    ) {
        hints.insert(0, format!("run {APP_NAME} daemon start"));
    }
    let hints = serde_json::json!(hints);
    let envelope: Envelope<Value> = Envelope::from(Err(operation));
    let value = serde_json::to_value(&envelope).expect("envelope");
    assert_eq!(value["ok"], false);
    assert!(value["data"].is_null());
    assert_eq!(value["version"], "1");
    let body = &value["error"];
    assert_eq!(body["schema"], "sc-error/1");
    assert_eq!(body["code"], error.code().wire());
    assert_eq!(body["class"], error.class().name());
    assert_eq!(body["message"], error.message().as_ref());
    assert_eq!(body["details"], Value::Object(details));
    assert_eq!(body["hints"], hints);
    if matches!(
        TransportError::of(error),
        Some(TransportError::DaemonNotRunning { .. })
    ) {
        assert_eq!(body["class"], "UNAVAILABLE");
        assert!(
            body["hints"]
                .as_array()
                .unwrap()
                .contains(&serde_json::json!(format!("run {APP_NAME} daemon start")))
        );
    }
    match std::error::Error::source(error) {
        Some(source) => assert_eq!(body["cause"][0]["message"], source.to_string()),
        None => assert_eq!(body["cause"], serde_json::json!([])),
    }
}

struct Boom;

impl Serialize for Boom {
    fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        Err(serde::ser::Error::custom("boom"))
    }
}
