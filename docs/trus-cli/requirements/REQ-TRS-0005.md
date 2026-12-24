# Requirement: CLI authoring and pinned export

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0005: CLI authoring and pinned export

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Provide add, drop and export through the Rust CLI over daemon HTTP.
- Accept one JSON definition file per submission, with a passing schema-match report bound to both inputs, and reject failed or skipped comparisons and either input hash mismatch before storage.
- Accept case evidence and QA through add with an evidence manifest before release.

### Rationale

Phase A implements ANC-010, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Submit a verified pair, try failed and skipped comparisons and each file-hash mismatch, attach reports and QA, then export and compare exact stored bytes.
