use std::process::Command;

fn guarded_output(mut command: Command) -> std::process::Output {
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let _ = send.send(command.output());
    });
    receive
        .recv_timeout(std::time::Duration::from_secs(120))
        .expect("child process hang guard")
        .expect("child process")
}

use serde_json::{Value, json};

#[cfg(unix)]
#[test]
fn non_unicode_file_argument_reports_usage_in_text_and_json_modes() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let cwd = tempfile::tempdir().unwrap();
    for json_mode in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command
            .current_dir(cwd.path())
            .env_clear()
            .env("HOME", cwd.path())
            .args(json_mode.then_some("--json"))
            .args(["add", "--review"])
            .arg(OsString::from_vec(b"private-\xff.json".to_vec()));
        let result = guarded_output(command);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert_eq!(
            String::from_utf8(result.stderr).unwrap(),
            "CLI.USAGE arguments must be valid Unicode — run with --help\n"
        );
    }
}

#[test]
fn local_contract_failures_keep_stdout_empty_and_use_exit_two() {
    let cwd = tempfile::tempdir().unwrap();
    let review = cwd.path().join("review.json");
    std::fs::write(
        &review,
        json!({
            "pin":{"key":{"name":"Rust::Type","version":"0.10"},"digest":"1".repeat(64)},
            "outcome":"pass","notes":"fixture"
        })
        .to_string(),
    )
    .unwrap();
    for json_mode in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command
            .current_dir(cwd.path())
            .env_clear()
            .env("HOME", cwd.path())
            .args(json_mode.then_some("--json"))
            .args(["--endpoint", "invalid-endpoint", "add", "--review"])
            .arg(&review);
        let result = guarded_output(command);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        if json_mode {
            let error: Value = serde_json::from_slice(&result.stderr).unwrap();
            assert_eq!(
                error,
                json!({"ok":false,"error":{"code":"INPUT_INVALID","message":"set a valid ATM_IDENTITY"}})
            );
        } else {
            assert_eq!(result.stderr, b"INPUT_INVALID: set a valid ATM_IDENTITY\n");
        }
    }
}

#[test]
fn contract_local_endpoint_errors_preserve_scaffold_diagnostic() {
    let cwd = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
    command
        .current_dir(cwd.path())
        .env_clear()
        .env("HOME", cwd.path())
        .args([
            "--json",
            "--endpoint",
            "invalid-endpoint",
            "drop",
            "Rust::Type",
            "--version",
            "0.10",
        ]);
    let result = guarded_output(command);
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        result.stderr,
        b"TRANSPORT.INVALID_ENDPOINT: invalid-endpoint: endpoint must start with uds: or tcp:; Use uds:<path> or tcp:<socket-addr>.\n"
    );
}

#[tokio::test]
async fn contract_binary_sends_drop_as_post_and_export_as_get() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    let f: Value =
        serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let digest = f["export_query"]["digest"].as_str().unwrap();
    let export_path = format!("/trus/export?name=Rust::Type&version=0.10&digest={digest}");
    for (args, request_line, request_body, reply, status, stdout, stderr) in [
        (
            vec!["drop", "Rust::Type", "--version", "0.10"],
            "POST /trus/types/drop HTTP/1.1".into(),
            Some(f["drop_request"].clone()),
            json!({"ok":true,"data":f["drop_request"]}),
            200,
            format!("{}\n", f["drop_request"]),
            "",
        ),
        (
            vec![
                "export",
                "Rust::Type",
                "--version",
                "0.10",
                "--digest",
                digest,
            ],
            format!("GET {export_path} HTTP/1.1"),
            None,
            f["export_response"].clone(),
            200,
            f["export_response"]["data"]["definition_json"]
                .as_str()
                .unwrap()
                .into(),
            "",
        ),
        (
            vec![
                "export",
                "Rust::Type",
                "--version",
                "0.10",
                "--digest",
                digest,
                "--json",
            ],
            format!("GET {export_path} HTTP/1.1"),
            None,
            json!({"version":"1","ok":false,"data":null,"error":{"code":"INPUT.INVALID","message":"invalid input"}}),
            409,
            String::new(),
            "{\"ok\":false,\"error\":{\"code\":\"INPUT_INVALID\",\"message\":\"invalid input\"}}\n",
        ),
        (
            vec![
                "export",
                "Rust::Type",
                "--version",
                "0.10",
                "--digest",
                digest,
                "--json",
            ],
            format!("GET {export_path} HTTP/1.1"),
            None,
            f["fault_response"].clone(),
            409,
            String::new(),
            "{\"ok\":false,\"error\":{\"code\":\"PIN_MISMATCH\",\"message\":\"pin does not match\"}}\n",
        ),
    ] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let endpoint = format!("tcp:{}", listener.local_addr().unwrap());
        let server = async {
            let (stream, _) = listener.accept().await.unwrap();
            let mut stream = BufReader::new(stream);
            let mut line = String::new();
            stream.read_line(&mut line).await.unwrap();
            assert_eq!(line.trim_end(), request_line);
            let mut length = 0;
            loop {
                line.clear();
                assert_ne!(stream.read_line(&mut line).await.unwrap(), 0);
                if line == "\r\n" {
                    break;
                }
                assert!(!line.to_ascii_lowercase().starts_with("x-request-id:"));
                if let Some(header) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = header.trim().parse().unwrap();
                }
            }
            let mut bytes = vec![0; length];
            stream.read_exact(&mut bytes).await.unwrap();
            if let Some(expected) = request_body {
                assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap(), expected);
            } else {
                assert!(bytes.is_empty());
            }
            let body = reply.to_string();
            let response = format!(
                "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.unwrap();
        };
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command
            .current_dir(cwd.path())
            .env_clear()
            .env("HOME", cwd.path())
            .args(["--endpoint", &endpoint])
            .args(args);
        let client = tokio::task::spawn_blocking(move || command.output());
        tokio::pin!(client);
        let result = tokio::time::timeout(std::time::Duration::from_secs(120), async {
            tokio::select! {
                biased;
                () = server => client.await.unwrap().unwrap(),
                result = &mut client => panic!("CLI exited before its HTTP request completed: {result:?}"),
            }
        }).await.expect("binary test hang guard");
        assert_eq!(result.stdout, stdout.as_bytes());
        assert_eq!(result.stderr, stderr.as_bytes());
        assert_eq!(
            result.status.code(),
            Some(if stderr.contains("INPUT_INVALID") {
                2
            } else {
                i32::from(status != 200)
            })
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn report_only_does_not_create_daemon_artifacts() {
    let dir = tempfile::tempdir().expect("temp");
    let socket = dir.path().join("missing.sock");
    let endpoint = format!("uds:{}", socket.display());
    let command = trus_cli::parse(&[
        "--json".into(),
        "--endpoint".into(),
        endpoint,
        "export".into(),
        "Rust::Type".into(),
        "--version".into(),
        "0.10".into(),
        "--digest".into(),
        "07d779758015b25dff5853ad988cbd62fd8538ee7d577b07fad67efd3d5868a6".into(),
    ])
    .expect("parse");
    let trus_cli::Command::Op(command) = command else {
        panic!("expected a report-only operation");
    };
    let (code, text) = trus_cli::execute(command).await;
    assert_eq!(code, std::process::ExitCode::from(1));
    assert!(text.starts_with("DAEMON.NOT_RUNNING"), "{text}");
    assert!(!socket.exists());
    assert!(!dir.path().join("daemon.lock").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn closed_stdout_fails_without_a_success_exit() {
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;
    use std::process::Stdio;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let endpoint = format!("tcp:{}", listener.local_addr().unwrap());
    let fixture: Value =
        serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap();
    let digest = fixture["export_query"]["digest"].as_str().unwrap();
    let body = fixture["export_response"].to_string();
    let (reader, writer) = UnixStream::pair().unwrap();
    drop(reader);
    let cwd = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
    command
        .env_clear()
        .env("HOME", cwd.path())
        .current_dir(cwd.path())
        .args([
            "--endpoint",
            &endpoint,
            "export",
            "Rust::Type",
            "--version",
            "0.10",
            "--digest",
            digest,
        ])
        .stdout(Stdio::from(OwnedFd::from(writer)));
    let server = async {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = [0; 4096];
        let _ = stream.read(&mut buf).await.unwrap();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).await.unwrap();
    };
    let client = tokio::task::spawn_blocking(move || guarded_output(command));
    let (_, output) = tokio::time::timeout(std::time::Duration::from_secs(120), async {
        tokio::join!(server, client)
    })
    .await
    .expect("binary test hang guard");
    let output = output.unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("output failed"));
}

#[test]
fn authored_typo_is_rejected_before_cli_transport() {
    let cwd = tempfile::tempdir().unwrap();
    let fixture: Value =
        serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).unwrap();
    for sample in [false, true] {
        let mut input = fixture["add_request"].clone();
        if sample {
            input["definition"]["samples"][0]["expectd"] = json!("lost");
        } else {
            input["definition"]["layuot"] = json!({"lost":true});
        }
        let path = cwd.path().join("bad.json");
        std::fs::write(&path, input.to_string()).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_trus"));
        command
            .env_clear()
            .env("HOME", cwd.path())
            .current_dir(cwd.path())
            .args([
                "--json",
                "--endpoint",
                "invalid-endpoint",
                "add",
                "Rust::Type",
                "--definition",
            ])
            .arg(path);
        let result = guarded_output(command);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        let error: Value = serde_json::from_slice(&result.stderr).unwrap();
        assert_eq!(error["error"]["code"], "INPUT_INVALID");
    }
}

#[test]
fn missing_daemon_via_normal_entry_point_reports_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let binary = dir
        .path()
        .join(if cfg!(windows) { "trus.exe" } else { "trus" });
    std::fs::copy(env!("CARGO_BIN_EXE_trus"), &binary).unwrap();
    let mut command = Command::new(binary);
    command
        .env_clear()
        .env("HOME", dir.path())
        .current_dir(dir.path())
        .args(["--json", "daemon", "start"]);
    let output = guarded_output(command);
    assert_eq!(output.status.code(), Some(1));
    let body: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(body["error"]["code"], "DAEMON.EXEC_FAILED");
    assert!(
        body["error"]["details"]["path"]
            .as_str()
            .unwrap()
            .contains("trus-daemon")
    );
    assert_eq!(
        (&body["error"]["schema"], &body["error"]["hints"]),
        (
            &json!("sc-error/1"),
            &json!(["build the sibling daemon binary and run daemon start again"])
        )
    );
}
