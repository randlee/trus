# trus v0.1.3 — Read, Review and Export Types Without Touching the Store

**Released:** January 1, 2027 · **Tag:** `v0.1.3` · **Previous:** `v0.1.2` (December 31, 2026)

**Install:**
`brew install randlee/tap/trus` · `scoop install randlee/trus` ·
`cargo install --locked trus-cli@0.1.3 trus-daemon@0.1.3` (Rust 1.98.1 or newer) ·
or the platform archive and `checksums.txt` from the [v0.1.3 release](https://github.com/randlee/trus/releases/tag/v0.1.3)

[README](https://github.com/randlee/trus/blob/develop/README.md) · [Getting started](https://github.com/randlee/trus/blob/develop/docs/getting-started.md) · [Capturing type source for review with sitr](https://github.com/randlee/trus/blob/v0.1.3/docs/user/sitr-review.md) · [Full changelog](https://github.com/randlee/trus/compare/v0.1.2...v0.1.3) · [Release v0.1.3](https://github.com/randlee/trus/releases/tag/v0.1.3)

> 0.1.3 makes trus usable as a review tool rather than only a submission tool.
> Phases E and F add the read side — read a type without changing anything,
> submit it under a guard that refuses the unsafe cases — and the decision side:
> a review can reject, a review can carry discussion, and a type can be exported
> in a form that travels without the store. Phase D closed the guide and
> backup-safety gaps that the earlier phases exposed.

---

## Reviewer

**As a reviewer, I want to record a decision on a submitted type — including rejection — and to leave the reasoning attached, so that a rejected definition is a documented decision instead of a silent absence.**

Phase F added review decisions and comments. A submission that does not pass is
now a recorded outcome with its discussion, not something that quietly never
appears in the store. `docs/user/sitr-review.md` documents the companion workflow:
capturing the type source for review with sitr, so the reviewer is looking at the
same bytes the producer submitted.

## Consumer working outside the store

**As a consumer, I want a type exported in a portable form, so that a definition I was granted can be used somewhere the daemon is not reachable.**

Phase F also added portable exports. This is deliberately narrower than "sync the
store elsewhere": an export carries what was released, and released versions
remain immutable, so the exported artifact is the same addressed bytes rather than
a copy that can drift.

## Producer at the command line

**As a producer, I want to read what is already stored before I write, and to be refused when a write would be unsafe, so that the fast path is also the safe one.**

Phase E added safe reads and a guarded add. Reading a type no longer requires
going through a flow that can write, and the add path refuses submissions that
would violate the store's rules instead of accepting them and failing later. The
same phase tightened the consumer-facing guide so the documented path and the
guarded path are the same path.

## Operator

**As an operator, I want backup handling to refuse the cases that would lose data, so that a backup taken at the wrong moment is an error rather than a plausible-looking file.**

Phase D added a backup folder guard, fixed the release guide and the store
summary, and produced the phase-end and wave review reports for the phases that
preceded it.

---

0.1.3 grew the Rust surface from 69 to 75 source files and added the sitr review
guide to a documentation set that now stands at 48 files. Phases D, E and F each
landed with their own wave reviews and retrospectives before the release was cut.
