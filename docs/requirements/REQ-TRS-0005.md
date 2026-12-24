# Requirement: Share core operations across CLI and wheel

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0005: Share core operations across CLI and wheel

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Provide add, show, export, check, rules, release and drop through the Rust CLI and the Python wheel.
- Emit JSON by default from the CLI and preserve equivalent values and errors across the entry points.
- Export schema, samples and layout through the common application path.

### Rationale

Phase A implements the behavior traced to ANC-002, ANC-005, ANC-010, ANC-013, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Run identical fixed operation cases through the native CLI and an installed wheel, including an invalid request.
- [ ] Verify schema, samples and layout use the common export path.
