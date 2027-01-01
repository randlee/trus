//! Shared type-release domain and typed store port.

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::{collections::BTreeMap, future::Future};

/// Lowercase hexadecimal SHA-256 digest.
pub type Digest = String;
/// Arbitrary JSON data.
pub type Json = serde_json::Value;

/// Exact type and version within the configured project.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TypeKey {
    /// Name within the configured project.
    pub name: String,
    /// Exact version label.
    pub version: String,
}

/// Type version bound to a canonical content digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Pin {
    /// Exact type and version.
    pub key: TypeKey,
    /// Lowercase hexadecimal SHA-256 digest.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub digest: Digest,
}

/// State of a type version in the release workflow.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum TypeState {
    Draft,
    Proposed,
    Locked,
    Released,
}

/// One source-attributed example of the type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Sample {
    /// Sample identifier.
    pub id: String,
    /// Whether the sample is expected to validate.
    pub valid: bool,
    /// Exact sample input text.
    pub input: String,
    /// Expected output text, if supplied.
    pub expected: Option<String>,
    /// Source attribution for the sample.
    pub source: String,
}

/// Stable identity of a required or reported consumer case.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CaseKey {
    /// Consumer repository short name.
    pub repo: String,
    /// Consumer language.
    pub language: String,
    /// Consumer test suite.
    pub suite: String,
    /// Identifier of the case in its suite.
    pub case_id: String,
}

/// Exact source and supporting data for one type version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Definition {
    /// Definition kind.
    pub kind: String,
    /// Exact Pydantic model source.
    pub model: String,
    /// Exact JSON Schema source.
    pub schema: String,
    /// Supplied renderings keyed by language.
    pub renderings: BTreeMap<String, String>,
    /// Source-attributed input and output examples.
    pub samples: Vec<Sample>,
    /// Optional layout data.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Value>))]
    pub layout: Option<Json>,
    /// Optional enum spelling data.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Value>))]
    pub enum_text: Option<Json>,
    /// Exact type and version references.
    pub references: Vec<TypeKey>,
    /// Consumer cases required for release.
    pub required_cases: Vec<CaseKey>,
}

/// Result of a recorded check or sign-off.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Pass,
    Fail,
    Skip,
}

/// Evidence that the schema corresponds to the model source.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SchemaMatch {
    /// SHA-256 of the exact model source bytes.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub model_hash: Digest,
    /// SHA-256 of the exact schema source bytes.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub schema_hash: Digest,
    /// Recorded check or review outcome.
    pub outcome: Outcome,
    /// Command used to reproduce the result.
    pub command: String,
}

/// Definition and schema check submitted for a type version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub struct AddRequest {
    /// Exact type and version.
    #[serde(deserialize_with = "authored")]
    pub key: TypeKey,
    /// Exact type definition.
    #[serde(deserialize_with = "authored")]
    pub definition: Definition,
    /// Schema correspondence check.
    #[serde(deserialize_with = "authored")]
    pub schema_match: SchemaMatch,
    /// Optional expected digest for a guarded draft write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub if_draft_digest: Option<Digest>,
    /// Optional submitted agent identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_actor: Option<String>,
}

/// Drop request with the same top-level name and version as a type key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DropRequest {
    /// Exact type version.
    #[serde(flatten)]
    pub key: TypeKey,
    /// Optional submitted agent identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_actor: Option<String>,
}

/// Submitted first-stage review of an exact pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct FirstReview {
    /// Type version and content digest.
    pub pin: Pin,
    /// Submitted reviewer identity.
    pub reviewer: String,
    /// Recorded check or review outcome.
    pub outcome: Outcome,
    /// Notes supplied by the reviewer.
    pub notes: String,
}

/// Stage at which a reviewer recorded an outcome.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum SignOffStage {
    First,
    Qa,
}

/// Current outcome and attribution of a review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SignOff {
    /// Stage of the sign-off.
    pub stage: SignOffStage,
    /// Submitted reviewer identity.
    pub reviewer: String,
    /// Recorded check or review outcome.
    pub outcome: Outcome,
    /// Notes supplied by the reviewer.
    pub notes: String,
    /// Server timestamp in Unix seconds.
    pub at: u64,
    /// Digest of the evidence for this lock.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub evidence_digest: Option<Digest>,
}

/// A reported artifact and its digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Artifact {
    /// Artifact path.
    pub path: String,
    /// Lowercase hexadecimal SHA-256 digest.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub digest: Digest,
}

/// Evidence from one execution of a consumer case.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CaseReport {
    /// Identity of the consumer case.
    pub case: CaseKey,
    /// Recorded check or review outcome.
    pub outcome: Outcome,
    /// Exact credential-free Git remote URL.
    pub repo_url: String,
    /// Exact consumer commit identifier.
    pub commit: String,
    /// Command used to reproduce the result.
    pub command: String,
    /// Reported artifacts and their digests.
    pub artifacts: Vec<Artifact>,
}

/// Review of the evidence digest for the current lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct QaReview {
    /// Submitted reviewer identity.
    pub reviewer: String,
    /// Digest of the evidence for this lock.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub evidence_digest: Digest,
    /// Recorded check or review outcome.
    pub outcome: Outcome,
    /// Notes supplied by the reviewer.
    pub notes: String,
}

/// Case report or QA sign-off submitted for a lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum EvidenceInput {
    /// Result of a consumer case.
    Report(CaseReport),
    /// Sign-off for the current evidence digest.
    Qa(QaReview),
}

/// Evidence bound to an exact type version and, when locked, its lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EvidenceRequest {
    /// Type version and content digest.
    pub pin: Pin,
    /// Identifier of the current lock; omitted for Proposed case reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lock_id: Option<String>,
    /// Case report or QA sign-off.
    pub evidence: EvidenceInput,
    /// Optional submitted agent identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_actor: Option<String>,
}

/// Requested group transition.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Lock,
    Unlock,
    Release,
}

/// Trusted identity supplied by the application boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Actor {
    /// Name within the configured project.
    pub name: String,
}

/// Selected pin and the state token seen during review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ReviewedType {
    /// Type version and content digest.
    pub pin: Pin,
    /// Token binding the observed review state.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub review_token: Digest,
}

/// Requested transition and its reviewed selection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GroupRequest {
    /// Requested or recorded state transition.
    pub action: Action,
    /// Selected pins and review tokens.
    pub selection: Vec<ReviewedType>,
}

/// Trusted transition input passed to the store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionRequest {
    /// Group transition input.
    pub group: GroupRequest,
    /// Identity attributed to this transition.
    pub actor: Actor,
    /// Server timestamp in Unix seconds.
    pub at: u64,
}

/// Reason a selected type was omitted from review.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Omission {
    /// Exact type and version.
    pub key: TypeKey,
    /// Stable contract error code.
    pub code: ErrorCode,
    /// Human-readable reason for omission.
    pub reason: String,
}

/// Reviewed selection and omissions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GroupReview {
    /// Group transition input.
    pub group: GroupRequest,
    /// Selections excluded from the reviewed group.
    pub omitted: Vec<Omission>,
}

/// State change recorded in type history.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    Propose,
    Lock,
    Unlock,
    Release,
}

/// Attribution and timestamp of a state change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct HistoryEntry {
    /// Requested or recorded state transition.
    pub action: HistoryAction,
    /// Identity attributed to this transition.
    pub actor: String,
    /// Server timestamp in Unix seconds.
    pub at: u64,
}

/// Persisted canonical definition bytes encoded as a string.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ExportDocument {
    /// Persisted canonical definition JSON text.
    pub definition_json: String,
}

/// An exact-pin comment submission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CommentRequest {
    /// Exact type version and digest.
    pub pin: Pin,
    /// Comment text.
    pub text: String,
    /// Optional submitted identity for an agent comment.
    pub submitted_by: Option<String>,
}

/// Decision to record against an exact pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum RejectionAction {
    Reject,
    Withdraw,
}

/// A rejection or withdrawal with the state token seen by the approver.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RejectRequest {
    /// Exact reviewed pin and its current token.
    pub target: ReviewedType,
    /// Decision to record.
    pub action: RejectionAction,
    /// Reason for the decision.
    pub reason: String,
}

/// The kind of event recorded in discussion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum DiscussionKind {
    Comment,
    Rejected,
    Withdrawal,
}

/// Whether the identity came from a session or was submitted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum AuthorAttribution {
    Session,
    Submitted,
}

/// Identity displayed with a discussion entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DiscussionAuthor {
    /// Display name recorded with the entry.
    pub name: String,
    /// Source of the displayed identity.
    pub attribution: AuthorAttribution,
}

/// An immutable discussion event tied to an exact pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct DiscussionEntry {
    /// Position in the discussion for this type version.
    pub sequence: u64,
    /// Exact pin discussed at the time of the entry.
    pub pin: Pin,
    /// Comment or decision recorded by this entry.
    pub kind: DiscussionKind,
    /// Author and source of their identity.
    pub author: DiscussionAuthor,
    /// Comment text or reason for the decision.
    pub text: String,
    /// Timestamp in Unix seconds.
    pub at: u64,
}

/// Full stored definition, state, and evidence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct StoredType {
    /// Type version and content digest.
    pub pin: Pin,
    /// Exact type definition.
    pub definition: Definition,
    /// Schema correspondence check.
    pub schema_match: SchemaMatch,
    /// Current release state.
    pub state: TypeState,
    /// Current first and QA sign-offs.
    pub sign_offs: Vec<SignOff>,
    /// Identifier of the current lock.
    pub lock_id: Option<String>,
    /// Consumer reports for the current lock.
    pub reports: Vec<CaseReport>,
    /// Digest of the evidence for this lock.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub evidence_digest: Digest,
    /// Token binding the observed review state.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub review_token: Digest,
    /// State changes in recorded order.
    pub history: Vec<HistoryEntry>,
    /// Type versions that reference this version.
    pub used_by: Vec<Pin>,
    /// Discussion in sequence order across revisions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discussion: Vec<DiscussionEntry>,
}

/// Comparison with the previous released version.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Changed,
    Unchanged,
}

/// Catalogue entry and release readiness summary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TypeSummary {
    /// Type version and content digest.
    pub pin: Pin,
    /// Definition kind.
    pub kind: String,
    /// Reachable property names in the submitted schema.
    #[serde(default)]
    pub field_names: Vec<String>,
    /// Current release state.
    pub state: TypeState,
    /// Previous released version, if one exists.
    pub previous: Option<Pin>,
    /// Previous rendering for comparison.
    pub before: Option<String>,
    /// Current rendering for comparison.
    pub after: String,
    /// Change relative to the previous release.
    pub change: ChangeKind,
    /// Reason this type is currently blocked from release.
    pub release_blocker: Option<Omission>,
    /// Token binding the observed review state.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub review_token: Digest,
    /// Project-local release order, if released.
    pub released_order: Option<u64>,
    /// Release timestamp in Unix seconds, if released.
    pub released_at: Option<u64>,
    /// Languages with passing consumer reports.
    pub passing_languages: Vec<String>,
    /// Most recent state change, if present.
    pub last_change: Option<HistoryEntry>,
    /// Active rejection of the current Draft pin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_rejection: Option<DiscussionEntry>,
}

/// Stable machine-readable contract failure code.
#[derive(Clone, Debug, PartialEq, Eq, Copy, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InputInvalid,
    NotFound,
    PinMismatch,
    StateConflict,
    EvidenceRequired,
    DependencyUnreleased,
    SessionRequired,
    Unavailable,
}

/// Typed error returned by the contract.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Fault {
    /// Stable contract error code.
    pub code: ErrorCode,
    /// Human-readable explanation of the failure.
    pub message: String,
}

fn authored<'de, D: serde::Deserializer<'de>, T: serde::Deserialize<'de>>(
    d: D,
) -> Result<T, D::Error> {
    let mut unknown = None;
    let value = serde_ignored::deserialize(d, |path| unknown = Some(path.to_string()))?;
    if let Some(path) = unknown {
        return Err(serde::de::Error::custom(format!("unknown field {path}")));
    }
    Ok(value)
}

/// Source of server timestamps.
pub trait Clock: Send + Sync {
    fn now_seconds(&self) -> u64;
}

/// A positive SQLite sequence carried on the wire as decimal text.
pub type ActivityCursor = String;

/// Pagination for the activity read, with an exclusive cursor.
///
/// ```compile_fail
/// let _ = trus_schema::contract::ActivityQuery { before: Some(0), limit: 0 };
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivityQuery {
    before: Option<i64>,
    limit: u16,
}

impl ActivityQuery {
    pub fn parts(self) -> (Option<i64>, u16) {
        (self.before, self.limit)
    }
    pub fn new(before: Option<&str>, limit: Option<u16>) -> Result<Self, Fault> {
        let limit = limit.unwrap_or(50);
        if !(1..=100).contains(&limit) {
            return Err(invalid("activity limit must be between 1 and 100"));
        }
        let before = before
            .map(|text| {
                text.parse::<i64>()
                    .ok()
                    .filter(|value| *value > 0 && text.bytes().all(|byte| byte.is_ascii_digit()))
                    .ok_or_else(|| invalid("expected a positive decimal activity cursor"))
            })
            .transpose()?;
        Ok(Self { before, limit })
    }
}

/// Successful contract transaction kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum ActivityAction {
    Add,
    Replace,
    Drop,
    FirstReview,
    Propose,
    Qa,
    Comment,
    Reject,
    Withdraw,
    Report,
    Lock,
    Unlock,
    Release,
}

/// The same attributed identity used by discussion entries.
pub type ActivityActor = DiscussionAuthor;

/// Target as recorded, with its current availability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ActivityTarget {
    /// Type key selected for the transaction.
    pub key: TypeKey,
    /// Exact digest recorded at write time, when available.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub digest: Option<Digest>,
    /// Whether the recorded target is currently available.
    pub available: bool,
}

/// One event for a successful transaction or batch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ActivityEvent {
    /// Stable event sequence.
    #[cfg_attr(feature = "openapi", schema(value_type = String))]
    pub id: ActivityCursor,
    /// Server-accepted time in Unix seconds.
    pub at: u64,
    /// Recorded transaction kind.
    pub action: ActivityAction,
    /// Report or review outcome, when present.
    pub outcome: Option<Outcome>,
    /// Attributed identity, when known.
    pub actor: Option<ActivityActor>,
    /// Report repository, separate from the actor.
    pub repository: Option<String>,
    /// Targets in transaction order.
    pub targets: Vec<ActivityTarget>,
}

/// A page of events ordered by descending sequence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ActivityPage {
    /// Newest event first.
    pub events: Vec<ActivityEvent>,
    /// Exclusive cursor for the next page, when more events exist.
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub next_before: Option<ActivityCursor>,
}

/// Independently implemented read port for the activity feed.
pub trait ContractActivityRead: Send + Sync {
    fn activity_page(
        &self,
        query: ActivityQuery,
    ) -> impl Future<Output = Result<ActivityPage, Fault>> + Send;
}

/// Async type-release storage port.
pub trait ContractStore: Send + Sync + 'static {
    fn get(&self, key: &TypeKey) -> impl Future<Output = Result<StoredType, Fault>> + Send;
    fn export(&self, pin: &Pin) -> impl Future<Output = Result<ExportDocument, Fault>> + Send;
    fn list(
        &self,
        version: Option<&str>,
    ) -> impl Future<Output = Result<Vec<TypeSummary>, Fault>> + Send;
    fn put_draft(
        &self,
        input: AddRequest,
        at: u64,
    ) -> impl Future<Output = Result<Pin, Fault>> + Send;
    fn first_review(
        &self,
        input: FirstReview,
        at: u64,
    ) -> impl Future<Output = Result<(), Fault>> + Send;
    fn append_comment(
        &self,
        pin: Pin,
        text: String,
        author: DiscussionAuthor,
        at: u64,
    ) -> impl Future<Output = Result<(), Fault>> + Send;
    fn decide_rejection(
        &self,
        request: RejectRequest,
        actor: Actor,
        at: u64,
    ) -> impl Future<Output = Result<StoredType, Fault>> + Send;
    fn drop_unlocked(
        &self,
        key: &TypeKey,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> impl Future<Output = Result<(), Fault>> + Send;
    fn record_evidence(
        &self,
        input: EvidenceRequest,
        at: u64,
    ) -> impl Future<Output = Result<(), Fault>> + Send;
    fn review(
        &self,
        request: GroupRequest,
    ) -> impl Future<Output = Result<GroupReview, Fault>> + Send;
    fn transition(
        &self,
        request: TransitionRequest,
    ) -> impl Future<Output = Result<Vec<StoredType>, Fault>> + Send;
}

/// Hash the exact supplied bytes.
pub fn sha256_hex(bytes: &[u8]) -> Digest {
    format!("{:x}", Sha256::digest(bytes))
}

fn valid_part(value: &str, allow_colon: bool) -> bool {
    (1..=64).contains(&value.len())
        && value.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'.' | b'_' | b'-')
                || (allow_colon && byte == b':')
        })
}

/// Validate both parts of an exact type/version key.
pub fn validate_key(key: &TypeKey) -> Result<(), Fault> {
    if valid_part(&key.name, true) && valid_part(&key.version, true) {
        Ok(())
    } else {
        Err(Fault {
            code: ErrorCode::InputInvalid,
            message: "type name and version must each contain 1 to 64 ASCII letters, digits, dots, underscores, hyphens or colons".into(),
        })
    }
}

fn invalid(message: &str) -> Fault {
    Fault {
        code: ErrorCode::InputInvalid,
        message: message.into(),
    }
}
/// Validate an exact version label using the same grammar as a key.
pub fn validate_version(version: &str) -> Result<(), Fault> {
    if valid_part(version, true) {
        Ok(())
    } else {
        Err(invalid("invalid version"))
    }
}
/// Validate an exact key and lowercase SHA-256 pin syntax.
pub fn validate_pin(pin: &Pin) -> Result<(), Fault> {
    validate_key(&pin.key)?;
    if pin.digest.len() == 64
        && pin
            .digest
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        Ok(())
    } else {
        Err(invalid("invalid digest"))
    }
}
/// Validate both schema-match source bindings without judging the outcome.
pub fn validate_schema_match(definition: &Definition, report: &SchemaMatch) -> Result<(), Fault> {
    if sha256_hex(definition.model.as_bytes()) == report.model_hash
        && sha256_hex(definition.schema.as_bytes()) == report.schema_hash
    {
        Ok(())
    } else {
        Err(invalid("invalid schema match hashes"))
    }
}

/// Check one part of a submitted signer identity.
pub fn valid_signer_part(value: &str) -> bool {
    valid_part(value, false)
}

fn canonical_json(mut value: Json) -> String {
    value.sort_all_objects();
    value.to_string()
}

/// Encode a definition as compact JSON with recursively sorted object keys.
pub fn canonical_definition(definition: &Definition) -> String {
    canonical_json(serde_json::json!(definition))
}

/// Hash an exact stored definition using the versioned pin frame.
pub fn digest_bytes(key: &TypeKey, definition_json: &str) -> Digest {
    sha256_hex(
        format!(
            "[\"trus-definition-v1\",{},{}]",
            serde_json::json!(key),
            definition_json
        )
        .as_bytes(),
    )
}

/// Pin a type/version and its exact definition.
pub fn digest(key: &TypeKey, definition: &Definition) -> Digest {
    digest_bytes(key, &canonical_definition(definition))
}

/// Hash the current lock and its reports, with one report per case key.
pub fn evidence_digest(pin: &Pin, lock_id: &str, reports: &[CaseReport]) -> Digest {
    let mut reports: Vec<_> = reports.iter().collect();
    reports.sort_by(|left, right| left.case.cmp(&right.case));
    sha256_hex(
        canonical_json(serde_json::json!([
            "trus-evidence-v1",
            pin,
            lock_id,
            reports
        ]))
        .as_bytes(),
    )
}

/// Bind the state, current evidence and current QA sign-offs to the reviewed pin.
pub fn review_token(
    pin: &Pin,
    state: TypeState,
    lock_id: Option<&str>,
    evidence: &Digest,
    qa_sign_offs: &[SignOff],
) -> Digest {
    review_token_with_decision(pin, state, lock_id, evidence, qa_sign_offs, None)
}

/// Bind the latest decision sequence when this exact pin has a decision.
pub fn review_token_with_decision(
    pin: &Pin,
    state: TypeState,
    lock_id: Option<&str>,
    evidence: &Digest,
    qa_sign_offs: &[SignOff],
    decision: Option<u64>,
) -> Digest {
    let mut sign_offs: Vec<_> = qa_sign_offs.iter().collect();
    sign_offs.sort_by(|left, right| left.reviewer.cmp(&right.reviewer));
    let mut frame = vec![
        serde_json::json!("trus-review-v1"),
        serde_json::json!(pin),
        serde_json::json!(state),
        serde_json::json!(lock_id),
        serde_json::json!(evidence),
        serde_json::json!(sign_offs),
    ];
    frame.extend(decision.map(|sequence| serde_json::json!(sequence)));
    sha256_hex(canonical_json(serde_json::Value::Array(frame)).as_bytes())
}
