use std::collections::BTreeMap;
use std::path::Path;

use schema::{EngineMembership, Membership, MembershipError, StoreCode, StoreError};

mod common;

#[test]
fn membership_describes_shared_and_engine_sided_names() {
    let membership = Membership::try_new(
        vec!["contract_types".to_owned()],
        BTreeMap::from([
            (
                "sqlite".into(),
                EngineMembership::new(
                    vec!["local_notes".into()],
                    vec!["contract_types.host_id".into()],
                ),
            ),
            (
                "postgres".into(),
                EngineMembership::new(vec!["remote_audit".into()], Vec::new()),
            ),
            (
                "mysql".into(),
                EngineMembership::new(vec!["remote_audit".into()], Vec::new()),
            ),
        ]),
    )
    .expect("asymmetric membership");
    assert_eq!(membership.shared(), &["contract_types".to_owned()]);
    let sqlite = membership.only_in().get("sqlite").expect("sqlite side");
    assert_eq!(sqlite.tables(), &["local_notes".to_owned()]);
    assert_eq!(sqlite.columns(), &["contract_types.host_id".to_owned()]);
    let postgres = membership.only_in().get("postgres").expect("postgres side");
    assert_eq!(postgres.tables(), &["remote_audit".to_owned()]);
    assert!(postgres.columns().is_empty());
    let mysql = membership.only_in().get("mysql").expect("mysql side");
    assert_eq!(mysql.tables(), &["remote_audit".to_owned()]);
    let engines: Vec<_> = membership.engines().collect();
    assert_eq!(engines, ["mysql", "postgres", "sqlite"]);
}

#[test]
fn empty_membership_is_valid_and_shared_schema_needs_no_file() {
    let membership = Membership::empty();
    assert!(membership.shared().is_empty());
    assert!(membership.only_in().is_empty());
    let parsed = common::membership_from_toml("shared = []\n").expect("empty document");
    assert_eq!(parsed, Membership::empty());
}

#[test]
fn membership_rejects_a_shared_table_listed_as_one_sided() {
    let mut only_in = BTreeMap::new();
    only_in.insert(
        "sqlite".to_owned(),
        EngineMembership::new(vec!["contract_types".to_owned()], Vec::new()),
    );
    let err = Membership::try_new(vec!["contract_types".to_owned()], only_in).expect_err("overlap");
    assert_eq!(
        err,
        MembershipError::SharedTable {
            engine: "sqlite".into(),
            table: "contract_types".into()
        }
    );
}

#[test]
fn membership_errors_have_structured_categories() {
    assert_eq!(
        Membership::try_new(vec!["".into()], BTreeMap::new()).unwrap_err(),
        MembershipError::InvalidName {
            scope: "shared".into()
        }
    );
    assert_eq!(
        Membership::try_new(
            vec!["contract_types".into(), "contract_types".into()],
            BTreeMap::new()
        )
        .unwrap_err(),
        MembershipError::DuplicateName {
            scope: "shared".into(),
            name: "contract_types".into()
        }
    );
    let invalid_engine = BTreeMap::from([(
        "not.an.engine".into(),
        EngineMembership::new(Vec::new(), Vec::new()),
    )]);
    assert_eq!(
        Membership::try_new(Vec::new(), invalid_engine).unwrap_err(),
        MembershipError::InvalidName {
            scope: "engines".into()
        }
    );
    for (column, expected) in [
        (
            "contract_types.a.b",
            MembershipError::InvalidColumn("contract_types.a.b".into()),
        ),
        (
            "missing.id",
            MembershipError::TableNotStored {
                engine: "sqlite".into(),
                column: "missing.id".into(),
            },
        ),
    ] {
        let sides = BTreeMap::from([(
            "sqlite".into(),
            EngineMembership::new(Vec::new(), vec![column.into()]),
        )]);
        assert_eq!(
            Membership::try_new(vec!["contract_types".into()], sides).unwrap_err(),
            expected
        );
    }
}

#[test]
fn store_error_display_includes_the_code_and_has_no_source() {
    let err = StoreError {
        code: StoreCode::Query,
        message: "missing column".to_owned(),
    };
    assert_eq!(err.to_string(), "Query: missing column");
    assert!(std::error::Error::source(&err).is_none());
    assert!(!err.code.is_retryable());
    assert!(!err.code.remediation().is_empty());
    let retry = StoreError::new(StoreCode::Unavailable, "sqlite pool acquire timed out");
    assert!(retry.code.is_retryable());
    assert!(retry.to_string().starts_with("Unavailable:"));
}

#[test]
fn schema_manifest_does_not_depend_on_sqlx() {
    let manifest = include_str!("../Cargo.toml");
    assert!(
        !manifest.contains("sqlx"),
        "the schema crate must not depend on sqlx"
    );
    let deps = manifest
        .split("[dev-dependencies]")
        .next()
        .expect("dependencies");
    assert!(
        !deps.contains("toml"),
        "toml stays a dev-dependency until the adaptor reads membership.toml"
    );
}

#[test]
fn workspace_manifests_match_except_the_checkout_exclude() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let generated = root.join("workspace.template.toml");
    if !generated.is_file() {
        return;
    }
    let checkout = std::fs::read_to_string(root.join("Cargo.toml")).expect("checkout manifest");
    let generated = std::fs::read_to_string(generated).expect("generated manifest");
    assert_eq!(
        lines_without_checkout_exclude(&checkout),
        generated.lines().collect::<Vec<_>>()
    );
}

#[test]
fn checkout_exclude_compare_ignores_line_endings() {
    let checkout = [
        "[workspace]",
        "resolver = \"2\"",
        "members = [\"crates/*\"]",
        "# cargo-generate replaces this file with workspace.template.toml, which has",
        "# no exclude.",
        "exclude = [\"crates/cli\", \"crates/daemon\", \"crates/service\"]",
        "",
        "[workspace.package]",
    ]
    .join("\r\n");
    let generated = [
        "[workspace]",
        "resolver = \"2\"",
        "members = [\"crates/*\"]",
        "",
        "[workspace.package]",
    ];
    assert_eq!(lines_without_checkout_exclude(&checkout), generated);
}

fn lines_without_checkout_exclude(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut skipping = false;
    for line in text.lines() {
        if line.starts_with("# cargo-generate replaces this file") {
            skipping = true;
            continue;
        }
        if skipping {
            if line.starts_with("exclude = ") {
                skipping = false;
            }
            continue;
        }
        lines.push(line);
    }
    lines
}

#[test]
fn redact_url_credentials_masks_password() {
    for input in [
        "connect postgres://contract_user:super-secret-password@127.0.0.1:5432/contract_types failed",
        "connect mysql://contract_user:super-secret-password@127.0.0.1:3306/contract_types failed",
    ] {
        let output = schema::redact_url_credentials(input);
        assert!(!output.contains("super-secret-password"));
        assert!(output.contains("contract_user:***@127.0.0.1"));
    }
}
