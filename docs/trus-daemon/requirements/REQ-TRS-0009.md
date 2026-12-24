# Requirement: Authenticated group transitions

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0009: Authenticated group transitions

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Require a signed-in web session for lock, unlock and release. Refuse those actions when the session is absent or invalid.
- Review the selected locked types and accepted evidence and QA before attempting release.
- Release the entire selection in one transaction only if the displayed group and every release gate pass recheck in that transaction.
- Require each referenced type/version to be already released or included in the group.

### Rationale

Phase A implements ANC-010, ANC-011, ANC-012, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Verify anonymous and expired sessions cannot perform any transition. Verify stale review or a missing reference blocks the whole group and mutual references can release together.
