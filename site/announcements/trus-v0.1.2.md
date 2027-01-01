# trus v0.1.2 — One Error Contract Across the CLI, the Daemon and the Wire

**Released:** December 31, 2026 · **Tag:** `v0.1.2` · **Previous:** `v0.1.1` (December 25, 2026)

**Install:**
`brew install randlee/tap/trus` · `scoop install randlee/trus` ·
`cargo install --locked trus-cli@0.1.2 trus-daemon@0.1.2` (Rust 1.98.1 or newer) ·
or the platform archive and `checksums.txt` from the [v0.1.2 release](https://github.com/randlee/trus/releases/tag/v0.1.2)

[README](https://github.com/randlee/trus/blob/develop/README.md) · [Getting started](https://github.com/randlee/trus/blob/develop/docs/getting-started.md) · [Full changelog](https://github.com/randlee/trus/compare/v0.1.1...v0.1.2) · [Release v0.1.2](https://github.com/randlee/trus/releases/tag/v0.1.2)

> 0.1.2 moves trus onto the sc-runtime 0.9.0 stack. The visible effect is that a
> failure now looks the same whether you met it on the CLI, in the daemon log or
> in a JSON body: one `sc-error/1` document with a stable wire `code`, an
> uppercase `class`, an ordered `hints` array and a `cause` chain. The store, the
> addressing model and the definitions themselves do not change — this release
> is about the shape of what goes wrong, not the shape of what you store.

---

## Consumer of a shared type

**As a consumer, I want a failed `trus` command to explain itself in the same vocabulary as every other Synaptic Canvas tool, so that my error handling is one decision rather than one per tool.**

The dependency family under trus moved from `0.7.1` to `0.9.0` — `sc-config`,
`sc-transport`, `sc-command`, `sc-runtime`, `sc-storage`, `sc-invoke`,
`monty-invoke` and `sc-cron` at 0.9.0, with `sc-observability` and
`sc-observability-types` held at `=1.5.0`. Because the 0.9.0 line replaced a dozen
crate-specific error enums with one error type, trus inherits that contract
rather than re-deriving it: a bad definition is `INPUT.INVALID`/`INVALID_INPUT`, a
missing type is `NOT_FOUND`, a conflicting write is `CONFLICT`, and the hints that
would previously have been a single `suggested_action` string arrive as an ordered
array. A script that keys on `code` keeps working across trus and the rest of the
family.

## Windows consumer

**As a consumer on Windows, I want the runtime requirement stated where I install, so that the first failure is not a missing DLL of unknown origin.**

The WinGet and Scoop paths now declare the Microsoft Visual C++ v14 Redistributable
for x64 as a requirement in the install documentation. It was always needed — the
release binaries link the MSVC runtime — but a requirement discovered after a
failed launch is not a documented requirement.

## Operator

**As an operator, I want a retried catalogue call to fail for the reason it actually failed, so that a transient network error is not reported as a bad credential.**

Phase C fixed exactly that: the sign-out error survives a catalogue retry instead
of being replaced by the retry's own outcome. Deferred findings from Phase B were
closed in the same release, along with the Phase B wave reviews that produced them.

---

0.1.2 was taken through Phase B (seven waves, ending in a Hexide retrospective)
and Phase C. The Rust surface grew from 65 to 69 source files; the behavioural
change consumers are most likely to notice is the error document, and the
compatibility risk is concentrated in code that matched on the old per-crate
error enums rather than on a wire `code`.
