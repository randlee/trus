# Phase A PRD review

The [PRD](../../prds/trus-lock-on-interop-types.md) is the source for this proposal. The plan branch starts from the documentation and orchestration setup; the runtime scaffold goes on the integration branch first. The crate names delivered by the generator are baseline implementation details. The numbered records will assign ownership of product behavior.

| PRD | Proposed architectural mapping |
| --- | --- |
| §4 | Keep library type generation, language parsing, source-host review workflows, serializer tolerance workarounds and undefined consumer input policy outside trus. Anchor the complete section in ANC-017. |
| §§2–3, 5, 7, 10 | Contract data and fixed rule predicates stay independent of CLI, web, SQLite and Python. SQLite owns transactions and persistence. Rule kinds and parameters, entries, samples and exceptions are stored data. |
| §§5–6, 9, 14–15 | A Pydantic adapter executes the approved model, validates and serializes JSON, and derives schema. The shared comparison operation uses an existing RFC 8785 implementation. Keep the consumer's serializer out of trus. |
| §§5–6, 8 | Export the fixed-width, 64-bit layout expectations and naming data. The consumer finds types through its existing attributes and owns the generator and compiler assertions. Record the existing naming conventions and publish vectors from the approved trus definitions. |
| §§9–10, 14 | Use one application path for Rust CLI and Python wheel. Verify the released digest before model execution and verify the release head for consumer checks. Keep candidate writes and release atomic. |
| §11 | Preserve the three report baseline pages. Use them for the database-only report and candidate diff in Wave 4. |
| §§12–13 | The usable core and critical seed set are the first milestone. Full PRD acceptance requires two consumers of the same pinned digest. |

## Proposed wave split

Waves 1 and 2 use normal review mode. This core is a new implementation with no reduction targets, so aggressive review would refuse an empty reduce list.

- Wave 0 installed and verified the pinned sc-runtime scaffold with SQLite, MCP and web enabled.
- Wave 1 proves the contract foundation with controlled fixtures. Separate work covers the SQLite version and candidate operations, Pydantic model execution and schema derivation, and data-defined rules and payload shapes. Shared items get explicit dependency edges.
- Wave 2 delivers the usable core through the Rust CLI and Python wheel. Load the synthetic pilot types in trus. Exercise candidate edits, `drop`, release, exports and pin failures against one database. Gate release on sample labels and rules, and retain compatibility evidence for Rand's approval when older samples change.
- Wave 3 supplies the consumer proof inputs. Publish samples, layout, naming vectors and pin instructions for the two acceptance consumers. Agree the handoff and collect evidence from the first library, then from a library in another language using the same pin. Each library owns its generator and serializer. Independent wave work can continue while evidence is pending. Late evidence keeps the PRD acceptance gate open unless Rand approves a separate delivery milestone with a tracked handoff.
- Wave 4 adds deterministic fuzz streaming, version diff and the database-only contract report against the approved presentation baseline. Keep the model and rule execution interfaces shared.
- Wave 5 verifies release stability, CLI and wheel parity and the two-consumer evidence. Run one architecture review and one quality review at each wave freeze.

## Decisions in Beads

Rand confirmed the full PRD delivery goal, trus ownership, MCP from sc-runtime and a manufactured pilot set. The two acceptance consumers and their test owners, the QA assignee, quality-policy approval and the existing naming convention required by ANC-009 (`trs-phase-a.15`) remain open. Rand locked the anchors and confirmed the ten synthetic types as the Phase A inventory (`trs-phase-a.14`). The current cut covers core Waves 1 and 2; later sprint cuts retain their acceptance and naming dependencies.

- `check` (`trs-phase-a.4`): read the original input by sample name or file and the consumer output from stdin. Validate the raw output, then compare its RFC 8785 bytes with the canonical model serialization of the original input.
- Model trust and distribution (`trs-phase-a.5`): Rand reviews model code before release. Verify the configured version and digest before executing released model source. The published read-only project database records its latest release. A consumer on an old database copy sees its recorded head until it updates the database.
- Release and candidate recovery (`trs-phase-a.6`): invalid samples and rule violations block release. Changes to older sample behavior may release only on Rand's approval after reviewing the compatibility evidence. Phase A includes `drop` for the candidate.

The records will also resolve the byte encoding and ordering of the version digest, version-selection defaults during candidate editing, stable error behavior, exact layout and enum payloads, and the first set of rule predicates. The draft's fuzz command promises valid values while §14 also calls for invalid enum cases. The fuzz record must state how consumers distinguish them. The numeric proof must state how bit preservation, including negative zero, will be demonstrated independently of canonical text comparison.

## Synthetic pilot coverage

All ten definitions and samples are manufactured in trus. Each type has valid and invalid samples. These feature assignments guide the records; the fixtures' values, precise payload shapes and C layouts follow in those records.

| Type | Required feature and planned fixture contrast |
| --- | --- |
| `task_result` | Alternate-text enum. Accept an alternate spelling of one member and write its canonical text. Reject an unknown spelling. |
| `channel_flags` | Flags enum. Accept a defined bit combination and reject undefined bits. |
| `axis_order` | Custom-parser enum. Exercise a spelling handled by the parser beyond its listed examples and an invalid parser input. |
| `band` | Fixed-width numeric struct used inside `region`. Exercise a complete instance and one with a missing required member. |
| `point` | Fixed-width point struct with observable C padding. Exercise a complete point and a point with a member of the wrong JSON type. |
| `region` | Nested struct-and-enum fixture containing a `band`, a `point` and an `axis_order`. Exercise both a valid region and an invalid nested value. |
| `histogram` | Fixed-length array of numbers. Exercise the declared length and a wrong-length array. |
| `outline` | Fixed-length array of `point` structs. Exercise the declared length and an invalid nested point. |
| `scan_setup` | Setup property with an optional member, proposed as a `band`. Exercise omitted and present forms and a malformed present value. |
| `scan_result` | Capture result combining an `outline`, a `histogram` and a `task_result`. Exercise a complete result and one with an invalid child payload. |

## Record briefs for the planning formula

| Proposed record | Source anchors | Designed result and proof |
| --- | --- | --- |
| Contract identity and payload formats | ANC-002–005, ANC-011 | Define versioned entry, sample, naming, fixed-width layout and enum text shapes. Derive schema from model code. Prove the declared pilot features with manufactured data. |
| Project database and release lifecycle | ANC-001, ANC-010–011, ANC-015 | Specify database selection, read-only pinned reads, the candidate lifecycle, owner publishing, deterministic digest input and latest-release checks. Prove transaction rollback, immutable release data and pin mismatch on controlled database fixtures. |
| Python model and canonical comparison boundary | ANC-002–003, ANC-005, ANC-015 | Specify the trusted model-admission boundary and the shared check operation. Cover same value with different JSON formatting, changed value, extra output member and invalid samples. |
| Rule data and enforcement | ANC-008–009, ANC-013 | Define which rule kinds belong in the first release, exceptions and stable violation fields. Prove that identical rule data yields identical violations and blocks an invalid candidate. |
| CLI and wheel operation contract | ANC-005, ANC-010, ANC-013, ANC-015 | Define request, response and error behavior for the core commands, fuzzing, diff and report. Decide whether `check` supports batches before fixing the core CLI contract. Exercise both entry points against the same public fixtures. |
| Seed-set sourcing and naming | ANC-004, ANC-009, ANC-013–015 | Record the ten synthetic type names and their agreed JSON and layout facts in the authoritative definitions. Report baseline data is illustrative. |

The report baseline supplies a project status page, a released enum page and a candidate change page. Before Wave 4, resolve how the baseline represents stored model text, rules and struct layouts required by PRD §11. Extend the baseline through the record owner if needed.

The [proposed repository quality policy](../../../.claude/project/quality-policy.md) is ready for owner review. The wave-end QA assignee remains open with the phase lead. The generated phase file's `plans/phase-a/phase-a.jsonl` path is the console index location, separate from these design documents. The phase export also writes the bead snapshot and DAG there.

## Scratch prototype evidence

- SQLite, `1325159` and `e4d94b0`: the first spike verified older snapshot stability through candidate edits. The follow-up verified the PRD's version-keyed entries, samples and rules through the scaffold's SharedDb API, with atomic candidate edits, release state and digest recorded in one transaction, and rollback at both failure points. Use one store-owned transaction per operation. Every supported edit must check that the version is a candidate within its write transaction. Filter by version in SQL when reading content. Production migrations, serialization and concurrent writers still need verification.
- Release digest proposal: keep version identity separate from the digest of normalized entries, samples and rules so identical logical content can have the same digest across versions. Pin both the version and digest. The spike included the version number in its hashed rows, so cross-version equality remains to be proven under the proposed encoding. The latest-release check depends on trusted release metadata outside the content digest. The published database is the release-head source under `trs-phase-a.5`. The guarantee applies to the copy the consumer uses.
- Pydantic and RFC 8785, `e5f783c`: fixtures proved model validation and schema derivation. Review found that serializing the parsed consumer output before comparison hides output differences. Validate the original consumer output with the model, then compare its canonical raw JSON with the canonical model serialization of the original input. Cover field aliases, coercion and alternate enum text with explicit fixtures. Use a separate numeric proof for negative zero.
- CLI and wheel, `4f00d08`, `584baae` and `e294213`: the first spike showed that a wheel built with maturin can call a shared Rust operation through PyO3. The second only passed fixture JSON through the two entry points. The final spike proved that the Rust CLI can invoke an installed pure-Python package and share the actual `check` implementation with its wheel. All eight cases passed on macOS arm64 with CPython 3.11, including equivalent JSON formatting, alternate enum input, invalid or changed output and distinct errors for a missing interpreter or module.
- In the phase lead's benchmark on macOS arm64, median elapsed time per check was 53 ms through the Rust CLI, 51 ms through the wheel module as a process and about 5 µs through the in-process Python function. A single process per value would take about nine minutes for 10,000 fuzz values at the measured CLI rate. Settle whether and how to support batch checks in the core command record before freezing the CLI contract. The approved single-value CLI takes the original from a sample name or file and the consumer output on stdin. The prototype's JSON envelope is an internal scratch interface.
- Before choosing the production seam, specify interpreter configuration, which commands can run without Python, and how the released wheel shares the Rust core and Python model behavior. The prototypes leave other supported platforms, daemon and MCP wiring, duplicate JSON object keys and numbers outside RFC 8785's range unverified.

The current public-interface decisions are the `add` definition document (`trs-phase-a.16`), the optional `scan_setup` C representation (`trs-phase-a.17`), and batch `check` (`trs-phase-a.18`). Their proposals and affected sprints are in Wave 2. Each awaits Rand's confirmation.

The critical review added owner decisions for the narrow CLI dependency gate (`trs-phase-a.42`), same-version composite model references (`trs-phase-a.43`), and explicit rule replacement and type removal (`trs-phase-a.44`). Batch decision `trs-phase-a.18` also gates the model and service interfaces.
