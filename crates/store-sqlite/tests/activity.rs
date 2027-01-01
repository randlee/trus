use rusqlite::Connection;

#[tokio::test]
async fn activity_table_exists_on_fresh_store() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("activity.db");
    let _store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let db = Connection::open(path).unwrap();
    let count: i64 = db
        .query_row("SELECT count(*) FROM contract_activity", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 0);
}
