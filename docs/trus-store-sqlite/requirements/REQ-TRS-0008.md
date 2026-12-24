# Requirement: Verify the published pin

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0008: Verify the published pin

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Use the configured project, version and digest for reads; the version and digest must match before results are returned.
- Use the latest release recorded in the published read-only database to determine stale pins.

### Rationale

Phase A implements the behavior traced to ANC-001, ANC-010, ANC-011, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Verify a differing content row fails its existing pin and an incorrect project/version selection fails.
- [ ] Check the current and older version pins against one published database containing both releases.
