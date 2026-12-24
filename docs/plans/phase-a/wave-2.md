# Wave 2 design

Wave 2 makes the first ten definitions usable. Beads reuse Wave 1 interfaces and share one operation path across the CLI and wheel.

## Application operations

REQ-TRS-0003, REQ-TRS-0004, REQ-TRS-0005, REQ-TRS-0007, REQ-TRS-0008, REQ-TRS-0009 and REQ-TRS-0010. ADR-TRS-0001 and ADR-TRS-0002. ANC-001, ANC-003, ANC-004, ANC-005, ANC-008, ANC-010, ANC-012 and ANC-015. Owner `crates/service/`.

```rust
pub type TypeName = String;
pub enum ProjectSession {
    Consumer { pin: ReleasePin },
    Owner { parent_pin: Option<ReleasePin>, publish_database: Option<std::path::PathBuf> },
}
pub struct ReleasePin { pub version: u64, pub digest: String }
pub struct ContractEdit { pub entry: ContractEntry, pub samples: Vec<ContractSample>, pub rules: Option<Vec<RuleSpec>> }
pub struct ExportRequest { pub what: ExportKind, pub type_name: Option<TypeName> }
pub struct SampleLabelFailure { pub type_name: TypeName, pub sample_name: String, pub expected_valid: bool }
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
    CandidateConflict, PinMismatch, StalePin, RuleViolation(Vec<RuleViolation>),
    SampleLabelMismatch(Vec<SampleLabelFailure>), Model(ModelError), StoreError,
    PublishFailed { version: u64, digest: String },
}
pub enum ModelError { ModelLoad, InvalidInput, InvalidOutput, WireMismatch, Canonicalization, PythonNotFound, ModuleMissing, RuntimeUnavailable }
pub enum OriginalInput { Sample(String), Json(Vec<u8>) }
pub enum ExportKind { Schema, Samples, Layout }
pub enum CoreOperation {
    Add { edit: ContractEdit, created: String }, Show(String), Export(ExportRequest),
    Check(CheckRequest), Rules, PreviewRelease(u64), Release(ReviewedCandidate), Drop,
}
pub struct CheckRequest {
    pub type_name: String,
    pub original: OriginalInput,
    pub consumer_json: Vec<u8>,
}
pub struct ReviewedCandidate { pub version: u64, pub approved_digest: String }
pub struct CompatibilityChange { pub type_name: TypeName, pub sample_name: String, pub outcome: CompatibilityOutcome }
pub enum CompatibilityOutcome { NowRejected, CanonicalOutputChanged }
pub struct ReleasePreview {
    pub version: u64,
    pub digest: String,
    pub compatibility_changes: Vec<CompatibilityChange>,
    pub violations: Vec<RuleViolation>,
    pub sample_label_failures: Vec<SampleLabelFailure>,
}
pub struct ModelContext<'a> {
    pub type_name: &'a str,
    pub sources: &'a std::collections::BTreeMap<String, String>,
}
pub trait ModelPort {
    fn schema(&self, model: ModelContext<'_>) -> Result<Vec<u8>, ModelError>;
    fn write(&self, model: ModelContext<'_>, original: &[u8]) -> Result<Vec<u8>, ModelError>;
    fn check(&self, model: ModelContext<'_>, original: &[u8], consumer: &[u8]) -> Result<(), ModelError>;
    fn accepts(&self, model: ModelContext<'_>, sample: &[u8]) -> Result<bool, ModelError>;
}
pub struct ProjectConfig {
    pub project: String,
    pub database: std::path::PathBuf,
    pub publish_database: Option<std::path::PathBuf>,
    pub pin: Option<ReleasePin>,
    pub python: Option<std::path::PathBuf>,
}
pub fn load_config(repo_root: &std::path::Path, name: &str) -> Result<ProjectConfig, CoreError>;
pub async fn run_core(
    project: &ProjectSession, store: &dyn schema::ContractStorePort,
    model: &dyn ModelPort, operation: CoreOperation,
) -> Result<CoreResult, CoreError>;
impl CoreError {
    pub fn code(&self) -> &'static str;
    pub fn to_op_error(&self) -> sc_command::OpError;
}
```

Use API value variants for operation results and stable error codes. A consumer session is read-only and verifies the configured released version and recomputed content digest before a released read or model invocation. `Check` returns `PIN.STALE` before model execution if the recorded latest release is greater than the pin. The pin from an older local copy sees only that copy's release head. A project owner session may create the first candidate without a released pin. If it reads a published parent, verify that release before using it. Use the owner session for authoring, release and explicit candidate inspection. Filesystem write access belongs to the trusted publishing workspace. Candidate inspection is read-only and follows the active candidate in that workspace; normal consumer show, export and rules keep their released pin. A named sample resolves within the requested type; a file becomes original bytes before entry. Reject invalid sample labels and reduce rules to a fixed named set with explicit exceptions. Report violations per type/member in stable order. Compare prior sample behavior before release; every release requires the project owner's explicit approval. In the trusted publishing workspace, `release --version <version>` is a read-only preview. It uses one candidate snapshot for its digest, rule violations, sample-label failures and compatibility changes, ordered by type and sample. The preview reports the candidate digest even when it finds release blockers. The owner supplies the exact reviewed digest with `release --version <version> --approve <digest>`. For compatibility changes, present the evidence before the owner confirms. Rand is the owner for the synthetic pilot. Abort promotion if current content differs. Validate `publish_database` before promoting. When approval succeeds, commit the release state first, then call `store.publish_release(version, digest, destination)`. If publication fails, return `RELEASE.PUBLISH_FAILED` with the committed version/digest. Do not undo promotion or replace the previous public file. Repeating the same approved release command republishes only when the approved version is already the latest release with that exact digest. The retry does not promote or mutate the released row. A newer head or a mismatched digest rejects the retry. Test publication failure after a successful promotion, a successful retry, and refusal to republish an older release. Prove that a brand-new project can reach its first candidate, and that a compatible candidate still cannot release without approval. A model port executes schema, canonical writing, check and sample validation, with no transport types in domain or store. The application path may run store-only read operations without launching Python. The composition roots select the owner or read-only SQLite constructor and inject the port. They supply the creation value as UTC RFC 3339 to `Add`; core uses it only when opening a new candidate. Tests pass a fixed value. The schema port owns the only digest implementation.

The shared service config reads `.sc/trus/<name>.toml` at the explicit repository root. Top-level keys are required `project` (nonempty name) and `database` (path resolved relative to that root), optional `version` (positive integer) and `digest` (lowercase hex, required with version), optional absolute `python`, and optional `publish_database` (a separate path resolved relative to the repository root and required for owner release approval). Consumers set `database` to the published copy and do not need `publish_database`. Config names are basenames without path separators, defaulting to `default`. CLI global options are `--config <name>` and `--python <absolute-path>`. The explicit interpreter overrides config. `add`, `release`, `drop` and explicit `--candidate` inspection select the trusted owner workspace. Other operations require a complete consumer pin.

Core rule IDs: `enum_text_format`, `enum_text_unique` and `valid_sample_coverage`. Fixed-width layout validation comes from the scalar type itself. Coverage checks every applicable member, including optional members, against a valid sample. The rule reads the member list from the stored layout and enum-text data. For struct fields, defaults are JSON object keys with the member's name. Rule parameter data can supply a JSON Pointer per member. The array wrapper members in histogram and outline point to the root JSON value (empty pointer). A layout-only presence field such as the proposed `has_band` maps to presence or absence of its `band` JSON field; valid samples exercise both bindings. Map exceptions explicitly in rule data, with no per-type Rust branches.

Service owns serialization and all error classification. Result and error payloads use serde tagged objects with `kind` and `data` (snake_case kind); the shared envelope is `{"ok":BOOL,"data":VALUE_OR_NULL,"error":ERROR_OR_NULL}`. Error serialization uses `sc_command::OpError` for code/message and adds the typed details from the service error: rule violations carry their listed violations, and label failures carry type, sample and expected label. Both adapters return the same application envelope. The CLI sets a nonzero exit when `ok` is false. The wheel exposes `trus.run_core(request: dict, *, repo: str, config: str = "default") -> dict` using the same serde operation representation and serializer.

Stable codes: `INPUT.INVALID`, `CONFIG.INVALID`, `TYPE.NOT_FOUND`, `SAMPLE.NOT_FOUND`, `CANDIDATE.NOT_FOUND`, `CANDIDATE.CONFLICT`, `PIN.MISMATCH`, `PIN.STALE`, `RULE.VIOLATION`, `SAMPLE.LABEL_MISMATCH`, `MODEL.LOAD`, `CHECK.INVALID_INPUT`, `CHECK.INVALID_OUTPUT`, `CHECK.WIRE_MISMATCH`, `CHECK.CANONICALIZATION`, `MODEL.RUNTIME_UNAVAILABLE`, `CLI.PYTHON_NOT_FOUND`, `CLI.PYTHON_MODULE_MISSING`, `STORE.ERROR` and `RELEASE.PUBLISH_FAILED`. Service has one conversion from port errors. Candidate absence/conflict and pin mismatch map to their named variants; missing versions on pinned reads map to PIN.MISMATCH. Other storage failures, invalid stored content and unexpected write access violations map to STORE.ERROR. The release operation converts publication failure to RELEASE.PUBLISH_FAILED with the already committed version and digest. No adapter reclassifies a port error.

## CLI and wheel

REQ-TRS-0003, REQ-TRS-0005 and REQ-TRS-0010, ADR-TRS-0002, ANC-005, ANC-010 and ANC-015. CLI owns `crates/cli/`. Strut owns the wheel sprint: `crates/wheel/`, top-level Python packaging and wheel parity tests, plus Justfile for wheel tooling. Cargo.toml and Cargo.lock have a single active owner as work proceeds: service first, then CLI, then wheel, then cleanup. Each sprint leaves both files consistent before passing ownership forward. CLI and wheel remain serial because both update Cargo.lock. The wheel may change python/pyproject.toml for its Rust build backend, without duplicating the Wave 1 dependency pins.

```text
trus [--config <name>] [--python <absolute-path>] add <type> --definition <path>
trus show <type> [--candidate]
trus export (schema|samples|layout) [<type>] [--candidate]
trus check <type> (--sample <name> | --input <path>) < consumer-output.json
trus rules [--candidate]
trus release --version <version> [--approve <digest>]
trus drop
```

The `add` input is an owner proposal: one JSON definition file containing `kind`, UTF-8 `model` source as a string, `layout`, optional `enum_text`, `samples` as named records with validity and raw JSON text, and optional project `rules` as a list of rule specifications. Pending owner decision `trs-phase-a.44`, an explicitly supplied rule list replaces all project rules in the same candidate transaction, including clearing them with an empty list. Omission keeps the current rules. Type removal is outside the executable core unless Rand approves it under the same decision. The positional type is the authoritative entry key. Keep this command contract pending Rand's input-format decision.

Use an absolute interpreter selected from project configuration, or explicitly for one invocation. Supply released model source to the installed private adapter via `python -I -m trus.model` only after the service verifies the pin. Python isolation ignores PYTHONPATH, so the selected interpreter must have the wheel installed. Python-free CLI tests cover parsing, config, store-only operations and the explicitly missing-interpreter path. The CLI sprint installs the Wave 1 model wheel to prove a successful isolated check and separate missing-module/interpreter failures before closing. The full wheel sprint then compares shared parity against the CLI. Emit a stable missing-interpreter or missing-module error when a model-dependent operation needs Python. Leave scratch commands out. The named sample and file are mutually exclusive. Keep the core check single-value with the approved syntax. Record a separate batch-interface decision before freezing the public CLI, with any batch work outside this first cut until settled. Do not accept a scratch JSON envelope from stdin as the public interface.

The wheel binds the shared Rust application and supplies the same Python model implementation in-process. Validate parity on an installed artifact using the same fixed success and error fixtures. No new daemon/MCP operations are in this core cut.

The CLI owns scripts/consumer_checks.py. Pending `trs-phase-a.42`, narrow the normal-tree gate to permit the service, contract store and their necessary SQLite dependencies while still denying daemon and web dependencies. Keep the check in just build-cli and prove both branches with fixed dependency fixtures. CLI: adapt only the isolated interpreter launch and startup-error mapping from `e29421332c8a7c2526504b6ed469e7f8e41b871f`, `crates/cli/src/main.rs`. Wheel: adapt the PyO3 binding pattern from `4f00d08398a26aab3e87f6684ab2448f6610c039`, `crates/entrypoint-fixture/{Cargo.toml,pyproject.toml,src/lib.rs}`. Apply approved slices in the wave worktree, replacing the fixture bindings with the core operation. Leave behind `fixture-*` commands, the scratch envelope and the `Ok(_) => panic!` edits in both generated widget tests.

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

The verifier passes that absolute interpreter path to the CLI for model-dependent operations. The verifier creates an isolated temporary project with separate working and publish_database paths, runs the supported commands, and checks the published database using a consumer pin. The C form of the optional `scan_setup` member is an owner proposal: an explicit fixed-width `has_band: u8` followed by an inline `band` slot, with 0 requiring zero-filled slot bytes and 1 carrying the value. JSON omission maps to 0. The layout records the discriminator, value slot and padding. Keep the final representation pending Rand's decision. Published SQLite is the runtime contract source. The fixture recipe is used to establish the synthetic initial release and prove data-driven addition, with no code from private sources.

## Retire the scaffold sample

REQ-TRS-0002, REQ-TRS-0005 and REQ-TRS-0010. ANC-010, ANC-011 and ANC-015.

After the CLI, wheel and pilot checks pass, Strut owns the final sequential cleanup. Remove widget-only definitions, store migration, CLI/daemon operations, UI sample and generated Widget-only snapshots. Keep the runtime, web shell and MCP plumbing. Verify that the separate contract database from Wave 1 still contains only the PRD application tables and any migration bookkeeping. Remove widget references in config/default.json, README.md and the API types boundary along with the sample code. No released contract predates the cut. The cleanup sprint holds exclusive access to the affected integration paths while it runs. Validate `just setup`, `just lint`, `SC_UI_NODE="$(command -v node)" just test`, `just build-cli`, `just build-daemon` and the table inventory of the resulting contract database.
