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

A passing external comparison must identify the exact model and schema by hash before the pair
is stored. Keep the original source and schema for export. Use a language-neutral contract name.

## 6. How a library proves it meets the contract

Each consumer owns its Python and Rust end-to-end tests. They use the same exact type and version
exported from trus, and submit a result per repo, language and case before release.

Record the tested digest, outcome and reproducible evidence. An agent reviews the evidence and
can regenerate the schema from the model. A passing QA review must identify the exact tested
digest and reviewed evidence.

Trus checks the submitted reports and stores them. It does not execute the tests, the models
or the QA commands.

## 7. Rules across types

Rule evaluation is later.

## 8. Style guide

Naming rules and enforcement are later.

## 9. The tool

| Command | Does |
|---|---|
| `add <type> --definition <path>` | stores one proposed type/version from a JSON file containing its definition and passing schema-match report |
| `add --evidence <manifest>` | attaches consumer case reports or a QA review to an exact locked digest before release |
| `drop <type> --version <version>` | removes a proposed type/version |
| `export <type> --version <version> --digest <digest>` | returns exactly the stored definition after checking its pin |

The Rust CLI calls the trus daemon over HTTP. Consumers can retrieve a locked export for testing
or a released export using the exact type, version and digest. A signed-in web session is required
for lock, unlock and release. The daemon refuses those actions without that session.

## 10. Database

Use one SQLite database per project. A type/version key identifies its own proposed, locked or
released record and digest. The same type cannot release twice at one version.

Agents submit or remove proposals. A signed-in approver can lock a selection, unlock it back to
proposed before release, or release a selected locked group. Record the account and time for each
transition. A locked definition is held fixed until unlocked or released.

Release one group in a transaction. Every reference must already be released or belong to the
group. Recheck passing evidence and QA for each exact locked digest. An incomplete selection
leaves all its members unchanged. SQLite guards keep released data, reports and QA immutable.

## 11. Viewing

**Contract report.** The web interface shows the before and after for the selected version, a
catalogue with status, and one page per type with changes, schema, renderings, samples and history.

**Consumer evidence report.** From the reports it retains, trus shows each consuming repository,
language, case, outcome and evidence. The evidence view is separate from the contract diff.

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
- **A model and schema are verified before storage.** The CLI refuses a comparison report whose
  model or schema hash differs from the submitted input.
- **Passing evidence is required before release.** An approver cannot bypass this check.

## 15. What a test looks like

The docs and skill show how an author submits a verified pair, how a consumer tests a pinned
export in Python and Rust, and how an independent agent reviews and reproduces the evidence.
Use the repository's own types for the first worked example.
