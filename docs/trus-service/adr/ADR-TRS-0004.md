# Decision: Use an additive trus HTTP surface and named web sessions

**Status:** Proposed
**Version:** 1.0.0
**Created:** 2026-12-24
**Last Updated:** 2026-12-24
**Owner:** Project owner
**Decision Date:** 2026-12-24

---

## ADR-TRS-0004: Use an additive trus HTTP surface and named web sessions

**Status:** Proposed

### Context

REQ-TRS-0005, REQ-TRS-0009 and REQ-TRS-0011 need interoperable CLI and browser
operations plus authenticated web transitions in the existing sc-runtime daemon.

### Decision

Keep the store port in schema and application wire types in api-types. Add annotated
trus routes with a stable JSON envelope. Continue using the runtime's transport and
middleware. Map unrecognised HTTP error bodies to UNAVAILABLE. Local CLI configuration and
transport failures keep their existing scaffold diagnostics on stderr. Lock, unlock and release
require a named same-origin web session. Keep opaque sessions and expiry in memory,
verify the configured Argon2id hash, and start with sign-in disabled when credentials
are absent.

### Rationale

Both clients use one daemon and one store. The runtime and route contracts can be
tested independently while preserving one authenticated transition path.

### Consequences

Sessions expire across restart. Existing readiness and default runtime behavior
continue. Real-runtime tests cover malformed requests, credentials and release gates.
