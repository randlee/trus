# Phase F intent

Base commit `5ac4371ae64eb81e1cbe9c58cd80836625445710`.

| Anchor | Outcome | Source issues | Observable acceptance |
| --- | --- | --- | --- |
| ANC-022 | A signed-in approver rejects one exact proposed type with a reason. | trs-joqg | Rejection returns it to Draft, displays the reason in catalogue and history, and prevents promotion and lock of an actively rejected pin. Signed-in withdrawal restores eligibility for fresh review. |
| ANC-023 | A person and a named agent can discuss a type version with messages tied to a pin. | trs-1uj | A human session produces an authenticated author. Agent comments display the submitted identity as agent@team. A correction keeps earlier messages visible under their old pin. |
| ANC-024 | Export all types in a selected eligible state to a portable folder and verify it offline. | trs-ked, offline part of trs-2z1 | The JSON index and exact definition bytes verify without a daemon. Missing or changed bytes return a failure exit status. |
| ANC-025 | See samples and sample-only changes during confirmation. | trs-x5y | The existing page shows validity, input and expected output and identifies a sample-only change. |
| ANC-026 | Complete the scoped deferred cleanup and preserve meaningful browser checks. | trs-phase-e.5, trs-phase-a.267, trs-i5do | Reuse the Store row-to-pin projection and run controlled browser/session checks that fail for the relevant regressions. |

The current approved design, lock authority and versioned model formats govern this work. Use synthetic fixtures and an existing-format database. Live comparison, workspace defaults, generated fixtures, certificate policy, proposed evidence reports, new approver roles and release publication remain outside Phase F. Phase E already delivered the guide safeguards in trs-phase-d.6 and trs-phase-d.7.

## Boundary map

| Boundary | Owns | Uses |
| --- | --- | --- |
| trus-schema | Exact-pin DTOs and Store port | Existing definition and digest types |
| trus-api-types | TrusRequest dispatch contract | trus-schema |
| trus-store-sqlite | Migration and guarded writes | trus-schema port |
| trus-service | Input checks and trusted timestamps | API types and Schema Store port |
| trus-daemon | Session authorship and route registration | API types and Service |
| trus-cli | Bundle files, offline checks and CLI wiring | API types and existing HTTP reads |
| trus-web | Existing-page disclosure and actions | Generated daemon wire types |
| trus-integration | Migration, browser and release evidence | Shipped surfaces |

## Wave 1

| Sprint | Wave | Boundary | Owned file families | Required artifact |
| --- | --- | --- | --- | --- |
| Discussion data and Store | 1 | Store/Schema | DTOs, port, fake, Store, migration, membership and response snapshots | Ready |
| Offline bundle files | 1 | CLI | bundle.rs and local fixture | Existing digest framing |
| Confirmation samples | 1 | Web | Approval.vue and focused Approval tests | Ready |
| Discussion application and HTTP | 1 | Daemon/Service | API-types contract/fake, Service, Daemon routes and generated operations | Working Store operations and DTOs |
| CLI command wiring | 1 | CLI | Parser/main/export, CLI tests and guide | Bundle functions and typed comment DTO |
| Discussion Web | 1 | Web | App, Type, Catalogue, Discussion, wire/client, page CSS and focused tests | Registered routes and generated operation types |
| Phase assembly | 1 | Integration | Migration and browser fixtures, quality policy, schema snapshot, shipped UI and caps | Measured CLI build, discussion views and confirmation sample comparison |

Seven sprints, critical path four, width three and seven artifact edges. Wave 1 uses aggressive review. Wave 2 is reserved for accepted fixes and conservative review, with independent QA required before phase start.

Updated forecast +827 across counted Rust and hand-authored Web: Schema +85, API types +9, Store +169, Service +66, Daemon +78, CLI +260 and Web +160. The increase covers reversible rejection and actual adapter ownership. Tests, docs, migration SQL and generated assets are excluded. Update crate ceilings using measured evidence and rulings.
