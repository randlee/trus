# Requirement: Versioned project database and pins

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0002: Versioned project database and pins

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Use one SQLite database per project with version, entry, sample and rule tables.
- Store candidate or released state, parent, creation value and digest with each version.
- Only allow supported candidate writes while the version is a candidate.
- Record release state and the digest over entries, samples and rules atomically.
- Use the configured project, version and digest for reads; the version and digest must match before results are returned.
- Use the latest release recorded in the published read-only database to determine stale pins.

### Rationale

Phase A implements the behavior traced to ANC-001, ANC-010, ANC-011, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Induce failures within candidate and promotion transactions and observe rollback.
- [ ] Verify an earlier release stays unchanged across candidate operations and a differing content row fails its existing pin.
- [ ] Check the current and older version pins against one published database containing both releases.
