# Requirement: Type definition

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner

---

## REQ-TRS-0001: Type definition

**Status:** Proposed

### Requirement Statement

**MUST statements:**

- Identify a definition by project, language-neutral type key and version label.
- Store the exact Pydantic model, JSON Schema, any supplied renderings, samples with source, and supplied layout and enum data.
- Include exact type/version references in the stored definition.
- Hash a canonical framing of the type/version identity and definition to verify pinned exports.

### Rationale

Phase A implements ANC-001, ANC-003, ANC-004.

### Success Criteria

**Acceptance Criteria:**

- [ ] Inspect stored fields and verify a changed byte or reference invalidates the original pin.
