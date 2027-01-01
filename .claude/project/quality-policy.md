# trus quality policy

Status: approved by Rand, 2026-12-24.

Use the approved [phase intent and anchors](../../docs/plans/phase-a/intent.md), numbered records and [Hexide context](../../.sc/hexide/context.md) to judge behavior and module boundaries. Each changed behavior must trace to a record. Review the actual consumers of any public item before recommending its removal.

Tests use fixed inputs and controlled fixtures. Drive readiness through explicit signals and choose inputs for both sides of each required failure. A test must not depend on races, sleeps, event-loop order or machine load. Use temporary databases to exercise release immutability, rollback and pin verification, and fixed JSON inputs to exercise round-trip comparison. Use the same contract cases to check CLI and wheel behavior once both ship.

For exact-pin navigation, verify that a current pin opens the intended record and that a stale
pin is refused. For History layout checks, wait for a signal that activity has loaded, such as
a rendered row or the **Load more** control, before measuring the layout.

Run `just lint` and `SC_UI_NODE="$(command -v node)" just test` for the integrated runtime workspace. Run `just build-cli` and `just build-daemon` when the shipped binary or its dependency tree changes. When API registration or schema changes, compare the relevant snapshots using `just api-check` or `just schema-check`. The wheel's validation command belongs in the approved packaging record.

Run one quality review and one Hexide review after each wave freezes. QA verifies the requirements assigned to the wave and records findings with file, line, code, record or rule, impact, the smallest fix and whether it blocks. The architect triages findings. At the milestone, run the full phase acceptance scenarios and verify the remaining fixes on the integrated result.

The phase lead assigns the quality reviewer before the wave-end graph is attached.
