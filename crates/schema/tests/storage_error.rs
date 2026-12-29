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
        (codes::other("other detail"), StoreCode::Query),
        (
            sc_error::Error::internal("unknown detail"),
            StoreCode::Query,
        ),
    ];
    for (error, expected) in cases {
        let message = error.to_string();
        let mapped = StoreError::from(error);
        assert_eq!(mapped.code, expected);
        assert_eq!(mapped.message, message);
    }
}
