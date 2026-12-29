# Phase B final architect review

Architect review passed on [PR 39](https://github.com/randlee/trus/pull/39) at
`ea8585d18b74f2ccdc109a2ecc174ff7b0e2c82d`. Execution base `0ddaab8e4dab73933a5b5c66c05e7a190a222062`. The landed product tree matches the
conservative-review and QA candidate `e0b7a13bfd8e72e9fc82907f6efdfc1858172d0d` exactly. The only intervening
tree change is the Wave 3 plan index entry. The integration checkout stayed clean.

The workspace resolves sc-runtime 0.9.0 and sc-error 0.2.4. The application
boundary still uses its own TrusResponse and Fault, while SDK failures use
sc-error/1. Boundary manifests, SQL migrations, schema snapshots, contract
definitions and embedded UI payload are unchanged. Phase B adds real cron parity
to the existing test profile. Wave 3 QA passed the old released-binary database
replay and verified that broken readiness returns HTTP 500 and STORE.QUERY, with
one actionable private cause through the existing Store log target. Healthy
readiness remains 200. The final CLI report distinguishes SDK decode details in
a controlled test from the generic response on actual /trus routes.

The approved plan mistakenly required 200 for failed readiness. The phase
ruling corrected that against released 0.1.1. A second conservative pass caught
the omitted private diagnostic; the third wave restored it and passed both
reviews. The sole accepted literal CLI wording difference is the
DAEMON.NOT_RUNNING stderr recovery recommendation, `run trus daemon start`.
Code, endpoint, cause and exit 1 agree with the previous release. This is
architect decision trs-phase-b.44.

All 42 wave findings have a disposition. Twenty-six findings map to eight
landed fix beads, twelve carry decisions (including the final CLI wording
decision), three were declined, and one was a duplicate. Every recorded fix
commit is an ancestor of this PR head. The separate plan QA finding .1 closed
after the explicit old-database replay was added to the plan. No new architect
finding. The independent phase QA and findings audit retain their own gates.

| Crate | Baseline | Final | Limit |
| --- | ---: | ---: | ---: |
| schema | 721 | 733 | 748 |
| api-types | 176 | 172 | 185 |
| store-sqlite | 949 | 946 | 949 |
| service | 286 | 299 | 320 |
| cli | 712 | 750 | 750 |
| daemon | 1538 | 1607 | 1607 |

The review-to-land transition preserved the frozen line counts. Phase B net
production Rust growth was +125. The wave 2 daemon limit moved from 1,570 to
1,607 under trs-phase-b.waves-wave_2.1, after bounded recuts and the measured
readiness reduction. All remaining limits stayed as approved.

## Finding dispositions

| Finding | Call | Fix | Reason |
| --- | --- | --- | --- |
| trs-phase-b.3 | fix | trs-phase-b.waves-wave_2.wave-fix_readiness | routes.rs:42 forces healthy status even for a broken store; return SDK-mapped 500. |
| trs-phase-b.4 | fix | trs-phase-b.waves-wave_2.wave-fix_readiness | store_map.rs:43 collapses the published STORE.QUERY identifier into ERR_INTERNAL. |
| trs-phase-b.5 | fix | trs-phase-b.waves-wave_2.wave-fix_cli_diagnostics | CLI lib.rs:579 loses the actual rejected endpoint carried by the 0.9 SDK. |
| trs-phase-b.6 | fix | trs-phase-b.waves-wave_2.wave-fix_store_diagnostics | Schema lib.rs:153 loses SDK adapter detail and recovery now that Display is message-only. |
| trs-phase-b.7 | fix | trs-phase-b.waves-wave_2.wave-fix_store_diagnostics | Schema lib.rs:139 repeats SDK decoding inside the classification already being corrected. |
| trs-phase-b.8 | fix | trs-phase-b.waves-wave_2.wave-fix_store_diagnostics | storage_error.rs:4 lacks explicit source and all-code assertions for the changed seam. |
| trs-phase-b.9 | declined | — | API types lib.rs:23 is already public in released 0.1.1; a pass-through alone does not justify removing the symbol. |
| trs-phase-b.10 | fix | trs-phase-b.waves-wave_2.wave-fix_daemon_diagnostics | cron.rs:127 is inside the cron error correction; preserve safe invalid-job context and stable input classification. |
| trs-phase-b.11 | decision | — | Cargo.toml:29 unused dependency existed at 0.7.1; remove in manifest cleanup rather than changing the lock cohort again. |
| trs-phase-b.12 | decision | — | Store Cargo.toml:28 unused dev dependencies predate the upgrade and can be removed in manifest cleanup. |
| trs-phase-b.13 | fix | trs-phase-b.waves-wave_2.wave-fix_validation | AGENTS.md:132 and CLAUDE.md:81 identify the wrong SDK version after this migration. |
| trs-phase-b.14 | fix | trs-phase-b.waves-wave_2.wave-fix_store_diagnostics | Store contract.rs:99 loses the useful adapter code and recovery at the only private event. |
| trs-phase-b.15 | fix | trs-phase-b.waves-wave_2.wave-fix_readiness | Store lib.rs:45 feeds the readiness route; keep an actionable public message and use private diagnostic context at its owner. |
| trs-phase-b.16 | decision | — | Store Cargo.toml:21 unused SDK/Tokio features predate the upgrade; defer with manifest cleanup. |
| trs-phase-b.17 | decision | — | Store contract.rs:154 and :182 repeat legacy sentinel decoding outside the changed error path. |
| trs-phase-b.18 | declined | — | Service common.rs:3 defines the retained typed StoreOpenError seam; removal would change the approved public handoff and touch unrelated consumers. |
| trs-phase-b.19 | fix | trs-phase-b.waves-wave_2.wave-fix_readiness | Service store_map.rs:63 checks only key presence; require values in the readiness mapping tests. |
| trs-phase-b.20 | decision | — | Service contracts.rs:75 legacy validation text is outside the SDK seam, and changing it alters application wire behavior. |
| trs-phase-b.21 | decision | — | Service lib.rs:1 include layout predates this upgrade; revisit as module cleanup with a formatter check. |
| trs-phase-b.22 | fix | trs-phase-b.waves-wave_2.wave-fix_cli_diagnostics | CLI lib.rs:579 drops the IO/transport source in stderr when it has moved out of the SDK message. |
| trs-phase-b.23 | fix | trs-phase-b.waves-wave_2.wave-fix_cli_diagnostics | CLI lib.rs:617 changes the released transport prefix and punctuation; restore the actual CLI contract assertion. |
| trs-phase-b.24 | fix | trs-phase-b.waves-wave_2.wave-fix_cli_diagnostics | transport_json.rs:231 only checks field shape; wrong diagnostic data can pass. |
| trs-phase-b.25 | fix | trs-phase-b.waves-wave_2.wave-fix_cli_diagnostics | CLI lib.rs:46 duplicates the new SDK catalog diagnostic in the exact text path being repaired. |
| trs-phase-b.26 | fix | trs-phase-b.waves-wave_2.wave-fix_cli_diagnostics | CLI lib.rs:569 is a now-empty wrapper in the same formatter path; remove it while repairing that path. |
| trs-phase-b.27 | decision | — | CLI main.rs:7 non-Unicode panic predates Phase B; retain as an explicit input robustness follow-up. |
| trs-phase-b.28 | declined | — | CLI lib.rs:533 is an existing published symbol; a workspace caller search cannot establish that removal is safe. |
| trs-phase-b.29 | fix | trs-phase-b.waves-wave_2.wave-fix_daemon_diagnostics | Daemon composition.rs:80 dropped startup path/endpoint context when SDK fields moved. |
| trs-phase-b.30 | fix | trs-phase-b.waves-wave_2.wave-fix_daemon_diagnostics | Daemon composition.rs:481 and cron startup replace operator codes with the SDK internal failure and wrong advice. |
| trs-phase-b.31 | fix | trs-phase-b.waves-wave_2.wave-fix_daemon_diagnostics | Daemon cron.rs:260 drops exit code and kind from both live and stored failure diagnostics. |
| trs-phase-b.32 | fix | trs-phase-b.waves-wave_2.wave-fix_daemon_diagnostics | Daemon composition.rs:95 prints the same config source twice inside the startup formatter being corrected. |
| trs-phase-b.33 | fix | trs-phase-b.waves-wave_2.wave-fix_validation | sc-lint.toml:58 currently executes no real SDK parity operations; gate the existing cron cases. |
| trs-phase-b.34 | decision | — | App.vue:264 duplicates a pre-existing catalogue error; defer the existing frontend behavior with controlled tests. |
| trs-phase-b.35 | decision | — | App.vue:322 missing-session sign-out behavior predates the upgrade; handle alongside session behavior follow-up. |
| trs-phase-b.36 | decision | — | App.vue:328 expiry feedback predates the upgrade; handle alongside session behavior follow-up. |
| trs-phase-b.37 | fix | trs-phase-b.waves-wave_2.wave-fix_validation | contracts.spec.ts:37 leaves listeners from earlier tests active; deterministic review gates require test isolation. |
| trs-phase-b.38 | fix | trs-phase-b.waves-wave_3.wave-fix_ready_log | Store probe lib.rs:45 drops the one private diagnostic before Service hides the raw detail from HTTP. |
| trs-phase-b.39 | decision | — | Composition.rs:98 needs clearer punctuation, but the endpoint and recovery remain actionable. Carry the cosmetic adjustment; no standalone daemon repair at its ceiling. |
| trs-phase-b.40 | duplicate | — | Duplicate of .38, with source-layer confirmation that the Store target is the correct place to log. |
| trs-phase-b.41 | fix | trs-phase-b.waves-wave_3.wave-fix_cli_decode | CLI lib.rs:575 combines two SDK representations of the same decode failure and duplicates status and preview. |
| trs-phase-b.42 | fix | trs-phase-b.waves-wave_3.wave-fix_cli_decode | transport_json.rs:213 dropped assertions on hints and details before validating the migrated envelope. |
| trs-phase-b.43 | fix | trs-phase-b.waves-wave_3.wave-fix_store_codes | Service store_map.rs:6 duplicates the same STORE wire identifiers and mapping used by startup. |
| trs-phase-b.44 | decision | — | Keep the actionable run trus daemon start wording at CLI lib.rs:627. Released 0.1.1 emits the SDK listener advice and already carries the start command in JSON. The code, endpoint, cause and exit 1 match the release; record this deliberate stderr wording difference. |

## Phase-wide removal accounting

The table reports measured savings only when attributable to the accepted
removal. The applied schema and CLI simplifications still lack a separate
verified net reduction and remain pending in accounting. Their behavior and
closure evidence were checked separately.

| Crate | Estimated | Landed | Kept | Obsolete | Pending |
| --- | ---: | ---: | ---: | ---: | ---: |
| api-types | 6 | 0 | 6 | 0 | 0 |
| cli | 20 | 0 | 11 | 0 | 9 |
| daemon | 3 | 3 | 0 | 0 | 0 |
| schema | 3 | 0 | 0 | 0 | 3 |
| service | 42 | 10 | 29 | 0 | 0 |
| store-sqlite | 12 | 0 | 12 | 0 | 0 |
| workspace | 1 | 0 | 1 | 0 | 0 |

## Phase PR checks at architect review

Passed: plan.

Still required before merge: project IN_PROGRESS, archive (x86_64-unknown-linux-gnu, ubuntu-latest, tar.gz) IN_PROGRESS, archive (aarch64-unknown-linux-gnu, ubuntu-24.04-arm, tar.gz) IN_PROGRESS, archive (x86_64-apple-darwin, macos-15-intel, tar.gz) IN_PROGRESS, archive (aarch64-apple-darwin, macos-15, tar.gz) IN_PROGRESS, archive (x86_64-pc-windows-msvc, windows-2025, zip) IN_PROGRESS.
