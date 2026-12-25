# Phase A Waves 5 and 6 page-building design

Approved by the phase lead on 2026-12-24. Wave 5 builds the pages and Wave 6 is the final fix wave. The owner approved the clickable mock-up on 2026-12-24. SHA-256 5f143402f194ad69ef611649663c5be6e2dad502437f5dd0cbf892a0825cc398. Wave 5 starts from the Wave 4 freeze at 75cc86be558a4abffb64211cd1d5d8f96cfb93db. Record that full PR base and the post-baseline worktree tip. Wave 4 triage and required fixes gate Wave 5 landing and MVP acceptance. The Wave 4 scope remains its three fixes. The later sitr repository-source work stays separate.

## Baseline and authority

The phase lead published the approved HTML at docs/prds/report-baseline/pages.html in e597045bedee3faf9c9036b4cf50151923ed4da0. Carry that commit into the Wave 5 base if the parent layer lacks it. The README designates the new presentation and marks the earlier examples historical. Do this before product changes, following the README's baseline-first rule. Record the revised presentation mapping in the Phase A plan and trace it to REQ-TRS-0011 / ANC-012 and REQ-TRS-0009 / ANC-010, -011 and -015. The new baseline replaces the separate Home and Types presentation. Existing access to release status, Draft count, exact released and in-progress versions, last change, changes, source, samples, references, evidence and sign-offs is preserved in the new list or its directly linked type tabs. Exact audit data still comes from the current daemon.

The mock-up's sample summaries, dates, sign-offs, case results and thousand-row toggle are demonstration data. The shipped product renders only stored data and deterministic projections of it. It must not infer a pass, review, provenance, missing cause, field description, or comment-only change from a label. Owner-approved addresses carry forward finding trs-phase-a.150 as a linked delivery, preserving the historical deferral.

## Designed behavior and seams

### Catalogue list and search

One catalogue replaces Home and Types. Rows represent exact type/version pins. Tabs are Needs you (Proposed plus Locked with no release blocker), Needs evidence (Locked with a blocker), Draft, Released and All. Use the returned blocker text rather than assuming a missing language or QA when the actual blocker differs. Count tabs over the version- and search-filtered set before status filtering; paginate the selected tab at 50 rows per page. Reset page when tab/search/version changes and clamp after a data refresh. Use a deterministic name/version comparison with an exact-key tie break; present version labels as labels, never infer release order from them. Use the existing latest release metadata where shown.

Search is a case-insensitive literal substring on type name or submitted field name, including nested fields present under supported local schema references. Do not issue per-type detail reads to populate the catalogue. Add a single compatible field to the existing schema response:

    #[serde(default)]
    pub field_names: Vec<String>

The existing GET /trus/types, including its exact optional version filter, returns it in each successful TypeSummary. Build field_names in the existing Store summary projection from the parsed, persisted JSON Schema, with deterministic sorting/deduplication, local-reference cycle protection and bounded work. Index plain property names only, including names found in reachable nested properties. Keep paths and pointer identities in the detail display, where they disambiguate repeated names. A malformed/non-object/unsupported schema yields available names or an empty list and does not hide the record. Keep the older wire fields and current fault codes and status mapping. The CLI list envelope continues to work and has the additive field. Regenerate committed OpenAPI/TypeScript and adjust the shared response fixture.

The What changed column uses the authoritative ChangeKind and previous version: first version, definition changed since X, or no definition change since X. The detail and approval pages show the actual field changes. The Store already sees both definitions for ChangeKind. Precise per-field catalogue counts would add a structural comparison in the Store and new response fields, duplicating the field comparison used in the Web detail. Keep the factual version-level summary on the list and link it directly to Changes for the actual field-level diff. Treat this as a disclosed departure from the mock-up. Search metadata, counts, display order and UI pagination never alter stored definition, pin, release token or migration.

The selection bar offers only legal action candidates for inspection; the server determines actual eligibility. Select-this-page touches only eligible visible rows. Preserve exact selections across paging of the same filter set, show the total, and clear on tab, query or version changes. If a pin disappears or changes, show the omission and reconcile the count rather than switching digests. Individual type actions may still review Unlock, with the existing consequences. Use the Wave 4 corrected catalogue freshness and stale/read-result rules, not the Wave 3 implementations in isolation.

### Exact-version type page and field changes

Default Overview shows a fields table, submitted examples, progress based on stored facts, real references and technical IDs. Tabs are Changes, Code, Evidence and History. Code switches between the exact model, JSON Schema and each submitted rendering; copy only the selected stored source and report failure without modifying it. Evidence and History use the existing case/evidence and sign-off data paths. Preserve each case's exact key, outcome, source URL and full commit, command, path/digest, and all submitted current sign-offs with attribution, stage, notes and server time.

Use a private shared Web display projection in schemaFields.ts, consumed by Type and approval:

    projectFields(schema: string): SchemaFields
    compareFields(before: SchemaFields, after: SchemaFields): FieldChange[]

Projection reports structured rows (stable schema-pointer identity, field/value label, type, required state, explicit limits and optional description), with an explicit partial/unavailable state when needed. Handle object properties, nested objects, arrays/items and item bounds, enum strings/values, nullable type alternatives, explicitly supplied numeric and string limits, and local JSON pointers including Pydantic definitions. Follow reachable local references with cycle/depth/work guards. Unresolved/remote refs or unsupported combinators remain visible as unsupported reference or incomplete overview; never fetch a remote schema or run a model. Missing descriptions display an em dash or equivalent truthful empty presentation. Keep field path identities unambiguous even if property names have dots or slashes. Only call a table field added, removed, or changed on evidence from the matched current/previous schemas; distinguish missing prior version, unsupported comparison, same fields but other definition bytes changed, and genuinely identical definitions. Keep full exact source artifacts available and reuse the Wave 4 bounded source diff for model/schema/renderings. Never treat this projection as JSON Schema validation or layout/padding validation.

### Addresses and approval

Use stable hash routes in the existing UI mount. Fragment routes work with the current daemon asset host without changing HTTP/API routes:

- #/types/<tab>?q=<query>&version=<label>&page=<one-based-page>
- #/type/<encoded-name>/<encoded-version>/<tab>, with an optional Code language segment
- #/approve/<lock|unlock|release> and #/signin

Default missing tab/page safely, validate known tabs/actions and reject malformed escaped keys without a blank or misleading type page. Preserve namespaced names and labels by encoding segments independently. Back, Forward, reload and direct links reconstruct catalogue controls or the exact type tab from the URL. In-app navigation uses one route-state owner and a single load per event. A Type/Evidence response addressed to an older route never publishes over the current route.

Store only the original action and selected exact pins as a non-secret browser history entry draft for Approval. On same-entry reload or return, fetch a fresh authenticated review and fresh matching details. No review token, sign-off/evidence payload, ack, session secret or queued mutation is persisted in a URL or route draft. A direct approval address without a draft offers a clear selection path. A failed/expired session clears active confirmation; sign-in requires fresh explicit Review. Browser restore never replays a transition. Capture the current operation's owner/session so late results cannot invalidate a newer session or erase the new route's independent failures.

The dedicated approval screen shows every included exact version's changes relative to its correct prior release, cases and accepted evidence with artifacts, submitted QA and first sign-offs as applicable, omitted rows with reasons, and lock/unlock/release consequences. Acknowledge only after the complete current snapshot is ready. Do not copy the mock-up's 20-item display cap or synthetic pass label. Reset acknowledgement on refresh, selection, route or session change. Only send the existing server-reviewed group and current review_token, once, on explicit confirm. Conflict or refusal is visible without overriding route navigation, and current affected reads are refreshed. The daemon still rechecks pins/tokens, identities, dependencies, reports and QA atomically. No release authority shifts to the browser. There are no new endpoints, storage tables, schema-validation services or product dependencies.

### Shared layout

The first Lintel bead owns a shared page header component and stylesheet beside App.vue, with the private route codec. Give views named slots for title, search and tools. Publish class names for the tab strip, state labels and sticky action bar in the brief. Reuse the current light and dark theme tokens and the approved narrow-width layout. The view beads use those slots and classes, own their page-specific markup, and share the one stylesheet. The Type projection work can begin against that interface immediately. The final wiring bead imports the stylesheet once from App.vue and removes superseded styles with the retired views.

## Proposed bead list and dependencies

Line values are net counted production forecasts and proposed task ceilings. Tests, recorded examples, generated API outputs and fixture data are counted separately. The current files Home.vue + Types.vue + GroupReview.vue total about 218 physical lines. Their removal is counted once, in the final wiring bead.

| Draft bead | Proposed owner | Owns and delivers | Waits for | Forecast | Ceiling |
| --- | --- | --- | --- | ---: | ---: |
| catalogue-contract | Trestle | Schema TypeSummary, Store summary/field names and their tests, API fixture and generated OpenAPI/TypeScript. One vertical change because a required schema field without a Store producer cannot be built or verified. | PR gate | +52 Rust (about +5 Schema, +47 Store) | +60 |
| type-schema-view | Strut | Type.vue, Evidence.vue, schemaFields.ts and dedicated component/projection tests; exact-version tabs, field display and comparisons. Publish SchemaFields and FieldChange for Approval and preserve the existing source diff. | PR gate | +126 Web | +145 |
| page-shell | Lintel | Own the private route codec and tests (+48 forecast / +55 ceiling) and shared PageHeader.vue and CSS (+76 / +90). Ship header with search/tools slots, tab strip, state labels, sticky action bar, theme tokens and narrow wrapping. Publish the layout interface in the brief before views start. | PR gate | +124 Web | +145 |
| catalogue-view | Trestle | New Catalogue.vue and its own unit tests; replace two catalogue presentations at final wiring. Use generated field_names, status mapping and callbacks for exact-pin selection. | catalogue-contract + page-shell | +112 Web | +129 |
| approval-view | Strut | New Approval.vue and its own unit tests. Accept the current confirmed-group input and exact comparison rows; render all accepted evidence and omissions. Use the shared type projection rather than re-parsing schema separately. | type-schema-view + page-shell | +88 Web | +101 |
| page-wiring | Lintel | App.vue and app-level contract tests, remove retired Home.vue, Types.vue and GroupReview.vue when their replacements are wired. Own the browser navigation adapter and history draft, request lifecycle, acknowledgement and unchanged Review/Transition HTTP actions. | catalogue-view + approval-view | -130 Web | -110 |
| **Wave 5 total** | | | | **+372** (+52 Rust, +320 Web) | **+470** |

Catalogue contract, Type schema view and page shell can start together. Catalogue and Approval can then proceed in parallel before final wiring. Dispatch ready beads only. The critical path is three development steps. The Wave 4 freeze, the baseline publication and the lead's worktree handoff precede the Wave 5 attach. Dispatch path-disjoint work after the PR gate while Wave 4 reviews run. Dispatch page-wiring after Wave 4 triage establishes any App.vue overlap and after any accepted overlapping repair lands in Wave 5. Sequence only the affected bead if triage identifies another path overlap.

## Review and final fix wave

After wiring and before freezing Wave 5, trus-qa compares the running Catalogue, Type and Approval pages with the committed HTML at 1440px and 390px in both light and dark, using fixed representative records. Capture paired screenshots and note the exact commit, viewport, theme and record pins. Check placement and wrapping of search, tabs and labels, narrow-width table scrolling, and whether the selection/action bar stays reachable without covering the last row or controls. Record any divergence and link the evidence to the review. The lead shows the running pages to Rand before freeze. The visual pass supplements the record-based tests below.

Wave 5 freezes for aggressive Hexide review and QA, with QA exercising the recorded behavior and high-risk seams. The architect triages every finding with a recorded disposition. Wave 6 starts from the accepted Wave 5 content and contains only accepted fixes, with explicit file scope, deterministic reproductions and line budgets set from each reviewed diff and measured base. Reserve the final wave in the plan now and pour fixes after triage. Freeze Wave 6 for conservative Hexide and QA reviews. Repeat the visual checks for any affected layout and run the closing record assertions against the final candidate. The final triage and report gate landing and MVP acceptance.

After the baseline is published, record the frozen Wave 4 base SHA and rerun the counted-production baseline, per-crate ceiling check and view-removal measurement before attaching Wave 5 beads. Current observed limits before Wave 4 closes are Schema 748 and Store 883. Earlier measured Schema was 719 and Store 883. Store's field search projection is the expected Rust budget issue because the crate is already at its ceiling; derive the smallest readable implementation, then rule on any measured ceiling delta and place the matching gate change with the code. Report the page wave's growth separately from the historical Phase A cap.

## Record-based closing evidence

- REQ-TRS-0011 catalogue: seed exact versions with the same type name, ambiguous property punctuation, a nested searchable schema ref, a malformed schema, Draft, eligible Locked/Proposed, and blocked cases. Assert the correct tabs/counts, version/field query, 50/51 boundary, selection scope, and that catalogue searching requires one list response and zero detail GETs. Verify existing CLI list fields and fault behavior.
- REQ-TRS-0011 field/report: compare exact stored versions with a removed field, added field, changed range, nullable field, array byte bounds and a local nested ref; assert resulting rows, correct prior-version association, missing descriptions honest, unsupported refs/cycles fail visibly, and the Wave 4 mid-file source diff still displays its change. Assert exact artifact path/digest and source commit, and report/history references are addressable.
- REQ-TRS-0009 approval: present two exact pins with complete and incomplete results; assert matched before/after, every included case and QA, explicit omissions and disabled confirm for incomplete view or absent/invalid session. Reject a changed digest/token and hold an old reply while a new group/navigation arrives. Verify only the current explicit accepted selection is sent once with the existing token and confirm does not replay on reload.
- REQ-TRS-0011 navigation: parse and round-trip deep links with special names/versions. Drive route entry, Back/Forward, reload and long-running reads with controlled events. Assert list tab/filter/page, exact requested key/tab, approval draft re-review and no action replay, direct-link empty approval and malformed URL feedback.
- Run cargo tests for the two Rust crates, just api-check and the committed generated-type comparison, plus the focused Vue regressions and actual Vue build. Use the visual comparison above as a separate acceptance check. Existing broad gates supplement the assertions above.
