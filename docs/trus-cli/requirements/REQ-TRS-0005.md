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

- Provide add, drop and export through the Rust CLI over daemon HTTP. Provide catalogue list and exact-version show through the existing read endpoints. Show the exact pin, state and sign-offs.
- Accept one JSON definition file per submission as Draft only when the schema-match report binds both input hashes.
- Accept JSON first-review files for exact Draft or Proposed pins, and evidence manifests for exact locks. Describe first-review file fields and outcomes in add help. Expose the opt-in guarded-add form.
- For first and QA sign-offs require a reviewer formatted as `<agent>@<team>`, with a single @ and each part 1–64 ASCII letters, digits, dots, underscores or hyphens. The CLI builds it from `ATM_IDENTITY` and `ATM_TEAM`, refusing missing or invalid values and reviewer fields in sign-off files before making an HTTP call. The Service refuses malformed reviewer identities before writes.

### Rationale

Phase A implements ANC-010, ANC-015.

### Success Criteria

**Acceptance Criteria:**

- [ ] Submit Drafts with pass, fail and skip comparisons, and reject each file-hash mismatch. Send first and QA sign-offs using injected valid identity values. Reject malformed identities before writes and reject missing variables or a reviewer field in a sign-off file before HTTP. Verify a case report submits without agent variables. Promote an eligible draft, attach case reports and evidence QA after locking, then export and compare exact stored bytes.

### Phase F

Export all exact pins in the selected eligible state to a new folder with an index. Verify exact definition bytes offline with the existing pin framing and a CI exit status. Agent comments submit the current exact pin and display the recorded attribution. Empty selections and empty indexes fail verification or export without a completed bundle.
