// Maps `schema::StoreError` into the service error types.
//
// Store layouts include this file. The no-database layout does not. The
// comment is `//` because this file is included after `common.rs`.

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

fn store_kind(code: schema::StoreCode) -> sc_error::Class {
    match code {
        schema::StoreCode::NotFound => sc_command::codes::NOT_FOUND,
        schema::StoreCode::Conflict => sc_command::codes::CONFLICT,
        schema::StoreCode::Unavailable | schema::StoreCode::Connection => sc_command::codes::UNAVAILABLE,
        _ => sc_command::codes::INTERNAL,
    }
}

fn open_error(err: schema::StoreError) -> StoreOpenError {
    let code = store_code_name(err.code);
    let recovery = err.code.remediation();
    StoreOpenError {
        code,
        cause: err.message,
        recovery,
    }
}

fn store_query(err: schema::StoreError) -> sc_error::Error {
    let code = store_code_name(err.code);
    let kind = store_kind(err.code);
    let retryable = err.code.is_retryable();
    let recovery = err.code.remediation();
    sc_error::Error::internal(&err.message)
        .with_class(kind)
        .with_hint(recovery)
        .with_field("code", code)
        .with_field("retryable", retryable)
}

#[cfg(test)]
mod mapping_tests {
    use super::*;

    #[test]
    fn readiness_errors_preserve_class_and_store_context() {
        let error = store_query(schema::StoreError::new(
            schema::StoreCode::Unavailable,
            "database offline",
        ));
        assert_eq!(error.class(), sc_command::codes::UNAVAILABLE);
        assert!(error.to_string().contains("database offline"));
        let fields = error.fields();
        assert!(fields.details.iter().any(|(key, _)| *key == "code"));
        assert!(fields.details.iter().any(|(key, _)| *key == "retryable"));
    }
}
