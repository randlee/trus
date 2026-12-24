# Phase A boundary map

Base inspected: trus 9d89a693e7caea2cdd485b23893ad4818da0285f, the integrated sc-runtime scaffold.
The plan branch carries the contracts and design. Integration and implementation start after review.

| Boundary | Change | Named consumer or dependency |
| --- | --- | --- |
| trus-schema | Define type key, stored definition, digest, state, evidence and transactional store port. | SQLite implements the port. Service consumes the domain and port. |
| trus-api-types | Define request/response fields and structured error codes for CLI, daemon and browser. | CLI and daemon consume Rust wire types. UI uses the generated TypeScript shapes. |
| trus-store-sqlite | Add project SQLite tables, released-row guards and group compare-and-transition. | Service calls the port. Daemon composition injects the adapter. |
| trus-service | Validate file hashes, required evidence, QA and pinned reads; gate group release. | Daemon maps application results to HTTP. |
| trus-daemon | Reuse sc-runtime HTTP registration, authenticate the approver and map requests. | CLI and browser use common read/authoring HTTP routes. Group routes require a signed-in session. |
| trus-cli | Send add, drop and export to daemon without a store dependency. | Authors submit definition/evidence; consumers export pinned bytes. |
| trus-web | Render the baseline and submit signed-in group actions. | Uses the HTTP request and response shapes. |
| trus-integration | Wire the existing composition root, regenerate snapshots, ship docs and skill, prove the workflow. | Consumes all adapter entry points. |

The contract bead owns shared boundary files and wire definitions. Six boundary and reference-evidence beads use the
same fixed doubles and edit distinct paths. One vertical integration bead owns the single
submitted-to-released workflow, including its user documentation and end-to-end proof.

The additive contract leaves widget public seams in place while the six siblings are
implemented. Proof takes explicit ownership of the three library entry files after those
boundaries finish and removes the retired compatibility seams. See the owned paths and test
handoff in the wave brief. The existing SQLite migration remains applied for legacy databases.

Store owns transitional membership tests and tbls descriptions before Proof refreshes final
snapshots. The additive daemon exports an annotated OpenApiRouter without changing the active
registry. Proof integrates the router, API facade and snapshots in one step. The Evidence sibling
owns Python/Rust reference fixtures, docs and the skill, and starts directly after Contract.
