# Phase B findings audit

Pinned integration head: `ea8585d18b74f2ccdc109a2ecc174ff7b0e2c82d` (integrate/phase-b). Code under crates, ui, api and the manifests is identical to wave 3 head e0b7a13.

## Findings
- trs-phase-b.1 | plan bead edit, no commit | verified by plan recheck: Recheck passed on snapshot sha256 e043149ee6087a6d5f294ca06fe33fe1fe55b2edf160d527c72ceda48d0e62f0. The Integration command now checks out 78d6c42 detached, builds old and candidate binaries, hashes all four, and runs replay_v011_database with --ignored; the test is #[ignore], fails without the paths, and close evidence needs 1 passed plus hashes and SHAs.
- trs-phase-b.3 | 7b5fa3fa627d6f488fb0f0d4c9095dba326142b5 | landed yes
- trs-phase-b.4 | 7b5fa3fa627d6f488fb0f0d4c9095dba326142b5 | landed yes
- trs-phase-b.5 | f6ff45d6f7210fbf6472f8895e397997bd46f4a3 | landed yes
- trs-phase-b.6 | 018f41873eb4ffb772b0c13675e5e097e5061ab5 | landed yes
- trs-phase-b.7 | 018f41873eb4ffb772b0c13675e5e097e5061ab5 | landed yes
- trs-phase-b.8 | 018f41873eb4ffb772b0c13675e5e097e5061ab5 | landed yes
- trs-phase-b.9 | rejected | declined: API types lib.rs:23 is already public in released 0.1.1; a pass-through alone does not justify removing the symbol.
- trs-phase-b.10 | fad5ca3a9e074b5c0f3c593e5a80df60aa7fc708 | landed yes
- trs-phase-b.11 | rejected | decision: Cargo.toml:29 unused dependency existed at 0.7.1; remove in manifest cleanup rather than changing the lock cohort again.
- trs-phase-b.12 | rejected | decision: Store Cargo.toml:28 unused dev dependencies predate the upgrade and can be removed in manifest cleanup.
- trs-phase-b.13 | 415f92212ec5e2b780cee1db82e49ef29f0e7451 | landed yes
- trs-phase-b.14 | 018f41873eb4ffb772b0c13675e5e097e5061ab5 | landed yes
- trs-phase-b.15 | 7b5fa3fa627d6f488fb0f0d4c9095dba326142b5 | landed yes
- trs-phase-b.16 | rejected | decision: Store Cargo.toml:21 unused SDK/Tokio features predate the upgrade; defer with manifest cleanup.
- trs-phase-b.17 | rejected | decision: Store contract.rs:154 and :182 repeat legacy sentinel decoding outside the changed error path.
- trs-phase-b.18 | rejected | declined: Service common.rs:3 defines the retained typed StoreOpenError seam; removal would change the approved public handoff and touch unrelated consumers.
- trs-phase-b.19 | 7b5fa3fa627d6f488fb0f0d4c9095dba326142b5 | landed yes
- trs-phase-b.20 | rejected | decision: Service contracts.rs:75 legacy validation text is outside the SDK seam, and changing it alters application wire behavior.
- trs-phase-b.21 | rejected | decision: Service lib.rs:1 include layout predates this upgrade; revisit as module cleanup with a formatter check.
- trs-phase-b.22 | f6ff45d6f7210fbf6472f8895e397997bd46f4a3 | landed yes
- trs-phase-b.23 | f6ff45d6f7210fbf6472f8895e397997bd46f4a3 | landed yes
- trs-phase-b.24 | f6ff45d6f7210fbf6472f8895e397997bd46f4a3 | landed yes
- trs-phase-b.25 | f6ff45d6f7210fbf6472f8895e397997bd46f4a3 | landed yes
- trs-phase-b.26 | f6ff45d6f7210fbf6472f8895e397997bd46f4a3 | landed yes
- trs-phase-b.27 | rejected | decision: CLI main.rs:7 non-Unicode panic predates Phase B; retain as an explicit input robustness follow-up.
- trs-phase-b.28 | rejected | declined: CLI lib.rs:533 is an existing published symbol; a workspace caller search cannot establish that removal is safe.
- trs-phase-b.29 | fad5ca3a9e074b5c0f3c593e5a80df60aa7fc708 | landed yes
- trs-phase-b.30 | fad5ca3a9e074b5c0f3c593e5a80df60aa7fc708 | landed yes
- trs-phase-b.31 | fad5ca3a9e074b5c0f3c593e5a80df60aa7fc708 | landed yes
- trs-phase-b.32 | fad5ca3a9e074b5c0f3c593e5a80df60aa7fc708 | landed yes
- trs-phase-b.33 | 415f92212ec5e2b780cee1db82e49ef29f0e7451 | landed yes
- trs-phase-b.34 | rejected | decision: App.vue:264 duplicates a pre-existing catalogue error; defer the existing frontend behavior with controlled tests.
- trs-phase-b.35 | rejected | decision: App.vue:322 missing-session sign-out behavior predates the upgrade; handle alongside session behavior follow-up.
- trs-phase-b.36 | rejected | decision: App.vue:328 expiry feedback predates the upgrade; handle alongside session behavior follow-up.
- trs-phase-b.37 | 415f92212ec5e2b780cee1db82e49ef29f0e7451 | landed yes
- trs-phase-b.38 | 68b19d1a7b83704e547c0516a2e7d5f534fcad86 | landed yes
- trs-phase-b.39 | rejected | decision: Composition.rs:98 needs clearer punctuation, but the endpoint and recovery remain actionable. Carry the cosmetic adjustment; no standalone daemon repair at its ceiling.
- trs-phase-b.40 | rejected | duplicate of trs-phase-b.38 (same defect, demonstrated by QA against released 0.1.1); this review's proposed fix is noted there
- trs-phase-b.41 | e0b7a13bfd8e72e9fc82907f6efdfc1858172d0d | landed yes
- trs-phase-b.42 | e0b7a13bfd8e72e9fc82907f6efdfc1858172d0d | landed yes
- trs-phase-b.43 | 6cafe9216159abb9a3556ab151a15fc75efe619e | landed yes
- trs-phase-b.44 | rejected | decision: Keep the actionable run trus daemon start wording at CLI lib.rs:627. Released 0.1.1 emits the SDK listener advice and already carries the start command in JSON. The code, endpoint, cause and exit 1 match the release; record this deliberate stderr wording difference.

## Plan-hardening findings (plan bead edits, no commits; the plan gate and recheck ran after them)
- trs-phase-b-ph-s2-c1-plan-scope-001 | plan bead edit, no commit | Corrected live sprint deliverables, ownership, artifact edges and exact handoff gates; final conservative review now requires triage before freeze. See Phase B plan snapshot.
- trs-phase-b-ph-s2-c1-plan-scope-002 | plan bead edit, no commit | Corrected live sprint deliverables, ownership, artifact edges and exact handoff gates; final conservative review now requires triage before freeze. See Phase B plan snapshot.
- trs-phase-b-ph-s2-c1-plan-scope-003 | plan bead edit, no commit | Corrected live sprint deliverables, ownership, artifact edges and exact handoff gates; final conservative review now requires triage before freeze. See Phase B plan snapshot.
- trs-phase-b-ph-s2-c1-plan-scope-004 | plan bead edit, no commit | Corrected live sprint deliverables, ownership, artifact edges and exact handoff gates; final conservative review now requires triage before freeze. See Phase B plan snapshot.
- trs-phase-b-ph-s2-c1-plan-scope-005 | plan bead edit, no commit | Corrected live sprint deliverables, ownership, artifact edges and exact handoff gates; final conservative review now requires triage before freeze. See Phase B plan snapshot.
- trs-phase-b-ph-s2-c2-plan-scope-003 | plan bead edit, no commit | Final scope-cycle corrections: explicit early daemon targets, UI payload gate only on Integration with SC_UI_NODE set before project gates, and final-review edges installed before Wave 1 triage closes.
- trs-phase-b-ph-s2-c2-plan-scope-005 | plan bead edit, no commit | Final scope-cycle corrections: explicit early daemon targets, UI payload gate only on Integration with SC_UI_NODE set before project gates, and final-review edges installed before Wave 1 triage closes.
- trs-phase-b-ph-s4-c1-plan-crit-001 | plan bead edit, no commit | SDK Contract now owns direct SDK entries across all six manifests and the once-resolved lock; downstream locked gates share it.
- trs-phase-b-ph-s4-c1-plan-crit-002 | plan bead edit, no commit | Joined Integration exclusively owns both parity harnesses, real case selection, raw and normalized results. UI remains independent.
- trs-phase-b-ph-s4-c1-plan-crit-003 | plan bead edit, no commit | Locked async Store and Service signature and the concrete StoreOpenError source chain; Store owns the trait and Daemon owns the adapter.
- trs-phase-b-ph-s4-c1-plan-crit-004 | plan bead edit, no commit | Pinned exact released source 78d6c42, isolated build and before-image provenance; candidate-only matrix and one old DB replay.
- trs-phase-b-ph-s4-c2-plan-crit-005 | plan bead edit, no commit | Assert the exact raw NOT_FOUND class, CRON.NOT_FOUND code, sc-error/1 schema and HTTP 404 before normalization.
- trs-phase-b-ph-s4-c2-plan-crit-m1 | plan bead edit, no commit | Name RuntimeStores as the closure output, distinct from the inner service::Stores value.
- trs-phase-b-ph-s6-c1-cqa-f001 | plan bead edit, no commit | Moved the joined all-features invocation exclusively to Integration and kept the local production CLI checks.
- trs-phase-b-ph-s6-c1-cqa-f002 | plan bead edit, no commit | Removed preliminary hash and API export reports; hand off the tested npm package and lock.
- trs-phase-b-ph-s6-c1-cqa-f003 | plan bead edit, no commit | Recorded the shared Wave 1 PR rule once on the phase root; removed the repeated handoff paragraphs.

## Totals
- Implementation and plan-gate findings: 43 (26 fixed and landed, 16 rejected, deferred or duplicate, 1 plan-gate fix).
- Plan-hardening findings: 16.
- Total: 59. Unresolved: none.
- All 90 entries in the 15 wave report JSON files on develop match a bead.
- Correction to the wave 2 verdict: trs-phase-b.5 is one of the 22 accepted wave 1 findings, not an addition to them.
