# Phase G plan

Base `develop` at `c955d2aa800005483248a253b651b5d87ac6d517`. The Phase G
working and integration branch is `phase-g`. Scope and exact acceptance
criteria live under `trs-phase-g`. The phase does not start at plan approval.

## Scope

Show the installed version near the brand, give the existing comment and
rejection actions one full-width editor, and highlight submitted code using
its known language. Make future contract writes observable in a global
History feed with actor provenance and expandable summaries. Accept case
reports on exact Proposed pins and show them during human approval. Preserve
first-review sign-offs and carry those case reports through lock on the same
pin. Clear reports on rejection, replacement, or unlock.

Independent C ABI comparison is deferred to the next planning pass.
Repository source retrieval and sitr verification are also outside this phase.
The daemon startup flag and error catalogue gap remain in their own backlog beads.

## Boundaries

- **Schema and API types** own the History event, page and cursor contract and
  the additive ContractActivityRead port. UIs and HTTP tests consume one shared fixture.
- **SQLite** owns migration, transactional event writes, the authoritative
  sequence, exact target availability, and report lifecycle. Global History
  starts empty on upgrade.
- **Service and daemon** validate the HTTP query and serve the existing public
  contract-read boundary. The feed excludes report contents and private
  evidence. Proposed reports regenerates its own API artifacts. Integration
  regenerates History and attribution on top. The CLI supplies available
  `agent@team` identities as submitted attribution. Legacy writes can omit identity.
- **Browser** consumes the declared wire contract. The History read and
  grouping code is separate from the brand and discussion widgets. The
  calendar day for grouping is UTC, and a batch keeps its own event boundary.
- **Integration** owns pinned HTTP/browser evidence and the normal build
  gates. For both structured and browser tests, fixed inputs and explicit
  completion signals replace sleeps and scheduling assumptions.

## Waves

| Wave | Review | Critical path | Width | Sprints | Must-follow edges |
| --- | --- | ---: | ---: | ---: | ---: |
| 1, development | Aggressive Hexide and independent QA | 3 | 7 | 10 | 9 |
| 2, final fix | Conservative Hexide and QA | Determined at triage | Determined at triage | Accepted fixes only | Determined at triage |

Wave 2 starts from the frozen Wave 1 commit. Triage turns accepted findings
into fix beads, with original findings linked and exact closures recorded.
Even with zero accepted findings, run the final verification against the
frozen tree. Landing waits for the final report. No releasable code goes into
the plan commit.

## Verification

Run `just lint`, `just test`, `just api-check`, `just schema-check`,
`just build-daemon`, and UI unit/build/browser gates. Verify the evidence
manifest over the CLI/HTTP path and a future-write History matrix against an
upgraded database. Reconcile the write-action list with actual transaction
entry points, including unsuccessful/no-op behavior and batches. For growth
limits count production only, retain tests, and require an architect ruling
for measured overruns. Published version and dispatch remain phase-lead
responsibilities.

Wave 1 sprints share one hotfix branch and stack layer. Edges identify the
contracts, storage mutation, or fixtures consumed by downstream work. Width
is the DAG maximum. Staffing is bounded by the available developers.

The integration sprint also consumes the Proposed Evidence component so its
real-browser acceptance cannot finish before that component is ready.

Before each UI push, its sprint owner builds and stages the matching daemon
release UI payload in that commit, then verifies it. The worktree is shared
only by Lintel's sequential UI tasks. Strut and Trestle use separate branches
from the reviewed execution base and exchange exact prerequisite commits. The
lead merges their boundary changes before Strut's integration and merges its
result before the wave freeze.
