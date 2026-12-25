# Requirement: Consumer proof, docs and skill

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0012: Consumer proof, docs and skill

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Provide docs and one skill for schema-pair submission, reproducible consumer testing and independent QA.
- Prove the workflow with trus-owned types using Python and Rust, and one owner-named outside repository using pinned exports.
- Demonstrate the released definition and its accepted evidence remain immutable.

### Rationale

Phase A implements ANC-005, ANC-006, ANC-013, ANC-014, ANC-016.

### Success Criteria

**Acceptance Criteria:**

- [ ] Run a deterministic group workflow that refuses missing evidence, then locks and releases only verified types. Verify a second repository can identify drift against the same pin.
