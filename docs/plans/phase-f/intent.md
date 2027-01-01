# Phase F intent

Base commit `5ac4371ae64eb81e1cbe9c58cd80836625445710`.

| Anchor | Outcome | Source issues | Observable acceptance |
| --- | --- | --- | --- |
| ANC-022 | A signed-in approver rejects one exact proposed type with a reason. | trs-joqg | Rejection returns it to Draft, displays the reason in catalogue and history, and prevents promotion and lock of the rejected pin. |
| ANC-023 | A person and a named agent can discuss a type version with messages tied to a pin. | trs-1uj | A human session produces an authenticated author. Agent comments display the submitted identity as agent@team. A correction keeps earlier messages visible under their old pin. |
| ANC-024 | Export all types in a selected eligible state to a portable folder and verify it offline. | trs-ked, offline part of trs-2z1 | The JSON index and exact definition bytes verify without a daemon. Missing or changed bytes return a failure exit status. |
| ANC-025 | See samples and sample-only changes during confirmation. | trs-x5y | The existing page shows validity, input and expected output and identifies a sample-only change. |
| ANC-026 | Complete the scoped deferred cleanup and preserve meaningful browser checks. | trs-phase-e.5, trs-phase-a.267, trs-i5do | Reuse the Store row-to-pin projection and run controlled browser/session checks that fail for the relevant regressions. |

The current approved design, lock authority and versioned model formats govern this work. Use synthetic fixtures and an existing-format database. Live comparison, workspace defaults, generated fixtures, certificate policy, proposed evidence reports, new approver roles and release publication remain outside Phase F. Phase E already delivered the guide safeguards in trs-phase-d.6 and trs-phase-d.7.

## Execution

Wave 1 develops the scoped features with aggressive review. Wave 2 addresses accepted findings and finishes with conservative review and independent QA. The report and final review use pinned heads. Quality approval is required before dispatch.

| Wave 1 sprint | Required predecessor artifact |
| --- | --- |
| Discussion wire contract | Ready at cut |
| Offline bundle files | Ready at cut; uses the existing digest contract |
| Confirm-page samples | Ready at cut |
| Discussion Store | Typed discussion and reject requests |
| Discussion Service and HTTP | Working Store operations |
| CLI command wiring | Local bundle module and typed comment request |
| Discussion Web | Generated HTTP types |
| Phase assembly | CLI commands, working discussion views, and confirmation sample comparison |

Wave 1 has eight sprints, a critical path of five, width three and eight required artifact edges. The first three sprints can start in parallel. Cross-layer ownership is limited to wire contracts and adapter glue where the code already crosses those boundaries.

Baseline counted Rust lines are CLI 826, Schema 736, Service 307, Store 969 and Daemon 1607. Forecast growth is CLI +260, Schema +97 including the port and application traits, Service +60, Store +155 and Daemon +70. Web forecasts +150 hand-authored lines. Estimates exclude tests and generated files. Assembly owns ceiling updates based on measured deltas after triage.

Schema owns the request and response types and port contracts. SQLite owns pin checks and the additive migration. Service validates and stamps writes. Daemon supplies the trusted web session. The CLI owns export and verify, reusing the existing HTTP reads and the schema's digest framing. Web owns presentation and uses generated wire types. Assembly proves the combined behavior. The allowed call path remains CLI and Web to Daemon, Daemon to Service, Service to the Schema Store port implemented by SQLite.

The +792 estimate covers DTOs and port signatures (+97 Schema), history/migration glue (+155 Store), service and HTTP adapters (+130), CLI export/verify/comment (+260), and existing-page changes (+150). SQL, tests, docs and generated assets are excluded. The confirm-page comparison and discussion UI have separate files and do not wait on each other. Existing database proof starts with the v0.1.2 migration chain and representative rows, then opens the new daemon and compares exact stored values before exercising the new writes.
