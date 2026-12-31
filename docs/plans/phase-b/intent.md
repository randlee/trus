# Phase B — Upgrade Trus to sc-runtime 0.9.0

Use the published sc-runtime 0.9.0 SDK, at upstream tag commit
`2b4ffd5b7b8b139929ae9d0c32519a4436770dec`. The Trus baseline is `develop`
at `4ffb833d1ddcf881ffecdc590d848dcb02c4744c`. Forecast 2–4 engineer-days
and roughly 200–350 handwritten Rust lines changed, plus tests and generated
schemas. Growth is measured separately from changed lines.

The SDK error boundary moves to `sc_error::Error` and the SDK-owned
envelope uses `sc-error/1`. Ship the daemon, CLI and SDK-facing client changes as
one coordinated update. The Trus-owned `/trus/*` successes and faults,
stored definition and evidence bytes, pin calculations, SQL migrations and
released version guards must continue to work with databases created by
Trus 0.1.1. Reuse the existing Store log bridge with its exact targets.
Phase A's outside consumer acceptance, script support, embedded Python,
publishing and new registry features are outside this upgrade.

[0.9.0 upgrade guide](https://github.com/randlee/sc-runtime/blob/v0.9.0/docs/upgrade/0.9.0.md).
Use `sc-error >=0.2.3` as specified by the release changelog and upstream
architect. The guide's 0.2.2 minimum is tracked upstream as `run-o7ge`.
The disposable spike resolved 0.2.4. With the pinned Node/npm toolchain the
runtime-ui 0.9.0 update passed 126 tests, and the four installed UI payload
files matched byte-for-byte before any API schema changes. The Rust spike
identified compile failures and did not implement the migration.

The phase plan and execution gates are in bead `trs-phase-b` and its children.
Current authority comes from the existing Phase A anchors and records.
This phase does not relock those anchors or redefine the records.

The development wave uses six sprint beads. SDK Contract owns the workspace
lock. Storage and CLI consume its handoff, Daemon consumes the Storage handoff,
and Integration joins the CLI, Daemon and SDK UI client. The npm client sprint
can start immediately alongside SDK Contract. The development wave freezes
for aggressive review, and the final fix-only wave runs conservative review.

| Rust crate | Baseline production lines | Existing ceiling |
| --- | ---: | ---: |
| schema | 721 | 748 |
| api-types | 176 | 185 |
| store-sqlite | 949 | 949 |
| service | 286 | 320 |
| cli | 712 | 750 |
| daemon | 1538 | 1570 |

These counts use the repository's sc-lint production check. The Store plan has
zero net growth. Sprint budgets are recorded on their beads and any overrun
goes to the architect with the measured cause and proposed correction.
