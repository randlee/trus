# Wave 2 design

Wave 2 makes the first ten definitions usable. Beads reuse Wave 1 interfaces and share one operation path across the CLI and wheel.

## Application operations

REQ-TRS-0003, REQ-TRS-0004 and REQ-TRS-0005, ADR-TRS-0001 and ADR-TRS-0002, ANC-005, ANC-008, ANC-010 and ANC-015. Owner `crates/service/`.

```rust
pub enum OriginalInput { Sample(String), Json(Vec<u8>) }
pub enum ExportKind { Schema, Samples, Layout }
pub enum CoreOperation {
    Add(ContractEdit), Show(String), Export(ExportRequest),
    Check(CheckRequest), Rules, Release(ReviewedCandidate), Drop,
}
pub struct CheckRequest {
    pub type_name: String,
    pub original: OriginalInput,
    pub consumer_json: Vec<u8>,
}
pub struct ReviewedCandidate { pub version: u64, pub reviewed_digest: String }
pub trait ModelPort {
    fn schema(&self, source: &str) -> Result<Vec<u8>, ModelError>;
    fn write(&self, source: &str, original: &[u8]) -> Result<Vec<u8>, ModelError>;
    fn check(&self, source: &str, original: &[u8], consumer: &[u8]) -> Result<(), ModelError>;
    fn accepts(&self, source: &str, sample: &[u8]) -> Result<bool, ModelError>;
}
pub async fn run_core(
    project: &ProjectSession, model: &dyn ModelPort, operation: CoreOperation,
) -> Result<CoreResult, CoreError>;
```

Use API value variants for operation results and stable error codes. A consumer session is read-only and verifies the configured released version and recomputed content digest before a released read or model invocation. A project owner session may create the first candidate without a released pin. If it reads a published parent, verify that release before using it. Only choose the owner session for authoring and release commands, with filesystem write access limited to the trusted publishing workspace. A named sample resolves within the requested type; a file becomes original bytes before entry. Reject invalid sample labels and reduce rules to a fixed named set with explicit exceptions. Report violations per type/member in stable order. Compare prior sample behavior before release; every release requires Rand's explicit approval. A documented trusted owner-only publishing boundary and explicit confirmation identify the approved version and digest. Compatibility changes require evidence presented to Rand before he approves. Abort promotion if current content differs. Prove that a brand-new project can reach its first candidate, and that a compatible candidate still cannot release without approval. A model port executes schema, canonical writing, check and sample validation, with no transport types in domain or store. The application path may run store-only read operations without launching Python.

## CLI and wheel

REQ-TRS-0003 and REQ-TRS-0005, ADR-TRS-0002, ANC-005, ANC-010 and ANC-015. CLI owns `crates/cli/`. Wheel owns `crates/wheel/`, top-level Python packaging and wheel parity tests.

```text
trus check <type> (--sample <name> | --input <path>) < consumer-output.json
```

Use an absolute interpreter selected from project configuration, or explicitly for one invocation. Supply released model source to the installed private module adapter only after the service verifies the pin. Emit a stable missing-interpreter or missing-module error when a model-dependent operation needs Python. Leave scratch commands out. The named sample and file are mutually exclusive. Keep the core check single-value with the approved syntax. Record a separate batch-interface decision before freezing the public CLI, with any batch work outside this first cut until settled. Do not accept a scratch JSON envelope from stdin as the public interface.

The wheel binds the shared Rust application and supplies the same Python model implementation in-process. Validate parity on an installed artifact using the same fixed success and error fixtures. No new daemon/MCP operations are in this core cut.

CLI: adapt only the isolated interpreter launch and startup-error mapping from `e29421332c8a7c2526504b6ed469e7f8e41b871f`, `crates/cli/src/main.rs`. Wheel: adapt the PyO3 binding pattern from `4f00d08398a26aab3e87f6684ab2448f6610c039`, `crates/entrypoint-fixture/{Cargo.toml,pyproject.toml,src/lib.rs}`. Apply approved slices in the wave worktree, replacing the fixture bindings with the core operation. Leave behind `fixture-*` commands, the scratch envelope and the `Ok(_) => panic!` edits in both generated widget tests.

## Synthetic pilot

REQ-TRS-0001 and REQ-TRS-0006, ANC-003, ANC-004 and ANC-013. Own `fixtures/pilot/`. Ship ten synthetic definitions and samples specified in the [pilot coverage map](intake.md#synthetic-pilot-coverage). Each data file identifies one type and its fixtures; a named manifest enumerates the input order. After service::run_core is available, load them through its owner path and confirm every positive and negative sample label. Published SQLite is the runtime contract source. The fixture recipe is used to establish the synthetic initial release and prove data-driven addition, with no code from private sources.
