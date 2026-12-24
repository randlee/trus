# Requirement: Publish derived schema and fixed C layout

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0007: Publish derived schema and fixed C layout

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Derive JSON Schema from the model on export.
- Publish one 64-bit layout per type with fixed-width member types, size, alignment and offsets and with enum representation and value numbers.

### Rationale

Phase A implements the behavior traced to ANC-003, ANC-004.

### Success Criteria

**Acceptance Criteria:**

- [ ] Load representative enumerated and nested fixtures and check exported layout and derived schema against fixed expectations.
- [ ] Verify a schema derives on request from the model without storing the derived schema.
