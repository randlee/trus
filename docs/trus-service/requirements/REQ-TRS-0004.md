# Requirement: Validate candidate edits and rules

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0004: Validate candidate edits and rules

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Store rule kinds, parameters and explicit exceptions as data and report violations by type and member.
- Validate all samples in the incoming definition on add, and every candidate sample on release, against their valid or invalid labels.
- Reject candidate writes or release when applicable rules fail.
- Support dropping the candidate while preserving released versions.

### Rationale

Phase A implements the behavior traced to ANC-008, ANC-010, ANC-011, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Exercise fixed rule inputs with one explicit exception, a sample-label mismatch and add or release blocked by a rule.
- [ ] Verify that a fresh project can stage its first candidate and that dropping it preserves the pinned release when one exists.
