// Maps `schema::StoreError` into the service error types.
//
// Store layouts include this file. The no-database layout does not. The
// comment is `//` because this file is included after `common.rs`.

pub use schema::redact_url_credentials;

fn store_code_name(code: schema::StoreCode) -> &'static str {
    match code {
        schema::StoreCode::Connection => "STORE.CONNECTION",
        schema::StoreCode::Query => "STORE.QUERY",
        schema::StoreCode::Migration => "STORE.MIGRATION",
        schema::StoreCode::NotFound => "STORE.NOT_FOUND",
        schema::StoreCode::Conflict => "STORE.CONFLICT",
        schema::StoreCode::Unavailable => "STORE.UNAVAILABLE",
        schema::StoreCode::Membership => "STORE.MEMBERSHIP",
        _ => "STORE.QUERY",
    }
}

fn store_kind(code: schema::StoreCode) -> ErrorKind {
    match code {
        schema::StoreCode::NotFound => ErrorKind::NotFound,
        schema::StoreCode::Conflict => ErrorKind::Conflict,
        schema::StoreCode::Unavailable | schema::StoreCode::Connection => ErrorKind::Unavailable,
        _ => ErrorKind::Internal,
    }
}

fn open_error(err: schema::StoreError) -> StoreOpenError {
    let code = store_code_name(err.code);
    let recovery = err.code.remediation();
    let detail = err.to_string();
    StoreOpenError {
        code,
        cause: err.message,
        recovery,
        detail,
    }
}

fn store_query(err: schema::StoreError) -> OpError {
    let code = store_code_name(err.code);
    let kind = store_kind(err.code);
    let retryable = err.code.is_retryable();
    let recovery = err.code.remediation();
    OpError::from_code(kind, code, err.message)
        .with_suggestion(recovery)
        .with_details(serde_json::json!({
            "code": code,
            "retryable": retryable,
        }))
}
