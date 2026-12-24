# Requirement: Manufacture the ten pilot definitions

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0006: Manufacture the ten pilot definitions

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Author task_result, channel_flags, axis_order, band, point, region, histogram, outline, scan_setup and scan_result as synthetic contract data in trus.
- Give every pilot type valid and invalid samples.
- Cover nesting, fixed numeric and struct arrays, alternate enum spelling, flag combinations, custom enum parsing, C padding, optionality, a setup property and a capture result.

### Rationale

Phase A implements the behavior traced to ANC-003, ANC-004, ANC-009, ANC-013, ANC-015; owner ATM 01MAJQ65RHQAFV9DF2JFH9H6FV.

### Success Criteria

**Acceptance Criteria:**

- [ ] Verify every named type and both sample labels appear in an installed pilot database.
- [ ] Check all required cases against the pilot coverage map in phase-a intake.
