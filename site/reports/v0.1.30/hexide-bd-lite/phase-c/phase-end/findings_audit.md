# Phase C findings audit

Pinned: phase-c at 8a53122c676af63be9a7e6ba59165a327268790d (same files as 4028286689740bbafde18271d1164f14ca01271c).
Inventory: 3 findings (`bd list --all -l phase-c -l stage:finding`), matching the phase bead tree and the review reports. Unresolved: none.

trs-phase-c.1 | 353ea1f432f02fd5e4dfb375c1d1d67a346b2efc | landed yes
trs-phase-c.3 | rejected | declined: main.rs emits the same line as api_types::agent_line, a subprocess test pins it, and the proposed change would exceed the CLI cap
trs-phase-c.4 | 4028286689740bbafde18271d1164f14ca01271c | landed yes

Evidence:
- .1 was a plan finding, settled by the ruling in trs-phase-c.2 (final value: +4 lines, CLI cap 754). sc-lint.toml:87 reads `cli = 754` at the pinned head; the fix commit is an ancestor of it.
- .3: crates/cli/src/main.rs writes `{CODE_USAGE} arguments must be valid Unicode — run with --help`; agent_line formats `{code} {cause} — {recovery}`, so the output is the same.
- .4: ui/src/App.vue:122 has the restored guard; regression test at ui/test/contracts.spec.ts:968, which failed against the previous App.vue and passed with the fix.
