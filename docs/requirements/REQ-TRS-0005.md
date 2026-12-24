# Requirement: Share the core through the CLI and Python wheel

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0005: Share the core through the CLI and Python wheel

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Provide add, show, export, check, rules, release and drop through the Rust CLI and the Python wheel.
- Emit JSON by default from the CLI and preserve equivalent values and errors across the entry points.
- Support repository configuration at .sc/trus/<config>.toml with project database, pinned version and digest.
- Use sc-runtime scaffolding and retain its MCP capability.
- Export schema, samples and layout through the common application path.

### Rationale

Phase A implements the behavior traced to ANC-002, ANC-005, ANC-010, ANC-013, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Run identical fixed operation cases through the native CLI and an installed wheel, including an invalid request.
- [ ] Check that a missing interpreter or model support produces a stable CLI diagnostic for operations that need it.
