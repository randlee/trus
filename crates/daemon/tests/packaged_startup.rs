#![cfg(unix)]

use std::{path::Path, process::Stdio};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    process::{Child, Command},
};

#[path = "support/hang_guard.rs"]
mod hang_guard;

fn start(cwd: &Path, state: &Path, scratch: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_trus-daemon"));
    command
        .current_dir(cwd)
        .env_clear()
        .env("XDG_RUNTIME_DIR", state)
        .env("TMPDIR", scratch)
        .args(["--endpoint", "tcp:127.0.0.1:0"])
        .stdout(Stdio::piped())
        .kill_on_drop(true);
    command
}

async fn ready(child: &mut Child) -> String {
    let mut output = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    tokio::time::timeout(hang_guard::HANG_GUARD, output.read_line(&mut line))
        .await
        .expect("bounded readiness")
        .expect("readiness pipe");
    line.trim()
        .strip_prefix("listening on http://")
        .unwrap_or_else(|| panic!("missing readiness: {line:?}"))
        .to_owned()
}

async fn get(address: &str, path: &str) -> Vec<u8> {
    tokio::time::timeout(hang_guard::HANG_GUARD, async {
        let mut connection = TcpStream::connect(address).await.unwrap();
        connection
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let mut response = Vec::new();
        connection.read_to_end(&mut response).await.unwrap();
        let end = response
            .windows(4)
            .position(|bytes| bytes == b"\r\n\r\n")
            .unwrap();
        assert!(
            response.starts_with(b"HTTP/1.1 200 "),
            "{}",
            String::from_utf8_lossy(&response)
        );
        response.split_off(end + 4)
    })
    .await
    .expect("bounded response")
}

async fn stop(mut child: Child) {
    assert!(
        Command::new("/bin/kill")
            .args(["-TERM", &child.id().unwrap().to_string()])
            .status()
            .await
            .unwrap()
            .success()
    );
    assert!(
        tokio::time::timeout(hang_guard::HANG_GUARD, child.wait())
            .await
            .expect("bounded graceful shutdown")
            .unwrap()
            .success()
    );
}

#[tokio::test]
async fn empty_directory_serves_exact_packaged_pages_and_cleans_up() {
    let cwd = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let mut child = start(cwd.path(), state.path(), scratch.path())
        .spawn()
        .unwrap();
    let address = ready(&mut child).await;
    let index = include_str!("../release-ui/index.html");
    assert_eq!(get(&address, "/").await, index.as_bytes());
    let payload = Path::new(env!("CARGO_MANIFEST_DIR")).join("release-ui");
    for file in std::fs::read_dir(payload.join("assets")).unwrap() {
        let file = file.unwrap();
        let url = format!("/assets/{}", file.file_name().to_string_lossy());
        assert!(index.contains(&url));
        assert_eq!(
            get(&address, &url).await,
            std::fs::read(file.path()).unwrap()
        );
    }
    let catalogue: serde_json::Value =
        serde_json::from_slice(&get(&address, "/trus/types").await).unwrap();
    assert_eq!(catalogue, serde_json::json!({"ok": true, "data": []}));
    assert_eq!(std::fs::read_dir(scratch.path()).unwrap().count(), 1);
    stop(child).await;
    assert_eq!(std::fs::read_dir(scratch.path()).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(cwd.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn local_and_environment_ui_overrides_take_precedence_and_bad_overrides_fail() {
    let cwd = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let config = cwd.path().join("config");
    std::fs::create_dir_all(config.join("custom")).unwrap();
    std::fs::write(config.join("custom/index.html"), "local UI").unwrap();
    std::fs::write(config.join("local.json"), r#"{"ui_dir":"custom"}"#).unwrap();
    let mut child = start(cwd.path(), state.path(), scratch.path())
        .spawn()
        .unwrap();
    assert_eq!(get(&ready(&mut child).await, "/").await, b"local UI");
    stop(child).await;

    let env_ui = tempfile::tempdir().unwrap();
    std::fs::write(env_ui.path().join("index.html"), "environment UI").unwrap();
    let mut child = start(cwd.path(), state.path(), scratch.path())
        .env("TRUS__UI_DIR", env_ui.path())
        .spawn()
        .unwrap();
    assert_eq!(get(&ready(&mut child).await, "/").await, b"environment UI");
    stop(child).await;
    assert_eq!(std::fs::read_dir(scratch.path()).unwrap().count(), 0);

    for (file, text, error) in [
        (
            "local.json",
            r#"{"ui_dir":"missing"}"#,
            "RUNTIME.UI_DIR_INVALID",
        ),
        ("local.json", "{", "CFG.PARSE"),
        ("default.json", "{", "CFG.PARSE"),
    ] {
        std::fs::write(config.join(file), text).unwrap();
        let output = tokio::time::timeout(
            hang_guard::HANG_GUARD,
            start(cwd.path(), state.path(), scratch.path()).output(),
        )
        .await
        .expect("bounded failed startup")
        .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(error), "{stderr}");
    }
}
