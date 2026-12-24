# Requirement: Type state and released immutability

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0002: Type state and released immutability

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Use SQLite with one row per type and version label and proposed, locked and released states.
- Allow edits or drop only while proposed and allow unlock only from locked back to proposed.
- Record each group state transition, authenticated name and time atomically.
- Guard released definitions, evidence and reviews against changes and duplicate release.

### Rationale

Phase A implements ANC-001, ANC-011.

### Success Criteria

**Acceptance Criteria:**

- [ ] Use plain SQL to attempt edits to released data, including child rows. Inject a group transition failure and verify rollback.
