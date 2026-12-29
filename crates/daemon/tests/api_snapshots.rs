#[path = "support/snapshots.rs"]
mod snapshots;

use serde_json::Value;

fn committed(file: &str) -> String {
    std::fs::read_to_string(snapshots::api_dir().join(file))
        .unwrap_or_else(|error| panic!("api/{file}: {error}; run `just api-bless`"))
}

#[test]
fn committed_openapi_matches_code() {
    let (openapi, _) = snapshots::snapshots().expect("regenerate API snapshots");
    #[cfg(not(feature = "cron"))]
    assert_eq!(
        committed("openapi.json"),
        openapi,
        "api/openapi.json is stale; run `just api-bless`"
    );
    #[cfg(feature = "cron")]
    {
        // The checked-in document is the default-feature deployment contract.
        let baseline: Value = serde_json::from_str(&committed("openapi.json")).unwrap();
        let mut generated: Value = serde_json::from_str(&openapi).unwrap();
        let paths = generated["paths"].as_object_mut().unwrap();
        for name in CRON_NAMES {
            assert!(
                paths.remove(&format!("/ops/{name}")).is_some(),
                "missing {name}"
            );
        }
        let schemas = generated["components"]["schemas"].as_object_mut().unwrap();
        schemas.retain(|name, _| baseline["components"]["schemas"].get(name).is_some());
        assert_eq!(generated, baseline);
    }
}

#[cfg(feature = "cron")]
const CRON_NAMES: [&str; 6] = [
    "cron.add",
    "cron.disable",
    "cron.enable",
    "cron.list",
    "cron.remove",
    "cron.trigger",
];

#[test]
fn committed_tools_match_code() {
    let (_, tools) = snapshots::snapshots().expect("regenerate API snapshots");
    if let Some(tools) = tools {
        #[cfg(not(feature = "cron"))]
        assert_eq!(
            committed("mcp-tools.json"),
            tools,
            "api/mcp-tools.json is stale; run `just api-bless`"
        );
        #[cfg(feature = "cron")]
        {
            let tools: Vec<Value> = serde_json::from_str(&tools).unwrap();
            let expected = CRON_NAMES.map(|name| name.replace('.', "_"));
            assert_eq!(
                tools
                    .iter()
                    .map(|tool| tool["name"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                expected
            );
            for tool in tools {
                assert!(!tool["description"].as_str().unwrap().is_empty());
                assert!(tool["inputSchema"].is_object());
            }
        }
    } else {
        assert!(!snapshots::api_dir().join("mcp-tools.json").exists());
    }
}

#[test]
fn no_empty_descriptions() {
    fn described(subject: &str, value: &Value) {
        assert!(
            value["description"]
                .as_str()
                .is_some_and(|text| !text.trim().is_empty()),
            "missing description for {subject}"
        );
    }
    let openapi: Value = serde_json::from_str(&committed("openapi.json")).expect("OpenAPI");
    for (path, item) in openapi["paths"].as_object().expect("paths") {
        for method in ["get", "post"] {
            if let Some(operation) = item.get(method) {
                described(path, operation);
            }
        }
    }
    fn described_schema(name: &str, schema: &Value) {
        let schema = schema["oneOf"]
            .as_array()
            .and_then(|options| options.iter().find(|option| option["type"] != "null"))
            .unwrap_or(schema);
        described(name, schema);
        if let Some(properties) = schema["properties"].as_object() {
            for (field, property) in properties {
                // Utoipa synthesizes tagged-union discriminators without a
                // property description; the enum variants carry the docs.
                if name == "EvidenceInput" && field == "kind" {
                    continue;
                }
                described_schema(&format!("{name}.{field}"), property);
            }
        }
    }

    for (name, schema) in openapi["components"]["schemas"]
        .as_object()
        .expect("schemas")
    {
        if name == "ScError" {
            // The SDK supplies this document with a title and a fixed schema discriminator.
            assert_eq!(schema["title"], "sc-error/1 error document");
            assert_eq!(
                schema["properties"]["schema"]["enum"],
                serde_json::json!(["sc-error/1"])
            );
            continue;
        }
        // Runtime envelopes and readiness are supplied by framework crates.
        if name.starts_with("Envelope")
            || matches!(
                name.as_str(),
                "ErrorKind" | "OpError" | "ReadyBody" | "TupleUnit"
            )
        {
            continue;
        }
        // The cron list's item schema is inlined rather than a component.
        let schema = if name == "Vec" {
            &schema["items"]
        } else {
            schema
        };
        described_schema(name, schema);
    }
    if trus_daemon::MCP_ENABLED {
        let (_, tools) = snapshots::snapshots().expect("describe MCP tools");
        let tools: Vec<Value> =
            serde_json::from_str(&tools.expect("enabled tools")).expect("MCP tools");
        #[cfg(feature = "cron")]
        assert!(!tools.is_empty());
        #[cfg(not(feature = "cron"))]
        assert!(tools.is_empty());
        for tool in &tools {
            described(tool["name"].as_str().expect("tool name"), tool);
        }
    }
}
