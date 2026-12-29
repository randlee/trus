use std::path::PathBuf;
use std::process::Stdio;

use tokio::io::AsyncReadExt;
use tokio::process::Command;

const NODE_MISSING: &str = "PARITY.NODE_MISSING SC_UI_NODE must name the node executable — install Node 22 and set SC_UI_NODE";

#[path = "support/hang_guard.rs"]
mod hang_guard;
#[path = "support/project.rs"]
mod project;

fn node() -> PathBuf {
    node_path(std::env::var_os("SC_UI_NODE").map(PathBuf::from)).expect(NODE_MISSING)
}

fn node_path(candidate: Option<PathBuf>) -> Result<PathBuf, &'static str> {
    let path = candidate.ok_or(NODE_MISSING)?;
    let metadata = path.metadata().map_err(|_| NODE_MISSING)?;
    if !metadata.is_file() {
        return Err(NODE_MISSING);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(NODE_MISSING);
        }
    }
    Ok(path)
}

#[cfg(unix)]
#[test]
fn node_rejects_a_file_without_execute_permission() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().expect("temp directory");
    let path = dir.path().join("node");
    std::fs::write(&path, b"node placeholder").expect("write node file");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))
        .expect("set non-executable mode");

    assert_eq!(node_path(Some(path)), Err(NODE_MISSING));
}

#[tokio::test]
async fn http_and_mcp_operation_envelopes_match() {
    let node = node();
    let ui = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    if !ui.join("node_modules/@synaptic-canvas/runtime-ui").exists() {
        panic!(
            "PARITY.UI_NOT_INSTALLED ui/node_modules/@synaptic-canvas/runtime-ui is missing — run just ui-install"
        );
    }
    let project = project::Project::open()
        .await
        .expect("open configured stores")
        .expect("parity requires configured databases");
    let daemon = project.serve().await.expect("start fixture daemon");
    let address = match daemon.endpoint() {
        sc_transport::Endpoint::Tcp(address) => address,
        _ => panic!("fixture endpoint must use TCP"),
    };
    let mut command = Command::new(&node);
    command
        .current_dir(&ui)
        .arg("test/parity.mjs")
        .arg(format!("http://{address}"))
        .arg(if cfg!(feature = "cron") {
            "cron"
        } else {
            "default"
        })
        .env_clear()
        .env("PATH", node.parent().expect("node directory"))
        .env(
            "SC_PARITY_MCP",
            if trus_daemon::MCP_ENABLED { "1" } else { "0" },
        )
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().expect("run UI parity client");
    let mut stdout = child.stdout.take().expect("node stdout");
    let mut stderr = child.stderr.take().expect("node stderr");
    let stdout = tokio::spawn(async move {
        let mut bytes = Vec::new();
        stdout
            .read_to_end(&mut bytes)
            .await
            .expect("read node stdout");
        bytes
    });
    let stderr = tokio::spawn(async move {
        let mut bytes = Vec::new();
        stderr
            .read_to_end(&mut bytes)
            .await
            .expect("read node stderr");
        bytes
    });
    let status = tokio::time::timeout(hang_guard::HANG_GUARD, child.wait()).await;
    if status.is_err()
        && let Err(error) = child.kill().await
    {
        eprintln!("failed to stop timed-out parity client: {error}");
    }
    let stdout = stdout.await.expect("stdout task");
    let stderr = stderr.await.expect("stderr task");
    let status = status
        .unwrap_or_else(|_| {
            panic!(
                "PARITY.NODE_TIMEOUT stdout: {} stderr: {}",
                String::from_utf8_lossy(&stdout),
                String::from_utf8_lossy(&stderr)
            )
        })
        .expect("wait for UI parity client");
    assert!(
        status.success(),
        "node parity failed: stdout: {}; stderr: {}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&stdout).expect("parity JSON");
    let http = result["http"].as_array().expect("HTTP results");
    let mcp = result["mcp"].as_array().expect("MCP results");
    if !cfg!(feature = "cron") {
        assert!(http.is_empty() && mcp.is_empty());
        assert_eq!(result["operations"], serde_json::json!([]));
        assert_eq!(
            result["ready"],
            serde_json::json!({
                "status": 200,
                "body": {"version":"1","ok":true,"data":{"status":"ready"},"error":null},
            })
        );
    } else {
        let cases: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../../ui/parity.json")).expect("parity cases");
        let cases: Vec<_> = cases
            .iter()
            .filter(|case| case["feature"] == "cron")
            .collect();
        assert_eq!(cases.len(), 2);
        assert_eq!(http.len(), cases.len());
        assert_eq!(
            mcp.len(),
            if trus_daemon::MCP_ENABLED {
                cases.len()
            } else {
                0
            }
        );
        for (index, (observed, case)) in http.iter().zip(cases).enumerate() {
            let body = &observed["raw"]["body"];
            assert_eq!(observed["raw"]["status"], case["status"], "{observed}");
            assert_eq!(body["ok"], case["ok"], "{observed}");
            assert_eq!(observed["normalized"], *body);
            if case["ok"] == true {
                assert_eq!(body["data"], serde_json::json!([]));
                assert!(body["error"].is_null());
            } else {
                assert!(body["data"].is_null());
                for field in ["code", "class", "schema"] {
                    assert_eq!(body["error"][field], case[field], "{observed}");
                }
            }
            if trus_daemon::MCP_ENABLED {
                let observed = &mcp[index];
                let raw = &observed["raw"];
                if case["ok"] == true {
                    assert!(
                        raw["isError"].is_null() || raw["isError"] == false,
                        "{observed}"
                    );
                } else {
                    assert_eq!(raw["isError"], true, "{observed}");
                }
                assert_eq!(raw["structuredContent"], *body);
                assert_eq!(observed["normalized"], raw["structuredContent"]);
            }
        }
    }
    daemon.shutdown().await.expect("fixture shutdown");
}
