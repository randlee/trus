# Wave 2 design

Wave 2 makes the first ten definitions usable. Beads reuse Wave 1 interfaces and share one operation path across the CLI and wheel.

## Application operations

REQ-TRS-0003, REQ-TRS-0004, REQ-TRS-0005, REQ-TRS-0007, REQ-TRS-0008, REQ-TRS-0009 and REQ-TRS-0010. ADR-TRS-0001 and ADR-TRS-0002. ANC-001, ANC-003, ANC-004, ANC-005, ANC-008, ANC-010, ANC-012 and ANC-015. Owner `crates/service/`.

```rust
pub type TypeName = String;
pub enum ProjectSession {
    Consumer { database: std::path::PathBuf, version: u64, digest: String },
    Owner { database: std::path::PathBuf, parent_pin: Option<ReleasePin> },
}
pub struct ReleasePin { pub version: u64, pub digest: String }
pub struct ContractEdit { pub entry: ContractEntry, pub samples: Vec<ContractSample>, pub rules: Vec<RuleSpec> }
pub struct ExportRequest { pub what: ExportKind, pub type_name: Option<TypeName> }
pub struct RuleViolation { pub rule_id: String, pub type_name: TypeName, pub member: Option<String> }
pub enum CoreResult {
    Added, Entry(ContractEntry), Export(ExportResult), CheckPassed,
    Violations(Vec<RuleViolation>), ReleasePreview(ReleasePreview), Released(ContractVersion), Dropped,
}
pub enum ExportResult {
    Schemas(std::collections::BTreeMap<TypeName, serde_json::Value>),
    Samples(Vec<ContractSample>),
    Layouts(std::collections::BTreeMap<TypeName, Layout>),
}
pub enum CoreError {
    InvalidRequest, ConfigInvalid, TypeMissing, SampleMissing, CandidateMissing,
    CandidateConflict, PinMismatch, StalePin, RuleViolation, SampleLabelMismatch,
    OwnerApprovalRequired, Model(ModelError), Storage(ContractStoreError),
}
pub enum ModelError { InvalidInput, InvalidOutput, WireMismatch, Canonicalization, RuntimeUnavailable }
pub enum OriginalInput { Sample(String), Json(Vec<u8>) }
pub enum ExportKind { Schema, Samples, Layout }
pub enum CoreOperation {
    Add(ContractEdit), Show(String), Export(ExportRequest),
    Check(CheckRequest), Rules, PreviewRelease(u64), Release(ReviewedCandidate), Drop,
}
pub struct CheckRequest {
    pub type_name: String,
    pub original: OriginalInput,
    pub consumer_json: Vec<u8>,
}
pub struct ReviewedCandidate { pub version: u64, pub approved_digest: String }
pub struct CompatibilityChange { pub type_name: TypeName, pub sample_name: String, pub outcome: CompatibilityOutcome }
pub enum CompatibilityOutcome { NowRejected, CanonicalOutputChanged, TypeRemoved }
pub struct ReleasePreview {
    pub version: u64,
    pub digest: String,
    pub compatibility_changes: Vec<CompatibilityChange>,
    pub violations: Vec<RuleViolation>,
}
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

Use API value variants for operation results and stable error codes. A consumer session is read-only and verifies the configured released version and recomputed content digest before a released read or model invocation. A project owner session may create the first candidate without a released pin. If it reads a published parent, verify that release before using it. Use the owner session for authoring, release and explicit candidate inspection. Filesystem write access belongs to the trusted publishing workspace. Candidate inspection is read-only and follows the active candidate in that workspace; normal consumer show, export and rules keep their released pin. A named sample resolves within the requested type; a file becomes original bytes before entry. Reject invalid sample labels and reduce rules to a fixed named set with explicit exceptions. Report violations per type/member in stable order. Compare prior sample behavior before release; every release requires the project owner's explicit approval. In the trusted publishing workspace, `release --version <version>` is a read-only preview. It uses one candidate snapshot for its digest, rule violations and compatibility changes, ordered by type and sample. The preview reports the candidate digest even when it finds release blockers. The owner supplies the exact reviewed digest with `release --version <version> --approve <digest>`. For compatibility changes, present the evidence before the owner confirms. Rand is the owner for the synthetic pilot. Abort promotion if current content differs. Prove that a brand-new project can reach its first candidate, and that a compatible candidate still cannot release without approval. A model port executes schema, canonical writing, check and sample validation, with no transport types in domain or store. The application path may run store-only read operations without launching Python. Shared `trus-service` config resolves the project, database path, version and digest from repository `.sc/trus/<config>.toml` for both entry points, and keeps interpreter and transport details out of stored contract data.

Core rule IDs: `enum_text_format` (configured pattern over emitted text), `enum_text_unique` (a normalized input spelling maps to one member), `valid_sample_coverage` (every required member/value has a positive fixture), and `layout_fixed_width` (layout scalars belong to the defined fixed-width set). Each applies where its declared kind and parameters say it does. An exception is named type and optional member data.

External error codes match these stable names: `INPUT.INVALID`, `CONFIG.INVALID`, `TYPE.NOT_FOUND`, `SAMPLE.NOT_FOUND`, `CANDIDATE.NOT_FOUND`, `CANDIDATE.CONFLICT`, `PIN.MISMATCH`, `PIN.STALE`, `RULE.VIOLATION`, `SAMPLE.LABEL_MISMATCH`, `RELEASE.APPROVAL_REQUIRED`, `CHECK.INVALID_INPUT`, `CHECK.INVALID_OUTPUT`, `CHECK.WIRE_MISMATCH`, `CHECK.CANONICALIZATION`, `MODEL.RUNTIME_UNAVAILABLE`, `CLI.PYTHON_NOT_FOUND`, `CLI.PYTHON_MODULE_MISSING` and `STORE.ERROR`. The command adapter maps errors to a JSON code and a nonzero exit; the wheel exposes the same codes.

## CLI and wheel

REQ-TRS-0003, REQ-TRS-0005 and REQ-TRS-0010, ADR-TRS-0002, ANC-005, ANC-010 and ANC-015. CLI owns `crates/cli/`. Strut owns the wheel sprint: `crates/wheel/`, top-level Python packaging and wheel parity tests, plus Justfile for wheel tooling. Cargo.toml and Cargo.lock have a single active owner as work proceeds: service first, then CLI, then wheel, then cleanup. Each sprint leaves both files consistent before passing ownership forward.

```text
trus add <type> --definition <path>
trus show <type> [--candidate]
trus export (schema|samples|layout) [<type>] [--candidate]
trus check <type> (--sample <name> | --input <path>) < consumer-output.json
trus rules [--candidate]
trus release --version <version> [--approve <digest>]
trus drop
```

The `add` input is an owner proposal: one JSON definition file containing `kind`, UTF-8 `model` source as a string, `layout`, optional `enum_text`, `samples` as named records with validity and raw JSON text, and optional project `rules` as a list of rule specifications. The authoring path applies supplied rule rows by ID in the same candidate transaction before checking candidate rules. An omitted rule list preserves the existing project rules. The positional type is the authoritative entry key. Keep this command contract pending Rand's input-format decision.

Use an absolute interpreter selected from project configuration, or explicitly for one invocation. Supply released model source to the installed private adapter via `python -I -m trus.model` only after the service verifies the pin. Python isolation ignores PYTHONPATH, so the selected interpreter must have the wheel installed. Before wheel packaging, CLI tests may cover parsing, config and store-only operations, plus an explicitly missing interpreter or an isolated empty environment. Successful model execution and missing-module parity on an installed package belong to the wheel parity test. Emit a stable missing-interpreter or missing-module error when a model-dependent operation needs Python. Leave scratch commands out. The named sample and file are mutually exclusive. Keep the core check single-value with the approved syntax. Record a separate batch-interface decision before freezing the public CLI, with any batch work outside this first cut until settled. Do not accept a scratch JSON envelope from stdin as the public interface.

The wheel binds the shared Rust application and supplies the same Python model implementation in-process. Validate parity on an installed artifact using the same fixed success and error fixtures. No new daemon/MCP operations are in this core cut.

CLI: adapt only the isolated interpreter launch and startup-error mapping from `e29421332c8a7c2526504b6ed469e7f8e41b871f`, `crates/cli/src/main.rs`. Wheel: adapt the PyO3 binding pattern from `4f00d08398a26aab3e87f6684ab2448f6610c039`, `crates/entrypoint-fixture/{Cargo.toml,pyproject.toml,src/lib.rs}`. Apply approved slices in the wave worktree, replacing the fixture bindings with the core operation. Leave behind `fixture-*` commands, the scratch envelope and the `Ok(_) => panic!` edits in both generated widget tests.

## Synthetic pilot

REQ-TRS-0001, REQ-TRS-0006 and REQ-TRS-0007, ANC-003, ANC-004 and ANC-013. Own `fixtures/pilot/`. Ship ten synthetic definitions and samples specified in the [pilot coverage map](intake.md#synthetic-pilot-coverage). Each data file identifies one type and its fixtures; a named manifest enumerates the input order. After the CLI and wheel are available, load the pilot through the CLI authoring path and confirm both labels. The pilot owns `fixtures/pilot/verify.py` and accepts explicit CLI and model-interpreter paths. Build and install the wheel and run this from the repository root:

```sh
pilot_tmp="$(mktemp -d)"
cargo build -p trus-cli --bin trus
uv build --wheel --out-dir "$pilot_tmp/dist" python
uv venv --python 3.11.16 "$pilot_tmp/venv"
uv pip install --python "$pilot_tmp/venv/bin/python" "$pilot_tmp"/dist/trus-*.whl
"$pilot_tmp/venv/bin/python" fixtures/pilot/verify.py target/debug/trus "$pilot_tmp/venv/bin/python"
```

The verifier passes that absolute interpreter path to the CLI for model-dependent operations. The verifier creates an isolated temporary project and database, runs the supported commands and checks expected results. The C form of the optional `scan_setup` member is an owner proposal: an explicit fixed-width `has_band: u8` followed by an inline `band` slot, with 0 requiring zero-filled slot bytes and 1 carrying the value. JSON omission maps to 0. The layout records the discriminator, value slot and padding. Keep the final representation pending Rand's decision. Published SQLite is the runtime contract source. The fixture recipe is used to establish the synthetic initial release and prove data-driven addition, with no code from private sources.

## Retire the scaffold sample

REQ-TRS-0002, REQ-TRS-0005 and REQ-TRS-0010. ANC-010, ANC-011 and ANC-015.

After the CLI, wheel and pilot checks pass, Strut owns the final sequential cleanup. Remove widget-only definitions, store migration, CLI/daemon operations, UI sample and generated Widget-only snapshots. Keep the runtime, web shell and MCP plumbing. Verify that the separate contract database from Wave 1 still contains only the PRD application tables and any migration bookkeeping. Remove widget references in config/default.json, README.md and the API types boundary along with the sample code. No released contract predates the cut. The cleanup sprint holds exclusive access to the affected integration paths while it runs. Validate `just setup`, `just lint`, `SC_UI_NODE="$(command -v node)" just test`, `just build-cli`, `just build-daemon` and the table inventory of the resulting contract database.
