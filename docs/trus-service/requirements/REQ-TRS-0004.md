# Requirement: Apply rules to the candidate and protect release

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0004: Apply rules to the candidate and protect release

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Store rule kinds, parameters and explicit exceptions as data and report violations by type and member.
- Validate all samples in the incoming definition on add, and every candidate sample on release, against their valid or invalid labels.
- Reject candidate writes or release when applicable rules fail.
- Provide a read-only review of the candidate digest and earlier sample compatibility before release.
- Require the project owner's explicit approval for every release.
- Permit a change to earlier sample behavior only after showing the compatibility evidence to the project owner and obtaining approval.
- Support dropping the candidate while preserving released versions.

### Rationale

Phase A implements the behavior traced to ANC-008, ANC-010, ANC-011, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Exercise fixed rule inputs with one explicit exception, sample label mismatch, failed release and a permitted owner-approved compatibility change.
- [ ] Verify that the owner can preview the digest and compatibility changes without mutating state, that a compatible candidate cannot release without approval and that a fresh project can stage its first candidate.
- [ ] Verify candidate drop preserves the pinned release.
