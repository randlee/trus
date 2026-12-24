# Decision: Pin canonical definition bytes

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner
**Decision Date:** 2026-12-24

---

## ADR-TRS-0003: Pin canonical definition bytes

**Status:** Proposed

### Context

REQ-TRS-0001 and REQ-TRS-0008 require the same type/version bytes for every consumer.

### Decision

Use SHA-256 over a version-tagged JSON tuple containing the type/version key and
canonical definition. Explicitly sort nested object keys, preserve arrays and strings,
and use compact JSON. Store the canonical definition bytes. Store checks the pin and state and returns those
bytes unchanged. HTTP returns them as a JSON string. The default export writes them directly. The daemon's configured
database scopes each pin by project.

### Rationale

Consumers can verify exact bytes without independently canonicalising a definition.

### Consequences

Keep the encoding stable for existing pins. A golden byte/digest fixture and consumer
checks exercise the encoding and the typed pin-mismatch result.
