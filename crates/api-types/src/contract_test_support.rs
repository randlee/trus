//! Deterministic application port double for the daemon's contract tests.

use std::sync::{Arc, Mutex};

use crate::contract::{Actor, ContractApplication, Fault, Json, TrusRequest};

/// Arguments recorded by the fake application.
pub type ApplicationCall = (TrusRequest, Option<Actor>);

/// Returns a preset result and shares the call log across clones.
#[derive(Clone)]
pub struct FakeContractApplication {
    result: Result<Json, Fault>,
    calls: Arc<Mutex<Vec<ApplicationCall>>>,
}

impl FakeContractApplication {
    pub fn new(result: Result<Json, Fault>) -> Self {
        Self {
            result,
            calls: Arc::default(),
        }
    }

    pub fn calls(&self) -> Vec<ApplicationCall> {
        self.calls.lock().expect("recorded calls").clone()
    }
}

impl ContractApplication for FakeContractApplication {
    async fn handle(&self, request: TrusRequest, actor: Option<Actor>) -> Result<Json, Fault> {
        self.calls
            .lock()
            .expect("recorded calls")
            .push((request, actor));
        self.result.clone()
    }
}
