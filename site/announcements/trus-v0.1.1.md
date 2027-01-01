# trus v0.1.1 — Versioned Interop Types, Addressed by Name, Version and Digest

**Released:** December 25, 2026 · **Tag:** `v0.1.1` · **First stable release**

**Install:**
`brew install randlee/tap/trus` (Apple Silicon or Intel macOS, x86-64 Linux) ·
`scoop install randlee/trus` (Windows x64) ·
`cargo install --locked trus-cli@0.1.1 trus-daemon@0.1.1` (Rust 1.98.1 or newer) ·
or the platform archive and `checksums.txt` from the [v0.1.1 release](https://github.com/randlee/trus/releases/tag/v0.1.1)

[README](https://github.com/randlee/trus/blob/develop/README.md) · [Getting started](https://github.com/randlee/trus/blob/develop/docs/getting-started.md) · [Type release guide](https://github.com/randlee/trus/blob/v0.1.1/docs/user/type-release.md) · [Release v0.1.1](https://github.com/randlee/trus/releases/tag/v0.1.1)

> 0.1.1 is the first release of trus: a store for versioned JSON and C interop
> type definitions, their review history and their release evidence. A definition
> is addressed by exact name, version and digest, and a released version is
> immutable — the consumer that pinned it keeps getting the bytes it pinned.

---

## Consumer of a shared type

**As a consumer of a shared interop type, I want to fetch the exact definition a producer released, by name, version and digest, so that what I compile against cannot silently change underneath me.**

`trus export <Name> --version <v> --digest <digest>` returns the definition,
and the same bytes are available over HTTP at `/trus/export`. The digest is part
of the address rather than a checksum you verify afterwards, which is what makes
"released versions are immutable" a property of the store instead of a promise in
a document.

## Producer of a shared type

**As a producer, I want to submit a definition and the evidence that it works, so that reviewers judge a release against what was actually measured.**

`trus add <Name> --definition <file>` submits a definition;
`trus add --review <file>` attaches a review; `trus add --evidence <file>` attaches
consumer evidence. The type-release guide walks the full path — verify the format
before submitting, submit, reproduce the consumer evidence, and configure web
approval — against a daemon listening on `tcp:127.0.0.1:4177`. Evidence entries
carry the source they were produced against, so a later reader can tell what was
measured and where.

`trus drop <Name> --version <v>` withdraws a version that should not be consumed.

## Distributor

**As the person shipping trus, I want every channel to come from the same release, so that "install trus" means one version regardless of how it was installed.**

0.1.1 ships through crates.io, Homebrew, Scoop, WinGet and platform archives,
all cut from the same release, with `checksums.txt` alongside the archives so a
direct download is verified before extraction rather than trusted after it. The
guide documents the Windows runtime requirement and the archive-verification
procedure explicitly, including the exact `awk`/`shasum` and PowerShell forms,
because a download step that is only described in prose is a step people skip.

An early-access build, `prerelease/v0.1.1`, was published the same day for
consumers who wanted to test the type-release flow before it was called stable.
This announcement covers both; the prerelease carried no behaviour the stable
release lacks.

---

0.1.1 is Phase A of the trus plan: the type-release MVP, taken through seven
review waves before release. The documentation set that shipped with it —
getting started, the type-release guide, archive verification, consumer preflight,
Go module and npm channel compatibility, and publication continuity — is the
surface this release is meant to be judged on, because the store is only as
useful as the path a consumer can actually follow.
