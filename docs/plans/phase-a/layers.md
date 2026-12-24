# Phase A boundary map

Base inspected: trus 9d89a693e7caea2cdd485b23893ad4818da0285f, the integrated sc-runtime scaffold.
The plan branch carries the design. Integration and implementation start after review.

| Boundary | Change | Named consumer or dependency | Record folder |
| --- | --- | --- | --- |
| [trus-schema](../../../boundaries/trus-schema/trus-schema.toml) | Type/version key, shared validator and canonical byte helpers, digests, state, Clock and store port. | SQLite implements the port. Service and daemon consume the shared domain and clock. | [trus-schema/requirements](../../trus-schema/requirements) |
| [trus-api-types](../../../boundaries/trus-api-types/trus-api-types.toml) | Wire fields, typed errors, app port, test doubles and stable browser type module. | CLI and daemon consume Rust wire types. API types depends on schema and re-exports Clock and Actor to daemon and the key, digest and byte helpers to Service and CLI. Web uses the stable module before Proof generates OpenAPI bindings. | [trus-api-types/adr](../../trus-api-types/adr) |
| [trus-store-sqlite](../../../boundaries/trus-store-sqlite/trus-store-sqlite.toml) | SQLite type rows, atomic first promotion and per-reviewer sign-offs, persisted-byte export and pin checks, guarded released data and transactional evidence/QA/reference gate. | Service calls the port. Proof adds the service::Stores accessor and injects a clone of the existing adapter; it opens no second database. The Service brief uses a test double rather than the concrete ContractStore implementation. | [trus-store-sqlite/requirements](../../trus-store-sqlite/requirements) |
| [trus-service](../../../boundaries/trus-service/trus-service.toml) | Request validation, hash-bound draft intake, sign-off and case-source validation, pinned export delegation, trusted actor and timestamp. | Daemon maps app outcomes to HTTP. The release gate executes in Store. | [trus-service/requirements](../../trus-service/requirements) |
| [trus-daemon](../../../boundaries/trus-daemon/trus-daemon.toml) | Additive HTTP router with CLI first-review intake, state-free OpenAPI description and signed-in approver session. | CLI and browser use HTTP. Proof merges live router and state-free description into existing entry points. | [trus-daemon/requirements](../../trus-daemon/requirements) |
| [trus-cli](../../../boundaries/trus-cli/trus-cli.toml) | Add (definition, first review or evidence), drop and export through daemon HTTP. | Authors submit verified definitions and evidence. Consumers export pinned bytes. | [trus-cli/requirements](../../trus-cli/requirements) |
| [trus-web](../../../boundaries/trus-web/boundary.md) | Report and diff baseline, Draft status and sign-off provenance, per-case Git source, same-origin fetch and signed-in group review/actions. | Uses the shared browser module and wire fixture without waiting for generated snapshots. | [trus-web/requirements](../../trus-web/requirements) |
| [Evidence](../../../boundaries/trus-integration/boundary.md) (trus-integration) | Python/Rust reference pairs, format bootstrap, consumer docs and one skill. | Depends only on the additive contract. Proof consumes the fixed fixtures. | [trus-integration/requirements](../../trus-integration/requirements) |
| [trus-integration](../../../boundaries/trus-integration/boundary.md) | Wire composition, retire widget seams, regenerate snapshots and test the integrated workflow. | Consumes the six sibling outputs. Outside-repo verification is phase acceptance only. | [trus-integration/requirements](../../trus-integration/requirements) |

Contract owns additive shared files and the JSON fixture. Siblings use the contract and test
doubles. Store hands schema metadata and test suites to Proof. Daemon keeps the old operation
registry while its new routes and state-free description are tested in isolation. Proof retires
the replaced compatibility seams in the explicit handoffs, retains applied SQLite migration
history, and redirects the stable browser type module to generated definitions. Siblings do not
edit the same file concurrently. See the [wave brief](wave-1.md) for the handoffs and clause owners.

## Architecture decisions

- [ADR-TRS-0001: SQLite group transaction](../../trus-store-sqlite/adr/ADR-TRS-0001.md)
- [ADR-TRS-0003: canonical pin bytes](../../trus-api-types/adr/ADR-TRS-0003.md)
