# Wave 1 — type release MVP

Single review cycle across one product workflow. Owner-approved scope is in the PRD. Wave branch: `wave/phase-a-1`. Base commit is assigned when the actual wave branch is cut.

## Cut

Contract → six independent boundaries → Proof. Critical path: three work steps. Width: six.
There are twelve named must-follow edges across eight work briefs and two held review briefs.

Total estimate: 2,303 added production lines, excluding tests, docs and fixtures. The phase-wide production cap is 2,400.
Contract 343, Store 482, Service 307, CLI 226, Daemon 327, Web 466, Evidence 0 and Proof 152.

The additive Contract leaves the widget sample buildable. Daemon adds the new routes without
changing the existing active registration or snapshots. Proof owns the sequential cleanup after
all existing widget consumers are retired. Store passes the schema membership checks before
handing the touched tests, membership file and annotation to Proof. Daemon adds an OpenAPI
description that needs no live store or session configuration. Web compiles against the
additive contract's stable TypeScript module while the generated snapshot still describes
the scaffold. Proof owns the final snapshot and the stable module's handoff.

## Shared contract

Contract owns the definitions below once. Store, Service, CLI, Daemon, Web and Evidence consume
them. Domain types, the typed store port and digest/key helpers live in
`crates/schema/src/contract.rs`. ExportDocument is a domain port result re-exported with the
wire types; wire structs
and `ContractApplication` live in `crates/api-types/src/contract.rs`. The API crate re-exports
domain shapes from schema. The configured daemon database supplies project scope. CLI pins
select that daemon and identify the type, version and digest within its project. These are signatures and field layouts. Visibility, serde and schema
derives are part of the contract bead.

```rust
type Digest = String;             // exactly 64 lowercase hexadecimal digits
type Json = serde_json::Value;
struct TypeKey { name: String, version: String }
struct Pin { key: TypeKey, digest: Digest }
enum TypeState { Draft, Proposed, Locked, Released }  // draft, proposed, locked, released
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
struct FirstReview { pin: Pin, reviewer: String, outcome: Outcome, notes: String }
enum SignOffStage { First, Qa }  // first, qa
struct SignOff {
    stage: SignOffStage, reviewer: String, outcome: Outcome, notes: String, at: u64,
    evidence_digest: Option<Digest>,
}
struct Artifact { path: String, digest: Digest }
struct CaseReport {
    case: CaseKey, outcome: Outcome, repo_url: String, commit: String, command: String, artifacts: Vec<Artifact>,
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
enum HistoryAction { Propose, Lock, Unlock, Release }  // propose, lock, unlock, release
struct HistoryEntry { action: HistoryAction, actor: String, at: u64 }
struct ExportDocument { definition_json: String }
struct StoredType {
    pin: Pin, definition: Definition, schema_match: SchemaMatch, state: TypeState,
    sign_offs: Vec<SignOff>, lock_id: Option<String>,
    reports: Vec<CaseReport>, evidence_digest: Digest,
    review_token: Digest, history: Vec<HistoryEntry>, used_by: Vec<Pin>,
}
enum ChangeKind { Added, Changed, Unchanged } // added, changed, unchanged
struct TypeSummary {
    pin: Pin, kind: String, state: TypeState, previous: Option<Pin>,
    before: Option<String>, after: String, change: ChangeKind, release_blocker: Option<Omission>,
    review_token: Digest,
    released_order: Option<u64>, released_at: Option<u64>,
    passing_languages: Vec<String>, last_change: Option<HistoryEntry>,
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
    Add(AddRequest), FirstReview(FirstReview), Evidence(EvidenceRequest), Drop(TypeKey), Export(Pin),
    List(Option<String>), Show(TypeKey), Review(GroupRequest), Transition(GroupRequest),
}
trait Clock: Send + Sync { fn now_seconds(&self) -> u64; }
trait ContractStore: Send + Sync + 'static {
    fn get(&self, key: &TypeKey) -> impl Future<Output = Result<StoredType, Fault>> + Send;
    fn export(&self, pin: &Pin) -> impl Future<Output = Result<ExportDocument, Fault>> + Send;
    fn list(&self, version: Option<&str>) -> impl Future<Output = Result<Vec<TypeSummary>, Fault>> + Send;
    fn put_draft(&self, input: AddRequest) -> impl Future<Output = Result<Pin, Fault>> + Send;
    fn first_review(&self, input: FirstReview, at: u64) -> impl Future<Output = Result<(), Fault>> + Send;
    fn drop_unlocked(&self, key: &TypeKey) -> impl Future<Output = Result<(), Fault>> + Send;
    fn record_evidence(&self, input: EvidenceRequest, at: u64) -> impl Future<Output = Result<(), Fault>> + Send;
    fn review(&self, request: GroupRequest) -> impl Future<Output = Result<GroupReview, Fault>> + Send;
    fn transition(&self, request: TransitionRequest) -> impl Future<Output = Result<Vec<StoredType>, Fault>> + Send;
}
trait ContractApplication: Clone + Send + Sync + 'static {
    fn handle(&self, request: TrusRequest, actor: Option<Actor>)
        -> impl Future<Output = Result<Json, Fault>> + Send;
}
fn sha256_hex(bytes: &[u8]) -> Digest;
fn validate_key(key: &TypeKey) -> Result<(), Fault>;
fn valid_signer_part(value: &str) -> bool;
fn canonical_definition(definition: &Definition) -> String;
fn digest(key: &TypeKey, definition: &Definition) -> Digest;
fn evidence_digest(pin: &Pin, lock_id: &str, reports: &[CaseReport]) -> Digest;
fn review_token(pin: &Pin, state: TypeState, lock_id: Option<&str>,
    evidence: &Digest, qa_sign_offs: &[SignOff]) -> Digest;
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
type TypeState = "draft"|"proposed"|"locked"|"released";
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
type FirstReview = {pin:Pin;reviewer:string;outcome:Outcome;notes:string};
type SignOff = {stage:"first"|"qa";reviewer:string;outcome:Outcome;notes:string;at:number;evidence_digest:Digest|null};
type Artifact = {path:string;digest:Digest};
type CaseReport = {case:CaseKey;outcome:Outcome;repo_url:string;commit:string;command:string;artifacts:Artifact[]};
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
type HistoryEntry = {action:Action|"propose";actor:string;at:number};
type ExportDocument = {definition_json:string};
type StoredType = {
  pin:Pin;definition:Definition;schema_match:SchemaMatch;state:TypeState;
  sign_offs:SignOff[];lock_id:string|null;
  reports:CaseReport[];evidence_digest:Digest;review_token:Digest;history:HistoryEntry[];used_by:Pin[];
};
type TypeSummary = {
  pin:Pin;kind:string;state:TypeState;previous:Pin|null;before:string|null;
  after:string;change:"added"|"changed"|"unchanged";release_blocker:Omission|null;review_token:Digest;
  released_order:number|null;released_at:number|null;passing_languages:string[];last_change:HistoryEntry|null;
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
schema-match hash with sha256_hex over the exact UTF-8 bytes of its respective source
string. Contract implements sha256_hex, validate_key and canonical_definition in
schema::contract. Re-export all three alongside digest in api_types::contract. Service and
CLI use those APIs through their existing api-types dependency. Store uses the same
schema implementation. Callers share the hash and validation logic. Service and CLI do not re-encode stored exports. Use the same canonical JSON encoding for these exact preimages:

- `evidence_digest`: `["trus-evidence-v1", pin, lock_id, reports]`. Sort reports by the
  CaseKey tuple (repo, language, suite, case_id), ascending lexically, with one report per
  key. The serialized report includes its exact repo_url and commit. CaseKey.repo remains
  the required-case short name. For an unlocked row use the empty lock ID and empty report list.
- `review_token`: `["trus-review-v1", pin, state, lock_id, evidence, qa_sign_offs]`.
  The state uses its lowercase wire spelling. An absent lock encodes as null. Include all
  current QA sign-offs for the lock, sorted lexically by reviewer, or an empty array.

Generate a new lock ID at lock, clear it on unlock and exclude stale reports and QA from the
new lock. Under an exact lock, an accepted report submission replaces the prior report for the
same CaseKey and clears every current QA sign-off in the same transaction. A reviewer reads
lock_id and evidence_digest from GET /trus/type or the type page, then submits QA via the
existing `add --evidence` command. QA accepts only the exact current lock and evidence digest.
A rerun requires fresh QA even if its result is unchanged. Store one current outcome per
reviewer for each stage. A second sign-off by the same reviewer and stage replaces their
entry. A released row refuses further sign-offs. Store sorts show results by stage (first,
then qa) and reviewer. The digest pins the stored row; dependency checks use exact referenced
type/version keys and do not recurse into definitions.

Define the HTTP paths below in the additive contract router. Trus success is HTTP 200 with
`{ok:true,data:<result>}`. Failure is `{ok:false,error:{code,message}}`. HTTP 400 maps
INPUT_INVALID; 401 SESSION_REQUIRED; 404 NOT_FOUND; 409 PIN_MISMATCH, STATE_CONFLICT,
EVIDENCE_REQUIRED and DEPENDENCY_UNRELEASED; 500 UNAVAILABLE. Each route also allows
UNAVAILABLE. Keep the runtime transport and middleware, including its readiness
behavior. The client compatibility and CLI output details follow below.

| Method and path | Request | Success data | Other faults |
| --- | --- | --- | --- |
| POST /trus/types | AddRequest | Pin | INPUT_INVALID, STATE_CONFLICT |
| POST /trus/types/review | FirstReview | TypeKey | INPUT_INVALID, NOT_FOUND, PIN_MISMATCH, STATE_CONFLICT |
| POST /trus/evidence | EvidenceRequest | TypeKey | INPUT_INVALID, NOT_FOUND, PIN_MISMATCH, STATE_CONFLICT, EVIDENCE_REQUIRED |
| POST /trus/types/drop | TypeKey JSON | TypeKey | INPUT_INVALID, NOT_FOUND, STATE_CONFLICT |
| GET /trus/export | name, version, digest query | ExportDocument | INPUT_INVALID, NOT_FOUND, PIN_MISMATCH, STATE_CONFLICT |
| GET /trus/types | optional version query | TypeSummary[] | INPUT_INVALID |
| GET /trus/type | name, version query | StoredType | INPUT_INVALID, NOT_FOUND |
| POST /trus/group/review | GroupRequest, session cookie | GroupReview | INPUT_INVALID, SESSION_REQUIRED |
| POST /trus/group | GroupRequest, session cookie | StoredType[] | INPUT_INVALID, NOT_FOUND, SESSION_REQUIRED, PIN_MISMATCH, STATE_CONFLICT, EVIDENCE_REQUIRED, DEPENDENCY_UNRELEASED |
| POST /trus/session | SignInRequest | SessionInfo and session cookie | INPUT_INVALID, SESSION_REQUIRED |
| DELETE /trus/session | session cookie, no body | {signed_out:true}, cookie cleared | SESSION_REQUIRED |

Service validates request shape, model/schema hashes and report structure before the call.
For CaseReport require an absolute Git remote URL with a host and repository path. Use the
existing url crate to parse it. Refuse user info, queries and fragments to keep credentials
out of stored URLs. Accept http, https, ssh and git schemes. Reject any commit outside
40 or 64 ASCII characters from 0–9 and a–f. Use INPUT_INVALID before a store call and
forward the exact accepted URL and commit without rewriting the submitted strings.
Draft submission accepts any schema-match outcome and an empty required_cases list after
checking both input hashes. Service validates first-review pin shape and the reviewer format
on both sign-off routes before a store call. Require one @ and validate each part with
valid_signer_part (1–64 ASCII letters, digits, dots, underscores or hyphens). Stamp sign-offs
with server time from Clock. Service requires a trusted actor for group transitions and
delegates release readiness to Store. All state, sign-off and release checks run in the
store write transaction. Add writes Draft for new keys and replacements over Draft or
Proposed, clearing every first sign-off on replacement. It leaves other keys unchanged.
Locked and Released refuse replacement. Drop accepts Draft and Proposed only.

For first sign-offs require an existing type (NOT_FOUND), exact pin (PIN_MISMATCH), then
Draft or Proposed state (STATE_CONFLICT). In Draft, record fail or skip without a state
change. For a Draft pass, return INPUT_INVALID without changes unless schema_match passed
and required_cases is nonempty. In one transaction upsert the sign-off, promote to Proposed
and append the propose history with the submitted reviewer name and server time. In
Proposed, upsert any outcome without a state change or history entry. Unlock retains first
sign-offs and clears QA for the old lock. The reviewer is submitted attribution. Signed-in
actor names are used only for lock, unlock and release. Export accepts an exact
locked or released pin. Store validates that pin against the stored bytes and returns
the persisted ExportDocument through ContractStore::export. Service delegates without
re-encoding the parsed Definition.

CLI grammar, which retains standard scaffold help and HTTP target options:

```text
trus add <type> --definition <path>           # file is one AddRequest JSON object; key.name must match <type>
trus add --review <path>                      # file fields: pin, outcome, notes
trus add --evidence <path>                    # file fields: pin, lock_id, and evidence {kind,data}
trus drop <type> --version <version>
trus export <type> --version <version> --digest <digest>
```

CLI first-review files and QA data omit reviewer. For QA the file carries evidence_digest,
outcome and notes inside evidence.data under kind "qa". Reject a reviewer field in either
sign-off file. For those two add modes build reviewer before HTTP from ATM_IDENTITY and
ATM_TEAM using valid_signer_part for each. A missing, empty or invalid part yields exit 2
and names the variable to set. Use one value per variable and no default; CI can set both.
Case-report files retain their existing format and need neither variable.
The CLI sends drop using sc_transport::Client::post and never dispatches a group request. A file kind, body or flag conflict is INPUT_INVALID
with exit 2; a HTTP conflict is exit 1 with the typed error, and no definition on stdout
after a failed export. Report path and digest fields are retained for independent QA.

Contract owns shared manifest changes. Add the schema dependency to api-types, sha2 0.10 and an optional workspace utoipa dependency to schema,
and the already resolved url 2.5 to service. Add argon2 0.5, rand 0.9 and base64 0.22 to daemon (hashed credential verification and opaque
session tokens). Forward api-types' schema feature to schema's new opt-in OpenAPI feature so
domain request/response fields can derive ToSchema where their types are defined. The default
CLI feature set must not enable it. No new generator or cryptography implementation. Expose one recording store stub in `crates/schema/src/contract_test_support.rs` and
`FakeContractApplication` in `crates/api-types/src/contract_test_support.rs`, behind
additive `test-support` features used only by daemon and service dev-dependencies.
The store stub records calls and returns test-provided results, including a preset
ExportDocument. It implements no storage, pin, state, evidence or release logic. Keep the shared JSON fixture `ui/test/contract-wire.json` and TypeScript type exports
`ui/src/contracts/wire.ts` under Contract. The type-only initial module is checked against this
contract. At Proof, re-export the equivalent generated OpenAPI types through the same module
names, keeping Web callers unchanged.

Boundary manifest changes in Contract:

- trus-api-types adds trus-schema to allowed_dependencies. Re-export
  `schema::contract::{Actor, Clock, ExportDocument, canonical_definition, digest, sha256_hex, validate_key, valid_signer_part}`
  for the daemon and other contract clients.
- trus-schema adds trus-api-types to allowed_dependents. For schema and api-types allow
  only each crate's `src/contract_test_support.rs` in allowed_test_double_paths.
- trus-daemon keeps allowed_dependencies trus-api-types, trus-service and trus-store-sqlite
  as already described. Its normal dependency for Clock/Actor is the api-types re-export.
  It does not gain a direct schema dependency or a normal store-sqlite dependency.
- Service retains schema and store-sqlite dependencies. CLI's existing daemon and service
  dev-dependencies are used for the acceptance fixture. No daemon-to-CLI dependency.

### Key, byte and response rules

Type names and version labels are 1–64 ASCII characters from A–Z, a–z, 0–9, dot,
underscore, hyphen and colon. Use the shared validator for authoring, evidence, group
and read paths. Empty keys, reserved query characters and non-ASCII fail INPUT_INVALID.
The wire fixture includes 0.10, Rust::Type, empty, and reserved-character cases.
A pin is scoped by the selected daemon project and its exact type/version/digest.

Canonical JSON sorting is explicit: recursively visit objects in ascending ASCII/UTF-8
byte order, even when serde_json has preserve_order enabled. Preserve array order, compact
serde JSON scalar encoding, and the original UTF-8 string values. Store canonical_definition's result as one byte sequence alongside its pin. On export
Store checks the locked or released state and verifies the supplied pin using those
stored bytes in the canonical tuple defined above. Store returns them unchanged. HTTP success returns ExportDocument with
`definition_json` containing those exact bytes as a JSON string. The caller decodes the
string once. No consumer re-encodes the Definition to check it: it hashes the ASCII framing
`["trus-definition-v1",` + compact sorted TypeKey JSON + `,` + the returned Definition
bytes + `]`. Include one fixed byte/digest fixture with reordered object keys and Unicode
source content. This is a stored-file encoding contract, independent of model execution.

| CLI operation | Default success on stdout, exit 0 | Success with --json |
| --- | --- | --- |
| add | compact Pin JSON plus one newline | trus success envelope plus one newline |
| add --review | compact TypeKey JSON plus one newline | trus success envelope plus one newline |
| add --evidence | compact TypeKey JSON plus one newline | trus success envelope plus one newline |
| drop | compact TypeKey JSON plus one newline | trus success envelope plus one newline |
| export | exact definition_json bytes, with no envelope and no trailing newline | trus success envelope with ExportDocument plus one newline |

On failure leave stdout empty. In default mode stderr is CODE: message plus newline; with
--json stderr is the failure envelope plus newline. Invalid input or CLI syntax exits 2,
other failures exit 1. Success and help exit 0. Never print a definition after a pin error. Keep scaffold help/usage formatting and existing scaffold command output.

The trus handlers catch Json and Query extractor errors before default axum rejection and
emit HTTP 400 INPUT_INVALID in the trus envelope. Runtime middleware can emit a different
envelope. CLI and browser map a recognized legacy INPUT.INVALID code to INPUT_INVALID.
An unrecognised HTTP error code or unexpected HTTP error body maps to UNAVAILABLE,
retaining no untrusted debug details. Valid trus errors keep their codes and messages.
This compatibility mapping applies only after an HTTP response arrives. On local CLI
configuration or transport failures, print the existing scaffold code and recovery text
to stderr. The browser displays a connection error for a rejected fetch separately
from its HTTP envelope decoder.

### Group-review and catalogue rules

Evaluate a well-formed, nonempty selection in caller order. Omit unknown keys as NOT_FOUND,
wrong digests as PIN_MISMATCH, and stale tokens as STATE_CONFLICT. Reject duplicate keys
and malformed or initially empty requests with INPUT_INVALID. For the remaining keys:

| Action | Omit and report |
| --- | --- |
| lock | STATE_CONFLICT unless proposed |
| unlock | STATE_CONFLICT unless locked |
| release | STATE_CONFLICT unless locked; EVIDENCE_REQUIRED unless all required cases pass, at least one current QA sign-off passes and none of the current QA sign-offs fail or skip |

A draft cannot lock, release, export, receive evidence or satisfy a reference. Refuse lock,
release, export and evidence with STATE_CONFLICT after matching the pin. For release, remove
all members with an exact reference neither released nor still in the eligible selection. Emit DEPENDENCY_UNRELEASED for each removal. Repeat until no more
members are removed, so a fully ready mutually referenced group survives. Preserve the
input order of eligible members and omissions. An empty resulting review is HTTP 200
with omissions and a disabled confirmation. For a row's release_blocker, run the same
release review over all locked types in the daemon project using their current pins and
tokens, then take that row's omission, if any. Preview reads only. Transition reruns
these checks in one write transaction; if any requested member is omitted, roll back the
entire request with the first omission in caller order. Never silently drop members at commit.

GET /trus/types without version returns all type/version rows in the current project;
the filter selects the exact version label. Determine previous from the type's release
event order, with the SQLite history sequence as the tie-breaker, never from label order.
For a draft, proposal or lock use the latest release, or null. For a released row use the
immediately preceding release. TypeSummary.released_order is that released row's committed
history sequence, or null. TypeSummary.released_at is the release timestamp or null;
last_change is the latest history entry or null. Display Draft as the current status even if a previous proposal left a history entry.
Passing languages are sorted distinct languages for which every required case in that
language currently passes for this lock or its frozen release. No renderer is certified.

Before is the previous definition's summary or null. After is the current definition's
summary. Set change to added if previous is absent, changed when the two canonical
Definition byte sequences differ, and unchanged otherwise. Do not compare pins for
this display flag because pins also encode version identity. For an enum use "enum: "
followed by sorted string values from the stored schema's enum array, e.g.
"enum: draft, locked, proposed, released". For a struct use "struct: " and sorted schema
property names, e.g. "struct: digest, name, version". For an array use "array: " and the
schema item type, e.g. "array: string". If the needed schema data is absent or the kind
is different, use the stored kind alone. Keep one golden fixture of each case and one
release-order fixture with 0.10 and 0.9 in deliberately different time order.

| Baseline field | Read or calculation |
| --- | --- |
| Home version and state counts; Type, Change, Before, After | Filter TypeSummary by exact version. Type is pin.key.name. Change displays the supplied change flag. Render before and after as supplied. State plus release_blocker distinguishes locked from ready. Count Draft separately. |
| Home released version list and last release | Group released summaries by version and show max released_at and the count. |
| Types Kind, Status, Released, In progress, Passing tests, Last change | Use kind/state/blocker; group all summaries by name to find latest released_order and the in-progress version selected by the version filter. If multiple in-progress rows are visible, list each with its exact version. Use passing_languages and last_change. Include Draft in the status filter. |
| Evidence report source | Under each case show its stored repo_url and full commit. Keep CaseKey.repo as the grouping label. |
| Type, comparisons, tabs, samples, history and evidence | Show returns StoredType. Resolve previous from the matching summary and read the previous pin's exact key for the stored diff. Render the definition's schema, renderings and sourced samples, its history, reports and all current sign-offs (agent@team, stage, outcome, notes and time). Label all sign-off reviewers as submitted identities. Links under Uses come from references, and Used by from StoredType.used_by (exact other type/version pins whose stored references contain this key, sorted by name then version). |
| Review and sign-in | GroupReview gives the confirmable group and per-member omissions. Show every selected type’s current first sign-offs from the type read before the signed-in approver confirms lock. Sign-in supplies SessionInfo; the browser memory view is restored from non-secret session metadata. |

No baseline column is removed. Preview-only synthetic fixture labels are not stored fields.

### Web sign-in rules

SessionToken is an opaque base64url string of 32 cryptographically random bytes. Store only
live sessions and expiry in memory. In POST /trus/session, a valid SignInRequest returns SessionInfo and the cookie
`trus_session` with HttpOnly, SameSite=Strict, Path=/trus and Max-Age equal to the
session TTL. Set Secure on HTTPS; permit non-Secure cookies for loopback HTTP only.
DELETE /trus/session takes no body. Invalidate the token, send the same cookie attributes
with Max-Age=0, and return {signed_out:true}. Malformed sign-in input fails INPUT_INVALID.
Sessions are cleared by process restart. Any sign-in,
sign-out or session-protected action requires an Origin that exactly matches the request's
server origin (scheme, host and effective port). Missing or mismatched origins fail 401
SESSION_REQUIRED. The loopback default uses HTTP; do not trust forwarded host/origin
headers. Read-only and CLI authoring routes do not require Origin.

Use an Argon2id PHC password hash from operator configuration, verified by the argon2 crate.
Wrong credentials, disabled approval, absent cookies and expired cookies return the same
SESSION_REQUIRED code. Without both TRUS_APPROVER_NAME and TRUS_APPROVER_PASSWORD_HASH,
the daemon still runs with sign-in disabled. A valid session expires at issued_at + 28,800
seconds. Production uses the shared clock, and tests drive it on both sides of the boundary.
Web keeps only returned SessionInfo in sessionStorage to restore the approver label on
reload, never the password or token. Expired metadata or a 401 clears the label and controls.
Server time and cookie validation remain authoritative. No session-query route is added.

## Contract

Strut owns this brief. Plan record paths: `docs/trus-schema/requirements`, `docs/trus-api-types/adr`. Records: REQ-TRS-0001, ADR-TRS-0003.

Owned paths: `crates/schema/src/lib.rs`, `crates/schema/src/contract.rs`, `crates/schema/tests/contract.rs`, `crates/api-types/src/lib.rs`, `crates/api-types/src/contract.rs`, `crates/api-types/tests/contract.rs`, `Cargo.toml`, `Cargo.lock`, `crates/schema/Cargo.toml`, `crates/daemon/Cargo.toml`, `crates/service/Cargo.toml`, `ui/test/contract-wire.json`, `crates/cli/Cargo.toml`, `crates/api-types/Cargo.toml`, `crates/store-sqlite/Cargo.toml`, `boundaries/trus-api-types/trus-api-types.toml`, `boundaries/trus-schema/trus-schema.toml`, `boundaries/trus-cli/trus-cli.toml`, `boundaries/trus-daemon/trus-daemon.toml`, `boundaries/trus-service/trus-service.toml`, `boundaries/trus-store-sqlite/trus-store-sqlite.toml`, `crates/schema/src/contract_test_support.rs`, `crates/api-types/src/contract_test_support.rs`, `ui/src/contracts/wire.ts`.

Delete: no whole paths.

### Designed result

1. Public shape:

See **Shared contract** above for the Rust and TypeScript signatures, CLI grammar and HTTP table.

2. Use the Shared contract route and outcome table. Consumes no new boundary artifact; delivers TypeKey, ContractStore, TrusRequest, ErrorCode, ContractApplication, SignInRequest, SessionInfo, EvidenceRequest, CaseReport, QaReview, Clock, evidence_digest, review_token, ui::ContractWire, sha256_hex, validate_key, canonical_definition, digest, ContractStore::export, FirstReview, SignOff, HistoryAction, valid_signer_part.
3. Add the Shared contract types, request fixtures, recording store stub, fake application and dependencies. Keep the original widget public seams. Add a golden byte/digest fixture and request round trip, matching Rust/TypeScript wire shapes (including Draft, FirstReview, SignOff, the propose history action and source fields on CaseReport), credential fields and endpoint examples. Give each published ToSchema type and field a doc comment that produces a nonempty OpenAPI description. Keep route registration and consumers additive.
4. Base seams: API type consumers at the base are cli/lib.rs, daemon/ops.rs, daemon/routes.rs, daemon/mcp.rs and service/lib.rs; OpenAPI and generated UI types follow the wire. Schema consumers are store-sqlite and service. Update those users through the listed boundary beads. Preserve cron, observability and readiness.
5. Use one generic caller check for Send futures. Check workspace builds, boundary lint, the API schema feature with ToSchema derives and the stable browser module's UI build. Verify hash/key/encoder helpers with key bounds, reserved characters, raw byte/newline and preserve_order vectors. Round-trip serialized keyed proposal, list, source/schema, typed fault, report and QA, sign-in, version order and group omission fixtures. The golden digest varies with array order and raw source whitespace and is recoverable from canonical export bytes; exercise response normalization fixtures. Use the evidence digest fixture to show that changing the URL alone or the commit alone changes the digest. Check the QA review token is invariant under reordered QA inputs and changes when a sign-off is added. Exercise 1- and 64-character signer parts and reject invalid lengths and characters. Run `cargo test -p trus-schema -p trus-api-types && just build-cli && just build-daemon && sc-lint lint sc-boundary --root . --config sc-lint.toml && npm --prefix ui run build`.
6. Estimate 343 added production lines; line_budget: 395. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Store

Trestle owns this brief. Plan record paths: `docs/trus-store-sqlite/requirements`. Records: REQ-TRS-0001, REQ-TRS-0002, REQ-TRS-0004, REQ-TRS-0009, ADR-TRS-0001, ADR-TRS-0003, REQ-TRS-0008.

Owned paths: `crates/store-sqlite/src/lib.rs`, `crates/store-sqlite/src/contract.rs`, `crates/store-sqlite/migrations/0002_contracts.sql`, `crates/store-sqlite/tests/contract.rs`, `crates/store-sqlite/tests/membership.rs`, `crates/schema/membership.toml`, `schema/widgets/.tbls.yml`.

Delete: no whole paths.

### Designed result

1. Public shape:

```rust
impl ContractStore for Store { /* Shared contract signatures and typed Fault */ }
pub async fn open(config: &OpenConfig) -> Result<Store, StoreError>;
```

2. Use the Shared contract route and outcome table. Consumes ContractStore, evidence_digest, review_token, canonical_definition, digest, ContractStore::export, SignOff, HistoryAction; delivers store_sqlite::Store.
3. Implement the shared port with typed faults and persisted schema_match and canonical_definition bytes. Export validates type/version, locked or released state and digest before returning stored bytes unchanged. Use one SharedDb release transaction for state, reviewed tokens, required evidence, QA and exact references. Use one sign_offs child table keyed by type, version, stage and reviewer, with outcome, notes, server time and optional evidence digest. Guard released sign-offs with the same direct-SQL protections as other owned rows. Reuse the history table and SharedDb transaction path for promotion, with the propose action in history only. Upsert by the composite key. Clear the right stage in the same transaction as draft replacement, release-lock invalidation on unlock, or evidence replacement. Build summaries and the common preview using release sequence and the rules in Shared contract. Check released parents and conflict targets before INSERT (REPLACE/upsert), and released owners before UPDATE or DELETE, including both old and new owners on child UPDATE. Reuse the transaction fixture from trus e4d94b0f8ebbb9186dde5c01d817f0b23c0b6626, crates/store-sqlite/tests/shareddb_spike.rs. Keep the applied migration. Update membership.toml and tbls descriptions for legacy and contract tables, then hand those files and the membership test to Proof.
4. Base seams: Existing facade consumers are service and daemon readiness/composition via Stores. A referenced legacy migration can be applied to an existing app database; retain it and test upgrading from it. No CLI links the SQL adapter.
5. Use temporary SQLite and controlled fixtures, with no readiness waits. Verify list and schema_match readback, separate state by type/version, draft refusal for lock, release, evidence and export, and refusal to release a group with a draft reference. Verify first sign-off failure/skip storage, pass conditions, wrong pin, locked and released refusal, promotion history and rollback, unlock retention and replacement clearing. Verify two first reviewers coexist, a repeated signer affects only their entry, and signing Proposed never changes state or history. Verify locked/released refusal, exact persisted export on a correct pin and refusal on wrong pin or wrong state. Test stale tokens, an empty stored required_cases with passing QA, missing/failed/skipped evidence, case replacement clearing all QA, stale QA, two QA reviewers with mixed outcomes, reviewer-local replacement, and a stale release token after a new QA sign-off. Verify fixed-point omission cascade, empty review, mutual references, release order 0.10 versus 0.9 and rollback on injected failure. Attempt UPDATE, DELETE, INSERT OR REPLACE, upsert and new released child INSERT against released parent/child data as applicable; verify guard refusal and unchanged digest, report and QA. In membership.rs copy every actual migration and plant the next version. Count missing descriptions across all tables and find the target by name, not tables[0]. Run `cargo test -p trus-store-sqlite`.
6. Estimate 482 added production lines; line_budget: 554. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Service

Trestle owns this brief. Plan record paths: `docs/trus-service/requirements`. Records: REQ-TRS-0005, ADR-TRS-0003, REQ-TRS-0004.

Owned paths: `crates/service/src/lib.rs`, `crates/service/src/contracts.rs`, `crates/service/tests/contracts.rs`.

Delete: no whole paths.

### Designed result

1. Public shape:

```rust
pub struct Contracts<S: ContractStore> { store: Arc<S>, clock: Arc<dyn Clock> }
impl<S: ContractStore> Clone for Contracts<S> { /* Arc clones; no S: Clone bound */ }
impl<S: ContractStore> ContractApplication for Contracts<S> { /* shared handle signature */ }
impl<S: ContractStore> Contracts<S> {
    pub fn new(store: S, clock: Arc<dyn Clock>) -> Self;
    pub async fn submit(&self, input: AddRequest) -> Result<Pin, Fault>;
    pub async fn first_review(&self, input: FirstReview) -> Result<(), Fault>;
    pub async fn evidence(&self, input: EvidenceRequest) -> Result<(), Fault>;
    pub async fn drop(&self, key: TypeKey) -> Result<(), Fault>;
    pub async fn export(&self, pin: Pin) -> Result<ExportDocument, Fault>;
    pub async fn transition(&self, group: GroupRequest, actor: Actor) -> Result<Vec<StoredType>, Fault>;
}
```

2. Use the Shared contract route and outcome table. Consumes ContractStore, TypeKey, ContractApplication, Clock, sha256_hex, validate_key, ContractStore::export, FirstReview, valid_signer_part; delivers service::Contracts, Contracts::new.
3. Implement the Arc-backed Contracts facade with manual Clone and the shared ContractStore port. Validate request shape, key grammar, both model/schema hashes, both sign-off reviewer identities and evidence structure before writing. Forward first and QA sign-offs with the injected clock time. Delegate export with the exact pin; pass the unchanged ExportDocument back without re-encoding. Store validates state and pin. Reject an absent trusted actor and fill TransitionRequest.at in seconds from the Clock shared with the daemon's session expiry. Retain legacy callable functions until Proof. No model or test execution. Use the Contract recording stub rather than the concrete SQLite implementation.
4. Base seams: The existing service exposes Stores and widget operations to daemon routes, ops and mcp. Keep non-widget store selection and readiness so cron and observability retain composition. Daemon consumes the contract application interface, verified with a fake until Proof.
5. Use the Contract recording stub and a fixed clock. Verify key grammar, both input-hash failures, incompatible manifest fields and invalid outcome. Accept valid 40- and 64-character commits with credential-free repository URLs and forward them unchanged. Reject embedded user info, query or fragment, missing source fields, mixed case, nonhex and incorrect commit lengths with INPUT_INVALID and no port call. Verify Draft submission forwards fail, skip and an empty required case list when the hashes match. Malformed submissions yield INPUT_INVALID before writes. Valid first and QA sign-offs forward the exact payload and fixed clock time once without a trusted actor. Test 1- and 64-character reviewer parts, missing and repeated @, empty and overlong parts, invalid characters and malformed pins. Refuse them with INPUT_INVALID before a port call. No trusted actor yields SESSION_REQUIRED without a port call. Verify the exact export pin is forwarded once, wrong-pin faults propagate, and the response preserves preset canonical bytes without re-encoding. Exercise List, Show and Review through ContractApplication::handle. Assert each forwards its exact payload to the recording store stub once and returns the stub result. A valid transition calls the port once with the injected timestamp and preserves its faults. Keep legacy services compiling; Proof exercises the SQLite accessor. Run `cargo test -p trus-service`.
6. Estimate 307 added production lines; line_budget: 353. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Cli

Strut owns this brief. Plan record paths: `docs/trus-cli/requirements`. Records: REQ-TRS-0005.

Owned paths: `crates/cli/src/lib.rs`, `crates/cli/src/main.rs`, `crates/cli/tests/contracts.rs`, `crates/cli/tests/config_failure.rs`, `crates/cli/tests/support/report_only.rs`, `crates/cli/tests/open/sqlite.rs`.

Delete: no paths or existing widget-specific lines.

### Designed result

1. Public shape:

```rust
pub fn parse(args: &[String]) -> Result<Command, ParseError>;
pub async fn execute(operation: Operation) -> (ExitCode, String);
```

2. Use the Shared contract route and outcome table. Consumes TrusRequest, ErrorCode, sha256_hex, validate_key, digest, FirstReview, valid_signer_part; delivers cli::Command.
3. Implement the Shared contract grammar, HTTP paths, exits and stdout/stderr/--json behavior. Drop uses Client::post at /trus/types/drop. The mutually exclusive add modes submit one definition, a first sign-off with the exact Draft or Proposed pin, or evidence with the exact locked pin. Keep sign-off file parsing distinct from the HTTP types that include reviewer. Read ATM_IDENTITY and ATM_TEAM at the normal CLI entry point and pass their values to the CLI signing path. Decode legacy INPUT.INVALID and unknown HTTP response errors as specified. Keep local config/transport scaffold codes and recovery text on stderr. Add only the new routes, grammar and regressions. Keep widget commands and both widget test files unchanged until Proof's atomic cleanup.
4. Base seams: The entry point is cli/main.rs; CLI tests consume parse/execute and HTTP output. Existing widget CLI/MCP test files are replaced by contract cases. Cron commands and daemon spawning retain their existing paths.
5. Use injected transport to test stated files, flags, HTTP paths and fields, including POST drop, first sign-off and QA bodies with their constructed reviewer. Inject both values into CLI tests without mutating the process environment. Refuse missing, empty or invalid values and reviewer fields in either sign-off file with exit 2 and no HTTP call. Exercise a case report with neither value. Malformed JSON and incompatible flags exit 2. PIN_MISMATCH exits 1 and prints no definition. The CLI exposes no lock, unlock or release action. Test operations with and without --json, compact Pin stdout, exact export bytes and digest recovery, stderr and exits, preserved local config/transport diagnostics, legacy INPUT.INVALID and unknown HTTP UNAVAILABLE fallback. Run `cargo test -p trus-cli`.
6. Estimate 226 added production lines; line_budget: 260. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Daemon

Strut owns this brief. Plan record paths: `docs/trus-daemon/requirements`. Records: REQ-TRS-0009, REQ-TRS-0005.

Owned paths: `crates/daemon/src/routes.rs`, `crates/daemon/src/auth.rs`, `crates/daemon/tests/contracts.rs`, `crates/daemon/src/lib.rs`.

Delete: no whole paths.

### Designed result

1. Public shape:

```rust
pub struct ApproverConfig { pub name: String, pub password_hash: String }
pub struct SessionToken(String);
pub struct WebSessions { /* credential verifier, clock, in-memory session tokens */ }
impl WebSessions {
    pub fn new(config: Option<ApproverConfig>, clock: Arc<dyn Clock>) -> Result<Self, Fault>;
    pub fn sign_in(&self, input: SignInRequest) -> Result<(SessionToken, SessionInfo), Fault>;
    pub fn sign_out(&self, token: &SessionToken);
    pub fn actor(&self, token: &SessionToken) -> Result<Actor, Fault>;
}
pub fn contract_routes<A: ContractApplication>(contracts: A, web: WebSessions) -> utoipa_axum::router::OpenApiRouter;
pub fn contract_openapi() -> utoipa::openapi::OpenApi;
```

2. Use the Shared contract route and outcome table. Consumes TrusRequest, ErrorCode, ContractApplication, SignInRequest, SessionInfo, Clock, FirstReview; delivers daemon::routes::contract_routes, WebSessions::new, daemon::routes::contract_openapi.
3. Add auth and the contract OpenApiRouter in routes.rs. Declare `pub mod auth;` in lib.rs. Use the api_types::contract Clock and Actor re-exports. Serve drop as POST /trus/types/drop and turn extractor rejections into typed HTTP 400. Implement POST and DELETE session handlers with the configured PHC hash, opaque token, cookie/origin rules, eight-hour injected-clock expiry and disabled sign-in fallback. Dispatch POST /trus/types/review through the shared typed router and existing extractor handling without requiring a session. Describe every contract route, including DELETE, in its OpenAPI annotation. From the same route annotations, build contract_openapi() like ready_openapi() without a database, clock, credentials or session. Expose the additive router and description separately for tests. Keep widget, readiness, Cron and MCP registration, ops::describe() and API snapshots unchanged until Proof merges routes and metadata and re-blesses API snapshots.
4. Base seams: HTTP consumers are CLI and UI, including the generated OpenAPI client. MCP and readiness probes consume registration and route behavior, so preserve their non-widget paths and test the sample removal. Never source actor names from request bodies.
5. Use the isolated annotated router, fake application and injected clock in daemon/tests/contracts.rs. Verify malformed JSON and query rejection including first-review bodies missing a required field, absent or invalid credentials, correct cookie issue/attributes/revocation, exact expiry and sign-out invalidation. Refuse anonymous, expired, absent-origin and foreign-origin lock, unlock and release. Refuse anonymous and foreign-origin POST /trus/group/review. Verify the distinct first-review endpoint accepts the exact typed request without a cookie and forwards no trusted actor. Compare the state-free OpenAPI document's methods with the live additive router. Assert nonempty descriptions on every contract operation, component schema and property in contract_openapi(), following the framework-owned schema exclusions in api_snapshots.rs. Existing daemon and parity tests keep using the scaffold registrations until Proof, which repeats extraction checks through the runtime middleware. Run `SC_UI_NODE="$(command -v node)" cargo test -p trus-daemon`.
6. Estimate 327 added production lines; line_budget: 377. Removal estimate 0; removal target 0. Test and fixture lines are counted separately.

## Web

Lintel owns this brief. Plan record paths: `docs/trus-web/requirements`. Records: REQ-TRS-0009, REQ-TRS-0011.

Owned paths: `ui/src/App.vue`, `ui/src/WidgetForm.vue`, `ui/test/contracts.spec.ts`, `ui/test/WidgetForm.test.ts`, `ui/vitest.config.ts`, `ui/src/contracts/Home.vue`, `ui/src/contracts/Types.vue`, `ui/src/contracts/Type.vue`, `ui/src/contracts/Evidence.vue`, `ui/src/contracts/SignIn.vue`, `ui/src/contracts/GroupReview.vue`, `ui/src/contracts/client.ts`, `ui/src/contracts/state.ts`.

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

2. Use the Shared contract route and outcome table. Consumes TrusRequest, ErrorCode, SignInRequest, SessionInfo, ui::ContractWire, SignOff, HistoryAction; delivers ui::ContractApp.
3. Deliver (1) version, before/after, history links and selection in home.html, (2) catalogue and status in types.html, (3) changes, schema, renderings, sourced samples, evidence and history in type.html, (4) separate repo/language/case evidence in evidence-report.html, (5) sign-in and authenticated sign-out on sign-in.html and app navigation, and (6) list/type transitions and review showing selected types and omissions. Use docs/prds/report-baseline/ and the Shared contract column mapping. Import TypeSummary, StoredType and GroupReview through the Contract-owned wire.ts before generated snapshots change. Show lock ID and evidence digest on the type page. The /trus fetch adapter uses same-origin credentials and TrusResponse decoding, separates connection errors from unknown HTTP errors, and leaves src/main.ts mounting App.vue. Keep only SessionInfo in sessionStorage; clear it on expiry or 401. Replace widget UI in owned Vue/test paths. In Vitest replace the stale include with test/contracts.spec.ts and src/contracts/**/*.test.ts.
   Show the Draft count, status and filter, all first and QA sign-offs, and the Git URL and full commit for each case. Show submitted agent@team, stage, outcome, notes and time. In lock confirmation use the existing per-type read to show first sign-offs. Test two agents and both stages, and test that a Draft has no lock or release action. Use text interpolation for submitted fields.
4. Base seams: App.vue is mounted by main.ts and currently passes the runtime UI client to WidgetForm. Reuse that client boundary. WidgetForm has only App.vue and its vitest consumer. Smoke, type parity and daemon-backed tests move in Proof.
5. Build with vue-tsc against the stable Contract module while generated snapshots still describe the scaffold. In Vitest use ui/test/contracts.spec.ts with injected fetch and wire fixtures to assert methods, credentials, envelopes, HTTP fallback, sign-in/out, 401 clearing reloaded SessionInfo and connection errors. Exercise all six page deliverables, field-to-column mapping, keyboard selection/focus, mutual references, and omitted reasons. Proof owns the real-daemon viewport overlap assertion. Run `npm --prefix ui run build && npm --prefix ui test`.
6. Estimate 466 added production lines; line_budget: 536. Removal estimate 165; removal target 140. Test and fixture lines are counted separately.

## Evidence

Strut owns this brief. Plan record paths: `docs/trus-integration/requirements`.
Records: REQ-TRS-0004, REQ-TRS-0012.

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

2. File results are a typed report or QA record, or a parser failure with no output file. Use FirstReview for the documented first-review fixture.
3. Own the evidence reference format in fixtures/phase-a/FORMAT.md (points to the Shared contract) and sample JSON in fixtures/phase-a/. Implement test-only readers in fixtures/phase-a/test_evidence.py and crates/api-types/tests/phase_a_evidence.rs that round-trip the same checked-in report and QA files. Provide fixtures/phase-a/verify_schema.py for the external Pydantic comparison, runnable with `uv run --with pydantic python fixtures/phase-a/verify_schema.py` against checked-in pairs. Stage first-batch fixtures for pin, status, first sign-off, evidence report and QA sign-off, including verified-pair examples. Provide distinct CLI fixture files without reviewer and first/QA HTTP fixtures with reviewer, including two distinct identities. Explain bootstrap in docs/user/ and the skill: test the checked-in format first, then submit and verify its own contract. Remove private values and source details that cannot be shared before submission. This bead runs against the additive Contract and does not need daemon or store. Document how to point a consumer at the daemon: trus --endpoint tcp:127.0.0.1:4177 export <type> --version <version> --digest <digest>, or GET http://127.0.0.1:4177/trus/export with name/version/digest query parameters. Say how to substitute the actual bound endpoint. Document default features (cron off) as the release deployment scope. Generate a credential with an existing tool, e.g. uv run --with argon2-cffi python -c 'from argon2 import PasswordHasher; from getpass import getpass; print(PasswordHasher().hash(getpass("Approver password: ")))' and store the PHC string in operator configuration, outside Git. Do not ship a credential tool.
4. No shipped service entry point changes. Proof reads the fixture files and operator workflow.
5. Run the Rust and Python readers and writers on the same checked-in CaseReport and QaReview fixtures, including key/digest binding, credential-free repository URLs, one exact 40-character commit and one exact 64-character commit, and malformed fields. Both consume the four representative first-batch inputs. In crates/api-types/tests/phase_a_evidence.rs, parse the first-review HTTP fixture as FirstReview and check that the CLI first and QA sign-off files have exactly the stated fields and omit reviewer. Run verify_schema.py on the pairs and require exit 0. Review that docs and the skill explain submission, reproduction, removing private sample values, daemon authority/port, the PHC hash command and default-feature deployment. Document both sign-off files, their required ATM_IDENTITY and ATM_TEAM inputs (CI can set both), submitted attribution and the signed-in approver. Document the HTTPS form for a conventional SSH remote, e.g. for `git@github.com:org/repo.git`, submit `https://github.com/org/repo.git`. Run `cargo test -p trus-api-types --test phase_a_evidence && python3 -m unittest discover -s fixtures/phase-a -p "test_*.py" && uv run --with pydantic python fixtures/phase-a/verify_schema.py`.
6. Estimate 0 production lines (all reader/writer code is test-only), about 100 fixture/test
   lines and 130 documentation lines. Production line_budget: 0.

## Proof

Lintel owns this brief. Plan record paths: `docs/trus-integration/requirements`. Records: REQ-TRS-0012.

Owned paths: `crates/daemon/src/composition.rs`, `crates/daemon/src/lib.rs`, `api/`, `ui/src/api/types.ts`, `ui/test/smoke.spec.ts`, `ui/test/daemon.ts`, `ui/test/parity.mjs`, `config/default.json`, `README.md`, `crates/service/src/layouts/common.rs`, `crates/service/src/layouts/store_map.rs`, `crates/service/src/layouts/sqlite/sqlite.rs`, `crates/schema/membership.toml`, `crates/schema/tests/pairing.rs`, `crates/schema/tests/support/engine_store_contract.rs`, `crates/store-sqlite/tests/membership.rs`, `crates/api-types/src/lib.rs`, `crates/schema/src/lib.rs`, `crates/store-sqlite/src/lib.rs`, `crates/daemon/src/main.rs`, `crates/daemon/src/ops.rs`, `crates/daemon/src/mcp.rs`, `crates/daemon/tests/parity.rs`, `crates/daemon/tests/api_snapshots.rs`, `crates/daemon/tests/response_schema.rs`, `crates/daemon/tests/application_storage.rs`, `ui/parity.json`, `boundaries/trus-api-types/trus-api-types.toml`, `schema/widgets/.tbls.yml`, `schema/widgets/sqlite.tbls.json`, `crates/cli/src/lib.rs`, `crates/cli/tests/widget.rs`, `crates/cli/tests/widget_mcp.rs`, `crates/cli/tests/runtime_mcp.rs`, `crates/cli/tests/contracts.rs`, `crates/cli/tests/config_failure.rs`, `crates/cli/tests/support/report_only.rs`, `fixtures/phase-a/export_probe.py`, `ui/src/contracts/wire.ts`, `crates/cli/tests/phase_a.rs`.

Delete: crates/cli/tests/widget.rs and crates/cli/tests/widget_mcp.rs after migrating generic coverage.

### Designed result

1. Public shape:

```rust
// Service's SQLite layout file is owned exclusively by this Proof brief.
impl Stores {
    pub fn contract_store(&self) -> impl schema::contract::ContractStore + Clone + use<>;
}
impl RuntimeStores {
    // Keep existing new(stores, cron) and existing callers unchanged.
    pub fn new_with_contracts(
        stores: service::Stores, clock: Arc<dyn api_types::contract::Clock>,
        approver: Option<crate::composition::ApproverConfig>,
        #[cfg(feature = "cron")] cron: Option<crate::cron::Scheduler>,
    ) -> Result<Self, sc_runtime::RuntimeError>;
}
```

Composition publicly re-exports ApproverConfig from the daemon auth module. Proof adds Stores::contract_store only after the Store implementation is present. The new constructor obtains the adapter via Stores::contract_store (a clone of the same
opened store), wires Contracts and sessions with one Arc clock, and does not open SQLite
again. The unchanged new delegates with the production clock and no approver. Production
run passes configured approver settings to new_with_contracts. The external test uses
daemon::composition::wire and DaemonFixture::start_with with this constructor; the
daemon tests/support/project.rs keeps calling new unchanged.

2. Use the Shared contract route and outcome table. Consumes store_sqlite::Store, service::Contracts, cli::Command, daemon::routes::contract_routes, ui::ContractApp, WebSessions::new, phase_a::reference_evidence, Contracts::new, daemon::routes::contract_openapi; delivers phase_a::workflow.
3. Wire the real daemon/session/app/store. Merge the live contract_routes into runtime and its state-free contract_openapi() into ops::describe(). Read TRUS_APPROVER_NAME and TRUS_APPROVER_PASSWORD_HASH from operator configuration. In composition construct one Arc<dyn Clock> backed by the runtime system clock and pass clones to Contracts::new and WebSessions::new; the integration test uses one shared fixed clock. Adopt api_types::contract::TrusRequest as the API facade in the handed-off boundary file. Remove the widget operations and widget-only delete.row operation together, including their daemon registrations, API types, CLI parser and dispatch arms, service helpers and widget-specific assertions in the owned paths. Retarget config_failure.rs and support/report_only.rs to trus export with a fixed pin,
preserving CFG.PARSE and daemon-down assertions. CFG.PARSE remains on stderr. Move only
the TRANSPORT.INVALID_ENDPOINT assertion from stdout to stderr along with its existing recovery text. Keep shared transport and diagnostics. Move generic report-only/envelope tests from widget.rs to contracts.rs, and retain runtime MCP coverage in runtime_mcp.rs. With default features require MCP initialization and exactly `[]` from tools/list. The default runtime has no /ops/ paths. Set ui/parity.json to `[]` and make parity.rs and ui/test/parity.mjs handle the empty case list without widget setup. In api_snapshots.rs require an empty MCP tool snapshot when Cron is off. Preserve the applied migration, readiness and the optional Cron routes and tools. Refresh response and API snapshots with just api-bless and regenerate TypeScript with npm --prefix ui run generate:types. Switch the handed-off ui/src/contracts/wire.ts to type-only re-exports of the matching generated shapes; keep UI import names stable. Keep STORE_NAME and rewrite schema/widgets/{.tbls.yml,sqlite.tbls.json} for all migrated tables via annotations and just schema-bless.
4. Base seams: Existing composition serves the executable daemon, CLI and embedded UI. Integration owns schema snapshots, the one E2E acceptance and docs. Keep cron, readiness and observability smoke coverage. Tests drive group outcomes from fixed locked candidates and injected evidence, with no waits or timing assertions.
5. See the numbered integrated acceptance below; these are the only wave-level feature criteria. Run `SC_UI_NODE="$(command -v node)" cargo test -p trus-cli --test phase_a && just lint && SC_UI_NODE="$(command -v node)" just test && just build-cli && just build-daemon && just api-check && just schema-check && npm --prefix ui run test:e2e -- test/smoke.spec.ts`.
6. Estimate 152 added production lines; line_budget: 175. Removal estimate 1,075 production lines and about 450 widget-only test lines. Production removal target 914; test-removal target 383. Preserve generic coverage from both old test files. Test and fixture lines are counted separately.

### Integrated acceptance (Proof only)

Run items 1–6 using `SC_UI_NODE="$(command -v node)" cargo test -p trus-cli --test phase_a`
in `crates/cli/tests/phase_a.rs`. Build real composition on temporary SQLite, inject
the clock and fixed Evidence fixtures, and drive readiness by an explicit signal. Start the daemon fixture on tcp:127.0.0.1:0. Invoke the binary from CARGO_BIN_EXE_trus and pass the bound address with --endpoint. Do not use a prebuilt target path.

1. Submit the four first-batch definitions and observe Draft status. Refuse mismatched
   schema hashes without a write. Submit fail and skip comparisons and an empty case list
   as drafts, then refuse a passing first review for those ineligible drafts. Verify a failed
   review remains Draft. Promote the eligible drafts via add --review using exact pins and
   no session. Pass ATM_IDENTITY and ATM_TEAM only to the spawned CLI for each signer. Read both first sign-offs and server time and verify only the promotion adds history. Replace a disposable proposal and verify
   Draft and review cleared. Drop a draft and a proposal, and refuse drop on locked and
   released types.
2. Sign in, lock a selected group, unlock a mistaken lock and lock again. Check the
   authenticated actor and the exact injected clock timestamp. Anonymous lock, unlock and release fail over HTTP.
3. Export a locked type via the CLI over daemon HTTP with the exact type/version/digest.
   Verify default CLI stdout is exact canonical Definition JSON with no newline, --json has the documented envelope, and a wrong digest returns no definition. Recompute the pin from the exact Definition bytes,
   and Python and Rust both use the same pin. The Rust phase_a.rs test invokes
   `python3 fixtures/phase-a/export_probe.py --origin <bound fixture HTTP origin> --name <type> --version <version> --digest <digest> --expected <fixture file>`
   from the repo root. The probe uses stdlib urllib to read the actual daemon GET /trus/export,
   decodes only the envelope and extracts definition_json without re-encoding it. It checks the same canonical bytes and digest as Rust, and must exit 0. The phase_a test fails
   if the child fails; the explicit cargo command above runs both consumers.
4. Attach case evidence and QA with `trus add --evidence`. Refuse release for missing,
   failed, skipped or mismatched required evidence and stale QA or a stale review token.
   Use two reviewer identities. Verify a fail or skip blocks release alongside a pass, and replacing only that reviewer’s entry with pass permits release after refreshing the stale review token. Rerun a case under the same lock and verify replacement invalidates all QA.
   Store tests, rather than the real-entry-point fixture, inject a stored empty case list and check that it cannot release.
5. Release a valid group with references in one transaction. Cover an already released
   reference and a mutually referenced pair in the group. If a reference is absent or
   omitted, or any member fails a gate, verify no member transitions. Verify released
   definition, reports, QA and pin remain unchanged after attempted edits.
6. Read released evidence, including its exact Git URL and commit, and actor/time history for the exported pin. In the same real runtime, send malformed JSON and a missing export query field, and verify trus HTTP 400 INPUT_INVALID without changing state.
7. Run `npm --prefix ui run test:e2e -- test/smoke.spec.ts` against the real daemon.
   In ui/test/smoke.spec.ts, compare before/after, status catalogue, type reference,
   evidence/history and group confirmation with the baseline. Assert Draft status, count and filter, both sign-off stages with submitted attribution and time, and the two source fields in a case report. At a 1280-wide viewport, assert
   that the Home before and after columns do not overlap. Use the real daemon's explicit
   readiness signal and Playwright locators. Do not add timed waits. Run the workspace commands.

### Requirement ownership and verification

The owner implements the listed clause. Proof owns the corresponding feature-level test, with one independent outside-repository acceptance gate.
Where a requirement spans both, each separately stated deliverable has one owner.
Numbers refer to MUST bullet order. ADR-TRS-0001 supplies the Store transaction decision. [ADR-TRS-0003](../../trus-api-types/adr/ADR-TRS-0003.md) is owned by Contract and used by Store and Service. [REQ-TRS-0009](../../trus-daemon/requirements/REQ-TRS-0009.md) records the group transition requirements.

| Record and clause | Owning brief | Deliverable and check |
| --- | --- | --- |
| REQ-TRS-0001 1, 3, 4 | Contract | Project-scoped type/version pin, exact reference keys and canonical digest. Round-trip keys and vary source bytes and references in the contract test. |
| REQ-TRS-0001 2 | Store | Persist all supplied bytes and provenance. Store tests compare readback, and Proof 3 verifies the locked export through crates/cli/tests/phase_a.rs. |
| REQ-TRS-0002 1–4 and ADR-TRS-0001 | Store | Four states, draft/proposed drop, first-review promotion and provenance, reversible lock, audited atomic transitions, permanent release. Assert state refusals, re-lock, rollback and direct SQL guards. Proof 1, 2 and 5 exercise the real composition. |
| REQ-TRS-0004 1 (intake) | Service | Validate the report Git URL and exact commit and refuse malformed input before writes. |
| REQ-TRS-0004 1 (retention), 2–3 | Store | Persist current repo/language/case reports with their exact Git URL and commit and digest-bound QA and enforce the transactional release gate. Verify case replacement, QA renewal and missing, failed or stale evidence. Proof 4 verifies CLI intake and release refusal. |
| REQ-TRS-0004 4 | Evidence | External Python/Rust examples and schema regeneration own execution. Run both format readers and the exact-pair check. Service only verifies submitted data; no model execution dependency. |
| REQ-TRS-0005 1, 3–4 (CLI) | CLI | Three daemon-backed commands. Build first and QA reviewer identities from ATM environment values and refuse reviewer fields in those files. Fake HTTP tests verify exact dispatch; Proof 1–4 runs the real binary in crates/cli/tests/phase_a.rs. |
| REQ-TRS-0005 2 | Service | Require both matching input hashes before calling the store. Verify fail and skip can be recorded in Draft while each hash mismatch leaves the store untouched. |
| REQ-TRS-0005 3 (HTTP intake) | Daemon | Accept an exact first-review payload without web sign-in. |
| REQ-TRS-0005 4 (validation) | Service | Validate reviewer format on both sign-off paths and supply server time. |
| REQ-TRS-0008 1, 2 | Store | Verify the exact pin and eligible state, then return persisted bytes. Service delegates with no re-encoding. Store tests persisted readback and refusal without a definition; Proof 3 compares Rust and Python on one pin. |
| REQ-TRS-0009 1 | Daemon | Trusted actor from an active web session. Test anonymous, expired and logged-out requests; Proof 2 tests the live router. |
| REQ-TRS-0009 2 | Web | Review selected locked types, accepted evidence and QA, and show omissions. Test the review response and confirmation in Vitest. |
| REQ-TRS-0009 3, 4 | Store | Recheck displayed tokens and exact referenced type/version keys in the release transaction. Test stale tokens, mutual references, missing dependencies and group rollback. Proof 5 repeats the feature-level gate. |
| REQ-TRS-0011 1–3 | Web | Home before/after, catalogue, type reference, evidence/history and signed-in group actions. Check keyboard and state in Vitest. Proof 6–7 compares the live pages to the baseline and checks Home columns at 1280 pixels. |
| REQ-TRS-0012 1 | Evidence | One skill, consumer docs, privacy guidance and a pre-release format bootstrap for the four first-batch types. Run the checked-in Python/Rust format and schema-pair fixtures. |
| REQ-TRS-0012 2, trus-owned proof | Proof | Run the first-batch flow in the real composition with Rust and Python on the same locked export. Proof 1–6 names the commands. |
| REQ-TRS-0012 2, outside repo | trs-phase-a.acceptance | Owner names the repo. Compare its checked pin bytes, then change a consumer fixture and show its own test fails against the unchanged digest. |
| REQ-TRS-0012 3 | Proof | Verify released definition, case evidence and QA reject edits and pin stays unchanged. Proof 5 tests it. |
