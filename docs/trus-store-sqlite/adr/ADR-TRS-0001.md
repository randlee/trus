# Decision: Transition a type group in a SQLite transaction

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Project owner
**Decision Date:** 2026-12-23

---

## ADR-TRS-0001: Transition a type group in a SQLite transaction

**Status:** Proposed

### Context

REQ-TRS-0002, REQ-TRS-0008 and ANC-011 govern stored state. The trus SharedDb spike
e4d94b0 demonstrated atomic grouped writes and rollback.

### Decision

Use the existing SharedDb transaction path in the application's working SQLite database.
Key each record by type and version. Verify all requested transition preconditions, including
the current digest and release gates, against rows read inside one transaction. Capture
transition actor and time as part of the commit. Consumers read verified pins through the
daemon. No separate publication file is needed for the first working version.

### Rationale

One writer-side transaction places immutable definition, evidence and the approval gate under
the same consistency rule.

### Consequences

Verify released guards, stale selections and atomic rollback using controlled inputs.
