# Phase A boundary map

Base inspected: trus 9d89a693e7caea2cdd485b23893ad4818da0285f, the integrated sc-runtime scaffold.
The plan branch carries the design. Integration and implementation start after review.

| Boundary | Change | Named consumer or dependency |
| --- | --- | --- |
| trus-schema | Type/version key, shared validator and canonical byte helpers, digests, state, Clock and store port. | SQLite implements the port. Service and daemon consume the shared domain and clock. |
| trus-api-types | Wire fields, typed errors, app port, test doubles and stable browser type module. | CLI and daemon consume Rust wire types. API types depends on schema and re-exports Clock and Actor to daemon and the key, digest and byte helpers to Service and CLI. Web uses the stable module before Proof generates OpenAPI bindings. |
| trus-store-sqlite | SQLite type rows, persisted-byte export and pin checks, guarded released data and transactional evidence/QA/reference gate. | Service calls the port. Proof adds the service::Stores accessor and injects a clone of the existing adapter; it opens no second database. The Service brief uses a test double rather than the concrete ContractStore implementation. |
| trus-service | Request validation, passing schema comparison, pinned export delegation, trusted actor and timestamp. | Daemon maps app outcomes to HTTP. The release gate executes in Store. |
| trus-daemon | Additive HTTP router, state-free OpenAPI description and signed-in approver session. | CLI and browser use HTTP. Proof merges live router and state-free description into existing entry points. |
| trus-cli | Add, drop and export through daemon HTTP. | Authors submit verified definitions and evidence. Consumers export pinned bytes. |
| trus-web | Report and diff baseline, same-origin fetch and signed-in group review/actions. | Uses the shared browser module and wire fixture without waiting for generated snapshots. |
| Evidence | Python/Rust reference pairs, format bootstrap, consumer docs and one skill. | Depends only on the additive contract. Proof consumes the fixed fixtures. |
| trus-integration | Wire composition, retire widget seams, regenerate snapshots and test the integrated workflow. | Consumes the six sibling outputs. Outside-repo verification is phase acceptance only. |

Contract owns additive shared files and the JSON fixture. Siblings use the contract and test
doubles. Store hands schema metadata and test suites to Proof. Daemon keeps the old operation
registry while its new routes and state-free description are tested in isolation. Proof retires
the replaced compatibility seams in the explicit handoffs, retains applied SQLite migration
history, and redirects the stable browser type module to generated definitions. Siblings do not
edit the same file concurrently. See the [wave brief](wave-1.md) for the handoffs and clause owners.

## Architecture decisions

- [ADR-TRS-0001: SQLite group transaction](../../trus-store-sqlite/adr/ADR-TRS-0001.md)
- [ADR-TRS-0003: canonical pin bytes](../../trus-schema/adr/ADR-TRS-0003.md)
- [ADR-TRS-0004: HTTP and web sessions](../../trus-service/adr/ADR-TRS-0004.md)
