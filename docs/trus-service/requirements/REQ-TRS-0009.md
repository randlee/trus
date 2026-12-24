# Requirement: Require reviewed approval for release

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0009: Require reviewed approval for release

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Provide a read-only review of the candidate digest and earlier sample compatibility before release.
- Require the project owner's explicit approval for every release.
- Permit a change to earlier sample behavior only after showing the compatibility evidence to the project owner and obtaining approval.

### Rationale

Phase A implements the behavior traced to ANC-001, ANC-010, ANC-012, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Verify the owner can preview the digest and compatibility changes without mutating state.
- [ ] Verify a compatible candidate cannot release without approval and an incompatible older sample can change only after its evidence is shown and approved.
