# PRD: trus, a lock on interop types

**Status:** Draft. Nothing here is built.
**Date:** 2026-12-23

A PRD is only a draft. Requirements and decisions become numbered records (REQ, NFR, ADR),
approved before code is written.

## 1. Problem

**Drift.** The interop types, their JSON form, their C layout and their naming were designed years
ago, and almost everything is generated from them. The design is not the problem. It does not stay
put:

- generated output changes whenever its source changes, and nothing compares it with what was
  agreed;
- each change is small, looks reasonable where it is made, and is reinterpreted by the next person
  or agent;
- a second library is checked against what the first one writes today, so it inherits the drift;
- each library's tests compare it with itself, so every library passes while they disagree;
- the owner can say "x is acceptable", and nothing makes that permanent.

Review gates such as CODEOWNERS do not stop drift. They add approval work on changes that cannot be
demonstrated.

## 2. Goal

A command-line tool, a web interface and a database lock the definition of interop types,
starting with the critical ones.

1. The definition of a type lives in one place owned by no library.
2. Any library can prove, in its own tests, that it meets that definition.
3. A released type at a version never changes. A change is a new version, shown as a diff and
   released by a signed-in approver. Other types may join the same version label later.

## 3. Principles

- **Two places only: the code and the database.** No generated copy of the contract is committed
  in a library or used as an input.
- **Trus stores and reports. Consumers run their own tests.** Trus executes no contract models,
  tests or library serializers.
- **Everything that varies is data in the contract.** Adding a type or a case adds data, not code.
- **The tool does not redesign or regenerate what exists.**

## 4. Not goals

- Generating a library's production types.
- Parsing any language's source.
- A review workflow in the source host. No CODEOWNERS.
- Tolerating one library's fault in another.
- Deciding how a library treats input the contract does not define, such as an extra member met
  on reading. That is the library's behaviour. A project that wants it tested adds an invalid
  sample for it.

## 5. What the contract holds for a type

| Item | Form | Purpose |
|---|---|---|
| Name, kind and version | language-neutral type key, kind and shared version label | identity |
| Model and schema | Pydantic source and JSON Schema stored together | the verified JSON contract |
| Language renderings | supplied source by language | show what the consumer implements |
| Samples | JSON text, valid or invalid, with source | reproducible examples |
| C layout and enum text | supplied layout, canonical text and read aliases, when available | display the stored form |
| References | exact type and version keys | identify other contract definitions |

Every submitted external comparison must identify the exact model and schema by hash. Keep
the original source and schema. Drafts can retain failed or skipped comparisons. Promotion to
Proposed requires a passing comparison and at least one required consumer case. Use a
language-neutral contract name.

## 6. How a library proves it meets the contract

Each consumer owns its Python and Rust end-to-end tests. They use the same exact type and version
exported from trus, and submit a result per repo, language and case before release.

Record the tested digest, outcome and reproducible evidence, including the tested repository’s
Git URL without embedded credentials and the exact commit (40 or 64 lowercase hex characters).
The URL and commit are part of the evidence digest. An agent reviews the evidence and can
regenerate the schema from the model. Each QA sign-off identifies the exact tested digest and reviewed evidence. Keep one current
QA sign-off per reviewer for the lock. Release requires at least one current pass and no
current fail or skip. Proposed types may accept exact-pin case reports without a lock ID; those reports survive locking. Replacing case evidence clears all QA sign-offs.

Trus checks the submitted reports and stores them. It does not execute the tests, the models
or the QA commands.

## 7. Rules across types

Rule evaluation is later.

## 8. Style guide

Naming rules and enforcement are later.

## 9. The tool

| Command | Does |
|---|---|
| `add <type> --definition <path>` | stores a Draft from a JSON file containing the definition and its hash-bound schema-match report |
| `add --review <path>` | records a first sign-off for an exact Draft or Proposed pin and promotes an eligible Draft on the first pass |
| `add --evidence <manifest>` | attaches a consumer case report to an exact Proposed or Locked pin, or an evidence-bound QA sign-off to an exact lock before release |
| `drop <type> --version <version>` | removes a draft or proposed type/version |
| `export <type> --version <version> --digest <digest>` | returns exactly the stored definition after checking its pin |

The Rust CLI calls the trus daemon over HTTP. Consumers can retrieve a locked export for testing
or a released export using the exact type, version and digest. A signed-in web session is required
for lock, unlock and release. The daemon refuses those actions without that session.

For first and QA sign-offs the CLI builds the reviewer as `$ATM_IDENTITY@$ATM_TEAM`. Each
side has 1–64 ASCII letters, digits, dots, underscores or hyphens. Missing or invalid values
refuse the submission before HTTP. Sign-off files omit the reviewer. The HTTP request includes
it as submitted attribution. The environment can be set by the caller, including in CI.
For CLI definition add or replacement, drop and case reports, attribution is optional. When
both variables are set, the CLI validates them and submits the resulting `agent@team`; an
invalid pair is refused before HTTP. If either variable is absent, the submission carries no
actor. Definition and evidence files must omit `submitted_actor`: the CLI supplies it from
the environment. The public History read (`GET /trus/history`) shows this as submitted
attribution, distinct from a signed-in approver. Entries with no actor are shown as unknown.
History records successful writes from the upgrade onward; it does not backfill earlier work.

## 10. Database

Use one SQLite database per project. A type/version key identifies its own draft, proposed,
locked or released record and digest. Each new version has independent state. The same type
cannot release twice at one version. A draft cannot be locked, released or exported, accept
evidence or satisfy a release reference. Draft submission and unsuccessful first reviews do not add a per-type state-transition history entry.

Every submission starts in Draft. Replacing a draft or proposal returns it to Draft and clears
all first sign-offs. Locked and released definitions refuse replacement. A first sign-off records
the exact Draft or Proposed pin, submitted reviewer, outcome, notes and server time. Keep
one current first sign-off per reviewer. Fail or skip leaves a Draft in place. The first
eligible pass requires a passing schema match and at least one required case, and records
promotion with the submitted name and time. Signing again replaces only that reviewer’s
entry in that stage. Later first sign-offs on Proposed do not change the state. A first
sign-off requires no web session. A signed-in approver can lock proposed types, unlock them
back to Proposed with their first sign-offs intact, or release a selected locked group. Record the account and time
for each authenticated transition. A locked definition is held fixed until unlocked or released.

Release one group in a transaction. Every reference must already be released or belong to the
group. Recheck passing evidence and all current QA sign-offs for each exact locked digest. Review
tokens include the full current QA sign-off list in reviewer order. An incomplete selection
leaves all its members unchanged. SQLite guards keep released data, reports and QA immutable.

## 11. Viewing

**Contract report.** The web interface shows the before and after for the selected version, a
catalogue with status, and one page per type with changes, schema, renderings, samples and history.
Draft appears as its own status, count and filter. The type page shows every current sign-off with its submitted agent@team, stage, outcome,
notes and server time. The signed-in approver sees the first sign-offs before locking.

**Consumer evidence report.** From the reports it retains, trus shows each consuming repository,
language, case, outcome and evidence, including the tested Git URL and exact commit per report.
The evidence view is separate from the contract diff.

The pages in `docs/prds/report-baseline/` set the presentation. The web interface places lock,
unlock and release beside the changes. The release confirmation shows the selected group and any
omissions.

## 12. Phases

1. Approve the records and agree on wire and store contracts.
2. Build the SQLite, service, CLI, daemon and web boundaries against the shared contract.
3. Integrate a complete group workflow, docs and one skill. Prove it with trus's own pin, status,
   evidence and QA types and one outside consumer before phase acceptance.

## 13. Done when

- Consumer Python and Rust cases use a single pinned definition and leave reproducible evidence.
- A signed-in approver locks and releases the group after passing evidence and QA.
- Missing evidence refuses release, and any attempted modification of a released definition
  is refused or fails pin verification.
- The outside consumer checks the same exact export from another repository.

## 14. Decided

- **Name: `trus`,** for the CLI and the repository.
- **One database per project.** A pin identifies the type, version and digest in that project.
- **Verify both input hashes before storage.** Trus refuses either hash mismatch. The first
  review can promote a draft only after a passing schema match.
- **Passing evidence is required before release.** An approver cannot bypass this check.

## 15. What a test looks like

The docs and skill show how an author submits a verified pair, how a consumer tests a pinned
export in Python and Rust, and how an independent agent reviews and reproduces the evidence.
Use the repository's own types for the first worked example.
