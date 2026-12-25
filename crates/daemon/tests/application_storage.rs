//! The application uses one real SQLite database.

use sc_runtime_db_sqlite::SharedDb;
use sc_storage::{
    Reader, StorageError, StorageErrorKind, StorageRow, StorageValue, Transactional, Tx, Writer,
};

#[derive(Debug, PartialEq)]
struct ProofRow {
    id: String,
    name: String,
}
impl StorageRow for ProofRow {
    const TABLE: &'static str = "widgets";
    const COLUMNS: &'static [&'static str] = &["id", "name"];
    const KEY_COLUMNS: &'static [&'static str] = &["id"];
    fn encode(&self) -> Result<Vec<StorageValue>, StorageError> {
        Ok(vec![
            StorageValue::Text(self.id.clone()),
            StorageValue::Text(self.name.clone()),
        ])
    }
    fn decode(values: Vec<StorageValue>) -> Result<Self, StorageError> {
        match values.as_slice() {
            [StorageValue::Text(id), StorageValue::Text(name)] => Ok(Self {
                id: id.clone(),
                name: name.clone(),
            }),
            _ => Err(StorageError::new(
                StorageErrorKind::Other,
                "TEST.ROW",
                "bad proof row",
                false,
                "inspect proof row",
            )),
        }
    }
}
#[tokio::test]
async fn application_database_preserves_rows_and_rolls_back_failed_transactions() {
    let root = tempfile::tempdir().expect("root");
    let path = root.path().join("application.db");
    let first_open = store_sqlite::open(&store_sqlite::OpenConfig::sqlite(&path))
        .await
        .expect("application schema");
    drop(first_open);
    let db = store_sqlite::open(&store_sqlite::OpenConfig::sqlite(&path))
        .await
        .expect("idempotent migration")
        .database();
    let row = ProofRow {
        id: "proof-1".into(),
        name: "one".into(),
    };
    <SharedDb as Writer<ProofRow>>::insert(&db, &row)
        .await
        .expect("proof row write");
    let key = [StorageValue::Text(row.id.clone())];
    assert_eq!(
        <SharedDb as Reader<ProofRow>>::get(&db, &key)
            .await
            .unwrap(),
        Some(row)
    );
    let error = db
        .transaction(|tx| {
            Box::pin(async move {
                tx.upsert(&ProofRow {
                    id: "doomed".into(),
                    name: "rollback".into(),
                })
                .await?;
                Err::<(), _>(StorageError::new(
                    StorageErrorKind::Other,
                    "TEST.ROLLBACK",
                    "producer refused",
                    false,
                    "retry",
                ))
            })
        })
        .await
        .expect_err("producer failure");
    assert_eq!(error.kind(), StorageErrorKind::Other);
    assert_eq!(error.code(), "TEST.ROLLBACK");
    assert!(
        <SharedDb as Reader<ProofRow>>::get(&db, &[StorageValue::Text("doomed".into())])
            .await
            .unwrap()
            .is_none()
    );
    drop(db);
    let reopened = store_sqlite::open(&store_sqlite::OpenConfig::sqlite(path))
        .await
        .expect("second start schema")
        .database();
    assert!(
        <SharedDb as Reader<ProofRow>>::get(&reopened, &key)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        <SharedDb as Writer<ProofRow>>::delete(&reopened, &key)
            .await
            .unwrap()
    );
    assert!(
        <SharedDb as Reader<ProofRow>>::get(&reopened, &key)
            .await
            .unwrap()
            .is_none()
    );
    assert!(!root.path().join("cron.db").exists());
}

#[tokio::test]
async fn failed_store_open_reports_one_cause_and_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let blocker = dir.path().join("not-a-directory");
    std::fs::write(&blocker, b"x").unwrap();
    let error = service::Stores::open(blocker.join("trus.db"))
        .await
        .unwrap_err();
    let mapped = trus_daemon::map_store_open(error);
    assert_eq!(mapped.code(), "STORE.CONNECTION");
    assert!(
        mapped
            .message()
            .contains("failed to create sqlite parent directory")
    );
    assert!(mapped.cause().is_none());
    assert!(!mapped.remediation().is_empty());
    let line = mapped.to_string();
    assert_eq!(
        line.matches("failed to create sqlite parent directory")
            .count(),
        1
    );
    assert!(line.contains(mapped.remediation()));
}

#[tokio::test]
async fn default_database_does_not_touch_existing_widgets_and_explicit_path_opens_it() {
    let root = tempfile::tempdir().expect("isolated instance");
    let old_path = root.path().join("widgets.db");
    let old = store_sqlite::open(&store_sqlite::OpenConfig::sqlite(&old_path))
        .await
        .expect("existing migrated database");
    let old_db = old.database();
    let row = ProofRow {
        id: "legacy".into(),
        name: "retained".into(),
    };
    <SharedDb as Writer<ProofRow>>::insert(&old_db, &row)
        .await
        .unwrap();
    let before = std::fs::read(&old_path).unwrap();
    let mut config: trus_daemon::AppConfig =
        serde_json::from_str(include_str!("../../../config/default.json")).unwrap();
    config.daemon.transport.instance_root = Some(root.path().to_path_buf());
    let app = sc_transport::AppName::new(trus_daemon::APP_NAME).unwrap();
    let default_path = trus_daemon::database_path(&config, &app).unwrap();
    assert_eq!(default_path, root.path().join("trus.db"));
    let default_store = trus_daemon::open_stores(default_path).await.unwrap();
    assert!(root.path().join("trus.db").is_file());
    assert_eq!(std::fs::read(&old_path).unwrap(), before);
    let key = [StorageValue::Text("legacy".into())];
    assert_eq!(
        <SharedDb as Reader<ProofRow>>::get(&old_db, &key)
            .await
            .unwrap(),
        Some(row)
    );
    config.database = "widgets.db".into();
    let explicit = trus_daemon::open_stores(trus_daemon::database_path(&config, &app).unwrap())
        .await
        .unwrap();
    assert_eq!(
        <SharedDb as Reader<ProofRow>>::get(&explicit.sqlite_database(), &key)
            .await
            .unwrap()
            .unwrap()
            .name,
        "retained"
    );
    drop((explicit, default_store, old_db, old));
}
