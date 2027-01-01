use api_types::contract::*;
use std::sync::Arc;

pub struct Contracts<S: ContractStore> {
    store: Arc<S>,
    clock: Arc<dyn Clock>,
}
impl<S: ContractStore> Clone for Contracts<S> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            clock: Arc::clone(&self.clock),
        }
    }
}
fn invalid(message: &str) -> Fault {
    Fault {
        code: ErrorCode::InputInvalid,
        message: message.into(),
    }
}
fn nonempty(s: &str) -> bool {
    !s.trim().is_empty()
}
fn lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn hash(s: &str) -> bool {
    s.len() == 64 && lower_hex(s)
}
fn reviewer(s: &str) -> bool {
    s.split_once('@')
        .is_some_and(|(a, b)| valid_signer_part(a) && valid_signer_part(b))
}
fn submitted_actor(actor: &Option<String>) -> Result<Option<&str>, Fault> {
    if actor.as_deref().is_some_and(|name| !reviewer(name)) {
        return Err(invalid("invalid submitted actor"));
    }
    Ok(actor.as_deref())
}

fn case(c: &CaseKey) -> bool {
    [&c.repo, &c.language, &c.suite, &c.case_id]
        .into_iter()
        .all(|s| nonempty(s))
}
fn validate_group(g: &GroupRequest) -> Result<(), Fault> {
    if g.selection.is_empty() {
        return Err(invalid("empty selection"));
    }
    for item in &g.selection {
        validate_reviewed(item)?;
    }
    Ok(())
}
fn validate_reviewed(item: &ReviewedType) -> Result<(), Fault> {
    validate_pin(&item.pin)?;
    if !hash(&item.review_token) {
        return Err(invalid("invalid review token"));
    }
    Ok(())
}

fn validate_discussion_text(text: &str) -> Result<(), Fault> {
    if !nonempty(text)
        || text.len() > 4000
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(invalid(
            "expected nonblank plain text of at most 4000 bytes",
        ));
    }
    Ok(())
}

fn trusted_actor_required() -> Fault {
    Fault {
        code: ErrorCode::SessionRequired,
        message: "trusted actor required".into(),
    }
}

impl<S: ContractStore> Contracts<S> {
    pub fn new(store: S, clock: Arc<dyn Clock>) -> Self {
        Self {
            store: Arc::new(store),
            clock,
        }
    }
    pub async fn submit(&self, input: AddRequest) -> Result<Pin, Fault> {
        validate_key(&input.key)?;
        let d = &input.definition;
        if !nonempty(&d.kind)
            || !nonempty(&d.model)
            || !nonempty(&d.schema)
            || !nonempty(&input.schema_match.command)
            || d.renderings
                .iter()
                .any(|(k, v)| !nonempty(k) || !nonempty(v))
            || d.samples
                .iter()
                .any(|s| !nonempty(&s.id) || !nonempty(&s.source))
            || d.required_cases.iter().any(|c| !case(c))
        {
            return Err(invalid("invalid definition or schema match"));
        }
        for reference in &d.references {
            validate_key(reference)?;
        }
        validate_schema_match(d, &input.schema_match)?;
        if let Some(digest) = &input.if_draft_digest {
            validate_pin(&Pin {
                key: input.key.clone(),
                digest: digest.clone(),
            })?;
        }
        submitted_actor(&input.submitted_actor)?;
        self.store.put_draft(input, self.clock.now_seconds()).await
    }
    pub async fn first_review(&self, input: FirstReview) -> Result<(), Fault> {
        validate_pin(&input.pin)?;
        if !reviewer(&input.reviewer) {
            return Err(invalid("invalid reviewer"));
        }
        self.store
            .first_review(input, self.clock.now_seconds())
            .await
    }
    pub async fn evidence(&self, input: EvidenceRequest) -> Result<(), Fault> {
        validate_pin(&input.pin)?;
        if input.lock_id.as_deref().is_some_and(|id| !nonempty(id))
            || (matches!(input.evidence, EvidenceInput::Qa(_)) && input.lock_id.is_none())
        {
            return Err(invalid("missing lock"));
        }
        match &input.evidence {
            EvidenceInput::Qa(q)
                if input.submitted_actor.is_some()
                    || !reviewer(&q.reviewer)
                    || !hash(&q.evidence_digest) =>
            {
                return Err(invalid("invalid QA"));
            }
            EvidenceInput::Report(r) => {
                let url =
                    url::Url::parse(&r.repo_url).map_err(|_| invalid("invalid repository URL"))?;
                if !case(&r.case)
                    || !nonempty(&r.command)
                    || !matches!(url.scheme(), "http" | "https" | "ssh" | "git")
                    || url.host_str().is_none()
                    || url.path().trim_matches('/').is_empty()
                    || r.repo_url.split_once("://").is_some_and(|(_, rest)| {
                        rest.split(['/', '?', '#'])
                            .next()
                            .is_some_and(|authority| authority.contains('@'))
                    })
                    || !url.username().is_empty()
                    || url.password().is_some()
                    || url.query().is_some()
                    || url.fragment().is_some()
                    || !matches!(r.commit.len(), 40 | 64)
                    || !lower_hex(&r.commit)
                    || r.artifacts
                        .iter()
                        .any(|a| !nonempty(&a.path) || !hash(&a.digest))
                {
                    return Err(invalid("invalid report"));
                }
            }
            _ => {}
        }
        submitted_actor(&input.submitted_actor)?;
        self.store
            .record_evidence(input, self.clock.now_seconds())
            .await
    }
    pub async fn drop(&self, request: DropRequest) -> Result<(), Fault> {
        validate_key(&request.key)?;
        self.store
            .drop_unlocked(
                &request.key,
                self.clock.now_seconds(),
                submitted_actor(&request.submitted_actor)?,
            )
            .await
    }
    pub async fn export(&self, p: Pin) -> Result<ExportDocument, Fault> {
        validate_pin(&p)?;
        self.store.export(&p).await
    }
    pub async fn transition(
        &self,
        group: GroupRequest,
        actor: Actor,
    ) -> Result<Vec<StoredType>, Fault> {
        validate_group(&group)?;
        if !nonempty(&actor.name) {
            return Err(trusted_actor_required());
        }
        self.store
            .transition(TransitionRequest {
                group,
                actor,
                at: self.clock.now_seconds(),
            })
            .await
    }
}
macro_rules! json {
    ($value:expr) => {
        serde_json::to_value($value).map_err(|_| Fault {
            code: ErrorCode::Unavailable,
            message: "response encoding failed".into(),
        })
    };
}

impl<S: ContractStore + ContractActivityRead> ContractApplication for Contracts<S> {
    async fn handle(&self, request: TrusRequest, actor: Option<Actor>) -> Result<Json, Fault> {
        match request {
            TrusRequest::Add(v) => json!(self.submit(v).await?),
            TrusRequest::FirstReview(v) => {
                let key = v.pin.key.clone();
                self.first_review(v).await?;
                json!(key)
            }
            TrusRequest::Evidence(v) => {
                let key = v.pin.key.clone();
                self.evidence(v).await?;
                json!(key)
            }
            TrusRequest::Drop(v) => {
                let key = v.key.clone();
                self.drop(v).await?;
                json!(key)
            }
            TrusRequest::Comment(v) => {
                validate_pin(&v.pin)?;
                validate_discussion_text(&v.text)?;
                let (name, attribution) = match (actor, v.submitted_by) {
                    (Some(actor), None) if nonempty(&actor.name) => {
                        (actor.name, AuthorAttribution::Session)
                    }
                    (None, Some(name)) if reviewer(&name) => (name, AuthorAttribution::Submitted),
                    (Some(_), Some(_)) => {
                        return Err(invalid(
                            "comment cannot use both session and submitted identity",
                        ));
                    }
                    (None, Some(_)) => return Err(invalid("invalid submitted identity")),
                    _ => return Err(trusted_actor_required()),
                };
                let key = v.pin.key.clone();
                self.store
                    .append_comment(
                        v.pin,
                        v.text,
                        DiscussionAuthor { name, attribution },
                        self.clock.now_seconds(),
                    )
                    .await?;
                json!(key)
            }
            TrusRequest::Reject(v) => {
                let actor = actor
                    .filter(|actor| nonempty(&actor.name))
                    .ok_or_else(trusted_actor_required)?;
                validate_reviewed(&v.target)?;
                validate_discussion_text(&v.reason)?;
                json!(
                    self.store
                        .decide_rejection(v, actor, self.clock.now_seconds())
                        .await?
                )
            }
            TrusRequest::History(query) => json!(self.store.activity_page(query).await?),
            TrusRequest::Export(v) => json!(self.export(v).await?),
            TrusRequest::List(v) => {
                if let Some(version) = &v {
                    validate_version(version)?;
                }
                json!(self.store.list(v.as_deref()).await?)
            }
            TrusRequest::Show(v) => {
                validate_key(&v)?;
                json!(self.store.get(&v).await?)
            }
            TrusRequest::Review(v) => {
                validate_group(&v)?;
                json!(self.store.review(v).await?)
            }
            TrusRequest::Transition(v) => {
                let actor = actor.ok_or_else(trusted_actor_required)?;
                json!(self.transition(v, actor).await?)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use schema::contract_test_support::{RecordingStore, StoreCall, StoreResults};
    struct Fixed;
    impl Clock for Fixed {
        fn now_seconds(&self) -> u64 {
            123
        }
    }
    fn key() -> TypeKey {
        TypeKey {
            name: "Widget".into(),
            version: "1.0.0".into(),
        }
    }
    fn pin_value() -> Pin {
        Pin {
            key: key(),
            digest: "a".repeat(64),
        }
    }
    fn app(results: StoreResults) -> Contracts<RecordingStore> {
        Contracts::new(RecordingStore::new(results), Arc::new(Fixed))
    }
    fn input() -> AddRequest {
        AddRequest {
            submitted_actor: None,
            if_draft_digest: None,
            key: key(),
            definition: Definition {
                kind: "object".into(),
                model: "model".into(),
                schema: "schema".into(),
                renderings: Default::default(),
                samples: vec![],
                layout: None,
                enum_text: None,
                references: vec![],
                required_cases: vec![],
            },
            schema_match: SchemaMatch {
                model_hash: sha256_hex(b"model"),
                schema_hash: sha256_hex(b"schema"),
                outcome: Outcome::Fail,
                command: "check".into(),
            },
        }
    }
    fn assert_invalid<T: std::fmt::Debug>(r: Result<T, Fault>) {
        assert_eq!(r.unwrap_err().code, ErrorCode::InputInvalid);
    }
    #[tokio::test]
    async fn submission_checks_inputs_before_write() {
        let app = app(StoreResults {
            put_draft: Some(Ok(pin_value())),
            ..Default::default()
        });
        for outcome in [Outcome::Fail, Outcome::Skip] {
            let mut v = input();
            v.schema_match.outcome = outcome;
            assert_eq!(app.submit(v.clone()).await.unwrap(), pin_value());
            assert_eq!(app.store.calls().last(), Some(&StoreCall::PutDraft(v, 123)));
        }
        let mut claimed = input();
        claimed.submitted_actor = Some("author@team".into());
        app.submit(claimed.clone()).await.unwrap();
        assert_eq!(
            app.store.calls().last(),
            Some(&StoreCall::PutDraft(claimed.clone(), 123))
        );
        let count = app.store.calls().len();
        claimed.submitted_actor = Some("invalid claim".into());
        assert_invalid(app.submit(claimed).await);
        for which in 0..4 {
            let mut v = input();
            match which {
                0 => v.key.name.clear(),
                1 => v.schema_match.model_hash = "bad".into(),
                2 => v.schema_match.schema_hash = "bad".into(),
                _ => v.definition.kind.clear(),
            };
            assert_invalid(app.submit(v).await);
        }
        assert_eq!(app.store.calls().len(), count);
    }
    #[tokio::test]
    async fn guarded_submit_rejects_malformed_digest_before_store() {
        let app = app(StoreResults {
            put_draft: Some(Ok(pin_value())),
            ..Default::default()
        });
        for bad in ["a".repeat(63), "A".repeat(64), "g".repeat(64)] {
            let mut request = input();
            request.if_draft_digest = Some(bad);
            assert_eq!(
                app.submit(request).await.unwrap_err().code,
                ErrorCode::InputInvalid
            );
        }
        assert!(app.store.calls().is_empty());
        let mut request = input();
        request.if_draft_digest = Some("a".repeat(64));
        app.submit(request.clone()).await.unwrap();
        assert_eq!(app.store.calls(), vec![StoreCall::PutDraft(request, 123)]);
    }
    #[tokio::test]
    async fn submission_preserves_reference_and_schema_match_faults() {
        let app = app(StoreResults {
            put_draft: Some(Ok(pin_value())),
            ..Default::default()
        });
        let mut bad_reference = input();
        bad_reference.definition.references.push(TypeKey {
            name: "bad key".into(),
            version: "1".into(),
        });
        assert_eq!(app.submit(bad_reference).await.unwrap_err(), Fault {
            code: ErrorCode::InputInvalid,
            message: "type name and version must each contain 1 to 64 ASCII letters, digits, dots, underscores, hyphens or colons".into(),
        });
        for model_hash in [true, false] {
            let mut bad_hash = input();
            if model_hash {
                bad_hash.schema_match.model_hash = "0".repeat(64);
            } else {
                bad_hash.schema_match.schema_hash = "0".repeat(64);
            }
            assert_eq!(
                app.submit(bad_hash).await.unwrap_err(),
                Fault {
                    code: ErrorCode::InputInvalid,
                    message: "invalid schema match hashes".into(),
                }
            );
        }
        assert!(app.store.calls().is_empty());
        let mut bad_command = input();
        bad_command.schema_match.command.clear();
        bad_command.schema_match.model_hash = "0".repeat(64);
        assert_eq!(
            app.submit(bad_command).await.unwrap_err(),
            invalid("invalid definition or schema match")
        );
        assert!(app.store.calls().is_empty());
    }
    #[tokio::test]
    async fn signoffs_and_evidence_validate_and_stamp() {
        let app = app(StoreResults {
            first_review: Some(Ok(())),
            record_evidence: Some(Ok(())),
            ..Default::default()
        });
        let mut review = FirstReview {
            pin: pin_value(),
            reviewer: "a@b".into(),
            outcome: Outcome::Pass,
            notes: "note".into(),
        };
        app.first_review(review.clone()).await.unwrap();
        assert_eq!(
            app.store.calls(),
            vec![StoreCall::FirstReview(review.clone(), 123)]
        );
        for r in [
            "a",
            "a@@b",
            "@b",
            "a@",
            "a b@c",
            &format!("{}@b", "a".repeat(65)),
        ] {
            review.reviewer = r.into();
            assert_invalid(app.first_review(review.clone()).await);
        }
        review.reviewer = format!("{}@{}", "a".repeat(64), "b".repeat(64));
        app.first_review(review.clone()).await.unwrap();
        let qa = EvidenceRequest {
            submitted_actor: None,
            pin: pin_value(),
            lock_id: Some("lock".into()),
            evidence: EvidenceInput::Qa(QaReview {
                reviewer: "x@y".into(),
                evidence_digest: "b".repeat(64),
                outcome: Outcome::Pass,
                notes: "ok".into(),
            }),
        };
        app.evidence(qa.clone()).await.unwrap();
        assert_eq!(
            app.store.calls().last(),
            Some(&StoreCall::RecordEvidence(qa.clone(), 123))
        );
        let mut no_lock = qa.clone();
        no_lock.lock_id = None;
        assert_invalid(app.evidence(no_lock).await);
        let mut bad_reviewer = qa.clone();
        if let EvidenceInput::Qa(ref mut review) = bad_reviewer.evidence {
            review.reviewer = "invalid@@reviewer".into();
        }
        assert_invalid(app.evidence(bad_reviewer).await);
        assert_eq!(app.store.calls().len(), 3);
        let mut bad = qa;
        bad.pin.digest = "x".into();
        assert_invalid(app.evidence(bad).await);
        assert_eq!(app.store.calls().len(), 3);
    }
    #[tokio::test]
    async fn report_source_validation() {
        let app = app(StoreResults {
            record_evidence: Some(Ok(())),
            ..Default::default()
        });
        let report = CaseReport {
            case: CaseKey {
                repo: "repo".into(),
                language: "rust".into(),
                suite: "suite".into(),
                case_id: "case".into(),
            },
            outcome: Outcome::Pass,
            repo_url: "https://example.org/org/repo".into(),
            commit: "a".repeat(40),
            command: "test".into(),
            artifacts: vec![],
        };
        for commit in ["a".repeat(40), "b".repeat(64)] {
            let mut r = report.clone();
            r.commit = commit;
            let e = EvidenceRequest {
                submitted_actor: None,
                pin: pin_value(),
                lock_id: Some("lock".into()),
                evidence: EvidenceInput::Report(r),
            };
            app.evidence(e.clone()).await.unwrap();
            assert_eq!(
                app.store.calls().last(),
                Some(&StoreCall::RecordEvidence(e, 123))
            );
        }
        let no_lock = EvidenceRequest {
            submitted_actor: None,
            pin: pin_value(),
            lock_id: None,
            evidence: EvidenceInput::Report(report.clone()),
        };
        app.evidence(no_lock.clone()).await.unwrap();
        assert_eq!(
            app.store.calls().last(),
            Some(&StoreCall::RecordEvidence(no_lock.clone(), 123))
        );
        let mut claimed = no_lock.clone();
        claimed.submitted_actor = Some("runner@team".into());
        app.evidence(claimed.clone()).await.unwrap();
        assert_eq!(
            app.store.calls().last(),
            Some(&StoreCall::RecordEvidence(claimed.clone(), 123))
        );
        let count_before_invalid = app.store.calls().len();
        claimed.submitted_actor = Some("invalid claim".into());
        assert_invalid(app.evidence(claimed).await);
        assert_eq!(app.store.calls().len(), count_before_invalid);
        for invalid_lock in ["", "   "] {
            let mut invalid = no_lock.clone();
            invalid.lock_id = Some(invalid_lock.into());
            assert_invalid(app.evidence(invalid).await);
        }
        let count = app.store.calls().len();
        for (url, commit) in [
            ("https://user@example.org/repo", "a".repeat(40)),
            ("https://example.org/repo?q=1", "a".repeat(40)),
            ("https://example.org/repo#x", "a".repeat(40)),
            ("https://example.org", "a".repeat(40)),
            ("https://example.org/repo", "A".repeat(40)),
            ("https://example.org/repo", "g".repeat(40)),
            ("https://example.org/repo", "a".repeat(39)),
        ] {
            let mut r = report.clone();
            r.repo_url = url.into();
            r.commit = commit;
            assert_invalid(
                app.evidence(EvidenceRequest {
                    submitted_actor: None,
                    pin: pin_value(),
                    lock_id: Some("lock".into()),
                    evidence: EvidenceInput::Report(r),
                })
                .await,
            );
        }
        for digest in ["a".repeat(63), "A".repeat(64), "g".repeat(64)] {
            let mut r = report.clone();
            r.artifacts.push(Artifact {
                path: "artifact".into(),
                digest,
            });
            assert_invalid(
                app.evidence(EvidenceRequest {
                    submitted_actor: None,
                    pin: pin_value(),
                    lock_id: Some("lock".into()),
                    evidence: EvidenceInput::Report(r),
                })
                .await,
            );
            assert_eq!(app.store.calls().len(), count);
        }
        for missing in 0..5 {
            let mut r = report.clone();
            match missing {
                0 => r.case.repo.clear(),
                1 => r.case.language.clear(),
                2 => r.case.suite.clear(),
                3 => r.case.case_id.clear(),
                _ => r.command.clear(),
            }
            assert_invalid(
                app.evidence(EvidenceRequest {
                    submitted_actor: None,
                    pin: pin_value(),
                    lock_id: Some("lock".into()),
                    evidence: EvidenceInput::Report(r),
                })
                .await,
            );
            assert_eq!(app.store.calls().len(), count);
        }
        assert_eq!(app.store.calls().len(), count);
    }
    #[tokio::test]
    async fn export_and_group_dispatch() {
        let doc = ExportDocument {
            definition_json: "{ \"raw\": true }".into(),
        };
        let app = app(StoreResults {
            export: Some(Ok(doc.clone())),
            list: Some(Ok(vec![])),
            transition: Some(Ok(vec![])),
            ..Default::default()
        });
        assert_eq!(app.export(pin_value()).await.unwrap(), doc);
        assert_eq!(app.store.calls(), vec![StoreCall::Export(pin_value())]);
        let req = GroupRequest {
            action: Action::Lock,
            selection: vec![ReviewedType {
                pin: pin_value(),
                review_token: "c".repeat(64),
            }],
        };
        assert_eq!(
            app.handle(TrusRequest::Transition(req.clone()), None)
                .await
                .unwrap_err()
                .code,
            ErrorCode::SessionRequired
        );
        assert_eq!(app.store.calls().len(), 1);
        let actor = Actor {
            name: "alice".into(),
        };
        app.handle(TrusRequest::Transition(req.clone()), Some(actor.clone()))
            .await
            .unwrap();
        assert_eq!(
            app.store.calls().last(),
            Some(&StoreCall::Transition(TransitionRequest {
                group: req,
                actor,
                at: 123
            }))
        );
        assert_eq!(
            app.handle(TrusRequest::List(Some("1".into())), None)
                .await
                .unwrap(),
            serde_json::json!([])
        );
        assert_eq!(
            app.store.calls().last(),
            Some(&StoreCall::List(Some("1".into())))
        );
    }
    #[tokio::test]
    async fn show_review_and_faults_forward_exactly() {
        let v = input();
        let stored = StoredType {
            pin: pin_value(),
            definition: v.definition,
            schema_match: v.schema_match,
            state: TypeState::Draft,
            sign_offs: vec![],
            lock_id: None,
            reports: vec![],
            evidence_digest: "d".repeat(64),
            review_token: "e".repeat(64),
            history: vec![],
            used_by: vec![],
            discussion: vec![],
        };
        let request = GroupRequest {
            action: Action::Lock,
            selection: vec![ReviewedType {
                pin: pin_value(),
                review_token: "e".repeat(64),
            }],
        };
        let result = GroupReview {
            group: request.clone(),
            omitted: vec![],
        };
        let fault = Fault {
            code: ErrorCode::PinMismatch,
            message: "wrong pin".into(),
        };
        let app = app(StoreResults {
            get: Some(Ok(stored.clone())),
            review: Some(Ok(result.clone())),
            export: Some(Err(fault.clone())),
            transition: Some(Err(fault.clone())),
            ..Default::default()
        });
        assert_eq!(
            app.handle(TrusRequest::Show(key()), None).await.unwrap(),
            serde_json::to_value(stored).unwrap()
        );
        assert_eq!(
            app.handle(TrusRequest::Review(request.clone()), None)
                .await
                .unwrap(),
            serde_json::to_value(result).unwrap()
        );
        assert_eq!(app.export(pin_value()).await.unwrap_err(), fault);
        assert_eq!(
            app.transition(
                request.clone(),
                Actor {
                    name: "alice".into()
                }
            )
            .await
            .unwrap_err(),
            fault
        );
        assert_eq!(
            app.store.calls(),
            vec![
                StoreCall::Get(key()),
                StoreCall::Review(request.clone()),
                StoreCall::Export(pin_value()),
                StoreCall::Transition(TransitionRequest {
                    group: request,
                    actor: Actor {
                        name: "alice".into()
                    },
                    at: 123
                })
            ]
        );
    }
    #[test]
    fn malformed_wire_inputs_are_rejected() {
        let mut value = serde_json::to_value(input()).unwrap();
        value["schema_match"]["outcome"] = serde_json::json!("unknown");
        assert!(serde_json::from_value::<AddRequest>(value).is_err());
        let mut value = serde_json::to_value(input()).unwrap();
        value["definition"]["samples"] = serde_json::json!("wrong shape");
        assert!(serde_json::from_value::<AddRequest>(value).is_err());
    }
    #[tokio::test]
    async fn catalogue_filter_uses_exact_version_grammar() {
        let app = app(StoreResults {
            list: Some(Ok(vec![])),
            ..Default::default()
        });
        for bad in ["", "a&b", "é", &"x".repeat(65)] {
            assert_invalid(app.handle(TrusRequest::List(Some(bad.into())), None).await);
            assert!(app.store.calls().is_empty());
        }
        for good in ["1", "Rust::v1", &"x".repeat(64)] {
            app.handle(TrusRequest::List(Some(good.into())), None)
                .await
                .unwrap();
            assert_eq!(
                app.store.calls().last(),
                Some(&StoreCall::List(Some(good.into())))
            );
        }
    }

    #[tokio::test]
    async fn comments_validate_text_and_record_only_the_selected_attribution() {
        let app = app(StoreResults {
            append_comment: Some(Ok(())),
            ..Default::default()
        });
        let actor = Actor {
            name: "approver".into(),
        };
        let human = CommentRequest {
            pin: pin_value(),
            text: "human\nnote".into(),
            submitted_by: None,
        };
        let agent = CommentRequest {
            text: "é".repeat(2000),
            submitted_by: Some("agent@team".into()),
            ..human.clone()
        };
        for (value, identity) in [(human.clone(), Some(actor.clone())), (agent.clone(), None)] {
            let response = app
                .handle(TrusRequest::Comment(value), identity)
                .await
                .unwrap();
            assert_eq!(response, serde_json::to_value(key()).unwrap());
        }
        assert_eq!(
            app.store.calls(),
            [
                StoreCall::AppendComment(
                    human.pin.clone(),
                    human.text.clone(),
                    DiscussionAuthor {
                        name: actor.name.clone(),
                        attribution: AuthorAttribution::Session
                    },
                    123
                ),
                StoreCall::AppendComment(
                    agent.pin.clone(),
                    agent.text.clone(),
                    DiscussionAuthor {
                        name: "agent@team".into(),
                        attribution: AuthorAttribution::Submitted
                    },
                    123
                ),
            ]
        );
        for text in [" \t\n".into(), "nul\0".into(), format!("{}!", agent.text)] {
            let invalid = CommentRequest {
                text,
                ..agent.clone()
            };
            assert_invalid(app.handle(TrusRequest::Comment(invalid), None).await);
        }
        for name in ["agent", "@team", "agent@team@other", "agent@two words"] {
            let invalid = CommentRequest {
                submitted_by: Some(name.into()),
                ..agent.clone()
            };
            assert_invalid(app.handle(TrusRequest::Comment(invalid), None).await);
        }
        let mut invalid = agent.clone();
        invalid.pin.digest = "invalid".into();
        assert_invalid(app.handle(TrusRequest::Comment(invalid), None).await);
        assert_invalid(app.handle(TrusRequest::Comment(agent), Some(actor)).await);
        assert_eq!(
            app.handle(TrusRequest::Comment(human), None)
                .await
                .unwrap_err()
                .code,
            ErrorCode::SessionRequired
        );
        assert_eq!(app.store.calls().len(), 2);
    }

    #[tokio::test]
    async fn decisions_forward_the_exact_selection_and_use_only_the_trusted_actor() {
        let fault = Fault {
            code: ErrorCode::StateConflict,
            message: "stale token".into(),
        };
        let app = app(StoreResults {
            decide_rejection: Some(Err(fault.clone())),
            ..Default::default()
        });
        let actor = Actor {
            name: "approver".into(),
        };
        let target = ReviewedType {
            pin: pin_value(),
            review_token: "a".repeat(64),
        };
        let mut expected = Vec::new();
        for action in [RejectionAction::Reject, RejectionAction::Withdraw] {
            let input = RejectRequest {
                target: target.clone(),
                action,
                reason: "fix required".into(),
            };
            assert_eq!(
                app.handle(TrusRequest::Reject(input.clone()), None)
                    .await
                    .unwrap_err()
                    .code,
                ErrorCode::SessionRequired
            );
            let mut invalid = input.clone();
            invalid.target.review_token.clear();
            assert_invalid(
                app.handle(TrusRequest::Reject(invalid), Some(actor.clone()))
                    .await,
            );
            let invalid = RejectRequest {
                reason: "  ".into(),
                ..input.clone()
            };
            assert_invalid(
                app.handle(TrusRequest::Reject(invalid), Some(actor.clone()))
                    .await,
            );
            assert_eq!(
                app.handle(TrusRequest::Reject(input.clone()), Some(actor.clone()))
                    .await
                    .unwrap_err(),
                fault
            );
            expected.push(StoreCall::DecideRejection(input, actor.clone(), 123));
        }
        assert_eq!(app.store.calls(), expected);
    }

    #[tokio::test]
    async fn add_replace_and_drop_forward_the_server_clock() {
        let app = app(StoreResults {
            put_draft: Some(Ok(pin_value())),
            drop_unlocked: Some(Ok(())),
            ..Default::default()
        });
        let original = input();
        let mut replacement = original.clone();
        replacement.definition.model.push_str(" revised");
        replacement.schema_match.model_hash = sha256_hex(replacement.definition.model.as_bytes());
        app.submit(original.clone()).await.unwrap();
        app.submit(replacement.clone()).await.unwrap();
        app.drop(DropRequest {
            key: key(),
            submitted_actor: None,
        })
        .await
        .unwrap();
        assert_eq!(
            app.store.calls(),
            [
                StoreCall::PutDraft(original, 123),
                StoreCall::PutDraft(replacement, 123),
                StoreCall::DropUnlocked(key(), 123, None),
            ]
        );
    }

    #[tokio::test]
    async fn history_dispatch_forwards_the_checked_query_and_result() {
        let query = ActivityQuery::new(Some("9007199254741005"), Some(2)).unwrap();
        let page = ActivityPage {
            events: vec![],
            next_before: None,
        };
        let fault = Fault {
            code: ErrorCode::Unavailable,
            message: "activity unavailable".into(),
        };
        for result in [Ok(page), Err(fault)] {
            let expected = result
                .clone()
                .map(|page| serde_json::to_value(page).unwrap());
            let app = app(StoreResults {
                activity_page: Some(result),
                ..Default::default()
            });
            assert_eq!(
                app.handle(TrusRequest::History(query), None).await,
                expected
            );
            assert_eq!(app.store.calls(), [StoreCall::ActivityPage(query)]);
        }
    }
}
