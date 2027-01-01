//! Core report-only projection with a declared CLI outcome, without a socket.
//! Actual TransportError mapping remains covered by the Unix missing-UDS test.

use super::*;

#[tokio::test]
async fn report_only_keeps_an_injected_daemon_down_report() {
    let endpoint = "tcp:127.0.0.1:0";
    let action = format!("run {APP_NAME} daemon start");
    let operation = sc_transport::codes::daemon_not_running(endpoint)
        .with_field("endpoint", endpoint)
        .with_source(std::io::Error::other("controlled refusal"));
    let (code, text) = transport_report(&operation, false);
    assert_eq!(code, ExitCode::from(1));
    assert_eq!(
        text,
        format!("DAEMON.NOT_RUNNING: {endpoint}: controlled refusal; {action}")
    );
    let operation = map_transport(&operation);
    let failure: Envelope<Value> = Envelope::from(Err(operation));
    let report = serde_json::to_string(&failure).expect("failure report");
    let args = [
        "--json".into(),
        "--endpoint".into(),
        endpoint.into(),
        "export".into(),
        "Rust::Type".into(),
        "--version".into(),
        "0.10".into(),
        "--digest".into(),
        "07d779758015b25dff5853ad988cbd62fd8538ee7d577b07fad67efd3d5868a6".into(),
    ];
    let command = parse(&args).expect("parse");
    let Command::Op(command) = command else {
        panic!("expected a report-only operation");
    };
    let called = std::cell::Cell::new(false);
    let (code, text) = execute_inner(command, async |_, flag, path, body, json| {
        called.set(true);
        assert_eq!(flag, Some(endpoint));
        assert_eq!(
            path,
            "/trus/export?name=Rust::Type&version=0.10&digest=07d779758015b25dff5853ad988cbd62fd8538ee7d577b07fad67efd3d5868a6"
        );
        assert!(body.is_null());
        assert!(json);
        Ok(Reply::Report(ExitCode::from(1), report))
    })
    .await
    .expect("configured command");
    assert!(
        called.get(),
        "the parsed request reached the injected sender"
    );
    assert_eq!(code, ExitCode::from(1));
    let body: Value = serde_json::from_str(&text).expect("json");
    assert_eq!(body["ok"], false);
    assert!(body["data"].is_null());
    assert_eq!(body["version"], "1");
    assert_eq!(body["error"]["schema"], "sc-error/1");
    assert_eq!(body["error"]["code"], "DAEMON.NOT_RUNNING");
    assert_eq!(body["error"]["class"], "UNAVAILABLE");
    assert_eq!(
        body["error"]["message"],
        format!("No listener is accepting connections on {endpoint}.")
    );
    assert_eq!(body["error"]["details"]["endpoint"], endpoint);
    assert!(
        body["error"]["hints"]
            .as_array()
            .unwrap()
            .contains(&json!(action))
    );
    assert_eq!(body["error"]["cause"][0]["message"], "controlled refusal");
    assert!(matches!(
        parse(&["daemon".into(), "start".into()]).expect("start"),
        Command::DaemonStart { json: false }
    ));
    let binary = daemon_binary().expect("binary");
    assert!(
        binary
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == format!("{APP_NAME}-daemon"))
    );
}

#[test]
fn transport_text_uses_one_decode_fact_and_deduplicates_recovery() {
    let decode = sc_transport::codes::response_decode(200, "not-json")
        .with_source(std::io::Error::other("invalid JSON"));
    assert_eq!(
        error_line(&decode, true),
        "TRANSPORT.RESPONSE_DECODE: http 200: invalid JSON: not-json; Compare the HTTP status, the decode cause, and body_preview with the requested type."
    );

    let recovery = "set TransportConfig::tcp_port or pass a tcp: endpoint override; this crate has no default port";
    let missing_port = sc_transport::codes::missing_tcp_port(recovery);
    assert_eq!(
        error_line(&missing_port, true),
        format!("TRANSPORT.MISSING_TCP_PORT: {recovery}")
    );
}

fn contract_fixture() -> Value {
    serde_json::from_str(include_str!("../../../../ui/test/contract-wire.json")).unwrap()
}

async fn submission(
    args: &[String],
    identity: Option<&str>,
    team: Option<&str>,
    expected_path: &str,
    expected: &Value,
) {
    let Command::Op(op) = parse_with_identity(args, identity, team).unwrap() else {
        panic!("expected operation");
    };
    let pin = contract_fixture()["show_response"]["data"]["pin"].clone();
    let payload = if expected_path == "/trus/types" {
        &pin
    } else {
        &expected["key"]
    };
    let (status, stdout) = execute_inner(op, async |_, _, path, body, flag| {
        assert_eq!(path, expected_path);
        assert_eq!(body, expected);
        assert!(!flag);
        Ok(Reply::Value(json!({"ok": true, "data": payload})))
    })
    .await
    .unwrap();
    assert_eq!(status, ExitCode::SUCCESS);
    assert_eq!(stdout, payload.to_string());
}

#[tokio::test]
async fn definition_outcomes_and_drop_keep_the_exact_request() {
    let f = contract_fixture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("definition.json");
    let args = ["add", "Rust::Type", "--definition", path.to_str().unwrap()].map(String::from);
    let mut body = f["add_request"].clone();
    for outcome in ["pass", "fail", "skip"] {
        body["schema_match"]["outcome"] = json!(outcome);
        std::fs::write(&path, body.to_string()).unwrap();
        submission(&args, None, None, "/trus/types", &body).await;
    }
    for field in ["model_hash", "schema_hash"] {
        let mut mismatched = body.clone();
        mismatched["schema_match"][field] = json!("0".repeat(64));
        std::fs::write(&path, mismatched.to_string()).unwrap();
        assert_eq!(parse(&args).unwrap_err().code, CONTRACT_INPUT_INVALID);
    }
    std::fs::write(&path, "{").unwrap();
    assert_eq!(parse(&args).unwrap_err().exit_code, 2);
    let args = ["drop", "Rust::Type", "--version", "0.10"].map(String::from);
    submission(&args, None, None, "/trus/types/drop", &f["drop_request"]).await;
    for command in ["lock", "unlock", "release"] {
        assert!(parse(&[command.into()]).is_err());
    }
}

#[tokio::test]
async fn signoffs_inject_identity_before_transport_and_reports_do_not_need_it() {
    let f = contract_fixture();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("submission.json");
    for (flag, fixture, response_path) in [
        ("--review", "first_review", "/trus/types/review"),
        ("--evidence", "qa_request", "/trus/evidence"),
        ("--evidence", "report_request", "/trus/evidence"),
    ] {
        let expected = f[fixture].clone();
        let mut input = expected.clone();
        let args = ["add", flag, path.to_str().unwrap()].map(String::from);
        std::fs::write(&path, input.to_string()).unwrap();
        if fixture == "report_request" {
            submission(&args, None, None, response_path, &expected).await;
            continue;
        }
        assert_eq!(
            parse(&args).unwrap_err().cause,
            "sign-off file must omit reviewer"
        );
        let reviewer = if fixture == "first_review" {
            input.as_object_mut().unwrap().remove("reviewer")
        } else {
            input["evidence"]["data"]
                .as_object_mut()
                .unwrap()
                .remove("reviewer")
        };
        let reviewer = reviewer.as_ref().and_then(Value::as_str).unwrap();
        let (identity, team) = reviewer.split_once('@').unwrap();
        std::fs::write(&path, input.to_string()).unwrap();
        submission(&args, Some(identity), Some(team), response_path, &expected).await;
        for invalid in [None, Some(""), Some("bad@part"), Some("é")] {
            for (first, second, variable) in [
                (invalid, Some(team), "ATM_IDENTITY"),
                (Some(identity), invalid, "ATM_TEAM"),
            ] {
                let error = parse_with_identity(&args, first, second).unwrap_err();
                assert_eq!(error.exit_code, 2);
                assert!(error.cause.contains(variable));
            }
        }
        let mut conflict = args.to_vec();
        conflict.extend(["--definition".into(), path.to_str().unwrap().into()]);
        assert_eq!(parse(&conflict).unwrap_err().code, CONTRACT_INPUT_INVALID);
    }
}

#[tokio::test]
async fn export_returns_exact_bytes_or_a_typed_error() {
    let f = contract_fixture();
    let digest = f["export_query"]["digest"].as_str().unwrap();
    let args = [
        "export",
        "Rust::Type",
        "--version",
        "0.10",
        "--digest",
        digest,
    ];
    let exported = f["export_response"]["data"]["definition_json"]
        .as_str()
        .unwrap();
    let preimage =
        format!(r#"["trus-definition-v1",{{"name":"Rust::Type","version":"0.10"}},{exported}]"#);
    assert_eq!(sha256_hex(preimage.as_bytes()), digest);

    for (mode, response, status, text) in [
        (None, &f["export_response"], 0, exported.to_owned()),
        (
            Some("--json"),
            &f["export_response"],
            0,
            f["export_response"].to_string(),
        ),
        (
            None,
            &f["fault_response"],
            1,
            "PIN_MISMATCH: pin does not match".into(),
        ),
        (
            None,
            &f["legacy_input_fault"],
            2,
            "INPUT_INVALID: invalid input".into(),
        ),
        (
            None,
            &f["unknown_fault"],
            1,
            "UNAVAILABLE: unexpected daemon response".into(),
        ),
    ] {
        let args: Vec<_> = args.into_iter().chain(mode).map(String::from).collect();
        let Command::Op(op) = parse(&args).unwrap() else {
            panic!("expected operation")
        };
        let (code, output) = execute_inner(op, async |_, _, path, body, json| {
            assert_eq!(
                path,
                format!("/trus/export?name=Rust::Type&version=0.10&digest={digest}")
            );
            assert!(body.is_null());
            assert_eq!(json, mode.is_some());
            Ok(Reply::Value(response.clone()))
        })
        .await
        .unwrap();
        assert_eq!(code, ExitCode::from(status));
        if mode.is_some() {
            assert_eq!(
                serde_json::from_str::<Value>(&output).unwrap(),
                serde_json::from_str::<Value>(&text).unwrap()
            );
        } else {
            assert_eq!(output, text);
        }
    }
}

#[test]
fn output_writer_propagates_write_and_flush_failures() {
    struct Broken {
        fail_flush: bool,
    }
    impl std::io::Write for Broken {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            if self.fail_flush {
                Ok(bytes.len())
            } else {
                Err(std::io::Error::other("write failed"))
            }
        }
        fn flush(&mut self) -> std::io::Result<()> {
            if self.fail_flush {
                Err(std::io::Error::other("flush failed"))
            } else {
                Ok(())
            }
        }
    }
    assert!(write_response(&mut Broken { fail_flush: false }, "definition", true).is_err());
    assert!(write_response(&mut Broken { fail_flush: true }, "definition", true).is_err());
    let mut bytes = Vec::new();
    write_response(&mut bytes, "definition", true).unwrap();
    assert_eq!(bytes, b"definition");
}
