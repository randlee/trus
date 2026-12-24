# trus Hexide context

Trus is the source of truth for versioned JSON and C layout contracts shared by consuming libraries. Contract definitions originate in trus. The source for phase A is [the PRD](../../docs/prds/trus-lock-on-interop-types.md). Numbered records will define the approved contracts and decisions.

- Inner layer: contract entries, samples, layout, rules and version data, with validation and comparison independent of I/O.
- Application: candidate and release operations, pin verification, exports and round-trip checks. Share their behavior across the Rust CLI and Python wheel.
- Outbound adapters: SQLite, repository configuration, Pydantic and canonical JSON. Pydantic model execution stays at the Python boundary. Trus publishes the contract and its proof inputs. Consumer serializers, type discovery and generated tests belong to each consuming library.
- Inbound adapters: the CLI and Python wheel. The sc-runtime bootstrap includes MCP, the owner-requested web shell and its daemon. Product behavior exposed over web or MCP needs a record.
- The database is the source for released contract definitions. The published read-only copy identifies its latest release. Verify the pinned version and digest before running released model code. Keep rules and exceptions as data, and keep derived schema and reports out of the stored definitions.

The [synthetic pilot](../../docs/plans/phase-a/intake.md#synthetic-pilot-coverage) is authored in trus using manufactured definitions and samples. Each consumer owns its implementation, tests and behavior for input outside the contract. See [PRD §4](../../docs/prds/trus-lock-on-interop-types.md#4-not-goals) for the corresponding scope boundary. The consumer evidence owners and exact module boundaries remain open. Tests use fixed inputs and controlled fixtures. See [repository instructions](../../AGENTS.md).
