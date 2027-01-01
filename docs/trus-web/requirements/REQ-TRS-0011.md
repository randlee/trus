# Requirement: HTTP contract and evidence views

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0011: HTTP contract and evidence views

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Expose the version before/after, types with status and a Draft count and filter, and a single type view with changes, schema, renderings, samples, history, evidence and every current sign-off with its submitted agent@team, stage, outcome, notes and time.
- Render reports from stored evidence for each repo, language and case, showing outcome, evidence, Git URL and exact commit.
- Preserve submitted line breaks in review notes in the existing Approval and Evidence views. Long text must wrap at narrow widths.
- Use the presentation baseline for web pages and offer group review and actions in the signed-in interface.

### Rationale

Phase A implements ANC-012.

### Success Criteria

**Acceptance Criteria:**

- [ ] Compare pages with the baseline and navigate from a type diff to the underlying case evidence and history.

### Phase F

Show a rejected current pin in the catalogue and retain exact-pin comments and rejection reasons on the Type page. Show current and previous samples in confirmation, including sample-only changes, while preserving the approval controls. A signed-in approver can withdraw an active exact-pin rejection with a new history entry, returning the Draft to normal review eligibility.
