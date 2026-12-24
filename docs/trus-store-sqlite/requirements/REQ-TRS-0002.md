# Requirement: Type state and released immutability

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0002: Type state and released immutability

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Use SQLite with one row per type and version label and draft, proposed, locked and released states.
- Write new and replacement definitions as Draft, clearing the first review on replacement, and allow replacement or drop only while draft or proposed.
- Store the first review against its exact Draft pin and promote atomically on pass only with a passing schema match and required cases. Record promotion with the submitted reviewer and time.
- Guard released definitions, evidence and reviews against changes and duplicate release. Record group transitions with the authenticated name and time atomically. Unlock returns to Proposed with its first review intact.

### Rationale

Phase A implements ANC-001, ANC-011.

### Success Criteria

**Acceptance Criteria:**

- [ ] Use plain SQL to attempt edits to released data, including child rows. Inject a group transition failure and verify rollback. Verify failed and skipped first reviews stay Draft, a gated pass leaves Draft unchanged, and promotion and its history commit together. Verify replace clears review and unlock retains it. Refuse lock, release, export and evidence on a draft. Verify it cannot satisfy a release reference, and changing a draft does not affect an earlier version.
