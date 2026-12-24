# Decision: Promote the candidate in a SQLite transaction

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee
**Decision Date:** 2026-12-23

---

## ADR-TRS-0001: Promote the candidate in a SQLite transaction

**Status:** Proposed

### Context

Sources: REQ-TRS-0002 and REQ-TRS-0008; ANC-011; scratch e4d94b0.

### Decision

Use the scaffold SharedDb transaction over version-keyed tables. Select only the version's rows in SQL. Guard edits with a same-transaction candidate-state check. Order and frame normalized entry, sample and rule rows before hashing with an established library. Store the content digest with released state before committing. The pin has a separate version identity. Published release state and head are read from the supplied read-only database.

### Rationale

The SharedDb scratch prototype demonstrated atomic grouped writes and rollback on the PRD layout.

### Consequences

Production must fix row framing and prove rollback, pin detection and stability from deterministic fixtures including a second writer with controlled steps.
