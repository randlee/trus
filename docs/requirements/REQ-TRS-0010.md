# Requirement: Use shared repository configuration and runtime scaffold

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0010: Use shared repository configuration and runtime scaffold

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Support repository configuration at .sc/trus/<config>.toml with project database, pinned version and digest.
- Use sc-runtime scaffolding and retain its MCP capability.

### Rationale

Phase A implements the behavior traced to ANC-010, ANC-015; owner ATM 01MAJQ65RHQAFV9DF2JFH9H6FV.

### Success Criteria

**Acceptance Criteria:**

- [ ] Resolve a fixed project database, version and digest through both front doors using the repository configuration.
- [ ] Inspect the sc-runtime scaffold for retained MCP capability and check that a missing interpreter or model support produces a stable CLI diagnostic for operations that need it.
