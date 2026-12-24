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
the signed-in session. `StoredType` includes `pin, definition, state, evidence, qa, history`.
List returns summaries with status and release blocker. Drop and evidence return the affected key.
Export returns the pinned definition with existing encoded byte fields unchanged.

## Cut

| Track | Closure | Boundaries |
| --- | --- | --- |
| Contract | Contract | Schema and API types |
| Store, service, CLI, daemon, web | Boundary (five independent briefs) | SQLite, application, native CLI, HTTP, browser |
| Proof | Integration | Composition and acceptance |

The critical path is Contract → one boundary → Proof (three work beads). The graph width is five.
There are ten named must-follow edges across seven work beads and two held review briefs.
The wave cut and reviews are lifecycle gates outside these counts.

## Contract

Strut owns this brief. Plan record paths: `docs/trus-schema/requirements`. Records: REQ-TRS-0001.

Owned paths: `crates/schema/src/lib.rs`, `crates/schema/src/contract.rs`, `crates/schema/tests/contract.rs`, `crates/api-types/src/lib.rs`, `crates/api-types/src/contract.rs`, `crates/api-types/tests/contract.rs`, `boundaries/`, `Cargo.toml`, `Cargo.lock`, `crates/schema/Cargo.toml`, `crates/daemon/Cargo.toml`, `crates/service/Cargo.toml`, `ui/test/contract-wire.json`, `crates/cli/Cargo.toml`, `crates/api-types/Cargo.toml`, `crates/store-sqlite/Cargo.toml`.

Delete: no whole paths; remove superseded items in the owned source files where stated.

### Designed result

1. Public shape:

```rust
pub struct TypeKey { pub name: String, pub version: String }
pub struct Pin { pub key: TypeKey, pub digest: String }
pub enum TypeState { Proposed, Locked, Released }
pub trait ContractStore: Send + Sync {
    async fn get(&self, key: &TypeKey) -> Result<StoredType, StoreError>;
    async fn put_proposal(&self, definition: Definition) -> Result<Pin, StoreError>;
    async fn drop_proposal(&self, key: &TypeKey) -> Result<(), StoreError>;
    async fn record_evidence(&self, pin: &Pin, input: EvidenceInput) -> Result<(), StoreError>;
    async fn transition(&self, request: TransitionRequest, actor: Actor) -> Result<Vec<StoredType>, StoreError>;
}
pub fn digest(key: &TypeKey, definition: &Definition) -> Digest;
pub enum TrusRequest { Add(AddRequest), Evidence(EvidenceRequest), Drop(TypeKey), Export(Pin), List, Show(TypeKey), Transition(GroupRequest) }
pub trait ContractApplication: Clone + Send + Sync + 'static {
    fn handle(&self, request: TrusRequest, actor: Option<Actor>) -> impl Future<Output = Result<TrusResponse, Fault>> + Send;
}
```

2. Outcomes use the common wire and exit table. Fields consumed: none; outputs: TypeKey, ContractStore, TrusRequest, ErrorCode.
3. Added public items are listed above. Add contract types, a fixed in-memory store double, and a request/application fake usable by daemon and CLI tests. Own workspace and affected crate manifests up front, and provide the shared UI wire fixture. Retire widget-only public DTOs and operation IDs with their named consumers. Keep Cron and readiness APIs.
4. Base seams: API type consumers at the base are cli/lib.rs, daemon/ops.rs, daemon/routes.rs, daemon/mcp.rs and service/lib.rs; OpenAPI and generated UI types follow the wire. Schema consumers are store-sqlite and service. Update those users through the listed boundary beads. Preserve cron, observability and readiness.
5. Deterministic acceptance: Add contract types, a fixed in-memory store double, and a request/application fake usable by daemon and CLI tests. Own workspace and affected crate manifests up front, and provide the shared UI wire fixture. Retire widget-only public DTOs and operation IDs with their named consumers. Keep Cron and readiness APIs. Run `cargo test -p trus-schema -p trus-api-types`.
6. Estimate 135 added lines. line_budget: 155. Removal estimate 95 lines; removal target 81 lines at about 85%.

## Store

Trestle owns this brief. Plan record paths: `docs/trus-store-sqlite/requirements`. Records: REQ-TRS-0002, REQ-TRS-0008, ADR-TRS-0001.

Owned paths: `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/src/contract.rs`, `crates/store-sqlite/migrations/0002_contracts.sql`, `crates/store-sqlite/tests/contract.rs`.

Delete: no whole paths; remove superseded items in the owned source files where stated.

### Designed result

1. Public shape:

```rust
impl ContractStore for Store { /* Contract bead signatures */ }
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError>;
```

2. Outcomes use the common wire and exit table. Fields consumed: ContractStore; outputs: store_sqlite::Store.
3. Added public items are listed above. Replace widget functions with the type store. Keep existing applied migration history so an existing scaffold database opens. Use the SharedDb transaction fixture from trus e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626, crates/store-sqlite/tests/shareddb_spike.rs. Prove guards with direct SQL and rollback with a controlled failure.
4. Base seams: Existing facade consumers are service and daemon readiness/composition via Stores. A referenced legacy migration can be applied to an existing app database; retain it and test upgrading from it. No CLI links the SQL adapter.
5. Deterministic acceptance: Replace widget functions with the type store. Keep existing applied migration history so an existing scaffold database opens. Use the SharedDb transaction fixture from trus e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626, crates/store-sqlite/tests/shareddb_spike.rs. Prove guards with direct SQL and rollback with a controlled failure. Run `cargo test -p trus-store-sqlite`.
6. Estimate 290 added lines. line_budget: 334. Removal estimate 65 lines; removal target 55 lines at about 85%.

## Service

Trestle owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0004, REQ-TRS-0009.

Owned paths: `crates/service/src/lib.rs`, `crates/service/src/contracts.rs`, `crates/service/tests/contracts.rs`.

Delete: no whole paths; remove superseded items in the owned source files where stated.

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

2. Outcomes use the common wire and exit table. Fields consumed: ContractStore, TypeKey; outputs: service::Contracts.
3. Added public items are listed above. Replace widget-only service facade members, retain readiness and store selection for daemon. Stub only the lower port in tests. Check both input hashes, case/QA binding and group reference readiness. Store rechecks state and reviewed revisions inside its transaction.
4. Base seams: The existing service exposes Stores and widget operations to daemon routes, ops and mcp. Keep non-widget store selection and readiness so cron and observability retain composition. Daemon consumes the contract application interface, verified with a fake until Proof.
5. Deterministic acceptance: Replace widget-only service facade members, retain readiness and store selection for daemon. Stub only the lower port in tests. Check both input hashes, case/QA binding and group reference readiness. Store rechecks state and reviewed revisions inside its transaction. Run `cargo test -p trus-service`.
6. Estimate 245 added lines. line_budget: 282. Removal estimate 45 lines; removal target 38 lines at about 85%.

## Cli

Strut owns this brief. Plan record paths: `docs/trus-cli/requirements`. Records: REQ-TRS-0005, REQ-TRS-0008.

Owned paths: `crates/cli/src/lib.rs`, `crates/cli/src/main.rs`, `crates/cli/tests/contracts.rs`, `crates/cli/tests/widget.rs`, `crates/cli/tests/widget_mcp.rs`.

Delete: crates/cli/tests/widget.rs, crates/cli/tests/widget_mcp.rs.

### Designed result

1. Public shape:

```rust
pub fn parse(args: &[String]) -> Result<Command, ParseError>;
pub async fn execute(operation: Operation) -> (ExitCode, String);
```

2. Outcomes use the common wire and exit table. Fields consumed: TrusRequest, ErrorCode; outputs: cli::Command.
3. Added public items are listed above. Replace widget subcommands with add/drop/export and keep CLI-to-daemon JSON envelopes and CLI-only daemon subprocess behavior. Preserve cron, conditional MCP launcher and diagnostics. Fake HTTP proves pinned credentials/fields, exact payload and no approval subcommands.
4. Base seams: The entry point is cli/main.rs; CLI tests consume parse/execute and HTTP output. Existing widget CLI/MCP test files are replaced by contract cases. Cron commands and daemon spawning retain their existing paths.
5. Deterministic acceptance: Replace widget subcommands with add/drop/export and keep CLI-to-daemon JSON envelopes and CLI-only daemon subprocess behavior. Preserve cron, conditional MCP launcher and diagnostics. Fake HTTP proves pinned credentials/fields, exact payload and no approval subcommands. Run `cargo test -p trus-cli`.
6. Estimate 125 added lines. line_budget: 144. Removal estimate 290 lines; removal target 246 lines at about 85%.

## Daemon

Lintel owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0009.

Owned paths: `crates/daemon/src/routes.rs`, `crates/daemon/src/ops.rs`, `crates/daemon/src/mcp.rs`, `crates/daemon/src/auth.rs`, `crates/daemon/tests/contracts.rs`.

Delete: no whole paths; remove superseded items in the owned source files where stated.

### Designed result

1. Public shape:

```rust
pub fn contract_routes<A: ContractApplication>(contracts: A, web: WebSessions) -> axum::Router;
pub fn actor_from_session(headers: &HeaderMap, web: &WebSessions) -> Result<Actor, Fault>;
```

2. Outcomes use the common wire and exit table. Fields consumed: TrusRequest, ErrorCode; outputs: daemon::routes::contract_routes.
3. Added public items are listed above. Register replaceable HTTP routes. Existing readiness and cron stay registered. Remove widget-only HTTP/MCP registrations without adding new MCP operations. Reject unauthenticated/expired requests on each group route; the CLI-facing routes never perform group changes. Test with a fake application and explicit fixed sessions.
4. Base seams: HTTP consumers are CLI and UI, including the generated OpenAPI client. MCP and readiness probes consume registration and route behavior, so preserve their non-widget paths and test the sample removal. Never source actor names from request bodies.
5. Deterministic acceptance: Register replaceable HTTP routes. Existing readiness and cron stay registered. Remove widget-only HTTP/MCP registrations without adding new MCP operations. Reject unauthenticated/expired requests on each group route; the CLI-facing routes never perform group changes. Test with a fake application and explicit fixed sessions. Run `cargo test -p trus-daemon`.
6. Estimate 220 added lines. line_budget: 253. Removal estimate 85 lines; removal target 72 lines at about 85%.

## Web

Lintel owns this brief. Plan record paths: `docs/trus-web/requirements`. Records: REQ-TRS-0011.

Owned paths: `ui/src/App.vue`, `ui/src/contracts/`, `ui/src/WidgetForm.vue`, `ui/test/contracts.spec.ts`, `ui/test/WidgetForm.test.ts`.

Delete: ui/src/WidgetForm.vue, ui/test/WidgetForm.test.ts.

### Designed result

1. Public shape:

```typescript
type Pin = { key: { name: string; version: string }; digest: string };
type GroupRequest = { action: "lock" | "unlock" | "release"; selection: ReviewedType[] };
async function transition(request: GroupRequest): Promise<StoredType[]>;
```

2. Outcomes use the common wire and exit table. Fields consumed: TrusRequest, ErrorCode; outputs: ui::ContractApp.
3. Added public items are listed above. Replace WidgetForm in App.vue. Render the five approved views off the agreed wire fixture; preserve sc-runtime mounting. Keep transition confirmation and case evidence drill-down. Test keyboard, statuses, stored diff and missing evidence without timed assertions.
4. Base seams: App.vue is mounted by main.ts and currently passes the runtime UI client to WidgetForm. Reuse that client boundary. WidgetForm has only App.vue and its vitest consumer. Smoke, type parity and daemon-backed tests move in Proof.
5. Deterministic acceptance: Replace WidgetForm in App.vue. Render the five approved views off the agreed wire fixture; preserve sc-runtime mounting. Keep transition confirmation and case evidence drill-down. Test keyboard, statuses, stored diff and missing evidence without timed assertions. Run `npm --prefix ui run test`.
6. Estimate 310 added lines. line_budget: 356. Removal estimate 165 lines; removal target 140 lines at about 85%.

## Proof

Lintel owns this brief. Plan record paths: `docs/trus-integration/requirements`. Records: REQ-TRS-0012, REQ-TRS-0004, REQ-TRS-0009, REQ-TRS-0011.

Owned paths: `crates/daemon/src/composition.rs`, `crates/daemon/src/lib.rs`, `crates/daemon/tests/phase_a.rs`, `api/`, `ui/src/api/types.ts`, `ui/test/smoke.spec.ts`, `ui/test/daemon.ts`, `ui/test/parity.mjs`, `schema/widgets/`, `config/default.json`, `README.md`, `docs/user/`, `fixtures/phase-a/`, `.agents/skills/trus-contracts/`.

Delete: schema/widgets/.tbls.yml, schema/widgets/sqlite.tbls.json.

### Designed result

1. Public shape:

```rust
pub async fn start(/* existing runtime inputs */) -> Result<(), sc_runtime::RuntimeError>;
```

2. Outcomes use the common wire and exit table. Fields consumed: store_sqlite::Store, service::Contracts, cli::Command, daemon::routes::contract_routes, ui::ContractApp; outputs: phase_a::workflow.
3. Added public items are listed above. Wire the real store, service, HTTP and UI in the existing composition root. Replace sample-based smoke steps and regenerate OpenAPI and TypeScript. Retire the widget schema exports and matching config only after verifying no consumer remains. Keep old migration compatibility. Own the sole integrated propose/lock/unlock/evidence/release/export acceptance, docs and one skill. The outside repo named in .3 gates phase acceptance only.
4. Base seams: Existing composition serves the executable daemon, CLI and embedded UI. Integration owns schema snapshots, the one E2E acceptance and docs. Keep cron, readiness and observability smoke coverage. Tests drive group outcomes from fixed locked candidates and injected evidence, with no waits or timing assertions.
5. Deterministic acceptance: Wire the real store, service, HTTP and UI in the existing composition root. Replace sample-based smoke steps and regenerate OpenAPI and TypeScript. Retire the widget schema exports and matching config only after verifying no consumer remains. Keep old migration compatibility. Own the sole integrated propose/lock/unlock/evidence/release/export acceptance, docs and one skill. The outside repo named in .3 gates phase acceptance only. Run `just lint && SC_UI_NODE="$(command -v node)" just test && just build-cli && just build-daemon && just api-check && just schema-check`.
6. Estimate 110 added lines. line_budget: 126. Removal estimate 125 lines; removal target 106 lines at about 85%.
