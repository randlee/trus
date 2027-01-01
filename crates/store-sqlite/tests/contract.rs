use rusqlite::{Connection, params};

#[tokio::test]
async fn migrated_released_rows_reject_direct_mutation() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("trus.db");
    let _store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO contract_types VALUES (?1,?2,'draft','pin','{}','{}','','','')",
        params!["A", "1"],
    )
    .unwrap();
    db.execute(
        "INSERT INTO sign_offs VALUES ('A','1','\"first\"','reviewer','\"pass\"','', '1','')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO reports VALUES ('A','1','repo','rust','suite','case','{}')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO contract_types VALUES ('B','1','draft','other','{}','{}','','','')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO sign_offs VALUES ('B','1','\"first\"','other','\"pass\"','','1','')",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO history VALUES ('A','1','0','{\"action\":\"lock\",\"actor\":\"user\",\"at\":1}')", []).unwrap();
    db.execute(
        "INSERT INTO sign_offs VALUES ('A','1', '\"qa\"','qa','\"pass\"','notes','2','digest')",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE contract_types SET state='released' WHERE name='A'",
        [],
    )
    .unwrap();
    for sql in [
        "UPDATE contract_types SET pin='changed' WHERE name='A'",
        "DELETE FROM contract_types WHERE name='A'",
        "INSERT OR REPLACE INTO contract_types VALUES ('A','1','draft','other','{}','{}','','','')",
        "UPDATE sign_offs SET notes='changed' WHERE name='A'",
        "UPDATE sign_offs SET name='B' WHERE name='A'",
        "UPDATE sign_offs SET name='A' WHERE name='B'",
        "INSERT INTO sign_offs VALUES ('A','1','\"first\"','reviewer','\"pass\"','','1','') ON CONFLICT(name,version,stage,reviewer) DO UPDATE SET notes='changed'",
        "DELETE FROM sign_offs WHERE name='A'",
        "INSERT OR REPLACE INTO sign_offs VALUES ('A','1','\"first\"','reviewer','\"pass\"','changed','1','')",
        "INSERT INTO sign_offs VALUES ('A','1','\"qa\"','new','\"pass\"','','1','')",
        "UPDATE reports SET data='changed' WHERE name='A'",
        "DELETE FROM reports WHERE name='A'",
        "INSERT OR REPLACE INTO reports VALUES ('A','1','repo','rust','suite','case','changed')",
        "INSERT INTO history VALUES ('A','1','1','{}')",
        "UPDATE history SET data='changed' WHERE name='A'",
        "DELETE FROM history WHERE name='A'",
        "INSERT OR REPLACE INTO history VALUES ('A','1','0','changed')",
    ] {
        assert!(db.execute(sql, []).is_err(), "{sql}");
    }
    let pin: String = db
        .query_row("SELECT pin FROM contract_types WHERE name='A'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(pin, "pin");
}

use schema::contract::*;

fn sample(name: &str, version: &str) -> AddRequest {
    let case = CaseKey {
        repo: "repo".into(),
        language: "rust".into(),
        suite: "suite".into(),
        case_id: "case".into(),
    };
    AddRequest {
        submitted_actor: None,
        if_draft_digest: None,
        key: TypeKey {
            name: name.into(),
            version: version.into(),
        },
        definition: Definition {
            kind: "struct".into(),
            model: "model".into(),
            schema: "{\"type\":\"object\",\"properties\":{\"id\":{}}}".into(),
            renderings: Default::default(),
            samples: vec![],
            layout: None,
            enum_text: None,
            references: vec![],
            required_cases: vec![case],
        },
        schema_match: SchemaMatch {
            model_hash: sha256_hex(b"model"),
            schema_hash: sha256_hex(b"schema"),
            outcome: Outcome::Pass,
            command: "check".into(),
        },
    }
}
fn group(action: Action, row: &StoredType) -> GroupRequest {
    GroupRequest {
        action,
        selection: vec![ReviewedType {
            pin: row.pin.clone(),
            review_token: row.review_token.clone(),
        }],
    }
}
async fn advance(
    store: &trus_store_sqlite::Store,
    action: Action,
    row: &StoredType,
) -> Result<Vec<StoredType>, Fault> {
    store
        .transition(TransitionRequest {
            group: group(action, row),
            actor: Actor {
                name: "approver".into(),
            },
            at: 42,
        })
        .await
}
async fn sign(
    store: &trus_store_sqlite::Store,
    pin: &Pin,
    who: &str,
    outcome: Outcome,
) -> Result<(), Fault> {
    store
        .first_review(
            FirstReview {
                pin: pin.clone(),
                reviewer: who.into(),
                outcome,
                notes: "notes".into(),
            },
            10,
        )
        .await
}
fn report(row: &StoredType, outcome: Outcome) -> EvidenceRequest {
    EvidenceRequest {
        submitted_actor: None,
        pin: row.pin.clone(),
        lock_id: row.lock_id.clone(),
        evidence: EvidenceInput::Report(CaseReport {
            case: row.definition.required_cases[0].clone(),
            outcome,
            repo_url: "https://example.org/repo".into(),
            commit: "a".repeat(40),
            command: "test".into(),
            artifacts: vec![],
        }),
    }
}
fn qa(row: &StoredType, reviewer: &str, outcome: Outcome) -> EvidenceRequest {
    EvidenceRequest {
        submitted_actor: None,
        pin: row.pin.clone(),
        lock_id: row.lock_id.clone(),
        evidence: EvidenceInput::Qa(QaReview {
            reviewer: reviewer.into(),
            evidence_digest: row.evidence_digest.clone(),
            outcome,
            notes: "qa".into(),
        }),
    }
}

#[tokio::test]
async fn state_evidence_and_atomic_release() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let req = sample("A", "1");
    let pin = store.put_draft(req.clone(), 1).await.unwrap();
    let draft = store.get(&pin.key).await.unwrap();
    assert_eq!(draft.schema_match, req.schema_match);
    assert_eq!(
        store.export(&pin).await.unwrap_err().code,
        ErrorCode::StateConflict
    );
    assert_eq!(
        advance(&store, Action::Lock, &draft)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    sign(&store, &pin, "one@team", Outcome::Fail).await.unwrap();
    sign(&store, &pin, "two@team", Outcome::Skip).await.unwrap();
    let current = store.get(&pin.key).await.unwrap();
    assert_eq!(current.state, TypeState::Draft);
    assert_eq!(current.sign_offs.len(), 2);
    sign(&store, &pin, "one@team", Outcome::Pass).await.unwrap();
    let proposed = store.get(&pin.key).await.unwrap();
    assert_eq!(proposed.state, TypeState::Proposed);
    assert_eq!(proposed.history.len(), 1);
    assert_eq!(proposed.sign_offs.len(), 2);
    sign(&store, &pin, "two@team", Outcome::Pass).await.unwrap();
    let proposed = store.get(&pin.key).await.unwrap();
    assert_eq!(proposed.history.len(), 1);
    let locked = advance(&store, Action::Lock, &proposed)
        .await
        .unwrap()
        .remove(0);
    for fault in [
        store.put_draft(req.clone(), 1).await.unwrap_err(),
        store.drop_unlocked(&pin.key, 1, None).await.unwrap_err(),
        sign(&store, &pin, "new@team", Outcome::Pass)
            .await
            .unwrap_err(),
    ] {
        assert_eq!(
            (fault.code, fault.message.as_str()),
            (ErrorCode::StateConflict, "type is locked")
        );
    }
    assert_eq!(store.get(&pin.key).await.unwrap(), locked);
    assert_eq!(
        store.export(&pin).await.unwrap().definition_json,
        canonical_definition(&req.definition)
    );
    assert_eq!(
        advance(&store, Action::Release, &locked)
            .await
            .unwrap_err()
            .code,
        ErrorCode::EvidenceRequired
    );
    store
        .record_evidence(report(&locked, Outcome::Pass), 20)
        .await
        .unwrap();
    let row = store.get(&pin.key).await.unwrap();
    store
        .record_evidence(qa(&row, "a@team", Outcome::Pass), 21)
        .await
        .unwrap();
    let row = store.get(&pin.key).await.unwrap();
    store
        .record_evidence(qa(&row, "b@team", Outcome::Fail), 22)
        .await
        .unwrap();
    let row = store.get(&pin.key).await.unwrap();
    assert_eq!(
        advance(&store, Action::Release, &row)
            .await
            .unwrap_err()
            .code,
        ErrorCode::EvidenceRequired
    );
    store
        .record_evidence(qa(&row, "b@team", Outcome::Pass), 23)
        .await
        .unwrap();
    let ready = store.get(&pin.key).await.unwrap();
    assert_eq!(
        advance(&store, Action::Release, &row)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    let released = advance(&store, Action::Release, &ready)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(released.state, TypeState::Released);
    assert_eq!(released.history.last().unwrap().actor, "approver");
    for fault in [
        store.put_draft(req, 1).await.unwrap_err(),
        store.drop_unlocked(&pin.key, 1, None).await.unwrap_err(),
        sign(&store, &pin, "new@team", Outcome::Pass)
            .await
            .unwrap_err(),
    ] {
        assert_eq!(
            (fault.code, fault.message.as_str()),
            (ErrorCode::StateConflict, "type is released")
        );
    }
    assert_eq!(store.get(&pin.key).await.unwrap(), released);
}

#[tokio::test]
async fn export_refuses_byte_level_tampering_and_show_sorts_dependants() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let mut self_reference = sample("A", "1");
    self_reference
        .definition
        .references
        .push(self_reference.key.clone());
    let p = store.put_draft(self_reference, 1).await.unwrap();
    for name in ["Z", "B"] {
        let mut v = sample(name, "1");
        v.definition.references.push(p.key.clone());
        store.put_draft(v, 1).await.unwrap();
    }
    let names: Vec<_> = store
        .get(&p.key)
        .await
        .unwrap()
        .used_by
        .into_iter()
        .map(|p| p.key.name)
        .collect();
    assert_eq!(names, vec!["B", "Z"]);
    sign(&store, &p, "r@team", Outcome::Pass).await.unwrap();
    let proposed = store.get(&p.key).await.unwrap();
    let transitioned = advance(&store, Action::Lock, &proposed)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(
        transitioned
            .used_by
            .iter()
            .map(|p| p.key.name.as_str())
            .collect::<Vec<_>>(),
        ["B", "Z"]
    );
    assert!(store.export(&p).await.is_ok());
    let db = Connection::open(&path).unwrap();
    db.execute(
        "UPDATE contract_types SET definition=definition || ' ' WHERE name='A'",
        [],
    )
    .unwrap();
    assert_eq!(
        store.export(&p).await.unwrap_err().code,
        ErrorCode::PinMismatch
    );
}

#[tokio::test]
async fn replacement_unlock_and_evidence_invalidation() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let req = sample("A", "1");
    let p = store.put_draft(req.clone(), 1).await.unwrap();
    sign(&store, &p, "a@team", Outcome::Pass).await.unwrap();
    store.put_draft(req, 1).await.unwrap();
    let replaced = store.get(&p.key).await.unwrap();
    assert_eq!(replaced.state, TypeState::Draft);
    assert!(replaced.sign_offs.is_empty());
    sign(&store, &p, "a@team", Outcome::Pass).await.unwrap();
    let proposed = store.get(&p.key).await.unwrap();
    let locked = advance(&store, Action::Lock, &proposed)
        .await
        .unwrap()
        .remove(0);
    store
        .record_evidence(report(&locked, Outcome::Pass), 1)
        .await
        .unwrap();
    let with_report = store.get(&p.key).await.unwrap();
    store
        .record_evidence(qa(&with_report, "q@team", Outcome::Pass), 2)
        .await
        .unwrap();
    let signed = store.get(&p.key).await.unwrap();
    store
        .record_evidence(report(&signed, Outcome::Pass), 3)
        .await
        .unwrap();
    let rerun = store.get(&p.key).await.unwrap();
    assert!(!rerun.sign_offs.iter().any(|s| s.stage == SignOffStage::Qa));
    let unlocked = advance(&store, Action::Unlock, &rerun)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(unlocked.state, TypeState::Proposed);
    assert!(
        unlocked
            .sign_offs
            .iter()
            .any(|s| s.stage == SignOffStage::First)
    );
}

#[tokio::test]
async fn upgrades_legacy_widget_database() {
    use sqlx::Connection as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.db");
    let migration_dir = dir.path().join("old");
    std::fs::create_dir(&migration_dir).unwrap();
    std::fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/migrations/0001_widgets.sql"),
        migration_dir.join("0001_widgets.sql"),
    )
    .unwrap();
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let mut conn = sqlx::SqliteConnection::connect_with(&options)
        .await
        .unwrap();
    sqlx::migrate::Migrator::new(migration_dir.as_path())
        .await
        .unwrap()
        .run_direct(None, &mut conn, false)
        .await
        .unwrap();
    sqlx::query("INSERT INTO widgets (id,name) VALUES ('legacy','retained')")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let mut conn = sqlx::SqliteConnection::connect_with(&options)
        .await
        .unwrap();
    let name: String = sqlx::query_scalar("SELECT name FROM widgets WHERE id = 'legacy'")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    assert_eq!(name, "retained");
    conn.close().await.unwrap();
    assert!(store.put_draft(sample("A", "1"), 1).await.is_ok());
}

async fn ready(store: &trus_store_sqlite::Store, request: AddRequest) -> StoredType {
    let p = store.put_draft(request, 1).await.unwrap();
    sign(store, &p, "r@team", Outcome::Pass).await.unwrap();
    let row = store.get(&p.key).await.unwrap();
    let row = advance(store, Action::Lock, &row).await.unwrap().remove(0);
    store
        .record_evidence(report(&row, Outcome::Pass), 1)
        .await
        .unwrap();
    let row = store.get(&p.key).await.unwrap();
    store
        .record_evidence(qa(&row, "q@team", Outcome::Pass), 2)
        .await
        .unwrap();
    store.get(&p.key).await.unwrap()
}
fn selection(rows: &[StoredType]) -> Vec<ReviewedType> {
    rows.iter()
        .map(|r| ReviewedType {
            pin: r.pin.clone(),
            review_token: r.review_token.clone(),
        })
        .collect()
}
#[tokio::test]
async fn fixed_point_review_and_mutual_release() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let mut a = sample("A", "1");
    a.definition.references.push(TypeKey {
        name: "B".into(),
        version: "1".into(),
    });
    let mut b = sample("B", "1");
    b.definition.references.push(TypeKey {
        name: "C".into(),
        version: "1".into(),
    });
    let a = ready(&store, a).await;
    let b = ready(&store, b).await;
    let request = GroupRequest {
        action: Action::Release,
        selection: selection(&[a.clone(), b.clone()]),
    };
    let reviewed = store.review(request.clone()).await.unwrap();
    assert!(reviewed.group.selection.is_empty());
    assert_eq!(reviewed.omitted.len(), 2);
    let catalogue = store.list(None).await.unwrap();
    let summary = catalogue.iter().find(|s| s.pin.key == a.pin.key).unwrap();
    assert_eq!(
        summary.release_blocker.as_ref().unwrap().code,
        ErrorCode::DependencyUnreleased
    );
    assert_eq!(summary.passing_languages, ["rust"]);
    assert_eq!(summary.change, ChangeKind::Added);
    assert!(summary.released_at.is_none());
    assert_eq!(
        summary.last_change.as_ref().unwrap().action,
        HistoryAction::Lock
    );
    assert!(
        reviewed
            .omitted
            .iter()
            .all(|o| o.code == ErrorCode::DependencyUnreleased)
    );
    assert_eq!(
        store
            .transition(TransitionRequest {
                group: request,
                actor: Actor {
                    name: "actor".into()
                },
                at: 20
            })
            .await
            .unwrap_err()
            .code,
        ErrorCode::DependencyUnreleased
    );
    assert_eq!(
        store.get(&a.pin.key).await.unwrap().state,
        TypeState::Locked
    );
    let mut c = sample("C", "1");
    c.definition.references.push(a.pin.key.clone());
    let c = ready(&store, c).await;
    let request = GroupRequest {
        action: Action::Release,
        selection: selection(&[a, b, c]),
    };
    assert!(
        store
            .review(request.clone())
            .await
            .unwrap()
            .omitted
            .is_empty()
    );
    assert_eq!(
        store
            .transition(TransitionRequest {
                group: request,
                actor: Actor {
                    name: "actor".into()
                },
                at: 21
            })
            .await
            .unwrap()
            .len(),
        3
    );
}

#[tokio::test]
async fn release_order_uses_commit_sequence_not_labels() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    for version in ["0.10", "0.9"] {
        let row = ready(&store, sample("A", version)).await;
        advance(&store, Action::Release, &row).await.unwrap();
    }
    let listed = store.list(None).await.unwrap();
    let newest = listed.iter().find(|v| v.pin.key.version == "0.9").unwrap();
    assert_eq!(newest.previous.as_ref().unwrap().key.version, "0.10");
    assert_eq!(newest.change, ChangeKind::Unchanged);
    assert_eq!(newest.released_at, Some(42));
    assert_eq!(
        newest.last_change.as_ref().unwrap().action,
        HistoryAction::Release
    );
    assert!(newest.release_blocker.is_none());
    assert_eq!(newest.passing_languages, ["rust"]);

    assert!(
        listed
            .iter()
            .find(|v| v.pin.key.version == "0.10")
            .unwrap()
            .released_order
            < newest.released_order
    );
}

#[tokio::test]
async fn failed_group_write_rolls_back_every_member() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let a = ready(&store, sample("A", "1")).await;
    let b = ready(&store, sample("B", "1")).await;
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TRIGGER induced_failure BEFORE UPDATE ON contract_types WHEN NEW.name='B' AND NEW.state='released' BEGIN SELECT RAISE(ABORT,'injected'); END;").unwrap();
    let request = GroupRequest {
        action: Action::Release,
        selection: selection(&[a.clone(), b.clone()]),
    };
    assert!(
        store
            .transition(TransitionRequest {
                group: request,
                actor: Actor {
                    name: "actor".into()
                },
                at: 20
            })
            .await
            .is_err()
    );
    assert_eq!(store.get(&a.pin.key).await.unwrap(), a);
    assert_eq!(store.get(&b.pin.key).await.unwrap(), b);
}

#[tokio::test]
async fn draft_gates_and_exact_pins_are_enforced() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    for (name, bad_schema, empty_cases) in [("bad", true, false), ("empty", false, true)] {
        let mut req = sample(name, "1");
        if bad_schema {
            req.schema_match.outcome = Outcome::Fail;
        }
        if empty_cases {
            req.definition.required_cases.clear();
        }
        let p = store.put_draft(req, 1).await.unwrap();
        sign(&store, &p, "r@team", Outcome::Skip).await.unwrap();
        assert_eq!(
            sign(&store, &p, "r@team", Outcome::Pass)
                .await
                .unwrap_err()
                .code,
            ErrorCode::InputInvalid
        );
        let row = store.get(&p.key).await.unwrap();
        assert_eq!(row.state, TypeState::Draft);
        assert!(row.history.is_empty());
        let mut wrong = p.clone();
        wrong.digest = "f".repeat(64);
        assert_eq!(
            sign(&store, &wrong, "r@team", Outcome::Pass)
                .await
                .unwrap_err()
                .code,
            ErrorCode::PinMismatch
        );
        assert_eq!(
            store.export(&wrong).await.unwrap_err().code,
            ErrorCode::PinMismatch
        );
        let invalid_evidence = EvidenceRequest {
            submitted_actor: None,
            pin: p,
            lock_id: Some("lock".into()),
            evidence: EvidenceInput::Qa(QaReview {
                reviewer: "a@team".into(),
                evidence_digest: "f".repeat(64),
                outcome: Outcome::Pass,
                notes: String::new(),
            }),
        };
        assert_eq!(
            store
                .record_evidence(invalid_evidence, 1)
                .await
                .unwrap_err()
                .code,
            ErrorCode::StateConflict
        );
    }
}

#[tokio::test]
async fn stale_qa_and_failing_reports_block_release() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let ready = ready(&store, sample("A", "1")).await;
    for outcome in [Outcome::Fail, Outcome::Skip] {
        store
            .record_evidence(report(&ready, outcome), 5)
            .await
            .unwrap();
        let current = store.get(&ready.pin.key).await.unwrap();
        assert_eq!(
            advance(&store, Action::Release, &current)
                .await
                .unwrap_err()
                .code,
            ErrorCode::EvidenceRequired
        );
        assert_eq!(
            store
                .record_evidence(qa(&ready, "q@team", Outcome::Pass), 6)
                .await
                .unwrap_err()
                .code,
            ErrorCode::EvidenceRequired
        );
    }
}

#[tokio::test]
async fn catalogue_uses_kind_specific_sorted_summaries() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    for (name, kind, schema, expected) in [
        ("Enum", "enum", r#"{"enum":["z","a"]}"#, "enum: a, z"),
        (
            "NumericEnum",
            "enum",
            r#"{"enum":[8,10,12]}"#,
            "enum: 8, 10, 12",
        ),
        (
            "MixedEnum",
            "enum",
            r#"{"enum":[10,"z",8,"a"]}"#,
            "enum: 10, \"z\", 8, \"a\"",
        ),
        (
            "Struct",
            "struct",
            r#"{"properties":{"z":{},"a":{}}}"#,
            "struct: a, z",
        ),
        (
            "Array",
            "array",
            r#"{"type":"array","items":{"type":"string"}}"#,
            "array: string",
        ),
        ("Other", "custom", r#"{"properties":{"a":{}}}"#, "custom"),
    ] {
        let mut v = sample(name, "1");
        v.definition.kind = kind.into();
        v.definition.schema = schema.into();
        store.put_draft(v, 1).await.unwrap();
        let rows = store.list(None).await.unwrap();
        assert_eq!(
            rows.iter().find(|r| r.pin.key.name == name).unwrap().after,
            expected
        );
    }
}

#[tokio::test]
async fn stored_empty_required_cases_cannot_release_even_with_passing_qa() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let row = ready(&store, sample("A", "1")).await;
    let mut definition = row.definition.clone();
    definition.required_cases.clear();
    let db = Connection::open(&path).unwrap();
    db.execute(
        "UPDATE contract_types SET definition=?1 WHERE name='A'",
        [canonical_definition(&definition)],
    )
    .unwrap();
    let modified = store.get(&row.pin.key).await.unwrap();
    assert_eq!(
        advance(&store, Action::Release, &modified)
            .await
            .unwrap_err()
            .code,
        ErrorCode::EvidenceRequired
    );
}

#[tokio::test]
async fn drop_removes_unlocked_types_and_children_but_refuses_locked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let draft = store.put_draft(sample("Draft", "1"), 1).await.unwrap();
    sign(&store, &draft, "a@team", Outcome::Fail).await.unwrap();
    let proposed = store.put_draft(sample("Proposed", "1"), 1).await.unwrap();
    sign(&store, &proposed, "a@team", Outcome::Pass)
        .await
        .unwrap();
    let locked = store.put_draft(sample("Locked", "1"), 1).await.unwrap();
    sign(&store, &locked, "a@team", Outcome::Pass)
        .await
        .unwrap();
    let row = store.get(&locked.key).await.unwrap();
    advance(&store, Action::Lock, &row).await.unwrap();
    assert_eq!(
        store
            .drop_unlocked(&locked.key, 1, None)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    for p in [draft, proposed] {
        store.drop_unlocked(&p.key, 1, None).await.unwrap();
        assert_eq!(
            store.get(&p.key).await.unwrap_err().code,
            ErrorCode::NotFound
        );
        let db = Connection::open(&path).unwrap();
        for table in ["contract_types", "sign_offs", "reports", "history"] {
            let n: i64 = db
                .query_row(
                    &format!("SELECT count(*) FROM {table} WHERE name=?1 AND version=?2"),
                    params![p.key.name, p.key.version],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 0, "{table}");
        }
    }
    assert_eq!(
        store.get(&locked.key).await.unwrap().state,
        TypeState::Locked
    );
}

#[tokio::test]
async fn released_rows_have_no_alternate_rowid_identity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let ready = ready(&store, sample("A", "1")).await;
    let released = advance(&store, Action::Release, &ready)
        .await
        .unwrap()
        .remove(0);
    let db = Connection::open(&path).unwrap();
    for sql in [
        "INSERT OR REPLACE INTO contract_types(rowid,name,version,state,pin,definition,schema_match,lock_id,released_order,released_at) SELECT rowid,'other',version,'draft',pin,definition,schema_match,lock_id,released_order,released_at FROM contract_types WHERE name='A'",
        "INSERT OR REPLACE INTO sign_offs(rowid,name,version,stage,reviewer,outcome,notes,at,evidence_digest) SELECT rowid,'other',version,stage,reviewer,outcome,notes,at,evidence_digest FROM sign_offs WHERE name='A' LIMIT 1",
        "INSERT OR REPLACE INTO reports(rowid,name,version,repo,language,suite,case_id,data) SELECT rowid,'other',version,repo,language,suite,case_id,data FROM reports WHERE name='A'",
        "INSERT OR REPLACE INTO history(rowid,name,version,sequence,data) SELECT rowid,'other',version,sequence,data FROM history WHERE name='A' LIMIT 1",
    ] {
        assert!(
            db.execute(sql, []).is_err(),
            "alternate identity accepted: {sql}"
        );
    }
    assert_eq!(store.get(&released.pin.key).await.unwrap(), released);
}

#[tokio::test]
async fn release_refuses_tampered_locked_bytes_before_any_group_write() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let first = ready(&store, sample("A", "1")).await;
    let second = ready(&store, sample("B", "1")).await;
    let db = Connection::open(&path).unwrap();
    db.execute(
        "UPDATE contract_types SET definition=definition || ' ' WHERE name='B'",
        [],
    )
    .unwrap();
    let result = store
        .transition(TransitionRequest {
            group: GroupRequest {
                action: Action::Release,
                selection: selection(&[first.clone(), second.clone()]),
            },
            actor: Actor {
                name: "actor".into(),
            },
            at: 42,
        })
        .await;
    assert_eq!(result.unwrap_err().code, ErrorCode::PinMismatch);
    assert_eq!(store.get(&first.pin.key).await.unwrap(), first);
    assert_eq!(
        store.get(&second.pin.key).await.unwrap().state,
        TypeState::Locked
    );
}

#[tokio::test]
async fn upgrades_populated_contract_database_without_changing_bytes() {
    for latest in [2, 3] {
        check_contract_upgrade(latest).await;
    }
}

async fn check_contract_upgrade(latest: usize) {
    use sqlx::Connection as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy-contract.db");
    let old = dir.path().join("old-migrations");
    std::fs::create_dir(&old).unwrap();
    for name in [
        "0001_widgets.sql",
        "0002_contracts.sql",
        "0003_contract_identity.sql",
    ]
    .into_iter()
    .take(latest)
    {
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name),
            old.join(name),
        )
        .unwrap();
    }
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let mut connection = sqlx::SqliteConnection::connect_with(&options)
        .await
        .unwrap();
    sqlx::migrate::Migrator::new(old.as_path())
        .await
        .unwrap()
        .run_direct(None, &mut connection, false)
        .await
        .unwrap();
    connection.close().await.unwrap();
    let db = Connection::open(&path).unwrap();
    let fixtures = [
        ("LegacyDraft", TypeState::Draft),
        ("LegacyProposed", TypeState::Proposed),
        ("LegacyLocked", TypeState::Locked),
        ("Legacy", TypeState::Released),
    ];
    for (name, state) in fixtures {
        let input = sample(name, "1");
        let can_export = matches!(state, TypeState::Locked | TypeState::Released);
        let (order, released_at) = if state == TypeState::Released {
            ("7", "42")
        } else {
            ("", "")
        };
        db.execute(
            "INSERT INTO contract_types VALUES (?1,'1','draft',?2,?3,?4,?5,?6,?7)",
            params![
                name,
                digest(&input.key, &input.definition),
                canonical_definition(&input.definition),
                serde_json::to_string(&input.schema_match).unwrap(),
                if can_export { "lock" } else { "" },
                order,
                released_at,
            ],
        )
        .unwrap();
        db.execute(
            "INSERT INTO sign_offs VALUES (?1,'1','\"first\"','author@team',?2,'first notes','39','')",
            params![name, if state == TypeState::Draft { "\"fail\"" } else { "\"pass\"" }],
        ).unwrap();
        if can_export {
            db.execute(
                "INSERT INTO sign_offs VALUES (?1,'1','\"qa\"','qa@team','\"pass\"','notes','41','evidence')",
                [name],
            ).unwrap();
            db.execute(
                "INSERT INTO reports VALUES (?1,'1','repo','rust','suite','case',?2)",
                params![
                    name,
                    serde_json::to_string(&CaseReport {
                        case: input.definition.required_cases[0].clone(),
                        outcome: Outcome::Pass,
                        repo_url: "https://example.invalid/repo".into(),
                        commit: "a".repeat(40),
                        command: "test".into(),
                        artifacts: vec![],
                    })
                    .unwrap()
                ],
            )
            .unwrap();
            db.execute(
                "INSERT INTO history VALUES (?1,'1','0',?2)",
                params![name, r#"{"action":"lock","actor":"who","at":40}"#],
            )
            .unwrap();
        }
        let state_wire = serde_json::to_value(state).unwrap();
        db.execute(
            "UPDATE contract_types SET state=?1 WHERE name=?2",
            params![state_wire.as_str().unwrap(), name],
        )
        .unwrap();
    }
    fn snapshot(db: &Connection) -> Vec<Vec<Vec<String>>> {
        [
            "SELECT * FROM contract_types ORDER BY name,version",
            "SELECT * FROM sign_offs ORDER BY name,version,stage,reviewer",
            "SELECT * FROM reports ORDER BY name,version,repo,language,suite,case_id",
            "SELECT * FROM history ORDER BY name,version,sequence",
        ]
        .into_iter()
        .map(|sql| {
            let mut statement = db.prepare(sql).unwrap();
            let width = statement.column_count();
            statement
                .query_map([], |row| (0..width).map(|i| row.get(i)).collect())
                .unwrap()
                .collect::<Result<Vec<_>, _>>()
                .unwrap()
        })
        .collect()
    }
    let before = snapshot(&db);
    drop(db);
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    for (name, state) in fixtures {
        let input = sample(name, "1");
        let restored = store.get(&input.key).await.unwrap();
        assert_eq!(restored.state, state);
        assert_eq!(restored.pin.digest, digest(&input.key, &input.definition));
        assert!(restored.discussion.is_empty());
        assert_eq!(restored.sign_offs[0].reviewer, "author@team");
        let qa = restored.sign_offs.get(1..).unwrap();
        assert_eq!(
            restored.review_token,
            review_token(
                &restored.pin,
                restored.state,
                restored.lock_id.as_deref(),
                &restored.evidence_digest,
                qa,
            )
        );
        if matches!(state, TypeState::Locked | TypeState::Released) {
            assert_eq!(qa[0].reviewer, "qa@team");
            assert_eq!(restored.reports[0].repo_url, "https://example.invalid/repo");
            assert_eq!(restored.history[0].actor, "who");
            assert_eq!(
                store.export(&restored.pin).await.unwrap().definition_json,
                canonical_definition(&input.definition)
            );
        }
    }
    let released_key = sample("Legacy", "1").key;
    let restored = store.get(&released_key).await.unwrap();
    let db = Connection::open(&path).unwrap();
    assert_eq!(snapshot(&db), before);
    let author = DiscussionAuthor {
        name: "agent@team".into(),
        attribution: AuthorAttribution::Submitted,
    };
    store
        .append_comment(
            restored.pin.clone(),
            "released note".into(),
            author.clone(),
            43,
        )
        .await
        .unwrap();
    let commented = store.get(&released_key).await.unwrap();
    assert_eq!(
        commented.discussion,
        [DiscussionEntry {
            sequence: 1,
            pin: restored.pin.clone(),
            kind: DiscussionKind::Comment,
            author,
            text: "released note".into(),
            at: 43
        }]
    );
    for sql in [
        "UPDATE discussion SET data='changed'",
        "DELETE FROM discussion",
        "INSERT OR REPLACE INTO discussion VALUES ('Legacy', '1', '1', 'changed')",
    ] {
        assert!(db.execute(sql, []).is_err(), "{sql}");
    }
    assert_eq!(store.get(&released_key).await.unwrap(), commented);
    assert_eq!(snapshot(&db), before);
    assert!(db.prepare("SELECT rowid FROM discussion").is_err());
    for table in ["contract_types", "sign_offs", "reports", "history"] {
        assert!(db.prepare(&format!("SELECT rowid FROM {table}")).is_err());
        assert!(
            db.execute(&format!("DELETE FROM {table} WHERE name='Legacy'"), [])
                .is_err()
        );
    }
}

#[tokio::test]
async fn typed_fault_messages_and_invalid_persisted_numbers_are_not_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("faults.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let missing = store
        .get(&TypeKey {
            name: "missing".into(),
            version: "1".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    assert_eq!(missing.message, "type not found");
    let row = ready(&store, sample("A", "1")).await;
    let db = Connection::open(&path).unwrap();
    db.execute(
        "UPDATE contract_types SET released_order='bad' WHERE name='A'",
        [],
    )
    .unwrap();
    assert_eq!(
        store.list(None).await.unwrap_err().code,
        ErrorCode::Unavailable
    );
    assert_eq!(
        advance(&store, Action::Release, &row)
            .await
            .unwrap_err()
            .code,
        ErrorCode::Unavailable
    );
    db.execute(
        "UPDATE contract_types SET released_order='', released_at='bad' WHERE name='A'",
        [],
    )
    .unwrap();
    assert_eq!(
        store.list(None).await.unwrap_err().code,
        ErrorCode::Unavailable
    );
    db.execute(
        "UPDATE contract_types SET released_at='' WHERE name='A'",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE history SET sequence='bad' WHERE name='A' AND sequence='0'",
        [],
    )
    .unwrap();
    assert_eq!(
        store.get(&row.pin.key).await.unwrap_err().code,
        ErrorCode::Unavailable
    );
}

#[tokio::test]
async fn catalogue_field_names_follow_reachable_schemas_per_exact_version() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let schemas = [
        (
            "1",
            r##"{
            "properties": {
                "same": {}, "with.dot": {},
                "nested": {"properties": {"same": {}, "deep/name": {}}},
                "array": {"items": {"$ref": "#/$defs/inside~1ref"}}
            },
            "$defs": {
                "inside/ref": {"properties": {"ref-name": {}, "loop": {"$ref": "#/$defs/inside~1ref"}}},
                "unused": {"properties": {"not-reachable": {}}}
            }
        }"##,
        ),
        ("2", r#"{"properties":{"other":{}}}"#),
        ("bad", "not json"),
    ];
    for (version, schema) in schemas {
        let mut request = sample("Record", version);
        request.definition.schema = schema.into();
        store.put_draft(request, 1).await.unwrap();
    }
    let first = store.list(Some("1")).await.unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(
        first[0].field_names,
        [
            "array",
            "deep/name",
            "loop",
            "nested",
            "ref-name",
            "same",
            "with.dot"
        ]
    );
    assert_eq!(
        store.list(Some("2")).await.unwrap()[0].field_names,
        ["other"]
    );
    assert!(
        store.list(Some("bad")).await.unwrap()[0]
            .field_names
            .is_empty()
    );
    let mut old = serde_json::to_value(&first[0]).unwrap();
    old.as_object_mut().unwrap().remove("field_names");
    assert!(
        serde_json::from_value::<TypeSummary>(old)
            .unwrap()
            .field_names
            .is_empty()
    );
}

#[tokio::test]
async fn catalogue_field_names_bounds_wide_property_work() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let properties: serde_json::Map<String, serde_json::Value> = (0..5000)
        .map(|i| (format!("field-{i:04}"), serde_json::json!({})))
        .collect();
    let mut request = sample("Wide", "1");
    request.definition.schema = serde_json::json!({"properties": properties}).to_string();
    store.put_draft(request, 1).await.unwrap();
    let rows = store.list(None).await.unwrap();
    assert_eq!(rows[0].field_names.len(), 4095);
    assert_eq!(rows[0].field_names.first().unwrap(), "field-0000");
    assert_eq!(rows[0].field_names.last().unwrap(), "field-4094");
}

#[tokio::test]
async fn catalogue_indexes_reachable_fields_in_pattern_schemas_with_a_work_bound() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("store.db"),
    ))
    .await
    .unwrap();
    let mut small = sample("Patterns", "1");
    small.definition.schema = r#"{
        "properties": {"by_code": {"type": "object", "patternProperties": {
            "^x": {"properties": {"serial": {}}}
        }}},
        "$defs": {"unused": {"properties": {"hidden": {}}}}
    }"#
    .into();
    store.put_draft(small, 1).await.unwrap();
    let fields = &store.list(Some("1")).await.unwrap()[0].field_names;
    assert_eq!(fields, &["by_code", "serial"]);
    assert!(
        !fields
            .iter()
            .any(|field| field == "^x" || field == "hidden")
    );

    let patterns: serde_json::Map<String, serde_json::Value> = (0..5000)
        .map(|i| {
            (
                format!("^pattern-{i:04}"),
                serde_json::json!({"properties": {"serial": {}}}),
            )
        })
        .collect();
    let mut wide = sample("Patterns", "2");
    wide.definition.schema = serde_json::json!({"patternProperties": patterns}).to_string();
    store.put_draft(wide, 1).await.unwrap();
    assert!(
        store.list(Some("2")).await.unwrap()[0]
            .field_names
            .is_empty()
    );
}

#[tokio::test]
async fn guarded_add_checks_preconditions_before_review_mutation() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("db"),
    ))
    .await
    .unwrap();
    let mut request = sample("Missing", "1");
    request.if_draft_digest = Some("a".repeat(64));
    let first = store.put_draft(request.clone(), 1).await.unwrap();
    request.if_draft_digest = Some(first.digest.clone());
    request.definition.model = "replacement".into();
    let replacement = store.put_draft(request.clone(), 1).await.unwrap();
    assert_ne!(replacement.digest, first.digest);
    let before = store.get(&first.key).await.unwrap();
    assert_eq!(
        store.put_draft(request, 1).await.unwrap_err().code,
        ErrorCode::PinMismatch
    );
    assert_eq!(store.get(&first.key).await.unwrap(), before);

    for outcome in [Outcome::Pass, Outcome::Fail, Outcome::Skip] {
        let name = format!("Review{outcome:?}");
        let pin = store.put_draft(sample(&name, "1"), 1).await.unwrap();
        sign(&store, &pin, "reviewer@team", outcome).await.unwrap();
        let before = store.get(&pin.key).await.unwrap();
        let mut request = sample(&name, "1");
        request.if_draft_digest = Some("0".repeat(64));
        let expected = if outcome == Outcome::Pass {
            ErrorCode::StateConflict
        } else {
            ErrorCode::PinMismatch
        };
        assert_eq!(
            store.put_draft(request.clone(), 1).await.unwrap_err().code,
            expected
        );
        assert_eq!(store.get(&pin.key).await.unwrap(), before);
        request.if_draft_digest = Some(pin.digest.clone());
        assert_eq!(
            store.put_draft(request.clone(), 1).await.unwrap_err().code,
            ErrorCode::StateConflict
        );
        assert_eq!(store.get(&pin.key).await.unwrap(), before);
        request.if_draft_digest = None;
        store.put_draft(request, 1).await.unwrap();
        let after = store.get(&pin.key).await.unwrap();
        assert_eq!(after.state, TypeState::Draft);
        assert!(after.sign_offs.is_empty());
    }
    let locked = ready(&store, sample("LockedGuard", "1")).await;
    let mut request = sample("LockedGuard", "1");
    request.if_draft_digest = Some(locked.pin.digest.clone());
    assert_eq!(
        store.put_draft(request, 1).await.unwrap_err().code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&locked.pin.key).await.unwrap(), locked);
    let released = advance(&store, Action::Release, &locked)
        .await
        .unwrap()
        .remove(0);
    let mut request = sample("LockedGuard", "1");
    request.if_draft_digest = Some(released.pin.digest.clone());
    assert_eq!(
        store.put_draft(request, 1).await.unwrap_err().code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&released.pin.key).await.unwrap(), released);
}

fn decision(current: &StoredType, action: RejectionAction) -> RejectRequest {
    RejectRequest {
        target: group(Action::Lock, current).selection.remove(0),
        action,
        reason: "revise the definition".into(),
    }
}

async fn decide(
    store: &trus_store_sqlite::Store,
    current: &StoredType,
    action: RejectionAction,
) -> Result<StoredType, Fault> {
    store
        .decide_rejection(
            decision(current, action),
            Actor {
                name: "approver".into(),
            },
            20,
        )
        .await
}

#[tokio::test]
async fn decisions_require_current_pin_state_and_token() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("decisions.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let input = sample("Decisions", "1");
    let pin = store.put_draft(input, 1).await.unwrap();
    let mut dependent = sample("UsesDecisions", "1");
    dependent.definition.references.push(pin.key.clone());
    let dependent_pin = store.put_draft(dependent, 1).await.unwrap();
    let draft = store.get(&pin.key).await.unwrap();
    assert_eq!(
        decide(&store, &draft, RejectionAction::Reject)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    sign(&store, &pin, "author@team", Outcome::Pass)
        .await
        .unwrap();
    let proposed = store.get(&pin.key).await.unwrap();

    let mut wrong = proposed.clone();
    wrong.pin.key.name = "absent".into();
    assert_eq!(
        decide(&store, &wrong, RejectionAction::Reject)
            .await
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
    wrong.pin = proposed.pin.clone();
    wrong.pin.digest = "f".repeat(64);
    assert_eq!(
        decide(&store, &wrong, RejectionAction::Reject)
            .await
            .unwrap_err()
            .code,
        ErrorCode::PinMismatch
    );
    wrong.pin = proposed.pin.clone();
    wrong.review_token = "f".repeat(64);
    assert_eq!(
        decide(&store, &wrong, RejectionAction::Reject)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&pin.key).await.unwrap(), proposed);

    let locked = advance(&store, Action::Lock, &proposed)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(
        decide(&store, &locked, RejectionAction::Reject)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&pin.key).await.unwrap(), locked);
    let proposed = advance(&store, Action::Unlock, &locked)
        .await
        .unwrap()
        .remove(0);

    let rejected = decide(&store, &proposed, RejectionAction::Reject)
        .await
        .unwrap();
    assert_eq!(rejected.state, TypeState::Draft);
    assert_eq!(rejected.used_by, vec![dependent_pin]);
    assert_eq!(rejected.used_by, store.get(&pin.key).await.unwrap().used_by);
    assert_eq!(rejected.sign_offs, proposed.sign_offs);
    assert_eq!(
        advance(&store, Action::Lock, &proposed)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(
        decide(&store, &rejected, RejectionAction::Reject)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&pin.key).await.unwrap(), rejected);

    let listed = store
        .list(None)
        .await
        .unwrap()
        .into_iter()
        .find(|row| row.pin == pin)
        .unwrap();
    assert_eq!(listed.state, TypeState::Draft);
    let reason = listed.current_rejection.unwrap();
    assert_eq!(reason.pin, pin);
    assert_eq!(
        reason.author,
        DiscussionAuthor {
            name: "approver".into(),
            attribution: AuthorAttribution::Session
        }
    );
    assert_eq!(reason.text, "revise the definition");
    assert_eq!(reason.kind, DiscussionKind::Rejected);

    let withdrawn = decide(&store, &rejected, RejectionAction::Withdraw)
        .await
        .unwrap();
    assert_eq!(withdrawn.state, TypeState::Draft);
    assert_eq!(withdrawn.sign_offs, proposed.sign_offs);
    assert_eq!(withdrawn.discussion[0], reason);
    assert_eq!(withdrawn.discussion[1].kind, DiscussionKind::Withdrawal);
    assert!(
        store
            .list(None)
            .await
            .unwrap()
            .into_iter()
            .find(|row| row.pin == pin)
            .unwrap()
            .current_rejection
            .is_none()
    );
    assert_eq!(
        decide(&store, &withdrawn, RejectionAction::Withdraw)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&pin.key).await.unwrap(), withdrawn);

    sign(&store, &pin, "author@team", Outcome::Pass)
        .await
        .unwrap();
    let reviewed_again = store.get(&pin.key).await.unwrap();
    assert_eq!(reviewed_again.state, TypeState::Proposed);
    assert_eq!(
        advance(&store, Action::Lock, &proposed)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&pin.key).await.unwrap(), reviewed_again);
    let rejected_again = decide(&store, &reviewed_again, RejectionAction::Reject)
        .await
        .unwrap();
    assert_eq!(
        decide(&store, &rejected, RejectionAction::Withdraw)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(store.get(&pin.key).await.unwrap(), rejected_again);
}

#[tokio::test]
async fn rejection_survives_drop_and_only_allows_corrected_adds() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("corrections.db"),
    ))
    .await
    .unwrap();
    for (name, guarded) in [("Ordinary", false), ("Guarded", true)] {
        let input = sample(name, "1");
        let pin = store.put_draft(input.clone(), 1).await.unwrap();
        let author = DiscussionAuthor {
            name: "agent@team".into(),
            attribution: AuthorAttribution::Submitted,
        };
        store
            .append_comment(pin.clone(), "draft note".into(), author.clone(), 1)
            .await
            .unwrap();
        sign(&store, &pin, "author@team", Outcome::Pass)
            .await
            .unwrap();
        let proposed = store.get(&pin.key).await.unwrap();
        store
            .append_comment(pin.clone(), "proposed note".into(), author.clone(), 2)
            .await
            .unwrap();
        let rejected = decide(&store, &proposed, RejectionAction::Reject)
            .await
            .unwrap();
        let mut request = input.clone();
        request.if_draft_digest = guarded.then(|| pin.digest.clone());
        let fault = store.put_draft(request.clone(), 1).await.unwrap_err();
        assert_eq!(fault.code, ErrorCode::StateConflict);
        assert_eq!(fault.message, "pin is rejected");
        assert_eq!(
            sign(&store, &pin, "author@team", Outcome::Pass)
                .await
                .unwrap_err(),
            fault
        );
        assert_eq!(store.get(&pin.key).await.unwrap(), rejected);

        let mut stale_identical = request.clone();
        stale_identical.if_draft_digest = Some("f".repeat(64));
        assert_eq!(
            store.put_draft(stale_identical, 1).await.unwrap_err().code,
            ErrorCode::PinMismatch
        );
        assert_eq!(store.get(&pin.key).await.unwrap(), rejected);

        request.definition.model = "corrected".into();
        request.schema_match.model_hash = sha256_hex(b"corrected");
        let mut stale = request.clone();
        stale.if_draft_digest = Some("f".repeat(64));
        assert_eq!(
            store.put_draft(stale, 1).await.unwrap_err().code,
            ErrorCode::PinMismatch
        );
        assert_eq!(store.get(&pin.key).await.unwrap(), rejected);
        let corrected = store.put_draft(request, 1).await.unwrap();
        let current = store.get(&pin.key).await.unwrap();
        assert_eq!(current.pin, corrected);
        assert!(current.sign_offs.is_empty());
        assert_eq!(current.discussion, rejected.discussion);
        assert!(
            store
                .list(None)
                .await
                .unwrap()
                .iter()
                .find(|item| item.pin == corrected)
                .unwrap()
                .current_rejection
                .is_none()
        );
        assert_eq!(
            store
                .append_comment(pin.clone(), "stale".into(), author.clone(), 3)
                .await
                .unwrap_err()
                .code,
            ErrorCode::PinMismatch
        );
        sign(&store, &corrected, "author@team", Outcome::Pass)
            .await
            .unwrap();
        let proposed = store.get(&pin.key).await.unwrap();
        let locked = advance(&store, Action::Lock, &proposed)
            .await
            .unwrap()
            .remove(0);
        store
            .append_comment(corrected.clone(), "locked note".into(), author.clone(), 4)
            .await
            .unwrap();
        let commented = store.get(&pin.key).await.unwrap();
        assert_eq!(locked.review_token, commented.review_token);
        assert_eq!(
            commented
                .discussion
                .iter()
                .map(|entry| entry.sequence)
                .collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        assert_eq!(commented.discussion[3].pin, corrected);
        advance(&store, Action::Unlock, &commented).await.unwrap();

        store.drop_unlocked(&pin.key, 1, None).await.unwrap();
        assert_eq!(
            store.get(&pin.key).await.unwrap_err().code,
            ErrorCode::NotFound
        );
        assert_eq!(
            store
                .append_comment(pin.clone(), "absent".into(), author, 5)
                .await
                .unwrap_err()
                .code,
            ErrorCode::NotFound
        );
        assert_eq!(store.put_draft(input, 1).await.unwrap(), pin);
        let readded = store.get(&pin.key).await.unwrap();
        assert_eq!(readded.discussion, commented.discussion);
        assert_eq!(
            sign(&store, &pin, "author@team", Outcome::Pass)
                .await
                .unwrap_err(),
            fault
        );
        assert_eq!(store.get(&pin.key).await.unwrap(), readded);
    }
}

#[tokio::test]
async fn proposed_reports_follow_the_exact_pin_lifecycle() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("proposed.db"),
    ))
    .await
    .unwrap();
    let input = sample("ProposedReport", "1");
    let pin = store.put_draft(input.clone(), 1).await.unwrap();
    let draft = store.get(&pin.key).await.unwrap();
    assert_eq!(
        store
            .record_evidence(report(&draft, Outcome::Pass), 1)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    sign(&store, &pin, "author@team", Outcome::Pass)
        .await
        .unwrap();
    let proposed = store.get(&pin.key).await.unwrap();
    let original_signs = proposed.sign_offs.clone();
    let mut wrong = report(&proposed, Outcome::Pass);
    wrong.pin.digest = "f".repeat(64);
    assert_eq!(
        store.record_evidence(wrong, 2).await.unwrap_err().code,
        ErrorCode::PinMismatch
    );
    let mut locked_manifest = report(&proposed, Outcome::Pass);
    locked_manifest.lock_id = Some("old-lock".into());
    assert_eq!(
        store
            .record_evidence(locked_manifest.clone(), 2)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    assert_eq!(
        store
            .record_evidence(qa(&proposed, "qa@team", Outcome::Pass), 2)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    for outcome in [Outcome::Pass, Outcome::Skip, Outcome::Fail] {
        store
            .record_evidence(report(&proposed, outcome), 3)
            .await
            .unwrap();
    }
    let with_report = store.get(&pin.key).await.unwrap();
    assert_eq!(with_report.reports[0].outcome, Outcome::Fail);
    assert_eq!(with_report.sign_offs, original_signs);
    assert_eq!(
        advance(&store, Action::Lock, &proposed)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    let locked = advance(&store, Action::Lock, &with_report)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(locked.reports, with_report.reports);
    assert_eq!(locked.sign_offs, original_signs);
    store
        .record_evidence(qa(&locked, "qa@team", Outcome::Pass), 4)
        .await
        .unwrap();
    let failed = store.get(&pin.key).await.unwrap();
    assert_eq!(
        advance(&store, Action::Release, &failed)
            .await
            .unwrap_err()
            .code,
        ErrorCode::EvidenceRequired
    );
    let unlocked = advance(&store, Action::Unlock, &failed)
        .await
        .unwrap()
        .remove(0);
    assert!(unlocked.reports.is_empty());
    assert_eq!(unlocked.sign_offs, original_signs);
    assert_eq!(
        store
            .record_evidence(report(&locked, Outcome::Pass), 5)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    store
        .record_evidence(report(&unlocked, Outcome::Pass), 6)
        .await
        .unwrap();
    let proposed_again = store.get(&pin.key).await.unwrap();
    let rejected = decide(&store, &proposed_again, RejectionAction::Reject)
        .await
        .unwrap();
    assert!(rejected.reports.is_empty());
    assert_eq!(
        store
            .record_evidence(report(&rejected, Outcome::Pass), 7)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
    let withdrawn = decide(&store, &rejected, RejectionAction::Withdraw)
        .await
        .unwrap();
    assert!(withdrawn.reports.is_empty());
    sign(&store, &pin, "author@team", Outcome::Pass)
        .await
        .unwrap();
    let proposed_again = store.get(&pin.key).await.unwrap();
    store
        .record_evidence(report(&proposed_again, Outcome::Pass), 8)
        .await
        .unwrap();
    store.put_draft(input, 1).await.unwrap();
    let replaced = store.get(&pin.key).await.unwrap();
    assert_eq!(replaced.state, TypeState::Draft);
    assert!(replaced.reports.is_empty());
    sign(&store, &pin, "author@team", Outcome::Pass)
        .await
        .unwrap();
    let proposed = store.get(&pin.key).await.unwrap();
    store
        .record_evidence(report(&proposed, Outcome::Pass), 9)
        .await
        .unwrap();
    let locked = advance(&store, Action::Lock, &store.get(&pin.key).await.unwrap())
        .await
        .unwrap()
        .remove(0);
    store
        .record_evidence(qa(&locked, "qa@team", Outcome::Pass), 10)
        .await
        .unwrap();
    let released = advance(&store, Action::Release, &store.get(&pin.key).await.unwrap())
        .await
        .unwrap()
        .remove(0);
    assert_eq!(
        store
            .record_evidence(report(&released, Outcome::Pass), 11)
            .await
            .unwrap_err()
            .code,
        ErrorCode::StateConflict
    );
}

#[tokio::test]
async fn activity_records_committed_writes_and_pages_by_numeric_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("activity.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let mut pins = Vec::new();
    for index in 0..12 {
        let mut input = sample(&format!("Item{index}"), "1");
        input.submitted_actor = Some("author@team".into());
        pins.push(store.put_draft(input, 7).await.unwrap());
    }
    let first = store
        .activity_page(ActivityQuery::new(None, Some(3)).unwrap())
        .await
        .unwrap();
    assert_eq!(
        first
            .events
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["12", "11", "10"]
    );
    assert_eq!(first.next_before.as_deref(), Some("10"));
    let plan: String = Connection::open(&path).unwrap().query_row("EXPLAIN QUERY PLAN SELECT sequence, data FROM contract_activity WHERE sequence < 10 ORDER BY sequence DESC LIMIT 3", [], |row| row.get(3)).unwrap();
    assert!(plan.contains("INTEGER PRIMARY KEY"), "{plan}");
    assert_eq!(first.events[0].actor.as_ref().unwrap().name, "author@team");
    assert_eq!(
        first.events[0].actor.as_ref().unwrap().attribution,
        AuthorAttribution::Submitted
    );
    assert_eq!(first.events[0].action, ActivityAction::Add);
    assert!(first.events[0].targets[0].available);
    let (later, another) = tokio::join!(
        store.put_draft(sample("Later", "1"), 7),
        store.put_draft(sample("Another", "1"), 7),
    );
    later.unwrap();
    another.unwrap();
    let newest = store
        .activity_page(ActivityQuery::new(None, Some(2)).unwrap())
        .await
        .unwrap();
    assert_eq!(
        newest
            .events
            .iter()
            .map(|event| event.id.as_str())
            .collect::<Vec<_>>(),
        ["14", "13"]
    );
    assert_eq!(
        newest
            .events
            .iter()
            .map(|event| event.targets[0].key.name.as_str())
            .collect::<std::collections::BTreeSet<_>>(),
        ["Later", "Another"].into_iter().collect()
    );
    let second = store
        .activity_page(ActivityQuery::new(first.next_before.as_deref(), Some(3)).unwrap())
        .await
        .unwrap();
    assert_eq!(
        second
            .events
            .iter()
            .map(|e| e.id.as_str())
            .collect::<Vec<_>>(),
        ["9", "8", "7"]
    );
    assert_eq!(
        store
            .activity_page(ActivityQuery::new(Some("1"), Some(5)).unwrap())
            .await
            .unwrap()
            .events
            .len(),
        0
    );
    for invalid in ["0", "-1", "18446744073709551616", "x"] {
        assert!(ActivityQuery::new(Some(invalid), None).is_err());
    }
    let mut replacement = sample("Item1", "1");
    replacement.definition.model = "updated model".into();
    replacement.schema_match.model_hash = sha256_hex(b"updated model");
    let updated = store.put_draft(replacement, 8).await.unwrap();
    assert_ne!(updated.digest, pins[1].digest);
    store.drop_unlocked(&pins[0].key, 8, None).await.unwrap();
    let all = store
        .activity_page(ActivityQuery::new(None, None).unwrap())
        .await
        .unwrap();
    let added = all.events.iter().find(|e| e.id == "1").unwrap();
    assert!(!added.targets[0].available);
    assert!(
        !all.events
            .iter()
            .find(|event| event.id == "2")
            .unwrap()
            .targets[0]
            .available
    );
    assert!(
        all.events
            .iter()
            .find(|event| event.action == ActivityAction::Replace)
            .unwrap()
            .targets[0]
            .available
    );
    let dropped = &all.events[0];
    assert_eq!(dropped.action, ActivityAction::Drop);
    assert_eq!(
        dropped.targets[0].digest.as_deref(),
        Some(pins[0].digest.as_str())
    );
    assert!(!dropped.targets[0].available);
    assert!(dropped.actor.is_none());
    let db = Connection::open(path).unwrap();
    assert!(db.execute("DELETE FROM contract_activity", []).is_err());
    assert!(
        db.execute(
            "UPDATE contract_activity SET data='{}' WHERE sequence=1",
            []
        )
        .is_err()
    );
    assert!(
        db.execute(
            "INSERT OR REPLACE INTO contract_activity(sequence,data) VALUES (1,'{}')",
            []
        )
        .is_err()
    );
}

#[tokio::test]
async fn activity_records_mutations_attribution_and_atomic_failures() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mutations.db");
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let mut input = sample("ActivityA", "1");
    input.submitted_actor = Some("agent@team".into());
    let a = store.put_draft(input.clone(), 1).await.unwrap();
    input.submitted_actor = None;
    store.put_draft(input, 2).await.unwrap();
    sign(&store, &a, "first@team", Outcome::Fail).await.unwrap();
    sign(&store, &a, "first@team", Outcome::Pass).await.unwrap();
    store
        .append_comment(
            a.clone(),
            "private text".into(),
            DiscussionAuthor {
                name: "human".into(),
                attribution: AuthorAttribution::Session,
            },
            11,
        )
        .await
        .unwrap();
    let proposed = store.get(&a.key).await.unwrap();
    let mut submitted_report = report(&proposed, Outcome::Fail);
    submitted_report.submitted_actor = Some("runner@team".into());
    store.record_evidence(submitted_report, 12).await.unwrap();
    let current = store.get(&a.key).await.unwrap();
    let rejected = decide(&store, &current, RejectionAction::Reject)
        .await
        .unwrap();
    decide(&store, &rejected, RejectionAction::Withdraw)
        .await
        .unwrap();
    sign(&store, &a, "first@team", Outcome::Pass).await.unwrap();
    let current = store.get(&a.key).await.unwrap();
    store
        .record_evidence(report(&current, Outcome::Pass), 13)
        .await
        .unwrap();
    let b = store.put_draft(sample("ActivityB", "1"), 14).await.unwrap();
    sign(&store, &b, "second@team", Outcome::Pass)
        .await
        .unwrap();
    let current_a = store.get(&a.key).await.unwrap();
    let current_b = store.get(&b.key).await.unwrap();
    let selection = [current_b.clone(), current_a.clone()]
        .iter()
        .map(|row| ReviewedType {
            pin: row.pin.clone(),
            review_token: row.review_token.clone(),
        })
        .collect();
    let locked = store
        .transition(TransitionRequest {
            group: GroupRequest {
                action: Action::Lock,
                selection,
            },
            actor: Actor {
                name: "approver".into(),
            },
            at: 15,
        })
        .await
        .unwrap();
    let row_a = locked.iter().find(|row| row.pin == a).unwrap();
    store
        .record_evidence(qa(row_a, "qa@team", Outcome::Pass), 16)
        .await
        .unwrap();
    let ready_a = store.get(&a.key).await.unwrap();
    advance(&store, Action::Release, &ready_a).await.unwrap();
    let row_b = store.get(&b.key).await.unwrap();
    advance(&store, Action::Unlock, &row_b).await.unwrap();
    store
        .drop_unlocked(&b.key, 17, Some("dropper@team"))
        .await
        .unwrap();
    let page = store
        .activity_page(ActivityQuery::new(None, Some(100)).unwrap())
        .await
        .unwrap();
    let actions: Vec<_> = page.events.iter().map(|event| &event.action).collect();
    assert_eq!(
        actions,
        vec![
            &ActivityAction::Drop,
            &ActivityAction::Unlock,
            &ActivityAction::Release,
            &ActivityAction::Qa,
            &ActivityAction::Lock,
            &ActivityAction::Propose,
            &ActivityAction::Add,
            &ActivityAction::Report,
            &ActivityAction::Propose,
            &ActivityAction::Withdraw,
            &ActivityAction::Reject,
            &ActivityAction::Report,
            &ActivityAction::Comment,
            &ActivityAction::Propose,
            &ActivityAction::FirstReview,
            &ActivityAction::Replace,
            &ActivityAction::Add
        ]
    );
    let lock = page
        .events
        .iter()
        .find(|event| event.action == ActivityAction::Lock)
        .unwrap();
    assert_eq!(
        lock.targets
            .iter()
            .map(|target| &target.key)
            .collect::<Vec<_>>(),
        [&b.key, &a.key]
    );
    assert_eq!(
        lock.actor.as_ref().unwrap().attribution,
        AuthorAttribution::Session
    );
    let failed_report = page
        .events
        .iter()
        .find(|event| {
            event.action == ActivityAction::Report && event.outcome == Some(Outcome::Fail)
        })
        .unwrap();
    assert_eq!(failed_report.actor.as_ref().unwrap().name, "runner@team");
    assert_eq!(failed_report.repository.as_deref(), Some("repo"));
    assert!(
        !serde_json::to_string(&page)
            .unwrap()
            .contains("private text")
    );
    let first_review = page
        .events
        .iter()
        .find(|event| event.action == ActivityAction::FirstReview)
        .unwrap();
    assert_eq!(first_review.outcome, Some(Outcome::Fail));
    assert_eq!(first_review.actor.as_ref().unwrap().name, "first@team");
    assert_eq!(page.events.iter().filter(|event| event.action == ActivityAction::Propose && event.targets[0].key == a.key).count(), 2);
    let qa_event = page
        .events
        .iter()
        .find(|event| event.action == ActivityAction::Qa)
        .unwrap();
    assert_eq!(qa_event.actor.as_ref().unwrap().name, "qa@team");
    assert_eq!(qa_event.outcome, Some(Outcome::Pass));
    let count = page.events.len();
    assert!(store.drop_unlocked(&a.key, 18, None).await.is_err());
    assert_eq!(
        store
            .activity_page(ActivityQuery::new(None, None).unwrap())
            .await
            .unwrap()
            .events
            .len(),
        count
    );
    let db = Connection::open(path).unwrap();
    db.execute_batch("CREATE TRIGGER fail_activity BEFORE INSERT ON contract_activity BEGIN SELECT RAISE(ABORT, 'controlled failure'); END;").unwrap();
    let failed = sample("RolledBack", "1");
    assert!(store.put_draft(failed.clone(), 19).await.is_err());
    assert_eq!(
        store.get(&failed.key).await.unwrap_err().code,
        ErrorCode::NotFound
    );
    assert_eq!(
        store
            .activity_page(ActivityQuery::new(None, None).unwrap())
            .await
            .unwrap()
            .events
            .len(),
        count
    );
}

#[tokio::test]
async fn upgrade_starts_empty_activity_and_records_existing_type_changes() {
    use sqlx::Connection as _;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("upgrade.db");
    let old = dir.path().join("old");
    std::fs::create_dir(&old).unwrap();
    for name in [
        "0001_widgets.sql",
        "0002_contracts.sql",
        "0003_contract_identity.sql",
        "0004_discussion.sql",
    ] {
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("migrations")
                .join(name),
            old.join(name),
        )
        .unwrap();
    }
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let mut conn = sqlx::SqliteConnection::connect_with(&options)
        .await
        .unwrap();
    sqlx::migrate::Migrator::new(old.as_path())
        .await
        .unwrap()
        .run_direct(None, &mut conn, false)
        .await
        .unwrap();
    conn.close().await.unwrap();
    let input = sample("Existing", "1");
    let pin = Pin {
        key: input.key.clone(),
        digest: digest(&input.key, &input.definition),
    };
    let author = DiscussionAuthor {
        name: "old@team".into(),
        attribution: AuthorAttribution::Submitted,
    };
    let entry = DiscussionEntry {
        sequence: 1,
        pin: pin.clone(),
        kind: DiscussionKind::Comment,
        author,
        text: "before upgrade".into(),
        at: 7,
    };
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO contract_types VALUES (?1,?2,'proposed',?3,?4,?5,'','','')",
        params![
            pin.key.name,
            pin.key.version,
            pin.digest,
            canonical_definition(&input.definition),
            serde_json::to_string(&input.schema_match).unwrap()
        ],
    )
    .unwrap();
    db.execute(
        "INSERT INTO history VALUES (?1,?2,'0',?3)",
        params![
            pin.key.name,
            pin.key.version,
            r#"{"action":"propose","actor":"old@team","at":6}"#
        ],
    )
    .unwrap();
    db.execute(
        "INSERT INTO discussion VALUES (?1,?2,'1',?3)",
        params![
            pin.key.name,
            pin.key.version,
            serde_json::to_string(&entry).unwrap()
        ],
    )
    .unwrap();
    drop(db);
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
        .await
        .unwrap();
    let restored = store.get(&pin.key).await.unwrap();
    assert_eq!(restored.pin, pin);
    assert_eq!(restored.history.len(), 1);
    assert_eq!(restored.discussion, vec![entry]);
    assert!(
        store
            .activity_page(ActivityQuery::new(None, None).unwrap())
            .await
            .unwrap()
            .events
            .is_empty()
    );
    let author = DiscussionAuthor {
        name: "new@team".into(),
        attribution: AuthorAttribution::Submitted,
    };
    store
        .append_comment(pin.clone(), "after upgrade".into(), author.clone(), 8)
        .await
        .unwrap();
    let events = store
        .activity_page(ActivityQuery::new(None, None).unwrap())
        .await
        .unwrap()
        .events;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].action, ActivityAction::Comment);
    assert_eq!(events[0].at, 8);
    assert_eq!(events[0].actor.as_ref(), Some(&author));
    assert_eq!(
        events[0].targets[0].digest.as_deref(),
        Some(pin.digest.as_str())
    );
    assert!(events[0].targets[0].available);
}

#[tokio::test]
async fn activity_uses_submitted_identity_from_each_request() {
    let dir = tempfile::tempdir().unwrap();
    let store = trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(
        dir.path().join("claims.db"),
    ))
    .await
    .unwrap();
    let mut input = sample("Claim", "1");
    input.submitted_actor = Some("actual@team".into());
    let pin = store.put_draft(input, 1).await.unwrap();
    sign(&store, &pin, "reviewer@team", Outcome::Pass)
        .await
        .unwrap();
    let proposed = store.get(&pin.key).await.unwrap();
    let mut evidence = report(&proposed, Outcome::Pass);
    evidence.submitted_actor = Some("runner@team".into());
    store.record_evidence(evidence, 2).await.unwrap();
    let events = store
        .activity_page(ActivityQuery::new(None, None).unwrap())
        .await
        .unwrap()
        .events;
    assert_eq!(events[0].actor.as_ref().unwrap().name, "runner@team");
    assert_eq!(events[2].actor.as_ref().unwrap().name, "actual@team");
}
