// Maps `schema::StoreError` into the service error types.
//
// Store layouts include this file. The no-database layout does not. The
// comment is `//` because this file is included after `common.rs`.

mod readiness_codes {
    sc_error::error_codes! {
        classes { STORE = "Store readiness failure." }
        CONNECTION wire "STORE.CONNECTION" => STORE, Error, "Store readiness check failed.", "";
        QUERY wire "STORE.QUERY" => STORE, Error, "Store readiness check failed.", "";
        MIGRATION wire "STORE.MIGRATION" => STORE, Error, "Store readiness check failed.", "";
        NOT_FOUND wire "STORE.NOT_FOUND" => STORE, Error, "Store readiness check failed.", "";
        CONFLICT wire "STORE.CONFLICT" => STORE, Error, "Store readiness check failed.", "";
        UNAVAILABLE wire "STORE.UNAVAILABLE" => STORE, Error, "Store readiness check failed.", "";
        MEMBERSHIP wire "STORE.MEMBERSHIP" => STORE, Error, "Store readiness check failed.", "";
    }
}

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
        schema::StoreCode::Unavailable | schema::StoreCode::Connection => {
            sc_command::codes::UNAVAILABLE
        }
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
    use readiness_codes as codes;
    let code = match err.code {
        schema::StoreCode::Connection => codes::CONNECTION,
        schema::StoreCode::Migration => codes::MIGRATION,
        schema::StoreCode::NotFound => codes::NOT_FOUND,
        schema::StoreCode::Conflict => codes::CONFLICT,
        schema::StoreCode::Unavailable => codes::UNAVAILABLE,
        schema::StoreCode::Membership => codes::MEMBERSHIP,
        _ => codes::QUERY,
    };
    sc_error::Error::from_code(code, "Store readiness check failed.")
        .with_class(store_kind(err.code))
        .with_hint(err.code.remediation())
        .with_field("retryable", err.code.is_retryable())
}

#[cfg(test)]
mod mapping_tests {
    use super::*;

    #[test]
    fn readiness_errors_preserve_class_and_store_context() {
        for (code, wire, class) in [
            (
                schema::StoreCode::Connection,
                "STORE.CONNECTION",
                sc_command::codes::UNAVAILABLE,
            ),
            (
                schema::StoreCode::Query,
                "STORE.QUERY",
                sc_command::codes::INTERNAL,
            ),
            (
                schema::StoreCode::Migration,
                "STORE.MIGRATION",
                sc_command::codes::INTERNAL,
            ),
            (
                schema::StoreCode::NotFound,
                "STORE.NOT_FOUND",
                sc_command::codes::NOT_FOUND,
            ),
            (
                schema::StoreCode::Conflict,
                "STORE.CONFLICT",
                sc_command::codes::CONFLICT,
            ),
            (
                schema::StoreCode::Unavailable,
                "STORE.UNAVAILABLE",
                sc_command::codes::UNAVAILABLE,
            ),
            (
                schema::StoreCode::Membership,
                "STORE.MEMBERSHIP",
                sc_command::codes::INTERNAL,
            ),
        ] {
            let error = store_query(schema::StoreError::new(code, "private database detail"));
            let fields = error.fields();
            assert_eq!(error.code().wire(), wire);
            assert_eq!(error.class(), class);
            assert_eq!(fields.message, "Store readiness check failed.");
            assert_eq!(fields.hints, vec![code.remediation()]);
            assert!(fields.details.iter().any(|(key, value)| *key == "retryable"
                && *value == sc_error::Field::Bool(code.is_retryable())));
            assert!(!error.to_string().contains("private"));
        }
    }
}
