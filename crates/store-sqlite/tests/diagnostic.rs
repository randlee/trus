use rusqlite::Connection;
use schema::contract::*;

#[test]
fn unexpected_storage_error_keeps_internal_cause_and_public_fault_generic() {
    use std::sync::{Arc, Mutex};
    use tracing::{
        Event, Id, Metadata, Subscriber,
        field::{Field, Visit},
        span::{Attributes, Record},
    };
    #[derive(Clone)]
    struct Capture(Arc<Mutex<Vec<String>>>);
    struct Fields(String);
    impl Visit for Fields {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            self.0.push_str(&format!("{}={value:?} ", field.name()));
        }
    }
    impl Subscriber for Capture {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }
        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, event: &Event<'_>) {
            let mut fields = Fields(String::new());
            event.record(&mut fields);
            self.0.lock().unwrap().push(fields.0);
        }
        fn enter(&self, _: &Id) {}
        fn exit(&self, _: &Id) {}
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("trus.db");
    let store = runtime.block_on(async {
        trus_store_sqlite::open(&trus_store_sqlite::OpenConfig::sqlite(&path))
            .await
            .unwrap()
    });
    let db = Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO contract_types VALUES ('A','1','draft','pin','{}','{}','','','')",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO history VALUES ('A','1','corrupt','{}')", [])
        .unwrap();
    let captured = Arc::new(Mutex::new(Vec::<String>::new()));
    tracing::subscriber::with_default(Capture(captured.clone()), || {
        runtime.block_on(async {
            let missing = store
                .get(&TypeKey {
                    name: "missing".into(),
                    version: "1".into(),
                })
                .await
                .unwrap_err();
            assert_eq!(
                (missing.code, missing.message.as_str()),
                (ErrorCode::NotFound, "type not found")
            );
            assert!(captured.lock().unwrap().is_empty());
            let failure = store.list(None).await.unwrap_err();
            assert_eq!(
                (failure.code, failure.message.as_str()),
                (ErrorCode::Unavailable, "storage unavailable")
            );
            assert!(!failure.message.contains("invalid stored number"));
            let events = captured.lock().unwrap();
            assert!(
                events
                    .iter()
                    .any(|entry| entry.contains("Correct the row description")),
                "events: {events:?}"
            );
            assert!(
                events.iter().any(|entry| entry.contains("STO.INVALID")),
                "events: {events:?}"
            );
            assert_eq!(
                events
                    .iter()
                    .filter(|entry| entry.contains("invalid stored number"))
                    .count(),
                1,
                "events: {events:?}"
            );
        });
    });
}
