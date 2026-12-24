# Locked PRD anchors

Rand locked these 17 verbatim PRD anchors when he authorized planning to proceed. The existing naming convention remains tracked in `trs-phase-a.15`. The proposed wave split assigns the full PRD across successive milestones.

## ANC-001 Independent authority and release immutability

[PRD §2](../../prds/trus-lock-on-interop-types.md#L28-L34)

> A command-line tool and a database, built quickly, that lock the definition of interop types,
> starting with the critical ones.
>
> 1. The definition of a type lives in one place owned by no library.
> 2. Any library can prove, in its own tests, that it meets that definition.
> 3. A released definition never changes. A change is a new version, seen as a diff, released on the
>    owner's word.

Check: Two consumers can use one version. Release and edit operations preserve its entries unchanged.

## ANC-002 Contract source and consumer boundary

[PRD §3](../../prds/trus-lock-on-interop-types.md#L38-L45)

> - **Two places only: the code and the database.** No generated copy of the contract is committed
>   in a library or used as an input.
> - **The tool stores and generates. The library round-trips.** The tool never calls a library's
>   serializer and knows nothing about any language, attribute or serializer context.
> - **No judgement in the tool.** Pass or fail comes from validation by the stored model and from
>   equality. There are no cases in the tool to maintain or revalidate.
> - **Everything that varies is data in the contract.** Adding a type or a case adds data, not code.
> - **The tool does not redesign or regenerate what exists.**

Check: Inspect tracked inputs and dependencies. The consumer owns serialization and trus consumes its JSON.

## ANC-003 Stored contract fields and derived schema

[PRD §5](../../prds/trus-lock-on-interop-types.md#L59-L68)

> | Item | Form | Purpose |
> |---|---|---|
> | Name and kind | contract name; enum, struct, setup property, capture result | identity |
> | Model | a Pydantic model | the definition of the JSON form. It can state what a schema cannot: enum text and alternate text, reading that ignores case, custom parsing, required members, lengths |
> | Samples | JSON text, marked valid or invalid | values every library must round-trip, and values every library must reject |
> | C layout | size, alignment, and the offset, size and numeric type of each member; for an enum its integer type and values | the binary form |
> | Enum text | for each member: the text written, and every other text that reads as it; a flag where the type's parser accepts more than can be listed | data for `show`, the rules and fuzzing |
>
> **Derived, never stored:** the JSON Schema, produced from the model. A library can also validate
> the JSON it writes against the exported schema with any standard validator.

Check: Export schema from a model and check the schema was not persisted alongside the source.

## ANC-004 Contract names and C layout

[PRD §5](../../prds/trus-lock-on-interop-types.md#L70-L76)

> **Contract name.** The key of a type, belonging to no language. Each library binds its type to the
> contract name by the naming convention in the style guide, or by one attribute on the type where
> the convention does not apply. The contract holds no language-specific names or namespaces.
>
> **C layout is one set of numbers per type: the 64-bit layout, on every platform.** Members use
> fixed-width types only. A 32-bit build that would lay a type out differently states the alignment
> on the type so that it matches.

Check: Export one fixed-width layout per pilot type. Check names and layout using approved source fixtures.

## ANC-005 JSON proof and canonical form

[PRD §6](../../prds/trus-lock-on-interop-types.md#L83-L91)

> **JSON, for each sample and each fuzz value of a type**
>
> 1. The library reads the JSON into its type and writes it back, with its own serializer.
> 2. The library's output is given to the tool, which validates it with the model and compares it
>    with the model's own writing of the same value.
> 3. An invalid sample must be rejected by the library.
>
> Comparison is of bytes after both texts are written in the standard canonical form for JSON
> (RFC 8785), using an existing implementation.

Check: Use fixed original, equivalent and mismatched outputs. Exercise invalid samples independently.

## ANC-006 Generated consumer proof

[PRD §6](../../prds/trus-lock-on-interop-types.md#L80-L81)

> All of this runs in the library's own tests, generated from the attribute its interop types
> already carry. Nobody writes a test per type.

Check: Future consumer generator discovers the existing attributes and generates per-type coverage.

## ANC-007 Compiler layout proof

[PRD §6](../../prds/trus-lock-on-interop-types.md#L93-L97)

> **C layout, for each type**
>
> A generated test asserts the compiler's size, alignment and member offsets against the contract's
> numbers. The same test runs on every platform the library builds for. There is one expected
> answer.

Check: Future consumer CI asserts the size, alignment and offsets on each supported target.

## ANC-008 Data-defined contract rules

[PRD §7](../../prds/trus-lock-on-interop-types.md#L101-L110)

> The tool evaluates rules over every type of a kind, for example over all enums.
>
> - A rule is data in the contract: the kind it applies to, a check from a fixed set the tool
>   implements, parameters, and explicit exceptions.
> - Examples of checks: the case and form of enum text; no text that reads as two members; every
>   member of a type appears in a valid sample; member types are fixed-width.
> - `rules` lists every violation by type and member. `add` refuses a definition that violates a
>   rule, and `release` refuses a version that does.
> - Rules judge the contract's own content. They never decide whether a library passes; that is
>   only validation and equality.

Check: A controlled violation is reported, blocks add/release, and does not change consumer check semantics.

## ANC-009 Existing naming convention and vectors

[PRD §8](../../prds/trus-lock-on-interop-types.md#L114-L119)

> A written record of the naming convention already in use, so that nobody chooses a spelling. It
> states, for each kind of name (type, enum member, struct member, JSON member, enum text), how it
> is spelled in the contract and in each language, and the one conversion between them, with test
> vectors that every library's generator is checked against. It ships with the tool and is enforced
> by the rules on the contract side and by each library's tests on its side. It records what exists;
> it does not introduce a convention.

Check: Record actual source transitions and test the pilot vectors.

## ANC-010 Commands and pin behavior

[PRD §9](../../prds/trus-lock-on-interop-types.md#L123-L143)

> Output is JSON by default.
>
> | Command | Does |
> |---|---|
> | `show <type>` | prints a type's definition |
> | `export <what> [<type>]` | writes the derived JSON Schema, the samples, or the layout numbers, to standard output |
> | `check <type>` | reads a library's written JSON on standard input, validates it with the model, and compares it with the model's writing of the given input |
> | `fuzz <type> [--seed N] [--count N]` | streams generated values that pass the model, one per line, for the library to round-trip |
> | `add <type>` | puts a new or changed definition into the candidate version; refuses it unless every sample behaves as marked under its own model |
> | `rules` | evaluates every rule over the types it applies to and lists violations |
> | `diff <a> <b> [--html]` | what changed between two versions |
> | `report` | writes the contract report for a version, from the database only |
> | `release` | makes the candidate a released version; run on the owner's word only |
> | `drop` | discards the candidate |
>
> A repository's `.sc/trus/<config>.toml` names the project database and the pinned version and
> digest. The tool refuses to answer from a database
> whose digest does not match the pin, and `check` fails when the pin is behind the latest released
> version.
>
> Every command is available from the CLI and from the wheel.

Check: Run the approved core operations through CLI and installed wheel with matching results. Check stale and mismatching pins.

## ANC-011 SQLite rows and digest

[PRD §10](../../prds/trus-lock-on-interop-types.md#L147-L160)

> SQLite, one database per project, read and written only by the tool. Published as one versioned
> file.
>
> | Table | Columns | Holds |
> |---|---|---|
> | `version` | `number`, `state` (candidate, released), `digest`, `parent`, `created` | one row per contract version |
> | `entry` | `version`, `name`, `kind`, `model`, `layout`, `enum_text` | one whole type per row. `model` is the Pydantic model's source; `layout` and `enum_text` are JSON |
> | `sample` | `version`, `type`, `name`, `valid`, `json` | samples |
> | `rule` | `version`, `id`, `applies_to`, `check`, `parameters`, `exceptions` | rules across types |
>
> - Released rows are never edited. The tool has no command that does it.
> - The digest is a hash over a version's entries, samples and rules in a fixed order.
> - The exact form of the `layout` and `enum_text` JSON, and of the model source, is fixed in the
>   records that follow this draft.

Check: Reopen migrated data; check release stability, digest reproducibility and changed content rejection.

## ANC-012 Database report and presentation baseline

[PRD §11](../../prds/trus-lock-on-interop-types.md#L164-L188)

> Two reports, with different purposes.
>
> **Contract report, from the database only.** `report` writes it; it reads no library's code.
>
> - every type in a version: its model, derived schema, samples, layout and enum text;
> - the rules, with violations and exceptions;
> - **changes by version:** a list of versions, and for each the entries added, removed and changed,
>   before and after. `diff --html` writes the same page for a candidate or any two versions; it is
>   what the owner reads before `release`.
>
> **Consumer report, generated in each consuming repository.** Each repository keeps generating its
> own schema report from its own source as it does today, and shows its result against the pinned
> contract version. The tool does not generate it.
>
> `show` prints one type in the terminal.
>
> **The presentation is fixed by a baseline.** The pages in `docs/prds/report-baseline/` (home, a
> type, and a type with a proposed change) are what the generated report must look like: the same
> pages, sections, order, columns and wording. Presentation changes are made to those pages first
> and the generator follows. A generator does not invent a different layout or interaction.
>
> **When a candidate changes a type,** its page shows only the changed rows, the released row above
> the proposed one, and a "before you release" list: the candidate's samples behave as marked, the
> rules pass, and every sample of the released version still reads and writes the same under the
> candidate's model, so it is plain whether a change only adds or alters something that exists.

Check: Future report compares generated structure with the committed baseline pages.

## ANC-013 Delivery order and first usable core

[PRD §12](../../prds/trus-lock-on-interop-types.md#L192-L198)

> 1. **Records** from this draft, approved.
> 2. **Core:** database, `add`, `show`, `export`, `check`, `rules`, `release`, digest pin. Loaded
>    with a first small set of critical types.
> 3. **First consumer:** generated JSON and layout tests in one library, passing against the pin.
> 4. **Second consumer** in another language.
> 5. **`fuzz`, `diff --html` and `report`.**
> 6. **Remaining types.**

Check: Review phase deliverables against core commands and verify critical types are seeded.

## ANC-014 Product acceptance

[PRD §13](../../prds/trus-lock-on-interop-types.md#L202-L205)

> - Two libraries in different languages pass against the same pinned digest for the first set of types.
> - Changing an enum's text, dropping a member, or moving an offset in either library fails that
>   library's tests.
> - No released version can be altered without the pin failing.

Check: Future consumer proof runs both libraries with the same digest and controlled negative changes.

## ANC-015 CLI and wheel, config and validation

[PRD §14](../../prds/trus-lock-on-interop-types.md#L209-L223)

> - **A consumer that fails cannot continue.** Its tests fail against its pin until the difference
>   is resolved. `check` also fails when the pin is behind the latest released version, so a
>   consumer cannot stay on an old contract. No consumer reports results to the tool.
> - **The tool is offered as a CLI and a Python wheel with the same functionality in both.** The CLI
>   is Rust on sc-runtime scaffolding; the commands that run a Pydantic model use Python.
> - **Name: `trus`,** for the CLI and the repository.
> - **One database per project, named by the project.** A repository states which database it uses
>   in `.sc/trus/<config>.toml`, a repository-level file compatible with sc-config.
>   Libraries that share a wire format name the same project and so the same
>   database. A different wire format is a different project with its own database.
> - **A member the contract does not define, written by a serializer, is a contract violation.** The
>   library's output then differs from the model's writing of the same value, and the check fails.
> - **A model is validated before it is accepted:** `add` runs every sample through it.
> - **The serializer ties JSON to the type, and the layout test ties the type to C.** Both name the
>   same members, so the round trip and the layout test together cover JSON to C.

Check: Exercise parity, pin loading, valid and invalid add cases and extra written members.

## ANC-016 Fuzzing and numeric round trips

[PRD §14](../../prds/trus-lock-on-interop-types.md#L224-L235)

> - **Fuzzing is after the first usable version.** It generates values, writes them with the model,
>   and streams that text for the library to round-trip.
> - **Enum text is listed as data, for fuzzing.** An enum's entry lists every text that reads as each
>   member, written and alternate. Where a type's parser accepts more than can be listed, the entry
>   says so and lists what it can. Fuzzing uses the list to generate valid text (every listed
>   spelling, in varied case) and invalid text (near misses, unknown words, numbers), to find text
>   one library accepts and another rejects.
> - **Number precision is negotiated by the consuming libraries, not assumed.** A double-precision
>   value must round-trip to the same bits in every library on every platform. The contract states
>   the numeric type of each member; fuzzing generates the values that expose differences (largest
>   and smallest magnitudes, values that need all 17 significant digits, negative zero, integers
>   near 2^53) and a difference between libraries is a failure to resolve between them.

Check: Future fixtures exercise declared enum variants and bit preservation for numeric edges.

## ANC-017 Product non-goals

[PRD §4](../../prds/trus-lock-on-interop-types.md#L47-L55)

> ## 4. Not goals
>
> - Generating a library's production types.
> - Parsing any language's source.
> - A review workflow in the source host. No CODEOWNERS.
> - Tolerating one library's fault in another.
> - Deciding how a library treats input the contract does not define, such as an extra member met
>   on reading. That is the library's behaviour. A project that wants it tested adds an invalid
>   sample for it.

Check: Review the module contract, operation catalogue and fixtures against §4. Unsupported consumer input has no trus-specific policy unless supplied as an explicit invalid sample.
