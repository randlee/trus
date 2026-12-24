# Decision: Keep model execution in one Python implementation

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-23
**Last Updated:** 2026-12-23
**Owner:** Rand Lee
**Decision Date:** 2026-12-23

---

## ADR-TRS-0002: Keep model execution in one Python implementation

**Status:** Proposed

### Context

Sources: REQ-TRS-0003, REQ-TRS-0005 and REQ-TRS-0010; ANC-005, ANC-015; scratch 4f00d08 and e294213.

### Decision

Use one Python model implementation and pass JSON bytes at the Rust boundary. The CLI supplies a configured absolute interpreter and invokes the installed module for model-dependent operations. The wheel exposes the same Rust application path through a narrow PyO3 binding and runs model validation in Python. Store and service share one request and error contract. Decide batching before freezing the model port, private module protocol or command interface; a per-invocation process is adequate for individual pilot checks.

### Rationale

The working scratch check demonstrated one comparison across both front doors and kept Pydantic behavior together.

### Consequences

Missing interpreter and missing package are separate errors. Recheck packaging and supported hosts, Python-free operations, duplicate keys, canonical JSON number limits and measured batch cost before freezing public behavior.
