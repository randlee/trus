use serde_json::Value;
use trus_schema::contract::*;

fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../ui/test/contract-wire.json")).expect("wire fixture")
}

#[test]
fn canonical_definition_preserves_bytes_and_binds_key_and_array_order() {
    let fixture = fixture();
    let add: AddRequest = serde_json::from_value(fixture["add_request"].clone()).unwrap();
    let exported = fixture["export_response"]["data"]["definition_json"]
        .as_str()
        .unwrap();
    let pin: Pin = serde_json::from_value(fixture["show_response"]["data"]["pin"].clone()).unwrap();
    assert_eq!(canonical_definition(&add.definition), exported);
    assert_eq!(digest(&add.key, &add.definition), pin.digest);
    assert_eq!(
        sha256_hex(add.definition.model.as_bytes()),
        add.schema_match.model_hash
    );
    assert_eq!(
        sha256_hex(add.definition.schema.as_bytes()),
        add.schema_match.schema_hash
    );
    let key_json = format!(
        r#"{{"name":{},"version":{}}}"#,
        serde_json::json!(add.key.name),
        serde_json::json!(add.key.version)
    );
    assert_eq!(
        sha256_hex(format!(r#"["trus-definition-v1",{key_json},{exported}]"#).as_bytes()),
        pin.digest
    );

    let mut reordered = add.definition.clone();
    reordered.layout =
        Some(serde_json::from_str(r#"{"a":true,"z":[{"a":0,"β":1},"raw"]}"#).unwrap());
    assert_eq!(canonical_definition(&reordered), exported);
    reordered.samples.reverse();
    assert_ne!(digest(&add.key, &reordered), pin.digest);

    let mut changed = add.definition;
    changed.model.pop();
    assert_ne!(digest(&add.key, &changed), pin.digest);
}

#[test]
fn key_and_signer_parts_have_separate_ascii_grammars() {
    let fixture = fixture();
    for row in fixture["keys"].as_array().unwrap() {
        let key: TypeKey = serde_json::from_value(row["key"].clone()).unwrap();
        assert_eq!(validate_key(&key).is_ok(), row["valid"] == true);
    }
    for value in ["a", &"x".repeat(64), ".-a_B9"] {
        assert!(valid_signer_part(value));
        assert!(
            validate_key(&TypeKey {
                name: value.into(),
                version: value.into()
            })
            .is_ok()
        );
    }
    for value in ["", &"x".repeat(65), "é", "a b", "a/b", "a@b", "a%2Fb"] {
        assert!(!valid_signer_part(value));
        assert_eq!(
            validate_key(&TypeKey {
                name: value.into(),
                version: "1".into()
            })
            .unwrap_err()
            .code,
            ErrorCode::InputInvalid
        );
    }
    assert!(!valid_signer_part("Rust::Type"));
}

#[test]
fn evidence_digest_binds_source_and_sorts_reports() {
    let request: EvidenceRequest =
        serde_json::from_value(fixture()["report_request"].clone()).unwrap();
    let lock_id = request.lock_id.as_deref().expect("locked fixture lock ID");
    let EvidenceInput::Report(report) = request.evidence else {
        panic!("expected report")
    };
    let original = evidence_digest(&request.pin, lock_id, std::slice::from_ref(&report));
    assert_eq!(
        original,
        fixture()["qa_request"]["evidence"]["data"]["evidence_digest"]
    );
    let mut changed = report.clone();
    changed.repo_url.push_str(".mirror");
    assert_ne!(evidence_digest(&request.pin, lock_id, &[changed]), original);
    let mut changed = report.clone();
    changed.commit = "3".repeat(64);
    assert_ne!(evidence_digest(&request.pin, lock_id, &[changed]), original);
    let mut other = report.clone();
    other.case.case_id.push_str("-other");
    assert_eq!(
        evidence_digest(&request.pin, lock_id, &[report.clone(), other.clone()]),
        evidence_digest(&request.pin, lock_id, &[other, report])
    );
}

#[test]
fn review_token_binds_all_current_qa_outcomes_independent_of_input_order() {
    let request: EvidenceRequest = serde_json::from_value(fixture()["qa_request"].clone()).unwrap();
    let lock_id = request.lock_id.as_deref().expect("locked fixture lock ID");
    let EvidenceInput::Qa(qa) = request.evidence else {
        panic!("expected QA review")
    };
    let token = |sign_offs: &[SignOff]| {
        review_token(
            &request.pin,
            TypeState::Locked,
            Some(lock_id),
            &qa.evidence_digest,
            sign_offs,
        )
    };
    let first = SignOff {
        stage: SignOffStage::Qa,
        reviewer: qa.reviewer,
        outcome: qa.outcome,
        notes: qa.notes,
        at: 73,
        evidence_digest: Some(qa.evidence_digest.clone()),
    };
    let second = SignOff {
        reviewer: "another@team".into(),
        outcome: Outcome::Skip,
        ..first.clone()
    };
    assert_ne!(token(&[]), token(std::slice::from_ref(&first)));
    assert_ne!(
        token(std::slice::from_ref(&first)),
        token(&[first.clone(), second.clone()])
    );
    assert_eq!(
        token(&[first.clone(), second.clone()]),
        token(&[second, first])
    );
}

#[cfg(feature = "test-support")]
#[tokio::test]
async fn generic_store_caller_gets_send_futures_and_exact_preset_export() {
    use trus_schema::contract_test_support::{RecordingStore, StoreCall, StoreResults};

    fn export<'a>(
        store: &'a impl ContractStore,
        pin: &'a Pin,
    ) -> impl std::future::Future<Output = Result<ExportDocument, Fault>> + Send + 'a {
        store.export(pin)
    }

    let f = fixture();
    let pin: Pin = serde_json::from_value(f["show_response"]["data"]["pin"].clone()).unwrap();
    let expected: ExportDocument =
        serde_json::from_value(f["export_response"]["data"].clone()).unwrap();
    let store = RecordingStore::new(StoreResults {
        export: Some(Ok(expected.clone())),
        ..StoreResults::default()
    });
    assert_eq!(export(&store, &pin).await.unwrap(), expected);
    assert_eq!(store.calls(), [StoreCall::Export(pin)]);
}

#[test]
fn authored_definition_rejects_unknown_fields_but_stored_read_remains_compatible() {
    let fixture = fixture();
    for path in ["definition", "sample", "key", "schema_match", "request"] {
        let mut value = fixture["add_request"].clone();
        match path {
            "definition" => value["definition"]["layuot"] = serde_json::json!({"lost":true}),
            "sample" => value["definition"]["samples"][0]["expectd"] = serde_json::json!("lost"),
            "key" => value["key"]["versoin"] = serde_json::json!("lost"),
            "schema_match" => value["schema_match"]["commnad"] = serde_json::json!("lost"),
            _ => value["unexpected"] = serde_json::json!(true),
        }
        assert!(
            serde_json::from_value::<AddRequest>(value).is_err(),
            "{path}"
        );
    }
    let mut stored = fixture["show_response"]["data"].clone();
    stored["definition"]["legacy_extension"] = serde_json::json!(true);
    assert!(serde_json::from_value::<StoredType>(stored).is_ok());
}

#[test]
fn shared_version_pin_and_schema_match_validators_cover_both_bindings() {
    for good in ["a", "Rust::Type", &"x".repeat(64)] {
        assert!(validate_version(good).is_ok());
    }
    for bad in ["", "bad?", &"x".repeat(65), "é"] {
        assert_eq!(
            validate_version(bad).unwrap_err().code,
            ErrorCode::InputInvalid
        );
    }
    let fixture = fixture();
    let mut add: AddRequest = serde_json::from_value(fixture["add_request"].clone()).unwrap();
    let mut pin: Pin =
        serde_json::from_value(fixture["show_response"]["data"]["pin"].clone()).unwrap();
    assert!(validate_pin(&pin).is_ok());
    for invalid in ["a".repeat(63), "A".repeat(64), "g".repeat(64)] {
        pin.digest = invalid;
        assert_eq!(
            validate_pin(&pin).unwrap_err().code,
            ErrorCode::InputInvalid
        );
    }
    for outcome in [Outcome::Pass, Outcome::Fail, Outcome::Skip] {
        add.schema_match.outcome = outcome;
        assert!(validate_schema_match(&add.definition, &add.schema_match).is_ok());
    }
    let mut bad = add.schema_match.clone();
    bad.model_hash = "0".repeat(64);
    assert_eq!(
        validate_schema_match(&add.definition, &bad)
            .unwrap_err()
            .code,
        ErrorCode::InputInvalid
    );
    let mut bad = add.schema_match;
    bad.schema_hash = "0".repeat(64);
    assert_eq!(
        validate_schema_match(&add.definition, &bad)
            .unwrap_err()
            .code,
        ErrorCode::InputInvalid
    );
}

#[test]
fn guarded_add_is_optional_and_does_not_change_the_definition() {
    let legacy_wire = fixture()["add_request"].clone();
    let legacy: AddRequest = serde_json::from_value(legacy_wire.clone()).unwrap();
    assert_eq!(legacy.if_draft_digest, None);
    assert!(
        serde_json::to_value(&legacy)
            .unwrap()
            .get("if_draft_digest")
            .is_none()
    );
    let mut guarded_wire = legacy_wire.clone();
    guarded_wire["if_draft_digest"] = serde_json::json!("a".repeat(64));
    let guarded: AddRequest = serde_json::from_value(guarded_wire.clone()).unwrap();
    assert_eq!(
        guarded.if_draft_digest.as_deref(),
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    assert_eq!(serde_json::to_value(&guarded).unwrap(), guarded_wire);
    assert_eq!(
        canonical_definition(&guarded.definition),
        canonical_definition(&legacy.definition)
    );
    assert_eq!(
        digest(&guarded.key, &guarded.definition),
        digest(&legacy.key, &legacy.definition)
    );
    guarded_wire["unexpected"] = serde_json::json!(true);
    assert!(serde_json::from_value::<AddRequest>(guarded_wire).is_err());
}

#[cfg(feature = "openapi")]
#[test]
fn guarded_add_openapi_field_is_optional_string() {
    use utoipa::PartialSchema;
    let schema = serde_json::to_value(AddRequest::schema()).unwrap();
    assert_eq!(
        schema["properties"]["if_draft_digest"]["type"],
        serde_json::json!(["string", "null"])
    );
    assert!(
        !schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|name| name == "if_draft_digest")
    );
}

#[test]
fn discussion_fields_are_optional_and_preserve_the_wire_shapes() {
    let wire = fixture();
    let mut stored: StoredType =
        serde_json::from_value(wire["show_response"]["data"].clone()).unwrap();
    let mut list: Vec<TypeSummary> =
        serde_json::from_value(wire["list_response"]["data"].clone()).unwrap();
    assert!(stored.discussion.is_empty());
    assert!(list.iter().all(|row| row.current_rejection.is_none()));
    assert!(
        serde_json::to_value(&stored)
            .unwrap()
            .get("discussion")
            .is_none()
    );
    assert!(
        serde_json::to_value(&list[0])
            .unwrap()
            .get("current_rejection")
            .is_none()
    );

    let pin = &stored.pin;
    let comment = serde_json::json!({"pin":pin,"text":"question","submitted_by":"agent@team"});
    assert_eq!(
        serde_json::to_value(serde_json::from_value::<CommentRequest>(comment.clone()).unwrap())
            .unwrap(),
        comment
    );
    let reject = serde_json::json!({
        "target":{"pin":pin,"review_token":stored.review_token},
        "action":"reject","reason":"correction required"
    });
    assert_eq!(
        serde_json::to_value(serde_json::from_value::<RejectRequest>(reject.clone()).unwrap())
            .unwrap(),
        reject
    );
    let entry = serde_json::json!({
        "sequence": 1, "pin": pin, "kind":"rejected", "author":{"name":"approver","attribution":"session"},
        "text":"correction required", "at":42
    });
    let entry: DiscussionEntry = serde_json::from_value(entry).unwrap();
    stored.discussion.push(entry.clone());
    list[0].current_rejection = Some(entry);
    assert_eq!(
        serde_json::from_value::<StoredType>(serde_json::to_value(&stored).unwrap()).unwrap(),
        stored
    );
    assert_eq!(
        serde_json::from_value::<TypeSummary>(serde_json::to_value(&list[0]).unwrap()).unwrap(),
        list[0]
    );
}

#[test]
fn activity_query_validates_bounded_pages_and_positive_sqlite_cursors() {
    assert_eq!(ActivityQuery::new(None, None).unwrap().parts().1, 50);
    for limit in [1, 100] {
        assert_eq!(
            ActivityQuery::new(Some("9223372036854775807"), Some(limit))
                .unwrap()
                .parts()
                .1,
            limit
        );
    }
    for value in ["", "0", "-1", "+1", " 1", "1e3", "9223372036854775808"] {
        assert_eq!(
            ActivityQuery::new(Some(value), None).unwrap_err().code,
            ErrorCode::InputInvalid,
            "{value}"
        );
    }
    for limit in [0, 101, u16::MAX] {
        assert_eq!(
            ActivityQuery::new(None, Some(limit)).unwrap_err().code,
            ErrorCode::InputInvalid
        );
    }
    for before in [9, 10, 9_007_199_254_741_005] {
        assert_eq!(
            ActivityQuery::new(Some(&before.to_string()), None)
                .unwrap()
                .parts()
                .0,
            Some(before)
        );
    }
}

#[cfg(feature = "test-support")]
#[tokio::test]
async fn activity_read_port_records_the_exact_query() {
    use trus_schema::contract_test_support::{RecordingStore, StoreCall, StoreResults};
    let fixture: Value =
        serde_json::from_str(include_str!("../../../ui/test/history-wire.json")).unwrap();
    let page: ActivityPage = serde_json::from_value(fixture["response"]["data"].clone()).unwrap();
    let store = RecordingStore::new(StoreResults {
        activity_page: Some(Ok(page.clone())),
        ..StoreResults::default()
    });
    let query = ActivityQuery::new(Some("9007199254741005"), Some(2)).unwrap();
    assert_eq!(store.activity_page(query).await.unwrap(), page);
    assert_eq!(store.calls(), [StoreCall::ActivityPage(query)]);
}

#[cfg(feature = "openapi")]
#[test]
fn history_openapi_cursor_is_a_string() {
    use utoipa::PartialSchema;
    let schema = serde_json::to_value(ActivityEvent::schema()).unwrap();
    assert_eq!(schema["properties"]["id"]["type"], "string");
}
