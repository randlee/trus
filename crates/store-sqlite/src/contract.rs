//! Transactional contract store, backed by the application's SharedDb.
use crate::Store;
use sc_error::Error as StorageError;
use sc_storage::{
    Filter, Query, SqlReader, SqlWriter, StorageRow, StorageValue, Transactional, Tx, codes,
};
use schema::contract::*;

macro_rules! row {
    ($name:ident, $table:literal, [$($col:literal),+], [$($key:literal),+]) => {
        #[derive(Clone, Debug)]
        struct $name(Vec<String>);
        impl StorageRow for $name {
            const TABLE: &'static str = $table;
            const COLUMNS: &'static [&'static str] = &[$($col),+];
            const KEY_COLUMNS: &'static [&'static str] = &[$($key),+];
            fn encode(&self) -> Result<Vec<StorageValue>, StorageError> {
                Ok(self.0.iter().cloned().map(StorageValue::Text).collect())
            }
            fn decode(values: Vec<StorageValue>) -> Result<Self, StorageError> {
                values.into_iter().map(|v| match v { StorageValue::Text(s) => Ok(s), _ => Err(codes::invalid("expected text")) }).collect::<Result<Vec<_>,_>>().map(Self)
            }
        }
    };
}
row!(
    TypeRow,
    "contract_types",
    [
        "name",
        "version",
        "state",
        "pin",
        "definition",
        "schema_match",
        "lock_id",
        "released_order",
        "released_at"
    ],
    ["name", "version"]
);
row!(
    SignRow,
    "sign_offs",
    [
        "name",
        "version",
        "stage",
        "reviewer",
        "outcome",
        "notes",
        "at",
        "evidence_digest"
    ],
    ["name", "version", "stage", "reviewer"]
);
row!(
    ReportRow,
    "reports",
    [
        "name", "version", "repo", "language", "suite", "case_id", "data"
    ],
    ["name", "version", "repo", "language", "suite", "case_id"]
);
row!(
    HistoryRow,
    "history",
    ["name", "version", "sequence", "data"],
    ["name", "version", "sequence"]
);
row!(
    DiscussionRow,
    "discussion",
    ["name", "version", "sequence", "data"],
    ["name", "version", "sequence"]
);
fn val(s: &str) -> StorageValue {
    StorageValue::Text(s.into())
}
fn key(k: &TypeKey) -> Vec<StorageValue> {
    vec![val(&k.name), val(&k.version)]
}
fn filter(k: &TypeKey) -> Filter {
    Filter::all()
        .eq("name", val(&k.name))
        .eq("version", val(&k.version))
}
fn stage_filter(k: &TypeKey, stage: SignOffStage) -> Filter {
    filter(k).eq("stage", val(&serde_json::json!(stage).to_string()))
}
#[derive(Debug)]
struct PortFault(Fault);
impl std::fmt::Display for PortFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.message)
    }
}
impl std::error::Error for PortFault {}
fn err(code: ErrorCode, message: &str) -> StorageError {
    codes::other(message).with_source(PortFault(Fault {
        code,
        message: message.into(),
    }))
}
fn fault(e: StorageError) -> Fault {
    std::error::Error::source(&e)
        .and_then(|s| s.downcast_ref::<PortFault>())
        .map(|f| f.0.clone())
        .unwrap_or_else(|| {
            tracing::warn!(code = e.code().wire(), error = %e, recovery = ?e.fields().hints, cause = ?std::error::Error::source(&e), adapter_code = ?e.fields().details.iter().find(|(key, _)| *key == "adapter_code"), "unexpected sqlite transaction failure");
            Fault {
                code: ErrorCode::Unavailable,
                message: "storage unavailable".into(),
            }
        })
}
fn number(value: &str) -> Result<Option<u64>, StorageError> {
    if value.is_empty() {
        Ok(None)
    } else {
        value
            .parse()
            .map(Some)
            .map_err(|_| codes::invalid("invalid stored number"))
    }
}
fn read_state(row: &TypeRow) -> Result<TypeState, StorageError> {
    serde_json::from_value(serde_json::json!(row.0[2])).map_err(|e| codes::invalid(e.to_string()))
}
fn editable(row: &TypeRow) -> Result<(), StorageError> {
    match read_state(row)? {
        TypeState::Draft | TypeState::Proposed => Ok(()),
        TypeState::Locked => Err(err(ErrorCode::StateConflict, "type is locked")),
        TypeState::Released => Err(err(ErrorCode::StateConflict, "type is released")),
    }
}
async fn row_for<T: Tx>(tx: &mut T, k: &TypeKey) -> Result<TypeRow, StorageError> {
    tx.get::<TypeRow>(&key(k))
        .await?
        .ok_or_else(|| err(ErrorCode::NotFound, "type not found"))
}
fn checked(row: &TypeRow, digest: &str) -> Result<(), StorageError> {
    if row.0[3] != digest {
        return Err(err(ErrorCode::PinMismatch, "pin does not match"));
    }
    Ok(())
}
macro_rules! parse {
    ($value:expr) => {
        serde_json::from_str($value)
            .map_err(|e| codes::invalid(format!("invalid stored JSON: {e}")))?
    };
}
fn pin_of(row: &TypeRow) -> Pin {
    Pin {
        key: TypeKey {
            name: row.0[0].clone(),
            version: row.0[1].clone(),
        },
        digest: row.0[3].clone(),
    }
}

fn activity_actor(name: Option<&str>, attribution: AuthorAttribution) -> Option<ActivityActor> {
    name.map(|name| ActivityActor {
        name: name.into(),
        attribution,
    })
}

async fn activity<T: SqlWriter>(
    tx: &mut T,
    at: u64,
    action: ActivityAction,
    outcome: Option<Outcome>,
    actor: Option<ActivityActor>,
    repository: Option<String>,
    pins: Vec<Pin>,
) -> Result<(), StorageError> {
    let event = ActivityEvent {
        id: String::new(),
        at,
        action,
        outcome,
        actor,
        repository,
        targets: pins
            .into_iter()
            .map(|pin| ActivityTarget {
                key: pin.key,
                digest: Some(pin.digest),
                available: false,
            })
            .collect(),
    };
    let data = serde_json::to_string(&event).map_err(|error| codes::invalid(error.to_string()))?;
    tx.execute(
        "INSERT INTO contract_activity(data) VALUES (?1)",
        &[val(&data)],
    )
    .await?;
    Ok(())
}

async fn discussion<T: Tx>(
    tx: &mut T,
    key: &TypeKey,
) -> Result<Vec<DiscussionEntry>, StorageError> {
    let mut entries = Vec::new();
    for row in tx.select::<DiscussionRow>(&Query::new(filter(key))).await? {
        entries.push(parse!(&row.0[3]));
    }
    entries.sort_by_key(|entry: &DiscussionEntry| entry.sequence);
    Ok(entries)
}

fn latest_decision<'a>(entries: &'a [DiscussionEntry], pin: &Pin) -> Option<&'a DiscussionEntry> {
    entries
        .iter()
        .rev()
        .find(|entry| entry.pin == *pin && entry.kind != DiscussionKind::Comment)
}

fn current_rejection<'a>(
    state: TypeState,
    entries: &'a [DiscussionEntry],
    pin: &Pin,
) -> Option<&'a DiscussionEntry> {
    if state != TypeState::Draft {
        return None;
    }
    latest_decision(entries, pin).filter(|entry| entry.kind == DiscussionKind::Rejected)
}

fn rejected() -> StorageError {
    err(ErrorCode::StateConflict, "pin is rejected")
}

async fn append<T: Tx>(
    tx: &mut T,
    entries: &[DiscussionEntry],
    mut entry: DiscussionEntry,
) -> Result<(), StorageError> {
    entry.sequence = entries
        .last()
        .map_or(0, |previous| previous.sequence)
        .checked_add(1)
        .ok_or_else(|| codes::invalid("discussion sequence exhausted"))?;
    tx.insert(&DiscussionRow(vec![
        entry.pin.key.name.clone(),
        entry.pin.key.version.clone(),
        entry.sequence.to_string(),
        serde_json::json!(entry).to_string(),
    ]))
    .await?;
    Ok(())
}

async fn load<T: Tx>(tx: &mut T, row: &TypeRow) -> Result<StoredType, StorageError> {
    let p = pin_of(row);
    let k = &p.key;
    let state = read_state(row)?;
    let mut sign_offs = Vec::new();
    for s in tx.select::<SignRow>(&Query::new(filter(k))).await? {
        sign_offs.push(SignOff {
            stage: parse!(&s.0[2]),
            reviewer: s.0[3].clone(),
            outcome: parse!(&s.0[4]),
            notes: s.0[5].clone(),
            at: s.0[6].parse().map_err(|_| codes::invalid("invalid time"))?,
            evidence_digest: if s.0[7].is_empty() {
                None
            } else {
                Some(s.0[7].clone())
            },
        });
    }
    sign_offs.sort_by(|a, b| (a.stage as u8, &a.reviewer).cmp(&(b.stage as u8, &b.reviewer)));
    let mut reports = Vec::new();
    for r in tx.select::<ReportRow>(&Query::new(filter(k))).await? {
        reports.push(parse!(&r.0[6]));
    }
    let mut history_rows = tx
        .select::<HistoryRow>(&Query::new(filter(k)))
        .await?
        .into_iter()
        .map(|h| {
            Ok((
                number(&h.0[2])?.ok_or_else(|| codes::invalid("missing history sequence"))?,
                h,
            ))
        })
        .collect::<Result<Vec<_>, StorageError>>()?;
    history_rows.sort_by_key(|(n, _)| *n);
    let mut history = Vec::new();
    for (_, h) in history_rows {
        history.push(parse!(&h.0[3]));
    }
    let lock_id = if row.0[6].is_empty() {
        None
    } else {
        Some(row.0[6].clone())
    };
    let evidence = evidence_digest(&p, lock_id.as_deref().unwrap_or(""), &reports);
    let qa: Vec<_> = sign_offs
        .iter()
        .filter(|s| s.stage == SignOffStage::Qa)
        .cloned()
        .collect();
    let discussion = discussion(tx, k).await?;
    let decision = latest_decision(&discussion, &p).map(|entry| entry.sequence);
    let token = review_token_with_decision(&p, state, lock_id.as_deref(), &evidence, &qa, decision);
    Ok(StoredType {
        pin: p,
        definition: parse!(&row.0[4]),
        schema_match: parse!(&row.0[5]),
        state,
        sign_offs,
        lock_id,
        reports,
        evidence_digest: evidence,
        review_token: token,
        history,
        used_by: vec![],
        discussion,
    })
}
async fn used_by<T: Tx>(tx: &mut T, k: &TypeKey) -> Result<Vec<Pin>, StorageError> {
    let mut used_by = Vec::new();
    for candidate in tx.select::<TypeRow>(&Query::new(Filter::all())).await? {
        let definition: Definition = parse!(&candidate.0[4]);
        if (candidate.0[0] != k.name || candidate.0[1] != k.version)
            && definition.references.contains(k)
        {
            used_by.push(pin_of(&candidate));
        }
    }
    used_by.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(used_by)
}
async fn load_complete<T: Tx>(tx: &mut T, row: &TypeRow) -> Result<StoredType, StorageError> {
    let mut stored = load(tx, row).await?;
    stored.used_by = used_by(tx, &stored.pin.key).await?;
    Ok(stored)
}
async fn history<T: Tx>(tx: &mut T, k: &TypeKey, entry: HistoryEntry) -> Result<(), StorageError> {
    let n = tx.count::<HistoryRow>(&filter(k)).await?;
    tx.insert(&HistoryRow(vec![
        k.name.clone(),
        k.version.clone(),
        n.to_string(),
        serde_json::json!(entry).to_string(),
    ]))
    .await?;
    Ok(())
}
async fn save_sign<T: Tx>(tx: &mut T, k: &TypeKey, s: SignOff) -> Result<(), StorageError> {
    tx.upsert(&SignRow(vec![
        k.name.clone(),
        k.version.clone(),
        serde_json::json!(s.stage).to_string(),
        s.reviewer,
        serde_json::json!(s.outcome).to_string(),
        s.notes,
        s.at.to_string(),
        s.evidence_digest.unwrap_or_default(),
    ]))
    .await
}
async fn clear_stage<T: Tx>(
    tx: &mut T,
    k: &TypeKey,
    stage: SignOffStage,
) -> Result<(), StorageError> {
    tx.delete_where::<SignRow>(&stage_filter(k, stage)).await?;
    Ok(())
}
fn state_text(state: TypeState) -> Result<String, StorageError> {
    serde_json::to_value(state)
        .map_err(|e| codes::invalid(e.to_string()))?
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| codes::invalid("invalid state"))
}

impl Store {
    async fn contract_transaction<R: Send, F>(&self, operation: F) -> Result<R, Fault>
    where
        F: for<'t> FnMut(
                &'t mut sc_runtime_db_sqlite::SqliteTx,
            ) -> std::pin::Pin<
                Box<dyn std::future::Future<Output = Result<R, StorageError>> + Send + 't>,
            > + Send,
    {
        self.db.transaction(operation).await.map_err(fault)
    }
}
impl ContractStore for Store {
    async fn get(&self, k: &TypeKey) -> Result<StoredType, Fault> {
        let k = k.clone();
        self.contract_transaction(|tx| {
            let k = k.clone();
            Box::pin(async move {
                let row = row_for(tx, &k).await?;
                load_complete(tx, &row).await
            })
        })
        .await
    }
    async fn export(&self, pin: &Pin) -> Result<ExportDocument, Fault> {
        let p = pin.clone();
        self.contract_transaction(|tx| {
            let p = p.clone();
            Box::pin(async move {
                let row = row_for(tx, &p.key).await?;
                checked(&row, &p.digest)?;
                if !matches!(read_state(&row)?, TypeState::Locked | TypeState::Released) {
                    return Err(err(ErrorCode::StateConflict, "not locked"));
                }
                if digest_bytes(&p.key, &row.0[4]) != p.digest {
                    return Err(err(ErrorCode::PinMismatch, "stored content differs"));
                }
                Ok(ExportDocument {
                    definition_json: row.0[4].clone(),
                })
            })
        })
        .await
    }
    async fn put_draft(
        &self,
        input: AddRequest,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> Result<Pin, Fault> {
        let actor = activity_actor(submitted_actor, AuthorAttribution::Submitted);
        self.contract_transaction(|tx| {
            let input = input.clone();
            let actor = actor.clone();
            Box::pin(async move {
                let p = Pin {
                    key: input.key.clone(),
                    digest: digest(&input.key, &input.definition),
                };
                let existing = tx.get::<TypeRow>(&key(&input.key)).await?;
                let action = if existing.is_some() {
                    ActivityAction::Replace
                } else {
                    ActivityAction::Add
                };
                if let Some(old) = existing {
                    let old_pin = pin_of(&old);
                    let state = read_state(&old)?;
                    let entries = discussion(tx, &p.key).await?;
                    let active = current_rejection(state, &entries, &old_pin).is_some();
                    let conflict =
                        || err(ErrorCode::StateConflict, "type is not an unreviewed draft");
                    match input.if_draft_digest.as_deref() {
                        Some(expected) if state == TypeState::Draft => checked(&old, expected)?,
                        Some(_) => return Err(conflict()),
                        None => editable(&old)?,
                    }
                    if active && p == old_pin {
                        return Err(rejected());
                    }
                    if active || input.if_draft_digest.is_none() {
                        clear_stage(tx, &input.key, SignOffStage::First).await?;
                    } else if tx
                        .count::<SignRow>(&stage_filter(&input.key, SignOffStage::First))
                        .await?
                        != 0
                    {
                        return Err(conflict());
                    }
                    tx.delete_where::<ReportRow>(&filter(&input.key)).await?;
                }
                tx.upsert(&TypeRow(vec![
                    input.key.name,
                    input.key.version,
                    state_text(TypeState::Draft)?,
                    p.digest.clone(),
                    canonical_definition(&input.definition),
                    serde_json::json!(input.schema_match).to_string(),
                    "".into(),
                    "".into(),
                    "".into(),
                ]))
                .await?;
                activity(tx, at, action, None, actor, None, vec![p.clone()]).await?;
                Ok(p)
            })
        })
        .await
    }
    async fn first_review(&self, input: FirstReview, at: u64) -> Result<(), Fault> {
        self.contract_transaction(|tx| {
            let input = input.clone();
            Box::pin(async move {
                let mut row = row_for(tx, &input.pin.key).await?;
                checked(&row, &input.pin.digest)?;
                editable(&row)?;
                let stored = load(tx, &row).await?;
                let passes = input.outcome == Outcome::Pass;
                let actor = activity_actor(Some(&input.reviewer), AuthorAttribution::Submitted);
                let pin = input.pin.clone();
                let outcome = input.outcome;
                if passes
                    && current_rejection(stored.state, &stored.discussion, &stored.pin).is_some()
                {
                    return Err(rejected());
                }
                if stored.state == TypeState::Draft
                    && passes
                    && (stored.schema_match.outcome != Outcome::Pass
                        || stored.definition.required_cases.is_empty())
                {
                    return Err(err(ErrorCode::InputInvalid, "draft is not eligible"));
                }
                save_sign(
                    tx,
                    &input.pin.key,
                    SignOff {
                        stage: SignOffStage::First,
                        reviewer: input.reviewer.clone(),
                        outcome: input.outcome,
                        notes: input.notes,
                        at,
                        evidence_digest: None,
                    },
                )
                .await?;
                if stored.state == TypeState::Draft && passes {
                    history(
                        tx,
                        &input.pin.key,
                        HistoryEntry {
                            action: HistoryAction::Propose,
                            actor: input.reviewer,
                            at,
                        },
                    )
                    .await?;
                    row.0[2] = state_text(TypeState::Proposed)?;
                    tx.upsert(&row).await?;
                }
                let action = if stored.state == TypeState::Draft && passes {
                    ActivityAction::Propose
                } else {
                    ActivityAction::FirstReview
                };
                activity(tx, at, action, Some(outcome), actor, None, vec![pin]).await
            })
        })
        .await
    }
    async fn append_comment(
        &self,
        pin: Pin,
        text: String,
        author: DiscussionAuthor,
        at: u64,
    ) -> Result<(), Fault> {
        self.contract_transaction(|tx| {
            let (pin, text, author) = (pin.clone(), text.clone(), author.clone());
            Box::pin(async move {
                let row = row_for(tx, &pin.key).await?;
                checked(&row, &pin.digest)?;
                let entries = discussion(tx, &pin.key).await?;
                append(
                    tx,
                    &entries,
                    DiscussionEntry {
                        sequence: 0,
                        pin: pin.clone(),
                        kind: DiscussionKind::Comment,
                        author: author.clone(),
                        text,
                        at,
                    },
                )
                .await?;
                activity(
                    tx,
                    at,
                    ActivityAction::Comment,
                    None,
                    Some(author),
                    None,
                    vec![pin],
                )
                .await
            })
        })
        .await
    }

    async fn decide_rejection(
        &self,
        request: RejectRequest,
        actor: Actor,
        at: u64,
    ) -> Result<StoredType, Fault> {
        self.contract_transaction(|tx| {
            let (request, actor) = (request.clone(), actor.clone());
            Box::pin(async move {
                let pin = request.target.pin;
                let mut row = row_for(tx, &pin.key).await?;
                checked(&row, &pin.digest)?;
                let item = load(tx, &row).await?;
                if item.review_token != request.target.review_token {
                    return Err(err(ErrorCode::StateConflict, "stale token"));
                }
                let active = current_rejection(item.state, &item.discussion, &item.pin).is_some();
                let kind = match request.action {
                    RejectionAction::Reject if item.state == TypeState::Proposed => {
                        tx.delete_where::<ReportRow>(&filter(&pin.key)).await?;
                        row.0[2] = state_text(TypeState::Draft)?;
                        tx.upsert(&row).await?;
                        DiscussionKind::Rejected
                    }
                    RejectionAction::Withdraw if active => DiscussionKind::Withdrawal,
                    _ => {
                        return Err(err(
                            ErrorCode::StateConflict,
                            "wrong state for rejection decision",
                        ));
                    }
                };
                let action = match request.action {
                    RejectionAction::Reject => ActivityAction::Reject,
                    RejectionAction::Withdraw => ActivityAction::Withdraw,
                };
                let activity_actor = activity_actor(Some(&actor.name), AuthorAttribution::Session);
                append(
                    tx,
                    &item.discussion,
                    DiscussionEntry {
                        sequence: 0,
                        pin: pin.clone(),
                        kind,
                        author: DiscussionAuthor {
                            name: actor.name,
                            attribution: AuthorAttribution::Session,
                        },
                        text: request.reason,
                        at,
                    },
                )
                .await?;
                activity(tx, at, action, None, activity_actor, None, vec![pin]).await?;
                load_complete(tx, &row).await
            })
        })
        .await
    }
    async fn drop_unlocked(
        &self,
        k: &TypeKey,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> Result<(), Fault> {
        let k = k.clone();
        let actor = activity_actor(submitted_actor, AuthorAttribution::Submitted);
        self.contract_transaction(|tx| {
            let k = k.clone();
            let actor = actor.clone();
            Box::pin(async move {
                let row = row_for(tx, &k).await?;
                editable(&row)?;
                tx.delete_where::<SignRow>(&filter(&k)).await?;
                tx.delete_where::<ReportRow>(&filter(&k)).await?;
                tx.delete_where::<HistoryRow>(&filter(&k)).await?;
                tx.delete::<TypeRow>(&key(&k)).await?;
                activity(
                    tx,
                    at,
                    ActivityAction::Drop,
                    None,
                    actor,
                    None,
                    vec![pin_of(&row)],
                )
                .await
            })
        })
        .await
    }
    async fn record_evidence(
        &self,
        input: EvidenceRequest,
        at: u64,
        submitted_actor: Option<&str>,
    ) -> Result<(), Fault> {
        let submitted = activity_actor(submitted_actor, AuthorAttribution::Submitted);
        self.contract_transaction(|tx| {
            let input = input.clone();
            let submitted = submitted.clone();
            Box::pin(async move {
                let row = row_for(tx, &input.pin.key).await?;
                checked(&row, &input.pin.digest)?;
                match (read_state(&row)?, input.lock_id.as_deref(), &input.evidence) {
                    (TypeState::Proposed, None, EvidenceInput::Report(_)) => {}
                    (TypeState::Locked, Some(lock), _)
                        if !lock.trim().is_empty() && lock == row.0[6] => {}
                    (TypeState::Locked, _, _) => {
                        return Err(err(ErrorCode::StateConflict, "lock differs"));
                    }
                    _ => {
                        return Err(err(
                            ErrorCode::StateConflict,
                            "type is not eligible for evidence",
                        ));
                    }
                }
                let pin = input.pin.clone();
                let (action, outcome, actor, repository) = match &input.evidence {
                    EvidenceInput::Report(r) => (
                        ActivityAction::Report,
                        r.outcome,
                        submitted,
                        Some(r.case.repo.clone()),
                    ),
                    EvidenceInput::Qa(q) => (
                        ActivityAction::Qa,
                        q.outcome,
                        activity_actor(Some(&q.reviewer), AuthorAttribution::Submitted),
                        None,
                    ),
                };
                match input.evidence {
                    EvidenceInput::Report(r) => {
                        clear_stage(tx, &input.pin.key, SignOffStage::Qa).await?;
                        tx.upsert(&ReportRow(vec![
                            input.pin.key.name,
                            input.pin.key.version,
                            r.case.repo.clone(),
                            r.case.language.clone(),
                            r.case.suite.clone(),
                            r.case.case_id.clone(),
                            serde_json::json!(r).to_string(),
                        ]))
                        .await?;
                    }
                    EvidenceInput::Qa(q) => {
                        let stored = load(tx, &row).await?;
                        if stored.evidence_digest != q.evidence_digest {
                            return Err(err(
                                ErrorCode::EvidenceRequired,
                                "evidence digest differs",
                            ));
                        }
                        save_sign(
                            tx,
                            &input.pin.key,
                            SignOff {
                                stage: SignOffStage::Qa,
                                reviewer: q.reviewer,
                                outcome: q.outcome,
                                notes: q.notes,
                                at,
                                evidence_digest: Some(q.evidence_digest),
                            },
                        )
                        .await?;
                    }
                }
                activity(tx, at, action, Some(outcome), actor, repository, vec![pin]).await
            })
        })
        .await
    }
    async fn review(&self, request: GroupRequest) -> Result<GroupReview, Fault> {
        self.contract_transaction(|tx| {
            let request = request.clone();
            Box::pin(async move { preview(tx, request).await })
        })
        .await
    }
    async fn transition(&self, request: TransitionRequest) -> Result<Vec<StoredType>, Fault> {
        self.contract_transaction(|tx| {
            let request = request.clone();
            Box::pin(async move {
                let reviewed = preview(tx, request.group.clone()).await?;
                if let Some(omission) = reviewed.omitted.first() {
                    return Err(err(omission.code, &omission.reason));
                }
                if request.group.action == Action::Release {
                    for item in &reviewed.group.selection {
                        let row = row_for(tx, &item.pin.key).await?;
                        if digest_bytes(&item.pin.key, &row.0[4]) != item.pin.digest {
                            return Err(err(ErrorCode::PinMismatch, "stored content differs"));
                        }
                    }
                }
                let mut order = 0;
                if request.group.action == Action::Release {
                    for row in tx.select::<TypeRow>(&Query::new(Filter::all())).await? {
                        order = order.max(number(&row.0[7])?.unwrap_or(0));
                        number(&row.0[8])?;
                    }
                }
                let pins = reviewed
                    .group
                    .selection
                    .iter()
                    .map(|selected| selected.pin.clone())
                    .collect();
                let mut result = Vec::new();
                for selected in reviewed.group.selection {
                    let mut row = row_for(tx, &selected.pin.key).await?;
                    let (next, action) = match request.group.action {
                        Action::Lock => (TypeState::Locked, HistoryAction::Lock),
                        Action::Unlock => (TypeState::Proposed, HistoryAction::Unlock),
                        Action::Release => (TypeState::Released, HistoryAction::Release),
                    };
                    if matches!(request.group.action, Action::Lock | Action::Unlock) {
                        if request.group.action == Action::Unlock {
                            tx.delete_where::<ReportRow>(&filter(&selected.pin.key))
                                .await?;
                        }
                        clear_stage(tx, &selected.pin.key, SignOffStage::Qa).await?;
                        row.0[6] = if request.group.action == Action::Lock {
                            uuid::Uuid::new_v4().to_string()
                        } else {
                            String::new()
                        };
                    }
                    history(
                        tx,
                        &selected.pin.key,
                        HistoryEntry {
                            action,
                            actor: request.actor.name.clone(),
                            at: request.at,
                        },
                    )
                    .await?;
                    if next == TypeState::Released {
                        order += 1;
                        row.0[7] = order.to_string();
                        row.0[8] = request.at.to_string();
                    }
                    row.0[2] = state_text(next)?;
                    tx.upsert(&row).await?;
                    result.push(load_complete(tx, &row).await?);
                }
                let action = match request.group.action {
                    Action::Lock => ActivityAction::Lock,
                    Action::Unlock => ActivityAction::Unlock,
                    Action::Release => ActivityAction::Release,
                };
                activity(
                    tx,
                    request.at,
                    action,
                    None,
                    activity_actor(Some(&request.actor.name), AuthorAttribution::Session),
                    None,
                    pins,
                )
                .await?;
                Ok(result)
            })
        })
        .await
    }
    async fn list(&self, version: Option<&str>) -> Result<Vec<TypeSummary>, Fault> {
        let version = version.map(str::to_owned);
        self.contract_transaction(|tx| {
            let version = version.clone();
            Box::pin(async move { summaries(tx, version.as_deref()).await })
        })
        .await
    }
}
impl ContractActivityRead for Store {
    async fn activity_page(&self, query: ActivityQuery) -> Result<ActivityPage, Fault> {
        let cursor = query.before.map(|value| value.to_string());
        ActivityQuery::new(cursor.as_deref(), Some(query.limit))?;
        self.contract_transaction(|tx| Box::pin(async move {
            let limit = StorageValue::Integer(i64::from(query.limit) + 1);
            let rows = match query.before {
                Some(before) => tx.query("SELECT sequence, data FROM contract_activity WHERE sequence < ?1 ORDER BY sequence DESC LIMIT ?2", &[StorageValue::Integer(before), limit]).await?,
                None => tx.query("SELECT sequence, data FROM contract_activity ORDER BY sequence DESC LIMIT ?1", &[limit]).await?,
            };
            let mut events = Vec::new();
            for row in rows {
                let [StorageValue::Integer(id), StorageValue::Text(data)] = row.as_slice() else { return Err(codes::invalid("invalid activity row")); };
                let mut event: ActivityEvent = parse!(data);
                event.id = id.to_string();
                events.push(event);
            }
            let has_more = events.len() > usize::from(query.limit);
            events.truncate(usize::from(query.limit));
            let targets: Vec<_> = events.iter().flat_map(|event| event.targets.iter()).collect();
            let encoded = serde_json::to_string(&targets).map_err(|e| codes::invalid(e.to_string()))?;
            let rows = tx.query("SELECT DISTINCT t.name, t.version, t.pin FROM json_each(?1) j JOIN contract_types t ON t.name = json_extract(j.value, '$.key.name') AND t.version = json_extract(j.value, '$.key.version') AND t.pin = json_extract(j.value, '$.digest')", &[val(&encoded)]).await?;
            let mut available = std::collections::HashSet::new();
            for row in rows {
                let [StorageValue::Text(name), StorageValue::Text(version), StorageValue::Text(pin)] = row.as_slice() else { return Err(codes::invalid("invalid activity target")); };
                available.insert((name.clone(), version.clone(), pin.clone()));
            }
            for target in events.iter_mut().flat_map(|event| event.targets.iter_mut()) {
                target.available = target.digest.as_ref().is_some_and(|digest| available.contains(&(target.key.name.clone(), target.key.version.clone(), digest.clone())));
            }
            let next_before = if has_more { events.last().map(|event| event.id.clone()) } else { None };
            Ok(ActivityPage { events, next_before })
        })).await
    }
}

fn case_passes(s: &StoredType, case: &CaseKey) -> bool {
    s.reports
        .iter()
        .any(|r| &r.case == case && r.outcome == Outcome::Pass)
}
fn release_ready(s: &StoredType) -> bool {
    !s.definition.required_cases.is_empty()
        && s.definition
            .required_cases
            .iter()
            .all(|k| case_passes(s, k))
        && s.sign_offs
            .iter()
            .any(|s| s.stage == SignOffStage::Qa && s.outcome == Outcome::Pass)
        && s.sign_offs
            .iter()
            .filter(|s| s.stage == SignOffStage::Qa)
            .all(|q| {
                q.outcome == Outcome::Pass && q.evidence_digest.as_ref() == Some(&s.evidence_digest)
            })
}
async fn preview<T: Tx>(tx: &mut T, request: GroupRequest) -> Result<GroupReview, StorageError> {
    let rows = tx.select::<TypeRow>(&Query::new(Filter::all())).await?;
    let mut all = Vec::new();
    for row in &rows {
        all.push(load(tx, row).await?);
    }
    preview_loaded(&all, request)
}
fn preview_loaded(all: &[StoredType], request: GroupRequest) -> Result<GroupReview, StorageError> {
    let mut seen = std::collections::BTreeSet::new();
    if request.selection.is_empty()
        || request
            .selection
            .iter()
            .any(|s| !seen.insert(s.pin.key.clone()))
    {
        return Err(err(ErrorCode::InputInvalid, "empty or duplicate selection"));
    }
    let mut eligible = Vec::new();
    let mut failures = std::collections::BTreeMap::new();
    for item in &request.selection {
        let problem = if let Some(s) = all.iter().find(|s| s.pin.key == item.pin.key) {
            if s.pin != item.pin {
                Some((ErrorCode::PinMismatch, "pin differs"))
            } else if s.review_token != item.review_token {
                Some((ErrorCode::StateConflict, "stale token"))
            } else if !matches!(
                (request.action, s.state),
                (Action::Lock, TypeState::Proposed)
                    | (Action::Unlock, TypeState::Locked)
                    | (Action::Release, TypeState::Locked)
            ) {
                Some((ErrorCode::StateConflict, "wrong state"))
            } else if request.action == Action::Release && !release_ready(s) {
                Some((ErrorCode::EvidenceRequired, "evidence incomplete"))
            } else {
                eligible.push((item.clone(), s));
                None
            }
        } else {
            Some((ErrorCode::NotFound, "type not found"))
        };
        if let Some((code, reason)) = problem {
            failures.insert(
                item.pin.key.clone(),
                Omission {
                    key: item.pin.key.clone(),
                    code,
                    reason: reason.into(),
                },
            );
        }
    }
    if request.action == Action::Release {
        loop {
            let keys: std::collections::BTreeSet<_> =
                eligible.iter().map(|(i, _)| i.pin.key.clone()).collect();
            let mut remove = Vec::new();
            for (item, s) in &eligible {
                for reference in &s.definition.references {
                    if keys.contains(reference) {
                        continue;
                    }
                    let released = all
                        .iter()
                        .any(|s| s.pin.key == *reference && s.state == TypeState::Released);
                    if !released {
                        remove.push(item.pin.key.clone());
                        break;
                    }
                }
            }
            if remove.is_empty() {
                break;
            }
            for k in &remove {
                failures.insert(
                    k.clone(),
                    Omission {
                        key: k.clone(),
                        code: ErrorCode::DependencyUnreleased,
                        reason: "dependency unreleased".into(),
                    },
                );
            }
            eligible.retain(|(item, _)| !remove.contains(&item.pin.key));
        }
    }
    let omitted = request
        .selection
        .iter()
        .filter_map(|item| failures.remove(&item.pin.key))
        .collect();
    Ok(GroupReview {
        group: GroupRequest {
            action: request.action,
            selection: eligible.into_iter().map(|(item, _)| item).collect(),
        },
        omitted,
    })
}
fn field_names(schema: Option<&serde_json::Value>) -> Vec<String> {
    let Some(root) = schema else {
        return Vec::new();
    };
    let mut names = std::collections::BTreeSet::new();
    let mut visited = std::collections::HashSet::new();
    let mut pending = vec![root];
    let mut budget = 4095usize;
    while let Some(node) = pending.pop() {
        if !visited.insert(node as *const _) {
            continue;
        }
        if let Some(properties) = node.get("properties").and_then(|v| v.as_object()) {
            for (name, child) in properties.iter().take(budget) {
                names.insert(name.clone());
                pending.push(child);
                budget -= 1;
            }
        }
        if let Some(patterns) = node.get("patternProperties").and_then(|v| v.as_object()) {
            for child in patterns.values().take(budget) {
                pending.push(child);
                budget -= 1;
            }
        }
        if budget > 0
            && let Some(reference) = node.get("$ref").and_then(|v| v.as_str())
            && let Some(pointer) = reference.strip_prefix('#')
            && let Some(target) = root.pointer(pointer)
        {
            pending.push(target);
            budget -= 1;
        }
        let children = [
            "items",
            "additionalProperties",
            "contains",
            "if",
            "then",
            "else",
            "allOf",
            "anyOf",
            "oneOf",
            "prefixItems",
        ]
        .iter()
        .filter_map(|key| node.get(key))
        .flat_map(|child| {
            child
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or(std::slice::from_ref(child))
        });
        for child in children.take(budget) {
            pending.push(child);
            budget -= 1;
        }
    }
    names.into_iter().collect()
}
fn summary(d: &Definition, schema: Option<&serde_json::Value>) -> String {
    let Some(schema) = schema else {
        return d.kind.clone();
    };
    if let Some(values) = schema
        .get("enum")
        .and_then(|v| v.as_array())
        .filter(|_| d.kind == "enum")
    {
        let mut strings: Vec<_> = values.iter().filter_map(Json::as_str).collect();
        if strings.len() == values.len() {
            strings.sort();
            return format!("enum: {}", strings.join(", "));
        }
        let values: Vec<_> = values.iter().map(Json::to_string).collect();
        return format!("enum: {}", values.join(", "));
    }
    if let Some(props) = schema
        .get("properties")
        .and_then(|v| v.as_object())
        .filter(|_| d.kind == "struct")
    {
        let mut keys: Vec<_> = props.keys().map(String::as_str).collect();
        keys.sort();
        return format!("struct: {}", keys.join(", "));
    }
    if d.kind == "array"
        && schema.get("type").and_then(|v| v.as_str()) == Some("array")
        && let Some(t) = schema
            .get("items")
            .and_then(|v| v.get("type"))
            .and_then(|v| v.as_str())
    {
        return format!("array: {t}");
    }
    d.kind.clone()
}
async fn summaries<T: Tx>(
    tx: &mut T,
    version: Option<&str>,
) -> Result<Vec<TypeSummary>, StorageError> {
    let rows = tx.select::<TypeRow>(&Query::new(Filter::all())).await?;
    let mut all = Vec::new();
    for row in &rows {
        all.push(load(tx, row).await?);
    }
    let selected: Vec<_> = all
        .iter()
        .filter(|s| s.state == TypeState::Locked)
        .map(|s| ReviewedType {
            pin: s.pin.clone(),
            review_token: s.review_token.clone(),
        })
        .collect();
    let omissions = if selected.is_empty() {
        vec![]
    } else {
        preview_loaded(
            &all,
            GroupRequest {
                action: Action::Release,
                selection: selected,
            },
        )?
        .omitted
    };
    let metadata = rows
        .iter()
        .map(|r| Ok((number(&r.0[7])?, number(&r.0[8])?)))
        .collect::<Result<Vec<_>, StorageError>>()?;
    let mut output = Vec::new();
    for (idx, s) in all.iter().enumerate() {
        if version.is_some_and(|v| v != s.pin.key.version) {
            continue;
        }
        let order = metadata[idx].0;
        let prev = all
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                p.pin.key.name == s.pin.key.name
                    && p.state == TypeState::Released
                    && order.is_none_or(|o| metadata[*i].0.is_some_and(|n| n < o))
            })
            .max_by_key(|(i, _)| metadata[*i].0.unwrap_or(0))
            .map(|(_, p)| p);
        let before = prev.map(|p| {
            summary(
                &p.definition,
                serde_json::from_str(&p.definition.schema).ok().as_ref(),
            )
        });
        let schema = serde_json::from_str(&s.definition.schema).ok();
        let change = match prev {
            None => ChangeKind::Added,
            Some(p)
                if canonical_definition(&p.definition) == canonical_definition(&s.definition) =>
            {
                ChangeKind::Unchanged
            }
            Some(_) => ChangeKind::Changed,
        };
        let mut languages = std::collections::BTreeSet::new();
        for c in &s.definition.required_cases {
            if s.definition
                .required_cases
                .iter()
                .filter(|x| x.language == c.language)
                .all(|x| case_passes(s, x))
            {
                languages.insert(c.language.clone());
            }
        }
        output.push(TypeSummary {
            pin: s.pin.clone(),
            kind: s.definition.kind.clone(),
            field_names: field_names(schema.as_ref()),
            state: s.state,
            previous: prev.map(|p| p.pin.clone()),
            before,
            after: summary(&s.definition, schema.as_ref()),
            change,
            release_blocker: omissions.iter().find(|o| o.key == s.pin.key).cloned(),
            review_token: s.review_token.clone(),
            released_order: order,
            released_at: metadata[idx].1,
            passing_languages: languages.into_iter().collect(),
            last_change: s.history.last().cloned(),
            current_rejection: current_rejection(s.state, &s.discussion, &s.pin).cloned(),
        });
    }
    Ok(output)
}

#[cfg(test)]
mod error_tests {
    use super::*;

    #[tokio::test]
    async fn transaction_rollback_preserves_the_typed_source() {
        let dir = tempfile::tempdir().expect("temporary directory");
        let store = crate::open(&crate::OpenConfig::sqlite(dir.path().join("db")))
            .await
            .expect("open");
        let error = store
            .db
            .transaction::<(), _>(|_| {
                Box::pin(async { Err(err(ErrorCode::PinMismatch, "pin mismatch")) })
            })
            .await
            .expect_err("transaction must fail");
        assert!(
            std::error::Error::source(&error)
                .unwrap()
                .downcast_ref::<PortFault>()
                .is_some()
        );
        let mapped = fault(error);
        assert_eq!(mapped.code, ErrorCode::PinMismatch);
        assert_eq!(mapped.message, "pin mismatch");
    }

    #[test]
    fn typed_fault_is_recovered_only_as_the_direct_source() {
        let original = err(ErrorCode::PinMismatch, "pin mismatch");
        let source = std::error::Error::source(&original).expect("typed source");
        assert!(source.downcast_ref::<PortFault>().is_some());
        let mapped = fault(original);
        assert_eq!(mapped.code, ErrorCode::PinMismatch);
        assert_eq!(mapped.message, "pin mismatch");

        let uncertain = codes::other("rollback uncertain")
            .with_source(err(ErrorCode::PinMismatch, "pin mismatch"));
        let mapped = fault(uncertain);
        assert_eq!(mapped.code, ErrorCode::Unavailable);
        assert_eq!(mapped.message, "storage unavailable");
    }
}
