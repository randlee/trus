use std::path::Path;

use serde_json::{Value, json};
use trus_api_types::contract::{
    AddRequest, CaseReport, EvidenceInput, EvidenceRequest, FirstReview, Pin, QaReview, TypeState,
    evidence_digest, sha256_hex,
};

fn read_report(input: &str) -> Result<CaseReport, serde_json::Error> {
    serde_json::from_str(input)
}

fn write_report(report: &CaseReport) -> Result<String, serde_json::Error> {
    serde_json::to_string(report)
}

fn read_qa(input: &str) -> Result<QaReview, serde_json::Error> {
    serde_json::from_str(input)
}

fn write_qa(review: &QaReview) -> Result<String, serde_json::Error> {
    serde_json::to_string(review)
}

fn file(folder: &str, name: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/phase-a");
    std::fs::read_to_string(root.join(folder).join(name)).unwrap()
}

fn sample(name: &str) -> String {
    file("evidence", name)
}

#[test]
fn shared_fixture_readers_round_trip_and_bind_evidence() {
    let pin: Pin = serde_json::from_str(&sample("pin.json")).unwrap();
    let state: TypeState = serde_json::from_str(&sample("status.json")).unwrap();
    assert_eq!(state, TypeState::Proposed);

    let report = read_report(&sample("report-40.json")).unwrap();
    let long_commit = read_report(&sample("report-64.json")).unwrap();
    for (report, length) in [(&report, 40), (&long_commit, 64)] {
        assert_eq!(report.commit.len(), length);
        assert!(
            report
                .commit
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        );
        assert_eq!(report.repo_url, "https://example.invalid/org/consumer.git");
        assert_eq!(
            read_report(&write_report(report).unwrap()).unwrap(),
            *report
        );
    }
    let review = read_qa(&sample("qa.json")).unwrap();
    assert_eq!(read_qa(&write_qa(&review).unwrap()).unwrap(), review);
    let report_http: EvidenceRequest =
        serde_json::from_str(&sample("report-request.json")).unwrap();
    let qa_http: EvidenceRequest = serde_json::from_str(&sample("qa-http.json")).unwrap();
    assert_eq!(report_http.pin, pin);
    assert_eq!(qa_http.pin, pin);
    assert_eq!(report_http.lock_id, qa_http.lock_id);
    let lock_id = qa_http.lock_id.as_deref().expect("locked fixture lock ID");
    assert_eq!(report_http.evidence, EvidenceInput::Report(report.clone()));
    assert_eq!(qa_http.evidence, EvidenceInput::Qa(review.clone()));
    assert_eq!(
        review.evidence_digest,
        evidence_digest(&pin, lock_id, &[report])
    );
    assert_ne!(
        review.evidence_digest,
        evidence_digest(&pin, lock_id, &[long_commit])
    );
}

#[test]
fn signoff_files_omit_only_the_cli_supplied_reviewer() {
    let first: FirstReview = serde_json::from_str(&sample("first-review-http.json")).unwrap();
    let qa: EvidenceRequest = serde_json::from_str(&sample("qa-http.json")).unwrap();
    let EvidenceInput::Qa(review) = &qa.evidence else {
        panic!("expected QA")
    };
    assert_ne!(first.reviewer, review.reviewer);
    let first_cli: Value = serde_json::from_str(&sample("first-review-cli.json")).unwrap();
    assert_eq!(
        first_cli,
        json!({"pin":first.pin,"outcome":first.outcome,"notes":first.notes})
    );
    let qa_cli: Value = serde_json::from_str(&sample("qa-cli.json")).unwrap();
    assert_eq!(
        qa_cli,
        json!({
            "pin":qa.pin, "lock_id":qa.lock_id, "evidence":{
                "kind":"qa", "data":{"evidence_digest":review.evidence_digest,"outcome":review.outcome,"notes":review.notes}
            }
        })
    );
}

#[test]
fn four_verified_drafts_carry_exact_model_and_schema_hashes() {
    for (stem, name) in [
        ("pin", "Pin"),
        ("status", "TypeStatus"),
        ("case_report", "CaseReport"),
        ("qa_review", "QaReview"),
    ] {
        let draft: AddRequest =
            serde_json::from_str(&file("pairs", &format!("{stem}.json"))).unwrap();
        assert_eq!(draft.key.name, name);
        assert_eq!(
            draft.definition.model,
            file("pairs", &format!("{stem}_model.py"))
        );
        assert_eq!(
            sha256_hex(draft.definition.model.as_bytes()),
            draft.schema_match.model_hash
        );
        assert_eq!(
            sha256_hex(draft.definition.schema.as_bytes()),
            draft.schema_match.schema_hash
        );
        assert_eq!(draft.definition.samples.len(), 1);
        let source = Path::new(&draft.definition.samples[0].source)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap();
        assert_eq!(
            draft.definition.samples[0].input,
            sample(source).trim_end_matches('\n')
        );
    }
}

#[test]
fn malformed_evidence_fails_before_a_record_can_be_written() {
    let mut report: Value = serde_json::from_str(&sample("report-40.json")).unwrap();
    report.as_object_mut().unwrap().remove("repo_url");
    assert!(read_report(&report.to_string()).is_err());
    let mut report: Value = serde_json::from_str(&sample("report-40.json")).unwrap();
    report["commit"] = json!(42);
    assert!(read_report(&report.to_string()).is_err());
    let mut qa: Value = serde_json::from_str(&sample("qa.json")).unwrap();
    qa["outcome"] = json!("unknown");
    assert!(read_qa(&qa.to_string()).is_err());
    qa["outcome"] = json!("pass");
    qa.as_object_mut().unwrap().remove("evidence_digest");
    assert!(read_qa(&qa.to_string()).is_err());
}
