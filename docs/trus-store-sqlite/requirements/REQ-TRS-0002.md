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
- Write new and replacement definitions as Draft, clearing all first sign-offs on replacement, and allow replacement or drop only while draft or proposed.
- A guarded add may insert an absent key or replace a Draft with the requested digest and no current first-review sign-offs. An actively rejected Draft with the requested digest may receive a different definition even when it retains first-review sign-offs. Evaluate the guard and any write in the same transaction. An unsuccessful guard leaves the type and its children unchanged.
- Store the current first sign-off per reviewer on the exact Draft or Proposed pin. The first eligible pass promotes only a Draft with a passing schema match and required cases, recording the submitted reviewer and time atomically.
- Guard released definitions, evidence and reviews against changes and duplicate release. Record group transitions with the authenticated name and time atomically. Unlock returns to Proposed with first sign-offs intact.

### Rationale

Phase A implements ANC-001, ANC-011.

### Success Criteria

**Acceptance Criteria:**

- [ ] Use plain SQL to attempt edits to released data, including child rows. Inject a group transition failure and verify rollback. Verify failed and skipped first reviews stay Draft, a gated pass leaves Draft unchanged, and promotion and its history commit together. Verify two reviewers coexist, a replacement affects just its reviewer, and later Proposed sign-offs do not promote or append history. Verify definition replacement clears all first sign-offs and unlock retains them. Refuse lock, release, export and evidence on a draft. Verify it cannot satisfy a release reference, and changing a draft does not affect an earlier version.

### Phase F

Persist exact-pin discussion and human rejection across corrections. Atomically refuse stale rejection, preserve released records, and prevent a rejected digest from promoting after re-add. Open earlier databases without losing existing records. A signed-in approver can withdraw an active exact-pin rejection with a new history entry, returning the Draft to normal review eligibility. Reject retains existing first sign-offs. Exact rejected definitions fail promotion and identical resubmission while active. Corrections use normal review and preserve the decision history. Review tokens reflect rejection and withdrawal so an older snapshot cannot approve the pin.
