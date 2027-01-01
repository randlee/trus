use schema::{self, EngineMembership, Membership};
use std::collections::BTreeMap;

#[path = "../../schema/tests/support/tbls.rs"]
mod tbls;

#[tokio::test]
async fn membership_matches_migrated_schema() {
    let root = tempfile::tempdir().expect("temporary SQLite directory");
    let path = root.path().join("trus.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .expect("open migrated SQLite store");
    tbls::assert_membership(&format!("sqlite://{}", path.display()), "sqlite");
    drop(store);
}

#[tokio::test]
async fn snapshot_is_location_independent() {
    let first = tempfile::tempdir().expect("first directory");
    let second = tempfile::tempdir().expect("second directory");
    let first_path = first.path().join("first.db");
    let second_path = second.path().join("second.db");
    let first_store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&first_path))
        .await
        .expect("first migrated store");
    let second_store =
        trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&second_path))
            .await
            .expect("second migrated store");
    let first_json = tbls::tbls_json("sqlite", &format!("sqlite://{}", first_path.display()));
    let second_json = tbls::tbls_json("sqlite", &format!("sqlite://{}", second_path.display()));
    assert_eq!(first_json, second_json);
    drop((first_store, second_store));
}

#[tokio::test]
async fn tbls_tables_and_columns_have_descriptions() {
    let root = tempfile::tempdir().expect("temporary directory");
    let path = root.path().join("trus.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .expect("migrated store");
    let json = tbls::tbls_json("sqlite", &format!("sqlite://{}", path.display()));
    assert_eq!(tbls::description_errors(&json), Vec::<String>::new());
    let mut missing: serde_json::Value = serde_json::from_str(&json).expect("tbls JSON");
    let tables = missing["tables"].as_array_mut().expect("tables");
    let contracts = tables
        .iter_mut()
        .find(|table| table["name"] == "contract_types")
        .expect("contract_types table");
    contracts["comment"] = serde_json::json!("");
    let columns = contracts["columns"].as_array_mut().expect("columns");
    columns
        .iter_mut()
        .find(|column| column["name"] == "name")
        .expect("name")["comment"] = serde_json::Value::Null;
    assert_eq!(
        tbls::description_errors(&missing.to_string()),
        ["table contract_types", "column contract_types.name"]
    );
    drop(store);
}

#[tokio::test]
async fn schema_check_fails_on_unblessed_migration() {
    use sqlx::Connection;
    let root = tempfile::tempdir().expect("temporary directory");
    let path = root.path().join("trus.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .expect("migrated store");
    let dsn = format!("sqlite://{}", path.display());
    let original = tbls::tbls_json("sqlite", &dsn);
    let snapshot = root.path().join("sqlite.tbls.json");
    std::fs::write(&snapshot, original).expect("baseline snapshot");
    let migrations = root.path().join("migrations");
    std::fs::create_dir(&migrations).expect("migration directory");
    let production = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut latest = 0;
    for entry in std::fs::read_dir(production).expect("production migrations") {
        let entry = entry.expect("migration entry");
        if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "sql")
        {
            let filename = entry.file_name();
            let filename = filename.to_str().expect("migration filename");
            let (version, _) = filename.split_once('_').expect("migration prefix");
            latest = latest.max(version.parse::<u64>().expect("migration number"));
            std::fs::copy(entry.path(), migrations.join(filename)).expect("copy migration");
        }
    }
    std::fs::write(
        migrations.join(format!("{:04}_planted.sql", latest + 1)),
        "CREATE TABLE planted (id TEXT NOT NULL);\n",
    )
    .expect("planted migration");
    let mut connection = sqlx::SqliteConnection::connect(&dsn)
        .await
        .expect("migration connection");
    sqlx::migrate::Migrator::new(migrations.as_path())
        .await
        .expect("migration files")
        .run_direct(None, &mut connection, false)
        .await
        .expect("apply planted migration");
    connection
        .close()
        .await
        .expect("close migration connection");
    let changed = tbls::tbls_json("sqlite", &dsn);
    assert_eq!(
        tbls::compare_snapshot("sqlite", &snapshot, &changed),
        Err("SCHEMA.STALE: sqlite schema differs".to_owned())
    );
    drop(store);
}

#[test]
fn disagreements_reports_planted_mismatch() {
    let actual = ["widgets", "widgets.id", "widgets.name"]
        .map(String::from)
        .into_iter()
        .collect();
    let correct = Membership::try_new(vec!["widgets".into()], BTreeMap::new()).expect("membership");
    assert!(tbls::disagreements(&correct, "sqlite", &actual).is_empty());
    let incorrect =
        Membership::try_new(vec!["missing".into()], BTreeMap::new()).expect("membership");
    assert_eq!(
        tbls::disagreements(&incorrect, "sqlite", &actual),
        [
            "unexpected: widgets",
            "unexpected: widgets.id",
            "unexpected: widgets.name",
            "missing: missing"
        ]
    );
}

#[test]
fn disagreements_rejects_columns_declared_only_on_another_engine() {
    let actual = ["widgets", "widgets.id", "widgets.host_id"]
        .map(String::from)
        .into_iter()
        .collect();
    let membership = Membership::try_new(
        vec!["widgets".into()],
        BTreeMap::from([(
            "sqlite".into(),
            EngineMembership::new(vec![], vec!["widgets.host_id".into()]),
        )]),
    )
    .expect("membership");
    assert!(tbls::disagreements(&membership, "sqlite", &actual).is_empty());
    assert_eq!(
        tbls::disagreements(&membership, "postgres", &actual),
        ["unexpected: widgets.host_id"]
    );
}
