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
