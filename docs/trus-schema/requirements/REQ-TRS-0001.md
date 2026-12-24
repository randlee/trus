# Requirement: Authoritative interop definitions

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee

---

## REQ-TRS-0001: Authoritative interop definitions

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Store each contract's language-neutral name, kind, Pydantic source, labeled JSON samples, C layout and applicable enum text in the project database.
- Record emitted enum text, accepted alternatives and whether a parser accepts more alternatives.
- Leave consumer parsing, production type generation, source-host workflows and unspecified input policy with the consumer.

### Rationale

Phase A implements the behavior traced to ANC-001, ANC-002, ANC-003, ANC-004, ANC-017.

### Success Criteria

**Acceptance Criteria:**

- [ ] Verify storage retains the language-neutral name, kind, model, sample text and labels, C layout and enum-text data for a fixed definition.
- [ ] Verify emitted and alternate enum text and the unlisted-parser flag are present, and that the tool leaves consumer-only work outside its supported operations.
