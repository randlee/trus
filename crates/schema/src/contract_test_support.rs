//! Deterministic store port double. Each call returns a test-supplied result.

use std::sync::Mutex;

use crate::contract::*;

/// Complete arguments recorded for a call to the store port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreCall {
    ActivityPage(ActivityQuery),
    Get(TypeKey),
    Export(Pin),
    List(Option<String>),
    PutDraft(AddRequest, u64, Option<String>),
    FirstReview(FirstReview, u64),
    AppendComment(Pin, String, DiscussionAuthor, u64),
    DecideRejection(RejectRequest, Actor, u64),
    DropUnlocked(TypeKey, u64, Option<String>),
    RecordEvidence(EvidenceRequest, u64, Option<String>),
    Review(GroupRequest),
    Transition(TransitionRequest),
}

/// Preset results for each store method. Unconfigured methods return Unavailable.
#[derive(Default)]
pub struct StoreResults {
    pub activity_page: Option<Result<ActivityPage, Fault>>,
    pub get: Option<Result<StoredType, Fault>>,
    pub export: Option<Result<ExportDocument, Fault>>,
    pub list: Option<Result<Vec<TypeSummary>, Fault>>,
    pub put_draft: Option<Result<Pin, Fault>>,
    pub first_review: Option<Result<(), Fault>>,
    pub append_comment: Option<Result<(), Fault>>,
    pub decide_rejection: Option<Result<StoredType, Fault>>,
    pub drop_unlocked: Option<Result<(), Fault>>,
    pub record_evidence: Option<Result<(), Fault>>,
    pub review: Option<Result<GroupReview, Fault>>,
    pub transition: Option<Result<Vec<StoredType>, Fault>>,
}

/// Recording store with no persistence or release rules.
#[derive(Default)]
pub struct RecordingStore {
    results: StoreResults,
    calls: Mutex<Vec<StoreCall>>,
}

impl RecordingStore {
    pub fn new(results: StoreResults) -> Self {
        Self {
            results,
            calls: Mutex::default(),
        }
    }

    pub fn calls(&self) -> Vec<StoreCall> {
        self.calls.lock().expect("recorded calls").clone()
    }

    fn record<T: Clone>(
        &self,
        call: StoreCall,
        result: &Option<Result<T, Fault>>,
    ) -> Result<T, Fault> {
        self.calls.lock().expect("recorded calls").push(call);
        result.clone().unwrap_or_else(|| {
            Err(Fault {
                code: ErrorCode::Unavailable,
                message: "no test result configured".into(),
            })
        })
    }
}

impl ContractActivityRead for RecordingStore {
    async fn activity_page(&self, query: ActivityQuery) -> Result<ActivityPage, Fault> {
        self.record(StoreCall::ActivityPage(query), &self.results.activity_page)
    }
}

impl ContractStore for RecordingStore {
    async fn get(&self, key: &TypeKey) -> Result<StoredType, Fault> {
        self.record(StoreCall::Get(key.clone()), &self.results.get)
    }

    async fn export(&self, pin: &Pin) -> Result<ExportDocument, Fault> {
        self.record(StoreCall::Export(pin.clone()), &self.results.export)
    }

    async fn list(&self, version: Option<&str>) -> Result<Vec<TypeSummary>, Fault> {
        self.record(
            StoreCall::List(version.map(str::to_owned)),
            &self.results.list,
        )
    }

    async fn put_draft(
        &self,
        input: AddRequest,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> Result<Pin, Fault> {
        self.record(
            StoreCall::PutDraft(input, at, submitted_actor.map(str::to_owned)),
            &self.results.put_draft,
        )
    }

    async fn first_review(&self, input: FirstReview, at: u64) -> Result<(), Fault> {
        self.record(
            StoreCall::FirstReview(input, at),
            &self.results.first_review,
        )
    }

    async fn append_comment(
        &self,
        pin: Pin,
        text: String,
        author: DiscussionAuthor,
        at: u64,
    ) -> Result<(), Fault> {
        self.record(
            StoreCall::AppendComment(pin, text, author, at),
            &self.results.append_comment,
        )
    }

    async fn decide_rejection(
        &self,
        request: RejectRequest,
        actor: Actor,
        at: u64,
    ) -> Result<StoredType, Fault> {
        self.record(
            StoreCall::DecideRejection(request, actor, at),
            &self.results.decide_rejection,
        )
    }

    async fn drop_unlocked(
        &self,
        key: &TypeKey,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> Result<(), Fault> {
        self.record(
            StoreCall::DropUnlocked(key.clone(), at, submitted_actor.map(str::to_owned)),
            &self.results.drop_unlocked,
        )
    }

    async fn record_evidence(
        &self,
        input: EvidenceRequest,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> Result<(), Fault> {
        self.record(
            StoreCall::RecordEvidence(input, at, submitted_actor.map(str::to_owned)),
            &self.results.record_evidence,
        )
    }

    async fn review(&self, request: GroupRequest) -> Result<GroupReview, Fault> {
        self.record(StoreCall::Review(request), &self.results.review)
    }

    async fn transition(&self, request: TransitionRequest) -> Result<Vec<StoredType>, Fault> {
        self.record(StoreCall::Transition(request), &self.results.transition)
    }
}
