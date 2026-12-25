# Phase A evidence fixtures

The [shared wire contract](../../docs/plans/phase-a/wave-1.md#shared-contract)
defines field names, enums and envelope shapes. These checked-in values are
synthetic examples. The repository URLs, commits, pins and lock IDs illustrate
the format and must be replaced with values from a real run.

| File | Shape |
| --- | --- |
| `evidence/pin.json` | Exact type/version key and SHA-256 definition digest |
| `evidence/status.json` | Type state as one lowercase JSON string |
| `evidence/report-40.json`, `evidence/report-64.json` | Consumer case, outcome, reproducible command, source repository and commit, and artifact digests |
| `evidence/qa.json` | Reviewer, evidence digest, outcome and notes |
| `evidence/report-request.json` | Report in a tagged evidence request bound to the pin and current lock |
| `evidence/first-review-cli.json`, `evidence/first-review-http.json` | First sign-off for a Draft or Proposed pin |
| `evidence/qa-cli.json`, `evidence/qa-http.json` | QA sign-off in a tagged evidence request bound to the pin, current lock and evidence digest |
| `pairs/*.json` | Draft requests for Pin, TypeStatus, CaseReport and QaReview, with exact model/schema bytes and source hashes |
| `pairs/*_model.py` | Checked-in Pydantic model source used to reproduce each schema |

CLI sign-off files omit `reviewer`. The first-review HTTP object includes it
at the top level, and the QA HTTP object includes it under `evidence.data`.
Set both `ATM_IDENTITY` and `ATM_TEAM` when submitting a CLI sign-off. Case
reports use the same tagged manifest on both paths and need neither variable.

The report and QA fixtures bind the same pin and lock. The QA evidence digest
covers the 40-character commit report. Substituting the 64-character commit
changes the evidence digest, requiring fresh QA.

Run from the repository root.

```sh
cargo test -p trus-api-types --test phase_a_evidence
python3 -m unittest discover -s fixtures/phase-a -p "test_*.py"
uv run --with pydantic python fixtures/phase-a/verify_schema.py
```

The schema verifier loads the checked-in model files and compares their
generated schema to the original schema string in each draft request. It
checks both source hashes and validates the sample for each model. The
Rust and Python fixture readers round-trip the representative inputs
independently. See the [consumer workflow](../../docs/user/type-release.md)
for using these formats with a running daemon.

For catalogue summaries, use `struct` for an object with properties, `enum`
for an enumeration and `array` for an array. Other kind strings are accepted
and displayed as supplied without a derived field summary.
