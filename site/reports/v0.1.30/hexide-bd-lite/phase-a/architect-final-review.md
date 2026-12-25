# Phase A architect final review

Integration head `7b802812c4680002374b3cb65ae85608a8470dd7` for [PR 21](https://github.com/randlee/trus/pull/21). Frozen Wave 7 `9b7b2778b0b5d2826afa803636425d07317c5a51` is an ancestor. Trees differ only in three phase-plan files. Product code, generated contracts, fixtures, tests, scripts and crate-limit configuration match the QA candidate.

## Disposition

The initial implementation review at this SHA found no new repair. The subsequent [findings audit](phase-end/findings_audit.md) found the removed fixed clock from .158, tracked as .265. The repair .266 and QA fixes re-review are tracked separately. Phase acceptance and PR completion are held by `trs-phase-a.3` and `trs-phase-a.acceptance`. ANC-013/014 and REQ-TRS-0012 require an owner-named outside repo to verify one exact pinned export and show its consumer test detects drift while the stored pin remains unchanged. The Trus-owned Python and Rust fixtures and Chromium workflow are internal evidence. The phase lead has requested the repository name from Rand.

Wave 7 QA reported 126 passing UI tests, one Playwright real-daemon smoke test, seven Phase A integration tests and passing remaining gates. At the integration check, GitHub reported PR 21 mergeable and project CI run 51718332062 in progress. Phase-wide QA and the findings audit are tracked on their own beads. A trailing blank line at `crates/service/Cargo.toml:34` is the only issue from the integration diff whitespace check and has no runtime effect.

## Architecture checks

- The Store owns exact definitions, pins and the release transaction. `state_evidence_and_atomic_release`, `migrated_released_rows_reject_direct_mutation` and `released_rows_have_no_alternate_rowid_identity` exercise the record and direct-SQL boundaries.
- CLI and Web read and act through the daemon. `web_group_transitions_and_locked_export_keep_fixed_audit_bytes` checks exact export bytes against the same pin, and `ui/test/smoke.spec.ts` exercises authenticated lock and release, reviewed evidence and exact-version navigation with the daemon.
- Consumer-side checks and audit procedure are retained in the `trus-contracts` skill and Phase A fixtures. The Store does not execute submitted models or consumer tests.
- Approval presents the exact reviewed source and ABI data. Metadata-only comparison labeling remains the non-blocking carry-forward `trs-phase-a.264`. The authoritative release decision stays with the reviewed pin and server-side evidence guards.

## Findings and removal accounting

Read 28 panels covering all seven waves. All 229 live findings and all 39 distinct linked fix beads were closed when reviewed. Recorded dispositions are 135 fix, 40 carry, 17 decline, 14 duplicate and 23 historic closures without a recorded disposition. The missing historical reasons belong to the findings audit. No reason or measured savings was inferred from a closed status.

Historical findings with missing reasons: `trs-phase-a.19`, `trs-phase-a.20`, `trs-phase-a.21`, `trs-phase-a.22`, `trs-phase-a.23`, `trs-phase-a.24`, `trs-phase-a.25`, `trs-phase-a.26`, `trs-phase-a.27`, `trs-phase-a.28`, `trs-phase-a.29`, `trs-phase-a.30`, `trs-phase-a.31`, `trs-phase-a.32`, `trs-phase-a.33`, `trs-phase-a.34`, `trs-phase-a.35`, `trs-phase-a.36`, `trs-phase-a.37`, `trs-phase-a.38`, `trs-phase-a.39`, `trs-phase-a.40`, `trs-phase-a.41`.

The Estimate column retains reported source estimates, including test and manifest lines where identified. Landed means measured production reduction. A closed finding without the necessary removal evidence remains pending in this accounting. Multi-crate estimates are allocated to the affected crates.

| Crate | Estimated | Landed | Kept | Obsolete | Pending |
| --- | ---: | ---: | ---: | ---: | ---: |
| trus-cli | 276 | 0 | 226 | 9 | 41 |
| trus-daemon | 540 | 0 | 431 | 13 | 96 |
| trus-model | 6 | 0 | 0 | 6 | 0 |
| trus-scaffold | 25 | 0 | 0 | 25 | 0 |
| trus-schema | 240 | 0 | 211 | 0 | 28 |
| trus-service | 36 | 0 | 4 | 18 | 13 |
| trus-store-sqlite | 111 | 0 | 77 | 6 | 28 |
| ui | 15 | 0 | 0 | 0 | 15 |
| web | 141 | 0 | 77 | 1 | 63 |

Simplify findings `trs-phase-a.243` and `trs-phase-a.245` removed two dev-dependency declarations and a lockfile edge. They account for zero measured production-line savings. Released-row identity, transport diagnostics and navigation tests were retained.

## Line limits

Integration crate-limit check passed.

| Crate | Count | Ceiling |
| --- | ---: | ---: |
| api-types | 176 | 185 |
| cli | 703 | 750 |
| daemon | 1482 | 1570 |
| schema | 721 | 748 |
| service | 286 | 320 |
| store-sqlite | 949 | 949 |

The historical phase cap remains 2,400 gross production additions. The recorded post-Proof measurement was 2,925 gross additions, 525 over cap, with 2,148 retained net at that checkpoint. The approved variance remains in `trs-phase-a.decision-phase-budget-actual`. Net wave measurements and absolute crate counts above use different denominators from that gross checkpoint. Store rose from 883 to 943 for the catalogue and to 949 for bounded pattern-map traversal. No other ceiling changed in Waves 5–7.

See the [retrospective](index.html) for itemized line-limit rulings, the [phase-end QA report](phase-end/quality_phase_review.json) for QA evidence at this SHA, and the [phase timeline and issue inventory](phase-report.html) ([JSON source](phase-report.json)).
