//! The default runtime initializes MCP and exposes no scaffold tools.

use sc_runtime::{DaemonConfig, testing::DaemonFixture};
use sc_transport::AppName;
use serde_json::{Value, json};
use trus_cli::APP_NAME;

#[tokio::test]
async fn initializes_and_lists_no_default_tools() {
    let app = AppName::new(APP_NAME).expect("app");
    let fixture = DaemonFixture::start_with(
        daemon::composition::wire(sc_runtime::Daemon::builder(&app, &fixture_config()).stores(
            || async {
                let stores = open_temp().await?;
                daemon::composition::RuntimeStores::new(
                    stores,
                    #[cfg(feature = "cron")]
                    None,
                )
            },
        )),
        || async {},
    )
    .await
    .expect("start");
    let base = match fixture.endpoint() {
        sc_transport::Endpoint::Tcp(address) => format!("http://{address}"),
        _ => panic!("MCP fixture must use TCP"),
    };
    let client = reqwest::Client::new();
    let initialize = client
        .post(format!("{base}/mcp"))
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"proof","version":"1"}}}))
        .send()
        .await
        .expect("initialize");
    assert!(initialize.status().is_success());
    let initialized: Value = initialize.json().await.expect("initialize JSON");
    assert!(initialized["result"]["protocolVersion"].is_string());

    let listed = client
        .post(format!("{base}/mcp"))
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}))
        .send()
        .await
        .expect("tools/list");
    assert!(listed.status().is_success());
    let listed: Value = listed.json().await.expect("tools/list JSON");
    assert_eq!(listed["result"]["tools"], json!([]));
    fixture.shutdown().await.expect("shutdown");
}

fn fixture_config() -> DaemonConfig {
    let mut config = DaemonConfig::default();
    config.endpoint_flag = Some("tcp:127.0.0.1:0".to_owned());
    config
}

include!("open/sqlite.rs");
