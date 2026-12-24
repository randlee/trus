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
- Accept one JSON definition file per submission as Draft only when the schema-match report binds both input hashes.
- Accept one JSON first-review file through add against an exact Draft pin, with a submitted reviewer, outcome and notes.
- Accept case evidence and QA through add with an evidence manifest before release.

### Rationale

Phase A implements ANC-010, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Submit Drafts with pass, fail and skip comparisons, and reject each file-hash mismatch. Send a first review over HTTP without web sign-in. Promote an eligible draft, attach case reports and evidence QA after locking, then export and compare exact stored bytes.
