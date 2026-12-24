# Requirement: Versioned project database

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0002: Versioned project database

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Use one SQLite database per project with version, entry, sample and rule tables.
- Store candidate or released state, parent, creation value and digest with each version.
- Only allow supported candidate writes while the version is a candidate.
- Record release state and the digest over entries, samples and rules atomically.

### Rationale

Phase A implements the behavior traced to ANC-001, ANC-011.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect one migrated project file for the version, entry, sample and rule tables and version metadata.
- [ ] Induce failures within candidate and promotion transactions and observe rollback.
- [ ] Verify an earlier release stays unchanged across candidate operations and promotion records state and digest atomically.
