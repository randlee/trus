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
pub enum LayoutType { Scalar(Scalar), Named(String), Array { length: u32, element: Box<LayoutType> } }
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

## SQLite

REQ-TRS-0002, REQ-TRS-0008 and ADR-TRS-0001, ANC-001, ANC-010 and ANC-011. Own `crates/store-sqlite/` including migrations and store integration tests. Trestle also owns root Cargo.toml and Cargo.lock for this wave, including SHA-256 and Rust RFC 8785 dependencies. The schema sprint uses its existing serde dependencies.

```rust
pub struct ContractStore { /* private SharedDb handle */ }
pub fn digest_snapshot(snapshot: &ContractSnapshot) -> Result<String, ContractStoreError>;
pub enum ContractStoreError { VersionMissing, CandidateMissing, CandidateConflict, PinMismatch, InvalidContent, Storage }
impl ContractStore {
    pub async fn snapshot(&self, version: u64) -> Result<ContractSnapshot, ContractStoreError>;
    pub async fn latest_released(&self) -> Result<Option<u64>, ContractStoreError>;
    pub async fn write_candidate(&self, snapshot: ContractSnapshot, expected_digest: Option<&str>) -> Result<(), ContractStoreError>;
    pub async fn promote(&self, version: u64, reviewed_digest: &str) -> Result<ContractVersion, ContractStoreError>;
    pub async fn drop_candidate(&self, version: u64) -> Result<(), ContractStoreError>;
}
```

Open the published contract as a separate SQLite project database with its own migration history. Put the contract migrations in `crates/store-sqlite/contract-migrations/` and never run the scaffold's widget migration on that database. Its application tables are version, entry, sample and rule. Preserve the scaffold `schema::StoreError` while the sample exists. The contract API uses `ContractStoreError` and maps underlying storage failures into it. Use the PRD tables, primary keys based on the version and each row's stable identity, and a version reference for version-owned rows. Constrain the active candidate to one. Creating a candidate requires no previous candidate. Replacing a candidate requires the caller's expected candidate content digest, recomputed within the write transaction before changing rows. An obsolete digest is a conflict and leaves rows untouched. Prove this with two edits derived sequentially from one snapshot. Filter reads by version in SQL. The store checks state within every write transaction. Promotion recomputes the reviewed digest in that transaction and fails if the content changed after review. Use SHA-256 through an established dependency and lowercase hex for the digest. Frame the bytes as fixed section order entry/sample/rule. Each section starts with its ASCII label followed by a single newline, then an unsigned big-endian u64 row count. Each row is an unsigned big-endian u64 byte length followed by RFC 8785 canonical UTF-8 JSON. Rows sort by the UTF-8 contract key, using the tuple (type, name) for samples and id for rules. Use exactly the fields defined for that content row, excluding version and release metadata. Model and sample text are framed as their original JSON string values rather than parsed and re-emitted. The pin carries the version separately. Keep invalid-release decisions above the store. Use SQLite temporary databases, induced rollback via a fixed failing input and controlled steps to prove stale reviewed content cannot promote.

Start by cherry-picking adaptable test material from `e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626`, `crates/store-sqlite/tests/shareddb_spike.rs`. Keep transaction and rollback assertions, move setup to production migrations and use version-scoped reads. Replace its version-number-inclusive digest fixture. Retain Cargo changes only if the final build needs them. The older `1325159` separate candidate table is evidence only.

## Python model

REQ-TRS-0003, REQ-TRS-0007 and ADR-TRS-0002, ANC-003, ANC-005 and ANC-015. Own `python/trus/model/` and its fixed fixtures, plus `python/model-requirements.txt`. Pin Python 3.11.16 and the runtime dependencies, including Pydantic 2.14.4, pydantic-core 2.50.5, rfc8785 0.1.4, annotated-types 0.8.0, typing-extensions 4.16.0 and typing-inspection 0.4.5. The wheel reuses the runtime versions. Lintel also owns `python/trus/model/__main__.py`, the private entry point that the CLI runs as `python -I -m trus.model` once the package is installed. Unit tests exercise its dispatcher in the model environment. Installed isolation and CLI-to-Python parity are checked in the wheel sprint.

```python
class CheckResult(Enum):
    OK = 'CHECK.OK'
    INVALID_INPUT = 'CHECK.INVALID_INPUT'
    INVALID_OUTPUT = 'CHECK.INVALID_OUTPUT'
    WIRE_MISMATCH = 'CHECK.WIRE_MISMATCH'
    CANONICALIZATION = 'CHECK.CANONICALIZATION'

def model_schema(model_source: str) -> bytes: ...
def write_model(model_source: str, original_json: bytes) -> bytes: ...
def check_model(model_source: str, original_json: bytes, consumer_json: bytes) -> CheckResult: ...
def accepts_sample(model_source: str, sample_json: bytes) -> bool: ...
```

Call model execution only after the published digest guard or in owner-authoring context. Compare canonical raw consumer JSON with canonical model serialization of the original input. Catch parse, validation and wire mismatch separately. Reject duplicate object keys before comparison and return a stable canonicalization error for values the RFC 8785 library cannot represent. Schemas derive on request. A CLI transport envelope is an implementation detail.

Cherry-pick adaptable comparison and fixed-case fixture code from `e29421332c8a7c2526504b6ed469e7f8e41b871f`, `prototypes/cli-python/trus_fixture/__init__.py` and `prototypes/cli-python/check_parity.py`. Move the logic into the model package. The embedded Widget definition stays test data. Do not carry the scratch request envelope or the older parser-normalizes-output approach from `e5f783c`.

## First stack layer

Wave 1 starts from the actual integration cut, recorded as the full commit SHA. The stack number is initially 0 (unminted). Trus-lead closes the first wave PR bead once that single PR is open and mergeable, records the single-PR exception, and links both PRs when Wave 2 opens. Wave 0 is already on the integration branch.

Run the model fixtures with `uv venv --python 3.11.16 target/phase-a-model-venv`, then `uv pip install --python target/phase-a-model-venv/bin/python -r python/model-requirements.txt`, then `PYTHONPATH=python target/phase-a-model-venv/bin/python -m unittest discover -s python/tests/model`.
