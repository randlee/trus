# Phase E intent

Use the merged Phase D tree at `cfa73256d4ab83579a022c7202574ff4bc6419fd` as the base.

| Anchor | Owner-approved outcome | Source |
|---|---|---|
| ANC-018 | Read the catalogue and one exact type from the CLI. Document the first-review input in CLI help. | trs-g0d, trs-35k |
| ANC-019 | Give loaders an atomic opt-in add condition that preserves reviews arriving after their read. | trs-9nn |
| ANC-020 | Make guide export and capture examples preserve previous artifacts on failure and verify sitr 0.6.5 built-ins before replacing custom queries. | trs-m90, trs-92n |
| ANC-021 | Preserve line breaks in existing review notes on Approval and Evidence. | trs-ru7 |

The owner approved this scope in the Phase E intake. The existing page design and approval authority, Proposed evidence, workspace-folder defaults, and publication remain outside this phase.

## Boundary and wave map

| Sprint | Boundary and ownership |
| --- | --- |
| Add request | Schema owns the wire field and its serialization. The compatibility edits in Service and Store touch only the existing test constructors. |
| Guarded writes | Service checks the digest before calling its Store port. SQLite enforces the condition in the existing transaction before any mutation. |
| CLI reads and add | CLI calls the existing daemon HTTP routes. Schema supplies the shared request contract. |
| Guide | Integration owns the consumer examples and sitr fixtures. The consumer runs sitr in a checkout. |
| Review notes | Web owns note rendering on the existing Approval and Evidence views and regenerates the native release UI payload. |
| Assembly | Integration owns the CLI and daemon fixtures and regenerates the API snapshots from Schema. |

The read and write flow is CLI to daemon over HTTP, daemon to Service, and Service to the Schema store port implemented by SQLite. These dependencies already exist.

| Producer | Consumer | Required artifact |
| --- | --- | --- |
| Add request | Guarded writes | Optional typed digest in the add request |
| Add request | CLI reads and add | Released request shape in the shared crate |
| Guarded writes | Assembly | Running daemon with the transactional guard |
| CLI reads and add | Assembly | CLI grammar and HTTP transport behavior |

Wave 1 has six sprints, a critical path of three, width four, and four required artifact edges. Wave 2 is reserved for reviewed fixes and a conservative closeout.
