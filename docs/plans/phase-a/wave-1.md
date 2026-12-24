# Wave 1 — type release MVP

Single review cycle across one product workflow. Owner-approved scope is in the PRD. Wave branch: `wave/phase-a-1`. Base commit is assigned when the actual wave branch is cut.

Use one trus response shape: success `{ok:true,data:<result>}` and failure
`{ok:false,error:{code,message}}`. Success maps HTTP 200 and CLI exit 0. Parse/invalid inputs:
400/2 `INPUT_INVALID`; absent type: 404/1 `NOT_FOUND`; bad pin: 409/1 `PIN_MISMATCH`;
wrong state or stale review: 409/1 `STATE_CONFLICT`; missing/failed evidence or QA:
409/1 `EVIDENCE_REQUIRED`; unresolved group reference: 409/1 `DEPENDENCY_UNRELEASED`;
anonymous/expired: 401/1 `SESSION_REQUIRED`; storage/transport failure: 500/1
`UNAVAILABLE`. Keep scaffold help/usage formatting. Never return a definition after a pin error.

`Definition` carries model/schema bytes, renderings, samples, optional layout and enum data,
references and required case IDs. `AddRequest` carries `key`, `definition` and `schema_match`
with both input hashes. `EvidenceRequest` carries `pin` and either `report` or `qa`.
Case rows carry `repo, language, suite, case_id, outcome, revision, artifacts`.
`GroupRequest` carries an action and selected key/digest/review tokens. The actor is assigned from
the signed-in session. `StoredType` includes `pin, definition, schema_match, state, evidence, qa, history`.
List returns summaries with status and release blocker. Drop and evidence return the affected key.
Export returns the pinned definition with existing encoded byte fields unchanged.
Web sign-in is POST /trus/session with SignInRequest. Success returns SessionInfo and an
opaque session cookie. Web sign-out is DELETE /trus/session with no body, returning
`{signed_out:true}` and clearing the cookie. Invalid credentials, missing sessions and
expired sessions use SESSION_REQUIRED; malformed input uses INPUT_INVALID.

## Cut

| Track | Closure | Boundaries |
| --- | --- | --- |
| Contract | Contract, additive | Schema and API types |
| Store, service, CLI, daemon, web | Boundary (five independent briefs) | SQLite, application, native CLI, HTTP, browser |
| Proof | Integration | Composition and acceptance |

The critical path is Contract → one boundary → Proof (three work beads). The graph width is five.
There are ten named must-follow edges across seven work beads and two held review briefs.
Strut owns 480 estimated additions, Trestle 535 and Lintel 420.
Contract initially adds only. The API, schema and SQLite library entry files have an explicit
sequential handoff to Proof after all boundary beads stop using the old widget seams. No two
beads edit the same file in parallel, and the handoff needs no new graph edge. Proof owns the
legacy-only Service layout edits (estimated 190 deletions) as part of its cleanup.
The wave cut and reviews are lifecycle gates outside these counts.

## Contract

Strut owns this brief. Plan record paths: `docs/trus-schema/requirements`. Records: REQ-TRS-0001.

Owned paths: `crates/schema/src/lib.rs`, `crates/schema/src/contract.rs`, `crates/schema/tests/contract.rs`, `crates/api-types/src/lib.rs`, `crates/api-types/src/contract.rs`, `crates/api-types/tests/contract.rs`, `boundaries/`, `Cargo.toml`, `Cargo.lock`, `crates/schema/Cargo.toml`, `crates/daemon/Cargo.toml`, `crates/service/Cargo.toml`, `ui/test/contract-wire.json`, `crates/cli/Cargo.toml`, `crates/api-types/Cargo.toml`, `crates/store-sqlite/Cargo.toml`.

Delete: no full paths.

### Designed result

1. Public shape:

```rust
pub struct TypeKey { pub name: String, pub version: String }
pub struct Pin { pub key: TypeKey, pub digest: String }
pub enum TypeState { Proposed, Locked, Released }
pub struct SignInRequest { pub name: String, pub password: String }
pub struct SessionInfo { pub name: String, pub expires_at: u64 }
pub trait ContractStore: Send + Sync {
    fn get(&self, key: &TypeKey) -> impl Future<Output = Result<StoredType, StoreError>> + Send;
    fn list(&self) -> impl Future<Output = Result<Vec<TypeSummary>, StoreError>> + Send;
    fn put_proposal(&self, key: TypeKey, definition: Definition, schema_match: SchemaMatch)
        -> impl Future<Output = Result<Pin, StoreError>> + Send;
    fn drop_proposal(&self, key: &TypeKey) -> impl Future<Output = Result<(), StoreError>> + Send;
    fn record_evidence(&self, pin: &Pin, input: EvidenceInput)
        -> impl Future<Output = Result<(), StoreError>> + Send;
    fn transition(&self, request: TransitionRequest, actor: Actor)
        -> impl Future<Output = Result<Vec<StoredType>, StoreError>> + Send;
}
pub fn digest(key: &TypeKey, definition: &Definition) -> Digest;
pub enum TrusRequest { Add(AddRequest), Evidence(EvidenceRequest), Drop(TypeKey), Export(Pin), List, Show(TypeKey), Transition(GroupRequest) }
pub trait ContractApplication: Clone + Send + Sync + 'static {
    fn handle(&self, request: TrusRequest, actor: Option<Actor>) -> impl Future<Output = Result<TrusResponse, Fault>> + Send;
}
```

2. Outcomes use the common wire and exit table. Fields consumed: none; outputs: TypeKey, ContractStore, TrusRequest, ErrorCode, ContractApplication, SignInRequest, SessionInfo.
3. Add the contract types, fixed memory-store double, application test double and UI wire fixture. Leave all widget public items, existing registration and legacy tests buildable. Own workspace and affected manifests up front. Plan no removals in this bead.
4. Base seams: API type consumers at the base are cli/lib.rs, daemon/ops.rs, daemon/routes.rs, daemon/mcp.rs and service/lib.rs; OpenAPI and generated UI types follow the wire. Schema consumers are store-sqlite and service. Update those users through the listed boundary beads. Preserve cron, observability and readiness.
5. Deterministic acceptance: Compile a generic caller that requires a Send future from each store method. Use a memory store to round-trip the keyed proposal and stored schema-match report through get/list. Serialize sign-in and sign-out envelopes, pin mismatch and missing session error fixtures. Check the pre-existing workspace and boundary validation still pass. Run `cargo test -p trus-schema -p trus-api-types`.
6. Estimate 135 added lines. line_budget: 155. Removal estimate 0 lines; removal target 0 lines.

## Store

Trestle owns this brief. Plan record paths: `docs/trus-store-sqlite/requirements`. Records: REQ-TRS-0002, REQ-TRS-0008, ADR-TRS-0001.

Owned paths: `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/src/contract.rs`, `crates/store-sqlite/migrations/0002_contracts.sql`, `crates/store-sqlite/tests/contract.rs`.

Delete: no full paths.

### Designed result

1. Public shape:

```rust
impl ContractStore for Store { /* Contract bead signatures */ }
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError>;
```

2. Outcomes use the common wire and exit table. Fields consumed: ContractStore; outputs: store_sqlite::Store.
3. Implement the new port and migration next to the existing widget adapter. Retain legacy callable functions until Proof removes their consumers. Keep the applied migration. Reuse the relevant transaction fixture from trus commit e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626, crates/store-sqlite/tests/shareddb_spike.rs.
4. Base seams: Existing facade consumers are service and daemon readiness/composition via Stores. A referenced legacy migration can be applied to an existing app database; retain it and test upgrading from it. No CLI links the SQL adapter.
5. Deterministic acceptance: Use a temporary SQLite database to retain both input hashes in schema_match and list the proposed type. Inject a failure on the second member of a group and assert rollback. Check STATE_CONFLICT for invalid transitions and direct SQL refusal of released-row and evidence mutation. Run `cargo test -p trus-store-sqlite`.
6. Estimate 290 added lines. line_budget: 334. Removal estimate 0 lines; removal target 0 lines.

## Service

Trestle owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0004, REQ-TRS-0009.

Owned paths: `crates/service/src/lib.rs`, `crates/service/src/contracts.rs`, `crates/service/tests/contracts.rs`.

Delete: no full paths.

### Designed result

1. Public shape:

```rust
pub struct Contracts<S> { /* injected contract store */ }
impl<S: ContractStore> ContractApplication for Contracts<S> { /* shared handle signature */ }
impl<S: ContractStore> Contracts<S> {
    pub async fn submit(&self, input: AddRequest) -> Result<Pin, Fault>;
    pub async fn evidence(&self, input: EvidenceRequest) -> Result<(), Fault>;
    pub async fn drop(&self, key: TypeKey) -> Result<(), Fault>;
    pub async fn export(&self, pin: Pin) -> Result<Definition, Fault>;
    pub async fn transition(&self, req: GroupRequest, actor: Actor) -> Result<Vec<StoredType>, Fault>;
}
```

2. Outcomes use the common wire and exit table. Fields consumed: ContractStore, TypeKey, ContractApplication; outputs: service::Contracts.
3. Implement Contracts alongside existing Stores/readiness and widget facade. New contract requests never call widget operations. Leave the legacy callable layout paths until Proof cuts their remaining callers.
4. Base seams: The existing service exposes Stores and widget operations to daemon routes, ops and mcp. Keep non-widget store selection and readiness so cron and observability retain composition. Daemon consumes the contract application interface, verified with a fake until Proof.
5. Deterministic acceptance: Use a fixed store double to reject either schema input hash mismatch as INPUT_INVALID before any write. Reject a bad pin as PIN_MISMATCH and missing or stale QA as EVIDENCE_REQUIRED. Reject an absent group dependency as DEPENDENCY_UNRELEASED and accept mutual references when both are selected. Run `cargo test -p trus-service`.
6. Estimate 245 added lines. line_budget: 282. Removal estimate 0 lines; removal target 0 lines.

## Cli

Strut owns this brief. Plan record paths: `docs/trus-cli/requirements`. Records: REQ-TRS-0005, REQ-TRS-0008.

Owned paths: `crates/cli/src/lib.rs`, `crates/cli/src/main.rs`, `crates/cli/tests/contracts.rs`, `crates/cli/tests/widget.rs`, `crates/cli/tests/widget_mcp.rs`, `crates/cli/tests/config_failure.rs`, `crates/cli/tests/support/report_only.rs`, `crates/cli/tests/open/sqlite.rs`.

Delete: crates/cli/tests/widget.rs, crates/cli/tests/widget_mcp.rs

### Designed result

1. Public shape:

```rust
pub fn parse(args: &[String]) -> Result<Command, ParseError>;
pub async fn execute(operation: Operation) -> (ExitCode, String);
```

2. Outcomes use the common wire and exit table. Fields consumed: TrusRequest, ErrorCode; outputs: cli::Command.
3. Replace widget commands with add/drop/export over daemon HTTP. Update the owned command tests and shared fixtures. Keep help, config reporting, cron and daemon spawning paths.
4. Base seams: The entry point is cli/main.rs; CLI tests consume parse/execute and HTTP output. Existing widget CLI/MCP test files are replaced by contract cases. Cron commands and daemon spawning retain their existing paths.
5. Deterministic acceptance: Use a fake HTTP transport to assert exact add/evidence/drop/export fields and bytes. Assert INVALID input exits 2 with INPUT_INVALID and bad pins exit 1 with PIN_MISMATCH. Verify no lock/unlock/release subcommand, and retain existing config and recovery assertions. Run `cargo test -p trus-cli`.
6. Estimate 125 added lines. line_budget: 144. Removal estimate 290 lines; removal target 246 lines.

## Daemon

Strut owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0009.

Owned paths: `crates/daemon/src/routes.rs`, `crates/daemon/src/ops.rs`, `crates/daemon/src/mcp.rs`, `crates/daemon/src/auth.rs`, `crates/daemon/tests/contracts.rs`, `crates/daemon/tests/parity.rs`, `crates/daemon/tests/application_storage.rs`, `crates/daemon/tests/response_schema.rs`.

Delete: no full paths.

### Designed result

1. Public shape:

```rust
pub struct ApproverConfig { pub name: String, pub password_hash: String }
pub trait Clock: Send + Sync { fn now_seconds(&self) -> u64; }
pub struct WebSessions { /* credential verifier, clock, in-memory session tokens */ }
impl WebSessions {
    pub fn new(config: ApproverConfig, clock: Arc<dyn Clock>) -> Result<Self, Fault>;
    pub fn sign_in(&self, input: SignInRequest) -> Result<(SessionToken, SessionInfo), Fault>;
    pub fn sign_out(&self, token: &SessionToken);
    pub fn actor(&self, token: &SessionToken) -> Result<Actor, Fault>;
}
pub fn contract_routes<A: ContractApplication>(contracts: A, web: WebSessions) -> axum::Router;
```

2. Outcomes use the common wire and exit table. Fields consumed: TrusRequest, ErrorCode, ContractApplication, SignInRequest, SessionInfo; outputs: daemon::routes::contract_routes, WebSessions::new.
3. Register the web session POST and DELETE routes, and derive the transition actor from the opaque cookie. Read the configured name and hashed credential passed from Proof, verify with an established password-hash implementation, keep sessions in memory, and expire them after an eight-hour TTL via the injected clock. Clear/revoke on sign-out and reject foreign origins on cookie-authenticated writes. Preserve existing readiness, cron and non-widget MCP operations. Remove widget routes and update owned tests once contract routes replace them.
4. Base seams: HTTP consumers are CLI and UI, including the generated OpenAPI client. MCP and readiness probes consume registration and route behavior, so preserve their non-widget paths and test the sample removal. Never source actor names from request bodies.
5. Deterministic acceptance: Inject a fixed clock. Verify wrong password, absent/invalid/expired cookie and post-sign-out actions return SESSION_REQUIRED on lock, unlock and release. Test the exact expiry boundary without sleeps, same-origin refusal, and verify submitted actor-like JSON cannot replace the authenticated name. Run `cargo test -p trus-daemon`.
6. Estimate 220 added lines. line_budget: 253. Removal estimate 85 lines; removal target 72 lines.

## Web

Lintel owns this brief. Plan record paths: `docs/trus-web/requirements`. Records: REQ-TRS-0011.

Owned paths: `ui/src/App.vue`, `ui/src/contracts/`, `ui/src/WidgetForm.vue`, `ui/test/contracts.spec.ts`, `ui/test/WidgetForm.test.ts`.

Delete: ui/src/WidgetForm.vue, ui/test/WidgetForm.test.ts

### Designed result

1. Public shape:

```typescript
type Pin = { key: { name: string; version: string }; digest: string };
type GroupRequest = { action: "lock" | "unlock" | "release"; selection: ReviewedType[] };
async function transition(request: GroupRequest): Promise<StoredType[]>;
async function signIn(request: { name: string; password: string }): Promise<SessionInfo>;
async function signOut(): Promise<void>;
```

2. Outcomes use the common wire and exit table. Fields consumed: TrusRequest, ErrorCode, SignInRequest, SessionInfo; outputs: ui::ContractApp.
3. Build the baseline views and sign-in/sign-out against the agreed wire fixture. The sign-in page sends the name and password to POST /trus/session and keeps no credential locally. Sign-out sends DELETE /trus/session. On HTTP 401, preserve the requested view and ask the user to sign in. Keep the runtime UI mount.
4. Base seams: App.vue is mounted by main.ts and currently passes the runtime UI client to WidgetForm. Reuse that client boundary. WidgetForm has only App.vue and its vitest consumer. Smoke, type parity and daemon-backed tests move in Proof.
5. Deterministic acceptance: Using fixed HTTP responses, test successful sign-in, refusal retaining the requested view, sign-out clearing available transitions, missing-evidence messaging, and keyboard-driven selection and release confirmation. Check before/after wrapping and keyboard access at 1280 and 1600 pixels. Run `npm --prefix ui run test`.
6. Estimate 310 added lines. line_budget: 356. Removal estimate 165 lines; removal target 140 lines.

## Proof

Lintel owns this brief. Plan record paths: `docs/trus-integration/requirements`. Records: REQ-TRS-0012, REQ-TRS-0004, REQ-TRS-0009, REQ-TRS-0011.

Owned paths: `crates/daemon/src/composition.rs`, `crates/daemon/src/lib.rs`, `crates/daemon/src/main.rs`, `crates/daemon/tests/phase_a.rs`, `api/`, `ui/src/api/types.ts`, `ui/test/smoke.spec.ts`, `ui/test/daemon.ts`, `ui/test/parity.mjs`, `schema/widgets/`, `config/default.json`, `README.md`, `docs/user/`, `fixtures/phase-a/`, `.agents/skills/trus-contracts/`, `crates/service/src/layouts/common.rs`, `crates/service/src/layouts/store_map.rs`, `crates/service/src/layouts/sqlite/sqlite.rs`, `crates/schema/membership.toml`, `crates/schema/tests/pairing.rs`, `crates/schema/tests/support/engine_store_contract.rs`, `crates/store-sqlite/tests/membership.rs`, `crates/api-types/src/lib.rs`, `crates/schema/src/lib.rs`, `crates/store-sqlite/src/lib.rs`.

Delete: schema/widgets/.tbls.yml, schema/widgets/sqlite.tbls.json.

### Designed result

1. Public shape:

```rust
pub async fn start(/* existing runtime inputs */) -> Result<(), sc_runtime::RuntimeError>;
```

2. Outcomes use the common wire and exit table. Fields consumed: store_sqlite::Store, service::Contracts, cli::Command, daemon::routes::contract_routes, ui::ContractApp, WebSessions::new; outputs: phase_a::workflow.
3. Wire the real app, store, sessions and UI. Read TRUS_APPROVER_NAME and TRUS_APPROVER_PASSWORD_HASH from operator configuration and pass them to WebSessions::new with the production clock. Keep credentials outside committed config. After the live adapters stop calling widget code, remove remaining widget public items from the three handed-off library files and the service layouts. Replace widget-specific cases with contract coverage in schema pairing/support and SQLite membership tests. Preserve generic engine-store and membership assertions, transport diagnostic fixtures and existing migration compatibility. Remove widget-only startup text in daemon main, regenerate snapshots, and ship docs and one skill.
4. Base seams: Existing composition serves the executable daemon, CLI and embedded UI. Integration owns schema snapshots, the one E2E acceptance and docs. Keep cron, readiness and observability smoke coverage. Tests drive group outcomes from fixed locked candidates and injected evidence, with no waits or timing assertions.
5. Deterministic acceptance: With a temporary database and a controlled session clock, prove proposal deposit, lock and unlock, failed release without QA, atomic valid group release, recorded actor/time, exact export and audit display. Run Python and Rust cases against the same pin. The owner-named outside repo remains an acceptance prerequisite only. Run `just lint && SC_UI_NODE="$(command -v node)" just test && just build-cli && just build-daemon && just api-check && just schema-check`.
6. Estimate 110 added lines. line_budget: 126. Removal estimate 1000 lines; removal target 850 lines.
