# Wave 1 design

Wave 1 proves storage and model behavior before publishing command interfaces. No trus-facing command is added here.

## Schema

REQ-TRS-0001, REQ-TRS-0002 and REQ-TRS-0007, ANC-003, ANC-004 and ANC-011. Own `crates/schema/`.

```rust
pub struct ContractVersion {
    pub number: u64,
    pub state: VersionState,
    pub digest: Option<String>,
    pub parent: Option<u64>,
    pub created: String,
}
pub enum VersionState { Candidate, Released }
pub enum TypeKind { Enum, Struct, SetupProperty, CaptureResult }
pub struct ContractEntry {
    pub name: String,
    pub kind: TypeKind,
    pub model: String,
    pub layout: Layout,
    pub enum_text: Option<EnumText>,
}
pub struct ContractSample { pub type_name: String, pub name: String, pub valid: bool, pub json: String }
pub struct RuleSpec {
    pub id: String,
    pub applies_to: TypeKind,
    pub check: String,
    pub parameters: serde_json::Value,
    pub exceptions: Vec<RuleException>,
}
pub struct Layout { pub size: u32, pub alignment: u32, pub kind: LayoutKind }
pub enum LayoutKind { Struct { members: Vec<LayoutMember> }, Enum { repr: Scalar, members: Vec<EnumValue> } }
pub struct LayoutMember { pub name: String, pub offset: u32, pub size: u32, pub member_type: LayoutType }
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayoutType {
    Scalar { name: Scalar },
    Named { name: String },
    Array { length: u32, element: Box<LayoutType> },
}
pub enum Scalar { I8, I16, I32, I64, U8, U16, U32, U64, F32, F64 }
pub struct EnumValue { pub name: String, pub value: String }
pub struct EnumText { pub members: Vec<EnumMemberText>, pub parser_accepts_unlisted: bool }
pub struct EnumMemberText { pub name: String, pub write: String, pub read: Vec<String> }
pub struct RuleException { pub type_name: String, pub member: Option<String> }
pub struct ContractSnapshot {
    pub version: ContractVersion,
    pub entries: Vec<ContractEntry>,
    pub samples: Vec<ContractSample>,
    pub rules: Vec<RuleSpec>,
}
```

Use these owned JSON shapes. Layout is a tagged object. Struct layout has `kind: "struct"`, `size`, `alignment` and ordered `members`. Each member has `name`, `offset`, `size` and `type`. A scalar type is `{"kind":"scalar","name":"u32"}`; named types use `{"kind":"named","name":"point"}`; fixed arrays use `{"kind":"array","length":N,"element":TYPE}`. Scalar names are i8/i16/i32/i64/u8/u16/u32/u64/f32/f64. Enum layout has `kind: "enum"`, size, alignment, its scalar integer `repr` and ordered `members` with names and decimal-string integer `value` so all fixed-width values survive cross-language JSON. Enum text is `{"members":[{"name":NAME,"write":TEXT,"read":[TEXT,...]}],"parser_accepts_unlisted":BOOL}`. A rule exception is `{"type":NAME,"member":NAME_OR_NULL}`. For histogram and outline, C uses a struct layout with one fixed-array member, while the JSON projection remains a top-level array. A model source is UTF-8 Python text defining the exported name `Model`, which is a Pydantic BaseModel subclass or RootModel for top-level enum and array shapes. JSON source and sample text retain their input form. Check the fixed-width, nested, array and enum layouts with pilot-independent fixtures. Duplicate identities within a version are invalid.

The schema module also owns the contract store port and the single digest implementation. The port returns typed values and does not open a database. Dynamic calls are object-safe through the returned future type.

```rust
pub type StoreFuture<'a, T> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<T, ContractStoreError>> + Send + 'a>>;
pub enum ContractStoreError {
    VersionMissing, CandidateMissing, CandidateConflict, PinMismatch, InvalidContent,
    ReadOnly, Storage, PublishFailed,
}
pub trait ContractStorePort: Send + Sync {
    fn snapshot(&self, version: u64) -> StoreFuture<'_, ContractSnapshot>;
    fn latest_released(&self) -> StoreFuture<'_, Option<u64>>;
    fn candidate(&self) -> StoreFuture<'_, Option<ContractVersion>>;
    fn write_candidate<'a>(&'a self, snapshot: ContractSnapshot, expected_digest: Option<&'a str>) -> StoreFuture<'a, ()>;
    fn promote<'a>(&'a self, version: u64, reviewed_digest: &'a str) -> StoreFuture<'a, ContractVersion>;
    fn publish_release<'a>(&'a self, version: u64, digest: &'a str, destination: &'a std::path::Path) -> StoreFuture<'a, ()>;
    fn drop_candidate(&self, version: u64) -> StoreFuture<'_, ()>;
}
pub fn digest_snapshot(snapshot: &ContractSnapshot) -> Result<String, ContractStoreError>;
```

The schema sprint owns the canonical JSON and SHA-256 dependency additions in the workspace manifest and lockfile before the SQLite sprint takes those files. Hash normalized content with an established SHA-256 library, emitting lowercase hex. Frame entry, sample and rule sections in that order. Each section is its ASCII label followed by newline, a big-endian u64 row count, then each row as a big-endian u64 byte length followed by RFC 8785 canonical UTF-8 JSON. Sort entry rows by name, samples by the (type, name) tuple, and rules by id, using UTF-8 ordering. Preserve model/sample text as JSON string values. Version identity and release metadata remain outside the content digest.

## SQLite

REQ-TRS-0002 and REQ-TRS-0008, ADR-TRS-0001, ANC-001, ANC-010 and ANC-011. Own `crates/store-sqlite/`, including `contract-migrations/`, and inherit root Cargo.toml/Cargo.lock after schema. The adapter implements `schema::ContractStorePort`, reusing `schema::digest_snapshot`. The scaffold's `schema::StoreError` remains for its existing callers.

```rust
pub struct ContractStore { /* private reader or owner writer */ }
impl ContractStore {
    pub async fn open_read_only(path: &std::path::Path) -> Result<Self, ContractStoreError>;
    pub async fn open_read_write(path: &std::path::Path) -> Result<Self, ContractStoreError>;
    pub async fn publish_release(&self, version: u64, digest: &str, destination: &std::path::Path)
        -> Result<(), ContractStoreError>;
}
```

Consumers use an existing SQLx SQLite connection configured read-only with creation disabled, outside SharedDb's writer startup. This path runs no migrations, creates no directories, and performs no journal-mode switch. It refuses missing files, and mutation methods return `ReadOnly`. The separate owner working database uses SharedDb with its normal writer and the contract migrations; it never runs the scaffold widget migration. The store sprint implements `publish_release` behind the owner adapter. After a release transaction commits, copy a consistent SQLite snapshot to a temporary file beside the configured destination. The snapshot includes released history only. Strip any candidate rows in the temporary copy and verify its head and content digest against the requested release. Switch the temporary database to DELETE journal mode, close it and atomically rename the file over the destination. Never write to the configured destination in place. Recheck the working database's released head under the same writer serialization used for promotion before replacement, so an older publisher cannot replace a newer release. A missing or mismatched released head fails without replacing the file. A failed write or rename leaves the previous publication intact and returns `PublishFailed`; release state is untouched and the identical version/digest can be published again if it is still the head. Readers receive one immutable file with no WAL or SHM sidecars. The read-only adapter cannot publish. Prove published reads from a file on a read-only path, no creation on a missing path, no mutation or sidecars, owner edits/rollback in the working database, and failed publication followed by retry. Drive publish failure with a fixed failing destination or injected filesystem error.

Use keys scoped by version and enforce at most one active candidate. `candidate()` locates it for add, drop and candidate inspection. A new candidate has the next version following the current released head, or version 1 for an empty project; check that selection inside the store transaction. Replacing a candidate requires the caller's expected content digest, recomputed within the write transaction. Reject stale edits without changing rows. Promotion recomputes the explicitly reviewed digest before recording released state. Keep sample/rule decisions outside storage.

Start by cherry-picking adaptable tests from trus commit `e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626`, `crates/store-sqlite/tests/shareddb_spike.rs`. Keep transaction and rollback assertions, move setup to production migrations, and use version-scoped reads and the shared digest. The older separate candidate table from `1325159` is evidence only.

## Python model

REQ-TRS-0003 and REQ-TRS-0007, ADR-TRS-0002, ANC-003, ANC-004, ANC-005 and ANC-015. Lintel owns `python/trus/model/`, its fixtures, and `python/pyproject.toml` with the single runtime pin list: Python 3.11.16 for verification, Pydantic 2.14.4, pydantic-core 2.50.5, rfc8785 0.1.4, annotated-types 0.8.0, typing-extensions 4.16.0 and typing-inspection 0.4.5. Wave 1 ships a pure-Python model wheel including `python/trus/model/__main__.py`. Wave 2 may change packaging backend to include the Rust binding; retain the one dependency definition.

`trs-phase-a.43` proposes the following model contract: take a snapshot-scoped map of entry name to verified source. Evaluate a named entry once per operation. Let its explicit references resolve through that map, with missing entries and cycles returning a model-load error. No imports from a different snapshot. For every named C layout, resolve its declared size and alignment against the referenced entry and reject inconsistent embedded size or alignment. No copy of a child's model is authored in the parent. The functions and launcher stay gated on this decision and the batch decision `trs-phase-a.18`.

```python
def model_schema(type_name: str, sources: dict[str, str]) -> ModelResult: ...
def write_model(type_name: str, sources: dict[str, str], original_json: bytes) -> ModelResult: ...
def check_model(type_name: str, sources: dict[str, str], original_json: bytes, consumer_json: bytes) -> ModelResult: ...
def accepts_sample(type_name: str, sources: dict[str, str], sample_json: bytes) -> ModelResult: ...
```

The private `python -I -m trus.model` request contains `op`, `type_name`, `sources`, and raw JSON text fields named `original_json`, `consumer_json` or `sample_json` as required by those signatures. The operations are `schema`, `write`, `check` and `accepts`. The response is one JSON object with `ok`, `value` and `error`: on success value is schema JSON, encoded output JSON text, null for a matched check, or a boolean; error is null. On failure value is null and error has stable `code` and diagnostic `message`. Model load failures, invalid input/output, wire mismatches and RFC 8785 limits are typed separately. A sample rejected by an otherwise valid model yields false. The CLI transport additionally distinguishes interpreter absent and installed module absent. This is a private protocol; public stdin for single-value check remains raw consumer JSON.

Only run released model source after pin verification in the application; owner authoring uses the trusted workspace. Compare canonical raw consumer JSON with canonical model serialization of the original input. Reject duplicate object keys before comparison and use the same RFC 8785 implementation limit for encoding errors.

Cherry-pick adaptable comparison and fixed-case fixtures from trus commit `e29421332c8a7c2526504b6ed469e7f8e41b871f`, `prototypes/cli-python/trus_fixture/__init__.py` and `prototypes/cli-python/check_parity.py`. Move the synthetic model into test fixtures and leave the scratch request envelope behind. Run Wave 1 tests with a freshly built model wheel in the pinned interpreter; Wave 2 CLI tests install the same artifact before the compiled wheel exists.

From the repository root, test the installed Wave 1 model wheel:

```sh
model_tmp="$(mktemp -d)" && \
uv build --wheel --out-dir "$model_tmp/dist" python && \
uv venv --python 3.11.16 "$model_tmp/venv" && \
uv pip install --python "$model_tmp/venv/bin/python" "$model_tmp"/dist/trus-*.whl && \
"$model_tmp/venv/bin/python" -m unittest discover -s python/tests/model && \
just lint
```

## First stack layer

Wave 1 starts from the actual integration cut, recorded as the full commit SHA. The stack number is initially 0 (unminted). Trus-lead closes the first wave PR bead once that single PR is open and mergeable, records the single-PR exception, and links both PRs when Wave 2 opens. Wave 0 is already on the integration branch.
