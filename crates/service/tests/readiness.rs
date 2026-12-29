use trus_service::{Stores, ready};

#[tokio::test]
async fn readiness_probes_the_opened_store_and_open_error_keeps_fields() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let stores = Stores::open(dir.path().join("trus.db"))
        .await
        .expect("open store");
    ready(&stores).await.expect("ready");

    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"x").expect("create blocker");
    let error = Stores::open(blocker.join("db"))
        .await
        .expect_err("open must fail");
    assert_eq!(error.code, "STORE.CONNECTION");
    assert!(error.cause.contains("failed to create sqlite parent"));
    assert!(!error.recovery.is_empty());
    assert!(error.to_string().contains(error.code));
    let _: &dyn std::error::Error = &error;
}
