# Phase D findings audit

Reviewer: quality-mgr trus-qa. Integration branch `phase-d`, pinned head
`50309689b40b5a6abc15f09825ab737f02371e43`.

Inventory: 6 findings (`bd list --all -l phase-d -l stage:finding`), reconciled
with the phase bead tree and the wave 1 to 3 review reports. No mismatch.

| Finding | Fix SHA | Landed |
|---|---|---|
| trs-phase-d.2 | e57c723 (fixed in plan, carried by the guide lane) | yes |
| trs-phase-d.3 | 3a13c09f70e6c45d1851f50686392030b4daf3b3 | yes |
| trs-phase-d.4 | 3a13c09f70e6c45d1851f50686392030b4daf3b3 | yes |
| trs-phase-d.5 | ea3cf21389fab7439a81b0a5de01dfcc6d11a4d7 | yes |

| Finding | Result | Reason |
|---|---|---|
| trs-phase-d.6 | rejected | deferred to a later guide pass: failed fetch can truncate local pin and export files; rerunnable, no stored data changes |
| trs-phase-d.7 | rejected | deferred to a later guide pass: stale scratch directory reused only if the operator continues after a failed check |

Evidence: each fix SHA is an ancestor of the pinned head; the guide files at the
head are the ones reviewed at ea3cf21, and the backup, restore and layout lines
were checked in the source at the head.

Unresolved IDs: none.

Note: trs-phase-d.6 and .7 are closed and labelled `phase-e-carry`. No open bead
carries them, so a later guide pass has to be planned from that label.
