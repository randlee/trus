use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use trus_api_types::contract::*;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).expect("wire fixture")
}

fn round_trip<T: DeserializeOwned + Serialize>(value: &Value) -> T {
    let parsed: T = serde_json::from_value(value.clone()).expect("fixture decodes");
    assert_eq!(
        &serde_json::to_value(&parsed).expect("fixture encodes"),
        value
    );
    parsed
}

#[test]
fn request_and_response_wire_examples_round_trip() {
    let f = fixture();
    round_trip::<AddRequest>(&f["add_request"]);
    round_trip::<FirstReview>(&f["first_review"]);
    round_trip::<EvidenceRequest>(&f["report_request"]);
    round_trip::<EvidenceRequest>(&f["qa_request"]);
    round_trip::<TypeKey>(&f["drop_request"]);
    round_trip::<TypeKey>(&f["show_query"]);
    round_trip::<GroupRequest>(&f["group_request"]);
    round_trip::<SignInRequest>(&f["sign_in_request"]);
    round_trip::<TrusResponse<SessionInfo>>(&f["sign_in_response"]);
    round_trip::<TrusResponse<ExportDocument>>(&f["export_response"]);
    round_trip::<TrusResponse<StoredType>>(&f["show_response"]);
    round_trip::<TrusResponse<Vec<StoredType>>>(&f["group_response"]);
    round_trip::<TrusResponse<Vec<TypeSummary>>>(&f["list_response"]);
    round_trip::<TrusResponse<GroupReview>>(&f["group_review_response"]);
    round_trip::<TrusResponse<Value>>(&f["sign_out_response"]);
    assert_eq!(round_trip::<TypeState>(&f["draft_state"]), TypeState::Draft);
    assert_eq!(
        round_trip::<Vec<String>>(&f["version_labels"]),
        ["0.10", "0.2"]
    );
    assert_eq!(f["list_query"]["version"], "0.10");
    assert_eq!(f["export_query"]["name"], f["show_query"]["name"]);
    assert_eq!(f["export_query"]["version"], f["show_query"]["version"]);
    assert_eq!(
        f["export_query"]["digest"],
        f["show_response"]["data"]["pin"]["digest"]
    );
}

#[test]
fn response_preserves_typed_fault_and_rejects_unmapped_transport_errors() {
    let f = fixture();
    assert_eq!(
        round_trip::<TrusResponse<ExportDocument>>(&f["fault_response"]),
        TrusResponse::Error(Fault {
            code: ErrorCode::PinMismatch,
            message: "pin does not match".into(),
        })
    );
    for value in [
        f["legacy_input_fault"].clone(),
        f["unknown_fault"].clone(),
        json!({"ok":false,"data":null}),
        json!({"ok":true,"error":{"code":"NOT_FOUND","message":"missing"}}),
    ] {
        assert!(serde_json::from_value::<TrusResponse<Value>>(value).is_err());
    }
    assert_eq!(
        round_trip::<TrusResponse<Option<String>>>(&json!({"ok":true,"data":null})),
        TrusResponse::Ok(None)
    );
}

#[test]
fn required_fields_and_closed_codes_are_enforced() {
    let f = fixture();
    let mut first_review = f["first_review"].clone();
    first_review.as_object_mut().unwrap().remove("reviewer");
    assert!(serde_json::from_value::<FirstReview>(first_review).is_err());
    let mut report = f["report_request"].clone();
    report["evidence"]["data"]
        .as_object_mut()
        .unwrap()
        .remove("repo_url");
    assert!(serde_json::from_value::<EvidenceRequest>(report).is_err());
    assert!(serde_json::from_value::<Outcome>(json!("unknown")).is_err());
}

#[cfg(feature = "schema")]
#[test]
fn contract_openapi_describes_domain_and_credential_fields() {
    use utoipa::ToSchema;

    fn check<T: ToSchema>() {
        let schema = serde_json::to_value(T::schema()).expect("schema");
        let described = |value: &Value| {
            value["description"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        };
        assert!(described(&schema), "missing description in {}", T::name());
        for (name, property) in schema["properties"].as_object().expect("fields") {
            assert!(
                described(property),
                "missing description for {}.{name}: {property}",
                T::name()
            );
        }
    }

    check::<Definition>();
    check::<CaseReport>();
    check::<FirstReview>();
    check::<SignOff>();
    check::<SignInRequest>();
    check::<SessionInfo>();
}

#[test]
fn shared_history_fixture_matches_the_wire() {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../ui/test/history-wire.json")).unwrap();
    let request = &fixture["request"];
    let limit = u16::try_from(request["limit"].as_u64().unwrap()).unwrap();
    let query = ActivityQuery::new(request["before"].as_str(), Some(limit)).unwrap();
    assert_eq!(query.parts(), (Some(9_007_199_254_741_005), 2));
    let TrusResponse::Ok(page) = round_trip::<TrusResponse<ActivityPage>>(&fixture["response"])
    else {
        panic!("expected activity page")
    };
    assert_eq!(page.events[0].action, ActivityAction::Release);
    assert_eq!(page.events[0].targets[1].key.name, "Glass");
    assert!(!page.events[0].targets[0].available);
    assert!(page.events[1].actor.is_none());
    assert_eq!(page.next_before, Some(page.events[1].id.clone()));
    round_trip::<TrusResponse<ActivityPage>>(&fixture["fault"]);
}
