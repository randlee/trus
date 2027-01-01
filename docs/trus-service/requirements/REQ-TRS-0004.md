# Requirement: Required consumer evidence and QA

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0004: Required consumer evidence and QA

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Retain consumer reports keyed by repository, language and case against the locked digest, with outcome, reproducible evidence, the credential-free Git URL and a 40- or 64-character lowercase hexadecimal commit. Bind the URL and commit into the evidence digest.
- Retain one current QA sign-off per reviewer bound to the exact locked digest and reviewed evidence. Clear all QA sign-offs when replacing a report.
- Refuse release for absent, failing or mismatched required evidence, no current passing QA sign-off, or any current failing or skipped QA sign-off.
- Keep execution of models, schema comparisons and tests in author and consumer infrastructure.

### Rationale

Phase A implements ANC-005, ANC-006, ANC-007, ANC-014.

### Success Criteria

**Acceptance Criteria:**

- [ ] Verify missing, failed and stale reports or QA each block release and retained case evidence can be reviewed and rerun. Refuse embedded credentials and malformed commits with INPUT_INVALID before a write. Verify changing either valid source field changes the evidence digest. Verify independent QA sign-offs, reviewer-local replacement, invalidation on report replacement and stale release tokens after the current QA list changes.

### Phase F

Validate exact-pin comment and rejection input. Distinguish session-authenticated people from submitted agent attribution and use the trusted clock. Agent comment submission grants no approval authority.
