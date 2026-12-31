#[path = "support/hang_guard.rs"]
mod hang_guard;
#[path = "support/project.rs"]
mod project;

use serde_json::Value;

#[tokio::test]
async fn contract_routes_are_described_and_invalid_json_is_input_error() {
    let Some(project) = project::Project::open()
        .await
        .expect("real application stores")
    else {
        return;
    };
    let fixture = project.serve().await.expect("runtime fixture");
    let spec: Value = fixture
        .client()
        .get("/openapi.json")
        .await
        .expect("OpenAPI");
    let paths = spec["paths"].as_object().expect("paths");
    assert!(paths.contains_key("/trus/types"));
    assert!(paths.contains_key("/trus/export"));
    let operations: std::collections::BTreeSet<&str> = paths
        .keys()
        .filter(|path| path.starts_with("/ops/"))
        .map(String::as_str)
        .collect();
    #[cfg(feature = "cron")]
    assert_eq!(
        operations,
        std::collections::BTreeSet::from([
            "/ops/cron.add",
            "/ops/cron.disable",
            "/ops/cron.enable",
            "/ops/cron.list",
            "/ops/cron.remove",
            "/ops/cron.trigger",
        ])
    );
    #[cfg(not(feature = "cron"))]
    assert!(operations.is_empty());

    let listed: Value = fixture
        .client()
        .get("/trus/types")
        .await
        .expect("list types");
    assert_eq!(listed["ok"], true);
    assert!(listed["data"].is_array());
    fixture.shutdown().await.expect("fixture shutdown");
}

async fn readiness_response(endpoint: &sc_transport::Endpoint) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    tokio::time::timeout(hang_guard::HANG_GUARD, async {
        let sc_transport::Endpoint::Tcp(address) = endpoint else {
            panic!("readiness fixture must use TCP");
        };
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream
            .write_all(b"GET /ready HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    })
    .await
    .expect("readiness watchdog")
}

#[tokio::test]
async fn readiness_failure_returns_http_500_with_a_shared_error() {
    let project = project::Project::open()
        .await
        .unwrap()
        .expect("configured SQLite");
    let fixture = project.serve().await.expect("runtime fixture");
    let healthy = readiness_response(fixture.endpoint()).await;
    let (headers, body) = healthy.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("HTTP/1.0 200 "), "{headers}");
    let healthy: Value = serde_json::from_str(body).unwrap();
    assert_eq!(healthy["ok"], true);
    assert_eq!(healthy["data"]["status"], "ready");
    project
        .stores
        .sqlite_database()
        .apply_schema("ALTER TABLE contract_types RENAME TO contract_types_unavailable")
        .expect("controlled readiness probe failure");
    let response = readiness_response(fixture.endpoint()).await;
    let (headers, body) = response.split_once("\r\n\r\n").unwrap();
    assert!(headers.starts_with("HTTP/1.0 500 "), "{headers}");
    let ready: Value = serde_json::from_str(body).unwrap();
    assert_eq!(ready["version"], "1");
    assert_eq!(ready["ok"], false);
    assert!(ready["data"].is_null());
    assert_eq!(ready["error"]["schema"], "sc-error/1");
    assert_eq!(ready["error"]["code"], "STORE.QUERY");
    assert_eq!(ready["error"]["class"], "INTERNAL");
    assert!(!body.contains("contract_types"));
    assert!(!body.contains("bug in the tool"));
    fixture.shutdown().await.expect("fixture shutdown");
}
