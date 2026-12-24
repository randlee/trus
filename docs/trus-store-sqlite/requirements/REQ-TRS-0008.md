# Requirement: Exact pinned consumer export

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0008: Exact pinned consumer export

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Read the exact stored type/version for a locked or released export, checking the supplied digest before returning data.
- Return the stored model, schema, renderings and samples without regeneration.

### Rationale

Phase A implements ANC-001, ANC-010, ANC-011.

### Success Criteria

**Acceptance Criteria:**

- [ ] Compare the bytes returned to two consumers, then show that a bad digest fails from the outside repository.
