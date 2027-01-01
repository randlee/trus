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
    let endpoint = Endpoint::Tcp((std::net::Ipv4Addr::LOCALHOST, 0).into());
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

fn contract_fixture() -> Value {
    serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap()
}

async fn exchange(args: &[&str], status: u16, response: &Value) -> (String, Vec<u8>, bool, String) {
    use std::time::Duration;
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap();
    let endpoint = format!("tcp:{}", listener.local_addr().unwrap());
    let mut argv = vec!["--endpoint".to_owned(), endpoint];
    argv.extend(args.iter().map(|value| (*value).to_owned()));
    let trus_cli::Command::Op(operation) =
        trus_cli::parse_with_identity(&argv, Some("agent"), Some("team")).unwrap()
    else {
        panic!("expected report-only operation");
    };
    let serve = async {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        let mut request_line = String::new();
        stream.read_line(&mut request_line).await.unwrap();
        let mut length = 0;
        loop {
            let mut header = String::new();
            assert_ne!(stream.read_line(&mut header).await.unwrap(), 0);
            if header == "\r\n" {
                break;
            }
            if let Some((name, value)) = header.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap();
            }
        }
        let mut request_body = vec![0; length];
        stream.read_exact(&mut request_body).await.unwrap();
        let body = response.to_string();
        let reason = if status == 404 { "Not Found" } else { "OK" };
        let wire = format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.get_mut().write_all(wire.as_bytes()).await.unwrap();
        (request_line, request_body)
    };
    let ((line, body), (code, output)) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(serve, trus_cli::execute(operation))
    })
    .await
    .expect("fixture watchdog");
    (line, body, code == std::process::ExitCode::SUCCESS, output)
}

#[tokio::test]
async fn list_and_show_use_get_with_exact_queries_and_existing_outputs() {
    let wire = contract_fixture();
    let listed = &wire["list_response"];
    for (args, line) in [
        (vec!["list"], "GET /trus/types HTTP/1.1\r\n"),
        (
            vec!["list", "--version", "series:1.0"],
            "GET /trus/types?version=series%3A1.0 HTTP/1.1\r\n",
        ),
    ] {
        let (request, body, passed, output) = exchange(&args, 200, listed).await;
        assert_eq!(request, line);
        assert!(body.is_empty() && passed);
        assert_eq!(
            serde_json::from_str::<Value>(&output).unwrap(),
            listed["data"]
        );
    }
    let shown = &wire["show_response"];
    let args = ["show", "Rust::Type", "--version", "0.10", "--json"];
    let (request, body, passed, output) = exchange(&args, 200, shown).await;
    assert_eq!(
        request,
        "GET /trus/type?name=Rust%3A%3AType&version=0.10 HTTP/1.1\r\n"
    );
    assert!(body.is_empty() && passed);
    let envelope: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(&envelope, shown);
    assert_eq!(envelope["data"]["state"], "proposed");
    assert_eq!(envelope["data"]["sign_offs"][0]["reviewer"], "author@team");

    let mut discussed = shown.clone();
    discussed["data"]["discussion"] = serde_json::json!([
        {"pin":"earlier", "text":"first"}, {"pin":"current", "text":"second"}
    ]);
    let (_, _, passed, output) = exchange(
        &["show", "Rust::Type", "--version", "0.10"],
        200,
        &discussed,
    )
    .await;
    assert!(passed);
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap()["discussion"],
        discussed["data"]["discussion"]
    );

    let fault =
        serde_json::json!({"ok":false,"error":{"code":"NOT_FOUND","message":"type not found"}});
    let (_, _, passed, output) = exchange(&args, 404, &fault).await;
    assert!(!passed);
    assert_eq!(serde_json::from_str::<Value>(&output).unwrap(), fault);

    let digest = wire["export_query"]["digest"].as_str().unwrap();
    let (_, _, passed, output) = exchange(
        &[
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            digest,
        ],
        200,
        &wire["export_response"],
    )
    .await;
    assert!(passed);
    assert_eq!(
        output,
        wire["export_response"]["data"]["definition_json"]
            .as_str()
            .unwrap()
    );
}

#[tokio::test]
async fn only_the_definition_flag_supplies_the_guard() {
    let wire = contract_fixture();
    let reply = serde_json::json!({"ok":true,"data":wire["show_response"]["data"]["pin"]});
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("definition.json");
    let mut draft = wire["add_request"].clone();
    std::fs::write(&path, draft.to_string()).unwrap();
    let digest = "a".repeat(64);
    let definition = ["add", "Rust::Type", "--definition", path.to_str().unwrap()];
    let mut guarded = definition.to_vec();
    guarded.extend(["--if-draft-digest", &digest]);
    for (args, guard) in [
        (definition.as_slice(), None),
        (guarded.as_slice(), Some(&digest)),
    ] {
        let (line, bytes, passed, _) = exchange(args, 200, &reply).await;
        assert_eq!(line, "POST /trus/types HTTP/1.1\r\n");
        assert!(passed);
        let actual: Value = serde_json::from_slice(&bytes).unwrap();
        let mut expected = draft.clone();
        expected["submitted_actor"] = serde_json::json!("agent@team");
        if let Some(value) = guard {
            expected["if_draft_digest"] = serde_json::json!(value);
        }
        assert_eq!(actual, expected);
    }

    let rejects = |args: &[&str]| {
        let args = args
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>();
        trus_cli::parse(&args).unwrap_err()
    };
    for flag in ["--review", "--evidence"] {
        let error = rejects(&[
            "add",
            flag,
            path.to_str().unwrap(),
            "--if-draft-digest",
            &digest,
        ]);
        assert_eq!(error.exit_code, 2);
        assert_eq!(error.code, "INPUT_INVALID");
    }
    let mut invalid = definition.to_vec();
    invalid.extend(["--if-draft-digest", "bad"]);
    assert!(rejects(&invalid).cause.contains("64 lowercase hexadecimal"));
    for authored in [Value::Null, serde_json::json!(digest)] {
        draft["if_draft_digest"] = authored;
        std::fs::write(&path, draft.to_string()).unwrap();
        for args in [definition.as_slice(), guarded.as_slice()] {
            assert!(
                rejects(args)
                    .cause
                    .contains("definition file must omit if_draft_digest")
            );
        }
    }

    let positional = serde_json::json!([draft["key"], draft["definition"], draft["schema_match"]]);
    std::fs::write(&path, positional.to_string()).unwrap();
    let (_, bytes, passed, _) = exchange(&definition, 200, &reply).await;
    assert!(passed);
    let mut expected = wire["add_request"].clone();
    expected["submitted_actor"] = serde_json::json!("agent@team");
    assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), expected);
    for authored in [Value::Null, serde_json::json!(digest)] {
        let mut positional = positional.clone();
        positional.as_array_mut().unwrap().push(authored);
        std::fs::write(&path, positional.to_string()).unwrap();
        for args in [definition.as_slice(), guarded.as_slice()] {
            assert!(
                rejects(args)
                    .cause
                    .contains("definition file must omit if_draft_digest")
            );
        }
    }

    let help = rejects(&["add", "--help"]).help.unwrap();
    for term in [
        "pin",
        "outcome",
        "pass/fail/skip",
        "notes",
        "ATM_IDENTITY",
        "ATM_TEAM",
    ] {
        assert!(help.contains(term), "missing {term}: {help}");
    }
    let help = help.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(help.contains(
        "Insert if absent, or replace an unreviewed Draft with the expected digest; an actively rejected Draft requires a different definition and matching expected digest"
    ));
    assert_eq!(rejects(&["show", "Rust::Type"]).exit_code, 2);
}

#[tokio::test]
async fn comment_uses_checked_environment_identity_and_plain_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("comment.txt");
    std::fs::write(&path, "plain text\nnot JSON").unwrap();
    let digest = "a".repeat(64);
    let args = [
        "comment",
        "Rust::Type",
        "--version",
        "0.10",
        "--digest",
        &digest,
        "--file",
        path.to_str().unwrap(),
    ];
    let argv: Vec<String> = args.iter().map(|s| (*s).into()).collect();
    for (identity, team) in [
        (None, Some("team")),
        (Some("bad name"), Some("team")),
        (Some("agent"), None),
        (Some("agent"), Some("bad team")),
    ] {
        assert!(trus_cli::parse_with_identity(&argv, identity, team).is_err());
    }
    let response = serde_json::json!({"ok":true,"data":{}});
    let (line, bytes, passed, _) = exchange(&args, 200, &response).await;
    assert!(passed);
    assert_eq!(line, "POST /trus/types/comment HTTP/1.1\r\n");
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).unwrap(),
        serde_json::json!({"pin":{"key":{"name":"Rust::Type","version":"0.10"},"digest":digest},"text":"plain text\nnot JSON","submitted_by":"agent@team"})
    );
}
