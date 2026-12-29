use trus_schema::{StoreCode, StoreError};

#[test]
fn storage_codes_preserve_existing_classification_and_cause() {
    use sc_storage::codes;

    let cases = [
        (codes::constraint("constraint detail"), StoreCode::Conflict),
        (
            codes::write_conflict("conflict detail"),
            StoreCode::Unavailable,
        ),
        (codes::timeout("timeout detail"), StoreCode::Unavailable),
        (codes::closed("closed detail"), StoreCode::Unavailable),
        (
            codes::store_unavailable("unavailable detail"),
            StoreCode::Unavailable,
        ),
        (codes::schema_mismatch("schema detail"), StoreCode::Query),
        (codes::invalid("invalid detail"), StoreCode::Query),
        (codes::other("other detail"), StoreCode::Query),
        (
            sc_error::Error::internal("unknown detail"),
            StoreCode::Query,
        ),
    ];
    for (error, expected) in cases {
        let wire = error.code().wire();
        let message = error.to_string();
        let mapped = StoreError::from(error);
        assert_eq!(mapped.code, expected);
        assert!(mapped.message.contains(wire), "{}", mapped.message);
        assert!(mapped.message.contains(&message), "{}", mapped.message);
    }
}

#[test]
fn storage_error_keeps_adapter_code_message_and_recovery() {
    let cause = std::io::Error::other("disk offline");
    let error = sc_storage::codes::other("operation failed")
        .with_field("adapter_code", "DBSQ.TEST")
        .with_hint("Check the database disk.")
        .with_source(cause);
    let mapped = StoreError::from(error);
    assert_eq!(mapped.code, StoreCode::Query);
    assert!(!mapped.message.contains("disk offline"));
    for text in ["DBSQ.TEST", "operation failed", "Check the database disk."] {
        assert!(mapped.message.contains(text), "{}", mapped.message);
    }
}
