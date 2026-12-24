# Wave 1 — type release MVP

Single review cycle across one product workflow. Owner-approved scope is in the PRD. Wave branch: `wave/phase-a-1`. Base commit is assigned when the actual wave branch is cut.

Use one trus response shape: success `{ok:true,data:<result>}` and failure
`{ok:false,error:{code,message}}`. Success maps HTTP 200 and CLI exit 0. Parse/invalid inputs:
400/2 `INPUT_INVALID`; absent type: 404/1 `NOT_FOUND`; bad pin: 409/1 `PIN_MISMATCH`;
wrong state or stale review: 409/1 `STATE_CONFLICT`; missing/failed evidence or QA:
409/1 `EVIDENCE_REQUIRED`; unresolved group reference: 409/1 `DEPENDENCY_UNRELEASED`;
anonymous/expired: 401/1 `SESSION_REQUIRED`; storage/transport failure: 500/1
`UNAVAILABLE`. Keep scaffold help/usage formatting. Never return a definition after a pin error.

Web sign-in is POST /trus/session with SignInRequest. Success returns SessionInfo and an
opaque session cookie. Web sign-out is DELETE /trus/session with no body, returning
`{signed_out:true}` and clearing the cookie. Invalid credentials, missing sessions and
expired sessions use SESSION_REQUIRED; malformed input uses INPUT_INVALID.

## Cut

Contract → six independent boundaries → Proof. Critical path: three work steps. Width: six.
There are twelve named must-follow edges across eight work briefs and two held review briefs.

Total estimate: 1,865 added production lines, excluding tests, fixtures and docs.
Contract 270, Store 345, Service 265, CLI 165, Daemon 295, Web 395,
Evidence 0 and Proof 130. The increment covers the shared clock and digest signatures,
case replacement and QA invalidation, schema comparison outcome validation, and the browser
fetch adapter. Assignments cover approximately 730 Strut, 610 Trestle and 525 Lintel
production additions.

The additive Contract leaves the widget sample buildable. Daemon adds the new routes without
changing the existing active registration or snapshots. Proof owns the sequential cleanup after
all existing widget consumers are retired. Store passes the schema membership checks before
handing the touched tests, membership file and annotation to Proof. Daemon adds an OpenAPI
description that needs no live store or session configuration. Web compiles against the
additive contract's stable TypeScript module while the generated snapshot still describes
the scaffold. Proof owns the final snapshot and the stable module's handoff.

## Shared contract

Contract owns the definitions below once. Store, Service, CLI, Daemon, Web and Evidence consume
them. Domain types and the typed store port live in `crates/schema/src/contract.rs`; wire structs
and `ContractApplication` live in `crates/api-types/src/contract.rs`. The API crate re-exports
domain shapes from schema. The configured daemon database supplies project scope. CLI pins
select that daemon and identify the type, version and digest within its project. These are signatures and field layouts. Visibility, serde and schema
derives are part of the contract bead.

```rust
type Digest = String;             // exactly 64 lowercase hexadecimal digits
type Json = serde_json::Value;
struct TypeKey { name: String, version: String }
struct Pin { key: TypeKey, digest: Digest }
enum TypeState { Proposed, Locked, Released }  // proposed, locked, released
struct Sample { id: String, valid: bool, input: String, expected: Option<String>, source: String }
struct CaseKey { repo: String, language: String, suite: String, case_id: String }
struct Definition {
    kind: String, model: String, schema: String, renderings: BTreeMap<String, String>,
    samples: Vec<Sample>, layout: Option<Json>, enum_text: Option<Json>,
    references: Vec<TypeKey>, required_cases: Vec<CaseKey>,
}
enum Outcome { Pass, Fail, Skip }   // pass, fail, skip
struct SchemaMatch { model_hash: Digest, schema_hash: Digest, outcome: Outcome, command: String }
struct AddRequest { key: TypeKey, definition: Definition, schema_match: SchemaMatch }
struct Artifact { path: String, digest: Digest }
struct CaseReport {
    case: CaseKey, outcome: Outcome, revision: String, command: String, artifacts: Vec<Artifact>,
}
struct QaReview { reviewer: String, evidence_digest: Digest, outcome: Outcome, notes: String }
enum EvidenceInput { Report(CaseReport), Qa(QaReview) }  // tagged below
struct EvidenceRequest { pin: Pin, lock_id: String, evidence: EvidenceInput }
enum Action { Lock, Unlock, Release }  // lock, unlock, release
struct Actor { name: String }      // internal; never deserialized from GroupRequest
struct ReviewedType { pin: Pin, review_token: Digest }
struct GroupRequest { action: Action, selection: Vec<ReviewedType> }
struct TransitionRequest { group: GroupRequest, actor: Actor, at: u64 } // internal
struct Omission { key: TypeKey, code: ErrorCode, reason: String }
struct GroupReview { group: GroupRequest, omitted: Vec<Omission> }
struct HistoryEntry { action: Action, actor: String, at: u64 }
struct StoredType {
    pin: Pin, definition: Definition, schema_match: SchemaMatch, state: TypeState,
    lock_id: Option<String>, reports: Vec<CaseReport>, evidence_digest: Digest, qa: Option<QaReview>,
    review_token: Digest, history: Vec<HistoryEntry>,
}
struct TypeSummary {
    pin: Pin, kind: String, state: TypeState, previous: Option<Pin>,
    before: Option<String>, after: String, release_blocker: Option<Omission>,
    review_token: Digest,
}
struct SignInRequest { name: String, password: String }
struct SessionInfo { name: String, expires_at: u64 }
enum ErrorCode {
    InputInvalid, NotFound, PinMismatch, StateConflict, EvidenceRequired,
    DependencyUnreleased, SessionRequired, Unavailable,
}
struct Fault { code: ErrorCode, message: String }
enum TrusResponse<T> { Ok(T), Error(Fault) }  // JSON envelope below
enum TrusRequest {
    Add(AddRequest), Evidence(EvidenceRequest), Drop(TypeKey), Export(Pin),
    List(Option<String>), Show(TypeKey), Review(GroupRequest), Transition(GroupRequest),
}
trait Clock: Send + Sync { fn now_seconds(&self) -> u64; }
trait ContractStore: Send + Sync {
    fn get(&self, key: &TypeKey) -> impl Future<Output = Result<StoredType, Fault>> + Send;
    fn list(&self, version: Option<&str>) -> impl Future<Output = Result<Vec<TypeSummary>, Fault>> + Send;
    fn put_proposal(&self, input: AddRequest) -> impl Future<Output = Result<Pin, Fault>> + Send;
    fn drop_proposal(&self, key: &TypeKey) -> impl Future<Output = Result<(), Fault>> + Send;
    fn record_evidence(&self, input: EvidenceRequest) -> impl Future<Output = Result<(), Fault>> + Send;
    fn review(&self, request: GroupRequest) -> impl Future<Output = Result<GroupReview, Fault>> + Send;
    fn transition(&self, request: TransitionRequest) -> impl Future<Output = Result<Vec<StoredType>, Fault>> + Send;
}
trait ContractApplication: Clone + Send + Sync + 'static {
    fn handle(&self, request: TrusRequest, actor: Option<Actor>)
        -> impl Future<Output = Result<Json, Fault>> + Send;
}
fn digest(key: &TypeKey, definition: &Definition) -> Digest;
fn evidence_digest(pin: &Pin, lock_id: &str, reports: &[CaseReport]) -> Digest;
fn review_token(pin: &Pin, state: TypeState, lock_id: Option<&str>,
    evidence: &Digest, qa: Option<&QaReview>) -> Digest;
```

Serde uses snake_case fields and the lowercase state, action and outcome values above. Missing
optional values serialize as null. EvidenceInput uses `{kind:"report"|"qa",data:<record>}`.
The closed ErrorCode values serialize as INPUT_INVALID, NOT_FOUND, PIN_MISMATCH, STATE_CONFLICT,
EVIDENCE_REQUIRED, DEPENDENCY_UNRELEASED, SESSION_REQUIRED and UNAVAILABLE. Use Fault directly at
the new port. The scaffold StoreError stays on its legacy path during the additive cut.

```typescript
type Digest = string;
type TypeKey = {name:string;version:string};
type Pin = {key:TypeKey;digest:Digest};
type TypeState = "proposed"|"locked"|"released";
type Outcome = "pass"|"fail"|"skip";
type Action = "lock"|"unlock"|"release";
type CaseKey = {repo:string;language:string;suite:string;case_id:string};
type Sample = {id:string;valid:boolean;input:string;expected:string|null;source:string};
type Definition = {
  kind:string;model:string;schema:string;renderings:Record<string,string>;samples:Sample[];
  layout:unknown;enum_text:unknown;references:TypeKey[];required_cases:CaseKey[];
};
type SchemaMatch = {model_hash:Digest;schema_hash:Digest;outcome:Outcome;command:string};
type AddRequest = {key:TypeKey;definition:Definition;schema_match:SchemaMatch};
type Artifact = {path:string;digest:Digest};
type CaseReport = {case:CaseKey;outcome:Outcome;revision:string;command:string;artifacts:Artifact[]};
type QaReview = {reviewer:string;evidence_digest:Digest;outcome:Outcome;notes:string};
type EvidenceInput = {kind:"report";data:CaseReport}|{kind:"qa";data:QaReview};
type EvidenceRequest = {pin:Pin;lock_id:string;evidence:EvidenceInput};
type ReviewedType = {pin:Pin;review_token:Digest};
type GroupRequest = {action:Action;selection:ReviewedType[]};
type ErrorCode = "INPUT_INVALID"|"NOT_FOUND"|"PIN_MISMATCH"|"STATE_CONFLICT"|
    "EVIDENCE_REQUIRED"|"DEPENDENCY_UNRELEASED"|"SESSION_REQUIRED"|"UNAVAILABLE";
type Fault = {code:ErrorCode;message:string};
type Omission = {key:TypeKey;code:ErrorCode;reason:string};
type GroupReview = {group:GroupRequest;omitted:Omission[]};
type HistoryEntry = {action:Action;actor:string;at:number};
type StoredType = {
  pin:Pin;definition:Definition;schema_match:SchemaMatch;state:TypeState;lock_id:string|null;
  reports:CaseReport[];evidence_digest:Digest;qa:QaReview|null;review_token:Digest;history:HistoryEntry[];
};
type TypeSummary = {
  pin:Pin;kind:string;state:TypeState;previous:Pin|null;before:string|null;
  after:string;release_blocker:Omission|null;review_token:Digest;
};
type SignInRequest = {name:string;password:string};
type SessionInfo = {name:string;expires_at:number};
type TrusResponse<T> = {ok:true;data:T}|{ok:false;error:Fault};
```

Actor, TransitionRequest and the Rust request dispatch enum are internal; HTTP supplies the
trusted actor from a session. Return compact JSON in the response envelope. The digest is
SHA-256 over UTF-8 compact JSON of the tuple `["trus-definition-v1", key, definition]`.
Recursively sort object keys in lexical UTF-8 order, encode with serde_json, preserve stored
string bytes and array order. Reject non-finite numbers at JSON parsing. Compute each
schema-match hash over the exact UTF-8 bytes of its respective source string. Use the same canonical JSON encoding for these exact preimages:

- `evidence_digest`: `["trus-evidence-v1", pin, lock_id, reports]`. Sort reports by the
  CaseKey tuple (repo, language, suite, case_id), ascending lexically, with one report per
  key. For an unlocked row use the empty lock ID and empty report list.
- `review_token`: `["trus-review-v1", pin, state, lock_id, evidence, qa]`. The state uses
  its lowercase wire spelling. An absent lock or QA encodes as null.

Generate a new lock ID at lock, clear it on unlock and exclude stale reports and QA from the
new lock. Under an exact lock, an accepted report submission replaces the prior report for the
same CaseKey and clears its current QA in the same transaction. A reviewer reads lock_id and
evidence_digest from GET /trus/type or the type page, then posts QA with that live digest via
the existing `add --evidence` command. Reject QA for a stale digest. A rerun requires a fresh
QA review even if the result is unchanged. The digest pins the stored row; dependency checks use exact referenced
type/version keys and do not recurse into definitions.

Define the HTTP paths below in the additive contract router. All responses use the common
envelope. HTTP 400 maps INPUT_INVALID, 404 NOT_FOUND, 401 SESSION_REQUIRED, 409 the other
domain conflicts, 500 UNAVAILABLE. Server errors use exit 1 in the CLI except invalid input
or syntax (exit 2); success and help exit 0. Each row also allows UNAVAILABLE.

| Method and path | Request | Success data | Other faults |
| --- | --- | --- | --- |
| POST /trus/types | AddRequest | Pin | INPUT_INVALID, STATE_CONFLICT |
| POST /trus/evidence | EvidenceRequest | TypeKey | INPUT_INVALID, NOT_FOUND, PIN_MISMATCH, STATE_CONFLICT, EVIDENCE_REQUIRED |
| POST /trus/types/drop | TypeKey JSON | TypeKey | INPUT_INVALID, NOT_FOUND, STATE_CONFLICT |
| GET /trus/export | name, version, digest query | Definition | INPUT_INVALID, NOT_FOUND, PIN_MISMATCH, STATE_CONFLICT |
| GET /trus/types | optional version query | TypeSummary[] | INPUT_INVALID |
| GET /trus/type | name, version query | StoredType | INPUT_INVALID, NOT_FOUND |
| POST /trus/group/review | GroupRequest, session cookie | GroupReview | INPUT_INVALID, SESSION_REQUIRED |
| POST /trus/group | GroupRequest, session cookie | StoredType[] | INPUT_INVALID, NOT_FOUND, SESSION_REQUIRED, PIN_MISMATCH, STATE_CONFLICT, EVIDENCE_REQUIRED, DEPENDENCY_UNRELEASED |
| POST /trus/session | SignInRequest | SessionInfo and session cookie | INPUT_INVALID, SESSION_REQUIRED |
| DELETE /trus/session | session cookie, no body | {signed_out:true}, cookie cleared | SESSION_REQUIRED |

List returns selected version summaries and looks up each type's last prior released version
for `previous` and `before`. Show returns one type and its history; the browser reads `previous`
through the same show route for the stored line diff. The one-type view resolves its previous
pin from that version’s list response. Compute before and after summaries from stored kind and
structured fields; include no generated prose in the wire. Preview returns a confirmable `group`
and omissions with reasons; it does not write. The explicit confirmation submits only the
displayed eligible group. On transition the store rereads the whole selection, checks tokens
and states, then checks passing required case reports, passing QA bound to current evidence and
references in the same SQLite write transaction. If one selected member fails, commit nothing.
Already released references and references in the same selected release group qualify.
Service validates request shape, model/schema hashes and report structure before the call. Any schema_match.outcome other than pass, including fail or skip, is INPUT_INVALID before any write.
It rejects an empty required_cases list on add with INPUT_INVALID before writing. The store independently refuses release with EVIDENCE_REQUIRED if the required case list is empty or a required case is missing or has any outcome other than pass. Both fail and skip are non-passing. Service rejects a transition without a trusted actor with SESSION_REQUIRED. It does not make a second release-readiness decision. A submitted new key
creates a proposal. An exact key already proposed replaces its fields and schema report.
Locked and released keys return STATE_CONFLICT. Export accepts an exact locked or released pin.

CLI grammar, which retains standard scaffold help and HTTP target options:

```text
trus add <type> --definition <path>           # file is one AddRequest JSON object; key.name must match <type>
trus add --evidence <path>                    # file is one EvidenceRequest JSON object, report or qa
trus drop <type> --version <version>
trus export <type> --version <version> --digest <digest>
```

The CLI sends drop using sc_transport::Client::post and never dispatches a group request. A file kind, body or flag conflict is INPUT_INVALID
with exit 2; a HTTP conflict is exit 1 with the typed error, and no definition on stdout
after a failed export. Report path and digest fields are retained for independent QA.

Contract owns shared manifest changes. Add the schema dependency to api-types, sha2 0.10 and an optional workspace utoipa dependency to schema,
and argon2 0.5, rand 0.9 and base64 0.22 to daemon (hashed credential verification and opaque
session tokens). Forward api-types' schema feature to schema's new opt-in OpenAPI feature so
domain request/response fields can derive ToSchema where their types are defined. The default
CLI feature set must not enable it. No new generator or cryptography implementation. Expose `MemoryContractStore`
in `crates/schema/src/contract_test_support.rs` and `FakeContractApplication` in
`crates/api-types/src/contract_test_support.rs`, behind additive `test-support` features.
Use test-support in daemon and service dev-dependencies only. Keep the shared JSON fixture `ui/test/contract-wire.json` and TypeScript type exports
`ui/src/contracts/wire.ts` under Contract. The type-only initial module is checked against this
contract. At Proof, re-export the equivalent generated OpenAPI types through the same module
names, keeping Web callers unchanged.

## Contract

Strut owns this brief. Plan record paths: `docs/trus-schema/requirements`. Records: REQ-TRS-0001.

Owned paths: `crates/schema/src/lib.rs`, `crates/schema/src/contract.rs`, `crates/schema/tests/contract.rs`, `crates/api-types/src/lib.rs`, `crates/api-types/src/contract.rs`, `crates/api-types/tests/contract.rs`, `Cargo.toml`, `Cargo.lock`, `crates/schema/Cargo.toml`, `crates/daemon/Cargo.toml`, `crates/service/Cargo.toml`, `ui/test/contract-wire.json`, `crates/cli/Cargo.toml`, `crates/api-types/Cargo.toml`, `crates/store-sqlite/Cargo.toml`, `boundaries/trus-api-types/trus-api-types.toml`, `boundaries/trus-schema/trus-schema.toml`, `boundaries/trus-cli/trus-cli.toml`, `boundaries/trus-daemon/trus-daemon.toml`, `boundaries/trus-service/trus-service.toml`, `boundaries/trus-store-sqlite/trus-store-sqlite.toml`, `crates/schema/src/contract_test_support.rs`, `crates/api-types/src/contract_test_support.rs`, `ui/src/contracts/wire.ts`.

Delete: no whole paths.

### Designed result

1. Public shape:

See **Shared contract** above for the Rust and TypeScript signatures, CLI grammar and HTTP table.

2. Use the Shared contract route and outcome table. Consumes no new boundary artifact; delivers TypeKey, ContractStore, TrusRequest, ErrorCode, ContractApplication, SignInRequest, SessionInfo, EvidenceRequest, CaseReport, QaReview, Clock, evidence_digest, review_token, ui::ContractWire.
3. Add the Shared contract types, request fixtures, doubles and dependencies. Keep the original widget public seams. Implement a golden digest and request round trip without modifying routes or removing consumers.
4. Base seams: API type consumers at the base are cli/lib.rs, daemon/ops.rs, daemon/routes.rs, daemon/mcp.rs and service/lib.rs; OpenAPI and generated UI types follow the wire. Schema consumers are store-sqlite and service. Update those users through the listed boundary beads. Preserve cron, observability and readiness.
5. Compile a generic caller that needs Send futures, verify the workspace still builds, and run boundary lint. Compile the API schema feature against the domain ToSchema derives and type-check the initial browser wire module in the existing UI build. Round-trip keyed proposal, list, source/schema bytes, typed store faults including INPUT_INVALID for an empty required case list and EVIDENCE_REQUIRED for skipped required cases, report and QA, sign-in, version summary and group omissions against shared fixtures. Include a golden digest and verify array order and raw source whitespace affect it. Run `cargo test -p trus-schema -p trus-api-types && just build-cli && just build-daemon && sc-lint lint sc-boundary --root . --config sc-lint.toml && npm --prefix ui run build`.
6. Estimate 270 added production lines; line_budget: 310. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Store

Trestle owns this brief. Plan record paths: `docs/trus-store-sqlite/requirements`. Records: REQ-TRS-0002, REQ-TRS-0008, ADR-TRS-0001.

Owned paths: `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/src/contract.rs`, `crates/store-sqlite/migrations/0002_contracts.sql`, `crates/store-sqlite/tests/contract.rs`, `crates/store-sqlite/tests/membership.rs`, `crates/schema/membership.toml`, `schema/widgets/.tbls.yml`.

Delete: no whole paths.

### Designed result

1. Public shape:

```rust
impl ContractStore for Store { /* Shared contract signatures and typed Fault */ }
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError>;
```

2. Use the Shared contract route and outcome table. Consumes ContractStore, evidence_digest, review_token; delivers store_sqlite::Store.
3. Implement the shared port, including typed faults and persisted schema_match. Enforce state, pins, reviewed tokens, required case evidence, QA binding and reference membership in the same SharedDb release transaction. Reuse the relevant transaction fixture from trus commit e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626, crates/store-sqlite/tests/shareddb_spike.rs. Update membership.toml and tbls descriptions to include both legacy and contract tables; hand them and the test to Proof.
4. Base seams: Existing facade consumers are service and daemon readiness/composition via Stores. A referenced legacy migration can be applied to an existing app database; retain it and test upgrading from it. No CLI links the SQL adapter.
5. Use temporary SQLite and controlled inputs. Prove proposal replacement and rejection for locked/released keys, list and stored schema_match, stale review token refusal, empty stored required_cases with passing QA only (EVIDENCE_REQUIRED), replacement of a failed report with a passing report and required QA renewal, missing, failed and skipped cases, stale QA, omitted references, mutual references accepted, injected failure rollback and direct SQL guards. In membership.rs copy every actual migration and then plant the next version. Count missing descriptions dynamically across all tables and find the target by name rather than tables[0]. No readiness waits. Run `cargo test -p trus-store-sqlite`.
6. Estimate 345 added production lines; line_budget: 397. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Service

Trestle owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0004, REQ-TRS-0009.

Owned paths: `crates/service/src/lib.rs`, `crates/service/src/contracts.rs`, `crates/service/tests/contracts.rs`.

Delete: no whole paths.

### Designed result

1. Public shape:

```rust
pub struct Contracts<S> { /* injected contract store and Arc<dyn Clock> */ }
impl<S: ContractStore> ContractApplication for Contracts<S> { /* shared handle signature */ }
impl<S: ContractStore> Contracts<S> {
    pub fn new(store: S, clock: Arc<dyn Clock>) -> Self;
    pub async fn submit(&self, input: AddRequest) -> Result<Pin, Fault>;
    pub async fn evidence(&self, input: EvidenceRequest) -> Result<(), Fault>;
    pub async fn drop(&self, key: TypeKey) -> Result<(), Fault>;
    pub async fn export(&self, pin: Pin) -> Result<Definition, Fault>;
    pub async fn transition(&self, group: GroupRequest, actor: Actor) -> Result<Vec<StoredType>, Fault>;
}
```

2. Use the Shared contract route and outcome table. Consumes ContractStore, TypeKey, ContractApplication, Clock; delivers service::Contracts, Contracts::new.
3. Use the Shared contract request and outcome fields. Validate request shape, schema-pair hashes and evidence structure, reject invalid input before writes, then use Contracts::new’s shared Clock to fill TransitionRequest.at in seconds and pass the actor and request to the store. The daemon uses the same Clock trait instance for session expiry. Retain legacy callable service functions until Proof. Never execute model or tests.
4. Base seams: The existing service exposes Stores and widget operations to daemon routes, ops and mcp. Keep non-widget store selection and readiness so cron and observability retain composition. Daemon consumes the contract application interface, verified with a fake until Proof.
5. Use the fixed memory store or a hand-controlled test double to check both input-hash failures, incompatible manifest fields and wrong-pin reporting. Reject empty required_cases and schema-match fail/skip as INPUT_INVALID and assert no store write. Assert no write for other malformed submissions, exactly one transition port call with the injected clock’s timestamp for a valid request, and propagation of store gate faults. Assert a transition without a trusted actor returns SESSION_REQUIRED without calling the port. Keep legacy services compiling. Run `cargo test -p trus-service`.
6. Estimate 265 added production lines; line_budget: 305. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Cli

Strut owns this brief. Plan record paths: `docs/trus-cli/requirements`. Records: REQ-TRS-0005, REQ-TRS-0008.

Owned paths: `crates/cli/src/lib.rs`, `crates/cli/src/main.rs`, `crates/cli/tests/contracts.rs`, `crates/cli/tests/config_failure.rs`, `crates/cli/tests/support/report_only.rs`, `crates/cli/tests/open/sqlite.rs`.

Delete: no paths or existing widget-specific lines.

### Designed result

1. Public shape:

```rust
pub fn parse(args: &[String]) -> Result<Command, ParseError>;
pub async fn execute(operation: Operation) -> (ExitCode, String);
```

2. Use the Shared contract route and outcome table. Consumes TrusRequest, ErrorCode; delivers cli::Command.
3. Implement the Shared contract grammar, HTTP paths and exit codes, including Client::post for /trus/types/drop. Add --evidence submits the exact locked pin and one report or QA payload. Keep existing widget commands and both widget test files unchanged until the atomic cleanup in Proof. Add only the new routes, grammar and regression cases. The new CLI commands do not consume widget operations.
4. Base seams: The entry point is cli/main.rs; CLI tests consume parse/execute and HTTP output. Existing widget CLI/MCP test files are replaced by contract cases. Cron commands and daemon spawning retain their existing paths.
5. Use injected transport. Assert definitions and reports use the stated files, flags, paths and field names; malformed JSON and incompatible flags exit 2; a PIN_MISMATCH exits 1 without definition bytes. Assert no programmatic release action is exposed through CLI. Run `cargo test -p trus-cli`.
6. Estimate 165 added production lines; line_budget: 190. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Daemon

Strut owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0009.

Owned paths: `crates/daemon/src/routes.rs`, `crates/daemon/src/auth.rs`, `crates/daemon/tests/contracts.rs`, `crates/daemon/src/lib.rs`.

Delete: no whole paths.

### Designed result

1. Public shape:

```rust
pub struct ApproverConfig { pub name: String, pub password_hash: String }
pub struct WebSessions { /* credential verifier, clock, in-memory session tokens */ }
impl WebSessions {
    pub fn new(config: ApproverConfig, clock: Arc<dyn Clock>) -> Result<Self, Fault>;
    pub fn sign_in(&self, input: SignInRequest) -> Result<(SessionToken, SessionInfo), Fault>;
    pub fn sign_out(&self, token: &SessionToken);
    pub fn actor(&self, token: &SessionToken) -> Result<Actor, Fault>;
}
pub fn contract_routes<A: ContractApplication>(contracts: A, web: WebSessions) -> utoipa_axum::router::OpenApiRouter;
pub fn contract_openapi() -> utoipa::openapi::OpenApi;
```

2. Use the Shared contract route and outcome table. Consumes TrusRequest, ErrorCode, ContractApplication, SignInRequest, SessionInfo, Clock; delivers daemon::routes::contract_routes, WebSessions::new, daemon::routes::contract_openapi.
3. Use the shared schema Clock in WebSessions and serve drop as POST /trus/types/drop. Add auth and contract OpenApiRouter in routes.rs and declare auth in lib.rs. Keep existing widget, readiness, Cron and MCP registrations, ops::describe() and API snapshots unchanged in this bead. Build contract_openapi() from the same route annotations, following the existing ready_openapi() pattern. It must require no opened database, clock, credentials or web session. Expose the additive live router and description independently to tests. Proof merges contract_routes into runtime wiring and contract_openapi() into ops::describe() together and re-blesses API snapshots. Add POST/DELETE session handlers using configured credentials, opaque tokens, origin checks, and the eight-hour TTL from the injected clock.
4. Base seams: HTTP consumers are CLI and UI, including the generated OpenAPI client. MCP and readiness probes consume registration and route behavior, so preserve their non-widget paths and test the sample removal. Never source actor names from request bodies.
5. Run isolated annotated router tests in daemon/tests/contracts.rs with a fake application and injected clock. Verify session cookie issue and revocation, invalid credentials, exact TTL boundary and rejection of anonymous, expired or foreign-origin lock/unlock/release. Assert route description works without runtime state and contains the same methods as the live additive router. Do not alter the live registration or v0.7.1 snapshots before Proof; existing daemon tests and parity continue using widget paths. Run `SC_UI_NODE="$(command -v node)" cargo test -p trus-daemon`.
6. Estimate 295 added production lines; line_budget: 339. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Web

Lintel owns this brief. Plan record paths: `docs/trus-web/requirements`. Records: REQ-TRS-0011.

Owned paths: `ui/src/App.vue`, `ui/src/WidgetForm.vue`, `ui/test/contracts.spec.ts`, `ui/test/WidgetForm.test.ts`, `ui/vitest.config.ts`, `ui/test/contract-layout.spec.ts`, `ui/playwright.config.ts`, `ui/src/contracts/Home.vue`, `ui/src/contracts/Types.vue`, `ui/src/contracts/Type.vue`, `ui/src/contracts/Evidence.vue`, `ui/src/contracts/SignIn.vue`, `ui/src/contracts/GroupReview.vue`, `ui/src/contracts/client.ts`, `ui/src/contracts/state.ts`.

Delete: ui/src/WidgetForm.vue, ui/test/WidgetForm.test.ts

### Designed result

1. Public shape:

```typescript
type Pin = { key: { name: string; version: string }; digest: string };
type GroupRequest = { action: "lock" | "unlock" | "release"; selection: ReviewedType[] };
async function review(request: GroupRequest): Promise<GroupReview>;
async function transition(request: GroupRequest): Promise<StoredType[]>;
async function signIn(request: { name: string; password: string }): Promise<SessionInfo>;
async function signOut(): Promise<void>;
```

2. Use the Shared contract route and outcome table. Consumes TrusRequest, ErrorCode, SignInRequest, SessionInfo, ui::ContractWire; delivers ui::ContractApp.
3. Deliver (1) version, before/after, history links and selection in home.html, (2) catalogue and status in types.html, (3) changes, schema, renderings, sourced samples, evidence and history in type.html, (4) separate repo/language/case views in evidence-report.html, (5) sign-in and authenticated sign-out in sign-in.html and application navigation, (6) list and type transitions and the review response showing selected types and omissions. Each filename refers to docs/prds/report-baseline/. Import TypeSummary, StoredType and GroupReview through the Contract-owned ui/src/contracts/wire.ts. Do not depend on the final generated snapshot during Web work. Show lock ID and evidence digest on the type page. Own a fetch adapter in ui/src/contracts/ for the /trus methods, with same-origin credentials and TrusResponse decoding. The existing src/main.ts mount still mounts App.vue; these routes bypass the runtime UI POST-only operation client. Replace widget UI only in owned Vue/test paths. Replace the stale Vitest include with test/contracts.spec.ts and src/contracts/**/*.test.ts.
4. Base seams: App.vue is mounted by main.ts and currently passes the runtime UI client to WidgetForm. Reuse that client boundary. WidgetForm has only App.vue and its vitest consumer. Smoke, type parity and daemon-backed tests move in Proof.
5. Build the Web boundary against the stable Contract module while the generated snapshot still contains scaffold types. In Vitest use ui/test/contracts.spec.ts with injected fetch to assert methods, credentials, envelope and session failures, and wire fixtures to check all six deliverables, keyboard state, omitted reasons, signin/signout and 401. In Playwright add contract-layout.spec.ts to testMatch alongside the existing smoke.spec.ts. Start the fixture Vite server on an ephemeral port inside ui/test/contract-layout.spec.ts, await its listen result, and intercept requests with shared wire fixtures. At 1280 and 1600, assert before/after columns do not overlap and keyboard selection and focus work. Use locators and controlled event readiness, no waits. Run `npm --prefix ui test && npm --prefix ui run test:e2e -- test/contract-layout.spec.ts`.
6. Estimate 395 added production lines; line_budget: 454. Removal estimate 165; removal target 140. Test and fixture lines are counted separately.

## Evidence

Strut owns this brief. Plan record paths: `docs/trus-integration/requirements`.
Records: REQ-TRS-0012, REQ-TRS-0004.

Owned paths: `crates/api-types/tests/phase_a_evidence.rs`, `docs/user/`, `.agents/skills/trus-contracts/`, `fixtures/phase-a/FORMAT.md`, `fixtures/phase-a/pairs/`, `fixtures/phase-a/evidence/`, `fixtures/phase-a/test_evidence.py`, `fixtures/phase-a/verify_schema.py`.

Delete: no paths.

### Designed result

1. Test-only interfaces (apply the Shared contract fields):

```rust
fn read_report(input: &str) -> Result<CaseReport, serde_json::Error>;
fn write_report(report: &CaseReport) -> Result<String, serde_json::Error>;
fn read_qa(input: &str) -> Result<QaReview, serde_json::Error>;
fn write_qa(review: &QaReview) -> Result<String, serde_json::Error>;
```

The Python fixture module exposes the equivalent `read_report(text)`, `write_report(report)`,
`read_qa(text)` and `write_qa(review)` using the standard library.

2. File results are a typed report or QA record, or a parser failure with no output file.
3. Own the evidence reference format in fixtures/phase-a/FORMAT.md (points to the Shared contract) and sample JSON in fixtures/phase-a/. Implement test-only readers in fixtures/phase-a/test_evidence.py and crates/api-types/tests/phase_a_evidence.rs that round-trip the same checked-in report and QA files. Provide fixtures/phase-a/verify_schema.py for the external Pydantic comparison, runnable with `uv run --with pydantic python fixtures/phase-a/verify_schema.py` against checked-in pairs. Stage the first batch fixtures for pin, status, evidence report and QA review, including verified-pair examples. Explain bootstrap in docs/user/ and the skill: test the checked-in format first, then submit and verify its own contract. Remove private values and source details that cannot be shared before submission. This bead runs against the additive Contract and does not need daemon or store.
4. No shipped service entry point changes. Proof reads the fixture files and operator workflow.
5. Run the Rust test module and Python unittest in the brief commands. Each reads then writes the same CaseReport and QaReview fixtures and tests key/digest binding and malformed fields. Both consume four representative first-batch inputs. Run verify_schema.py on the checked-in pairs and require exit 0. Docs and skill explain submission, reproduction and removing private sample values. Run `cargo test -p trus-api-types --test phase_a_evidence && python3 -m unittest discover -s fixtures/phase-a -p "test_*.py" && uv run --with pydantic python fixtures/phase-a/verify_schema.py`.
6. Estimate 0 production lines (all reader/writer code is test-only), about 100 fixture/test
   lines and 130 documentation lines. Production line_budget: 0.

## Proof

Lintel owns this brief. Plan record paths: `docs/trus-integration/requirements`. Records: REQ-TRS-0012, REQ-TRS-0004, REQ-TRS-0009, REQ-TRS-0011.

Owned paths: `crates/daemon/src/composition.rs`, `crates/daemon/src/lib.rs`, `crates/daemon/tests/phase_a.rs`, `api/`, `ui/src/api/types.ts`, `ui/test/smoke.spec.ts`, `ui/test/daemon.ts`, `ui/test/parity.mjs`, `config/default.json`, `README.md`, `crates/service/src/layouts/common.rs`, `crates/service/src/layouts/store_map.rs`, `crates/service/src/layouts/sqlite/sqlite.rs`, `crates/schema/membership.toml`, `crates/schema/tests/pairing.rs`, `crates/schema/tests/support/engine_store_contract.rs`, `crates/store-sqlite/tests/membership.rs`, `crates/api-types/src/lib.rs`, `crates/schema/src/lib.rs`, `crates/store-sqlite/src/lib.rs`, `crates/daemon/src/main.rs`, `crates/daemon/src/ops.rs`, `crates/daemon/src/mcp.rs`, `crates/daemon/tests/parity.rs`, `crates/daemon/tests/response_schema.rs`, `crates/daemon/tests/application_storage.rs`, `ui/parity.json`, `boundaries/trus-api-types/trus-api-types.toml`, `schema/widgets/.tbls.yml`, `schema/widgets/sqlite.tbls.json`, `crates/cli/src/lib.rs`, `crates/cli/tests/widget.rs`, `crates/cli/tests/widget_mcp.rs`, `crates/cli/tests/runtime_mcp.rs`, `crates/cli/tests/contracts.rs`, `crates/cli/tests/config_failure.rs`, `crates/cli/tests/support/report_only.rs`, `fixtures/phase-a/export_probe.py`, `ui/src/contracts/wire.ts`.

Delete: crates/cli/tests/widget.rs and crates/cli/tests/widget_mcp.rs after migrating generic coverage.

### Designed result

1. Public shape:

No new public signatures. Proof removes retired widget-only public items and composes the already declared router and app.

2. Use the Shared contract route and outcome table. Consumes store_sqlite::Store, service::Contracts, cli::Command, daemon::routes::contract_routes, ui::ContractApp, WebSessions::new, phase_a::reference_evidence, Contracts::new, daemon::routes::contract_openapi; delivers phase_a::workflow.
3. Wire the real daemon/session/app/store. Merge the live contract_routes into runtime and its state-free contract_openapi() into ops::describe(). Read TRUS_APPROVER_NAME and TRUS_APPROVER_PASSWORD_HASH from operator configuration. In composition construct one Arc<dyn Clock> backed by the runtime system clock and pass clones to Contracts::new and WebSessions::new; the integration test uses one shared fixed clock. Adopt api_types::contract::TrusRequest as the API facade in the handed-off boundary file. Remove legacy widget registrations and consumers, including widget CLI imports, variants, parser arms and widget-specific assertions in the handed-off lib.rs, in one commit. Retarget config_failure.rs and support/report_only.rs to trus export with a fixed pin, preserving CFG.PARSE and daemon-down assertions. Keep shared transport and diagnostics. Move generic report-only/envelope tests from widget.rs to contracts.rs, and generic MCP parity from widget_mcp.rs to runtime_mcp.rs, preserving the old migration and unrelated readiness, Cron and MCP. Adapt parity.rs and ui/test/parity.mjs against ui/parity.json; refresh response and API snapshots with just api-bless and regenerate TypeScript with npm --prefix ui run generate:types. Switch the handed-off ui/src/contracts/wire.ts to type-only re-exports of the matching generated shapes; keep UI import names stable. Keep STORE_NAME and rewrite schema/widgets/{.tbls.yml,sqlite.tbls.json} for all migrated tables via annotations and just schema-bless. No public signature changes in Proof.
4. Base seams: Existing composition serves the executable daemon, CLI and embedded UI. Integration owns schema snapshots, the one E2E acceptance and docs. Keep cron, readiness and observability smoke coverage. Tests drive group outcomes from fixed locked candidates and injected evidence, with no waits or timing assertions.
5. See the numbered integrated acceptance below; these are the only wave-level feature criteria. Run `SC_UI_NODE="$(command -v node)" cargo test -p trus-daemon --test phase_a && just lint && SC_UI_NODE="$(command -v node)" just test && just build-cli && just build-daemon && just api-check && just schema-check && npm --prefix ui run test:e2e -- test/smoke.spec.ts`.
6. Estimate 130 added production lines; line_budget: 150. Removal estimate 1,075 production lines and about 450 widget-only test lines. Production removal target 914; test-removal target 383. Preserve generic coverage from both old test files. Test and fixture lines are counted separately.

### Integrated acceptance (Proof only)

Run items 1–6 using `SC_UI_NODE="$(command -v node)" cargo test -p trus-daemon --test phase_a`
in `crates/daemon/tests/phase_a.rs`. Build real composition on temporary SQLite, inject
the clock and fixed Evidence fixtures, and drive readiness by an explicit signal.

1. Submit the four first-batch definitions. Drop a disposable proposal. Refuse drop
   on locked and released types. Refuse submission with a mismatched schema hash, a failed
   or skipped schema comparison, or empty required_cases without a store write.
2. Sign in, lock a selected group, unlock a mistaken lock and lock again. Check the
   authenticated actor and the exact injected clock timestamp. Anonymous lock, unlock and release fail over HTTP.
3. Export a locked type via the CLI over daemon HTTP with the exact type/version/digest.
   Verify the response carries the stored bytes, a wrong digest returns no definition,
   and Python and Rust both use the same pin. The Rust phase_a.rs test invokes
   `python3 fixtures/phase-a/export_probe.py --origin <bound fixture HTTP origin> --name <type> --version <version> --digest <digest> --expected <fixture file>`
   from the repo root. The probe uses stdlib urllib to read the actual daemon GET /trus/export,
   checks the same stored definition bytes as Rust, and must exit 0. The phase_a test fails
   if the child fails; the explicit cargo command above runs both consumers.
4. Attach case evidence and QA with `trus add --evidence`. Refuse release for missing,
   failed, skipped or mismatched required evidence and stale QA or a stale review token.
   Rerun a failed case under the same lock and verify its replacement invalidates QA.
   Assert the store independently rejects an empty required case list, even with passing QA.
5. Release a valid group with references in one transaction. Cover an already released
   reference and a mutually referenced pair in the group. If a reference is absent or
   omitted, or any member fails a gate, verify no member transitions. Verify released
   definition, reports, QA and pin remain unchanged after attempted edits.
6. Read released evidence and actor/time history for the exported pin.
7. Run `npm --prefix ui run test:e2e -- test/smoke.spec.ts` against the real daemon.
   In ui/test/smoke.spec.ts, compare before/after, status catalogue, type reference,
   evidence/history and group confirmation with the baseline. Run the workspace commands.

### Requirement ownership and verification

The owner implements the listed clause. Proof owns the corresponding feature-level test.
Where a requirement spans both, each separately stated deliverable has one owner.
Numbers refer to MUST bullet order. ADR-TRS-0001 supplies the Store transaction decision.

| Record and clause | Owning brief | Deliverable and check |
| --- | --- | --- |
| REQ-TRS-0001 1, 3, 4 | Contract | Project-scoped type/version pin, exact reference keys and canonical digest. Round-trip keys and vary source bytes and references in the contract test. |
| REQ-TRS-0001 2 | Store | Persist all supplied bytes and provenance. Store tests compare readback, and Proof 3 verifies the locked export. |
| REQ-TRS-0002 1–4 and ADR-TRS-0001 | Store | Three states, proposal-only edits, reversible lock, audited atomic transitions, permanent release. Assert state refusals, re-lock, rollback and direct SQL guards. Proof 1, 2 and 5 exercise the real composition. |
| REQ-TRS-0004 1–3 | Store | Persist current repo/language/case reports and digest-bound QA and enforce the transactional release gate. Verify case replacement, QA renewal and missing, failed or stale evidence. Proof 4 verifies CLI intake and release refusal. |
| REQ-TRS-0004 4 | Evidence | External Python/Rust examples and schema regeneration own execution. Run both format readers and the exact-pair check. Service only verifies submitted data; no model execution dependency. |
| REQ-TRS-0005 1, 3 | CLI | Three daemon-backed commands and add with an evidence manifest. Fake HTTP tests verify exact dispatch; Proof 1–4 runs the real path. |
| REQ-TRS-0005 2 | Service | Require a passing schema comparison and both matching input hashes before calling the store. Verify fail, skip and each hash mismatch leave the store untouched. |
| REQ-TRS-0008 1, 2 | Service | Export only stored bytes for the requested locked/released digest. The pin mismatch returns no definition. Proof 3 compares Rust and Python on one pin. |
| REQ-TRS-0009 1 | Daemon | Trusted actor from an active web session. Test anonymous, expired and logged-out requests; Proof 2 tests the live router. |
| REQ-TRS-0009 2 | Web | Review selected locked types, accepted evidence and QA, and show omissions. Test the review response and confirmation in Vitest. |
| REQ-TRS-0009 3, 4 | Store | Recheck displayed tokens and exact referenced type/version keys in the release transaction. Test stale tokens, mutual references, missing dependencies and group rollback. Proof 5 repeats the feature-level gate. |
| REQ-TRS-0011 1–3 | Web | Home before/after, catalogue, type reference, evidence/history and signed-in group actions. Check keyboard/state in Vitest and layout in Playwright; Proof 6–7 compares the live pages to the baseline. |
| REQ-TRS-0012 1 | Evidence | One skill, consumer docs, privacy guidance and a pre-release format bootstrap for the four first-batch types. Run the checked-in Python/Rust format and schema-pair fixtures. |
| REQ-TRS-0012 2, trus-owned proof | Proof | Run the first-batch flow in the real composition with Rust and Python on the same locked export. Proof 1–6 names the commands. |
| REQ-TRS-0012 2, outside repo | trs-phase-a.acceptance | Owner names the repo. Compare its checked pin bytes, then change a consumer fixture and show its own test fails against the unchanged digest. |
| REQ-TRS-0012 3 | Proof | Verify released definition, case evidence and QA reject edits and pin stays unchanged. Proof 5 tests it. |
