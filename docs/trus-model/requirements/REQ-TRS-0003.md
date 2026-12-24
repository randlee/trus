# Requirement: Validate the original and consumer JSON

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0003: Validate the original and consumer JSON

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Resolve the original JSON as a named sample or a file; consume the library's output from CLI stdin.
- Validate original and raw consumer JSON with the approved model.
- Compare RFC 8785 canonical bytes of the raw consumer JSON against the model's writing of the original JSON using an established implementation.
- Verify the configured release digest before executing released model source and use model source approved by the owner.

### Rationale

Phase A implements the behavior traced to ANC-003, ANC-005, ANC-010, ANC-015, ANC-017.

RFC 8785 canonical equality treats negative zero and positive zero alike. Wave 4's numeric proof must show bit preservation outside this text comparison to satisfy ANC-016.

### Success Criteria

**Acceptance Criteria:**

- [ ] Use fixed inputs for formatting-only differences, alternate input accepted with canonical output, alternate output, changed numeric type, changed alias, extra member and invalid input.
- [ ] Check successful schema derivation and missing-model errors.
