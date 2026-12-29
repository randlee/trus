#[test]
fn input_error_preserves_code_and_cause() {
    let error = trus_api_types::input_error("bad input");
    assert_eq!(error.code(), sc_command::codes::INPUT_INVALID);
    assert_eq!(error.to_string(), "bad input");
}
