# trus v0.1.4 — A History You Can Read Back, and Evidence That Survives the Lock

**Released:** January 1, 2027 · **Tag:** `v0.1.4` · **Previous:** `v0.1.3` (January 1, 2027)

**Install:**
`brew install randlee/tap/trus` · `scoop install randlee/trus` ·
`cargo install --locked trus-cli@0.1.4 trus-daemon@0.1.4` (Rust 1.98.1 or newer) ·
or the platform archive and `checksums.txt` from the [v0.1.4 release](https://github.com/randlee/trus/releases/tag/v0.1.4)

[README](https://github.com/randlee/trus/blob/develop/README.md) · [Getting started](https://github.com/randlee/trus/blob/develop/docs/getting-started.md) · [Releasing a type](https://github.com/randlee/trus/blob/v0.1.4/docs/user/type-release.md) · [Full changelog](https://github.com/randlee/trus/compare/v0.1.3...v0.1.4) · [Release v0.1.4](https://github.com/randlee/trus/releases/tag/v0.1.4)

> 0.1.4 is Phase G, and it answers a question the earlier releases left open:
> what happened here? Every successful contract write is now a row in a global
> History — who submitted it, against which exact pin, in which transaction —
> readable as a feed in the browser and as `GET /trus/history` on the wire.
> Alongside it, case reports on an exact Proposed pin can be submitted before a
> lock exists and are carried through the lock on that same pin, while the
> approver gets one full-width editor for comment and rejection and the stored
> code is highlighted in its known language.

---

## Reviewer

**As a reviewer, I want the whole story of a type — who wrote what, when, and against which digest — plus the code in a form I can actually read, so that reviewing is looking at the record instead of reconstructing it from memory and channel messages.**

History is the new feed, and it is global rather than per-type: it groups by UTC calendar day, newest first, keeps each batch as its own event boundary, and expands a summary into its detail on demand. The provenance column is the important part. A submitted identity is shown as submitted — `agent@team` when the CLI supplied one, `unknown` when a legacy or direct write carried nothing — and it is never conflated with the signed-in approver who later locks, unlocks or rejects. A rejection and a withdrawal of that rejection both land in the feed, so a pin that was rejected and then rescued reads as a sequence rather than as an empty gap.

Submitted code is highlighted where the language is known. The browser registers grammars for C, C#, Go, JSON, Python and Rust and maps the aliases the contract already uses (`c-abi`, `c#`, `cs`), and falls back to plain text for anything it does not recognise — the highlight is presentation over the stored bytes, never a transformation of them. The packaged UI notice carries the Highlight.js license.

The comment and rejection paths share one full-width editor instead of the smaller inline inputs, so a rejection reason is written in the space a rejection reason needs, and the same component serves the discussion tab.

## Approver

**As an approver, I want the case reports submitted against a Proposed pin in front of me at the moment I lock it, so that approval reads the evidence rather than trusting that it exists somewhere.**

Case reports may now be submitted on an exact Proposed pin with no lock ID, and they are shown during the human approval step. The reports and the first-review sign-offs are preserved across the lock: they were recorded against the same pin and the same digest, so an approval that succeeds does not invalidate the evidence that justified it. Trus checks the submitted reports and stores them — it does not execute tests, models or QA commands, and it never claims a run it did not perform.

The clearing rules are strict and deliberate. Replacing case evidence clears all QA sign-offs; rejecting, replacing or unlocking clears the reports. That means the presence of a report at approval time is meaningful: it belongs to the pin you are looking at, not to an earlier incarnation of the same name and version.

## Producer at the command line

**As a producer, I want to attach case reports to a Proposed pin before a lock exists, so that the evidence I gathered is recorded at submission time instead of being held back until somebody approves.**

`ATM_IDENTITY` and `ATM_TEAM` are optional for definition adds and replacements, drops and case reports. Set both and the CLI validates them and submits `<agent>@<team>`; set one and it submits nothing, rather than a half-identity; set an invalid pair and it refuses before any HTTP call. First-review and QA submissions still require both. The History feed shows the result honestly, which is the point: a report carries attribution when the environment supplied it, and reads as unknown when it did not.

Definition and evidence files must omit `submitted_actor` — the CLI supplies it from the environment, so a file cannot claim an author the process was not running as.

## Operator

**As an operator, I want the activity read to be a paginated contract with an authoritative order, so that a dashboard or an audit export can page through writes deterministically and never see private evidence.**

`GET /trus/history` lists committed contract activity newest first, takes `before` (an exclusive positive decimal event ID) and `limit` (1–100, default 50), and returns a page plus its cursor. The sequence is assigned by the store inside the write transaction, so an event's position is part of its durability rather than a timestamp guess. The feed excludes report contents and private evidence — it names the activity, not the payload.

Upgrading the database starts History empty: it begins recording successful writes from the upgrade forward and does not backfill earlier activity. That is a stated limitation, not a bug — plan an audit boundary around it. Invariants are enforced in the store, the service and daemon validate the HTTP query rather than trusting the client, and the browser consumes the same declared wire contract that the HTTP tests verify against one shared fixture, so the feed cannot drift between the two.

## Consumer working outside the store

**Skipped for this release.** Portable exports and the immutable released-version guarantee are unchanged in 0.1.4. A case report is evidence attached to a Proposed pin inside the store; it does not travel in an export, and the export surface gains no new state.

---

0.1.4 grew the Rust surface from 75 to 78 source files and added the History and pre-lock evidence material to a documentation set that now stands at 33 markdown files under `docs/`. Phase G landed across two waves with an aggressive then a conservative review before the release was cut, and the web payload, API artifacts and pinned browser proofs were regenerated on top of the final tree.
