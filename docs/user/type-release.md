# Submit and verify a type release

Phase A uses the default Rust features, with cron off. Build the CLI and
daemon with `just build-cli` and `just build-daemon`. The daemon's configured
database identifies the project. Use the daemon's actual bound authority and
port wherever this guide uses `127.0.0.1:4177`.

## Verify the format before submitting it

Run the Rust and Python readers and regenerate the schemas from the
[checked-in pairs](../../fixtures/phase-a/FORMAT.md).

```sh
cargo test -p trus-api-types --test phase_a_evidence
python3 -m unittest discover -s fixtures/phase-a -p "test_*.py"
uv run --with pydantic python fixtures/phase-a/verify_schema.py
```

Use the verified pairs as a template when authoring a new contract or
submitting a new version of one of the four format types. Keep the original
Pydantic source and JSON Schema as exact strings. Record SHA-256 hashes of
their UTF-8 bytes in `schema_match` along with the comparison outcome and
the command that reproduces it. Include required consumer cases and exact
type/version references. Use synthetic samples and omit private values,
credentials, internal source details or artifacts that consumers cannot
access.

Submit a Draft using its exact key name.

```sh
trus --endpoint tcp:127.0.0.1:4177 add Pin --definition pin-draft.json
```

Use the returned pin for the first sign-off. In a CLI first-review file,
include exactly `pin`, `outcome` and `notes`. A passing first review promotes
an eligible Draft to Proposed when its schema comparison passed and it has
required consumer cases.

```sh
ATM_IDENTITY=author ATM_TEAM=interop \
  trus --endpoint tcp:127.0.0.1:4177 add --review first-review.json
```

Each environment value must be 1–64 ASCII letters, digits, dots, underscores
or hyphens. CI can set both explicitly. The CLI joins them as
`<agent>@<team>` and refuses an explicit `reviewer` in either sign-off file.
For direct HTTP submission include `reviewer` in the first-review body for
POST `/trus/types/review` or in `evidence.data` for QA posted to
`/trus/evidence`. These are submitted identities. The approver who signs in
to the web interface is the trusted actor for lock, unlock and release.

## Reproduce consumer evidence

After the approver locks a Proposed version, record its exact pin and
`lock_id`. Export the canonical bytes before running consumer checks.

```sh
trus --endpoint tcp:127.0.0.1:4177 export Pin --version 0.1 --digest "$digest" > definition.json
curl --get http://127.0.0.1:4177/trus/export \
  --data-urlencode name=Pin --data-urlencode version=0.1 --data-urlencode "digest=$digest"
```

The HTTP response carries the bytes in `data.definition_json`. Decode this
string once. To verify the pin, hash the UTF-8 byte framing
`["trus-definition-v1",` + compact key JSON with sorted keys + `,` + the
returned definition bytes + `]`. Preserve array order and source whitespace.
Both consumer languages should test the same verified pin and retain the
exact reproduction command and relevant artifact hashes.

Submit each report with `trus add --evidence report-request.json` using the
same endpoint. Use the exact tested repository commit (40 or 64 lowercase
hex characters) and an absolute Git remote URL with no credentials, query
or fragment. For a remote originally written `git@github.com:org/repo.git`,
submit `https://github.com/org/repo.git`. Do not place private test values
in submissions.

For independent QA, check out the reported commit, verify the export, rerun
the command and inspect the retained artifacts. Read the current
`evidence_digest` from GET `/trus/type` or the type page. Put it in the CLI
QA file under `evidence.data` with `outcome` and `notes`. Set
`evidence.kind` to `qa` and use the same top-level `pin` and `lock_id`.
Use the reviewer’s own identity when submitting.

```sh
ATM_IDENTITY=qa-reviewer ATM_TEAM=interop \
  trus --endpoint tcp:127.0.0.1:4177 add --evidence qa.json
```

Every report submission clears all QA sign-offs for that lock, including a
first report for another case. Submit all consumer reports before QA. Unlocking
removes the lock's reports and QA sign-offs; after relocking, submit them again.
The approver reviews the selected versions, their current evidence and any
omissions before asking the daemon to release the eligible group.

A Draft or Proposed version can be removed with:

```sh
trus --endpoint tcp:127.0.0.1:4177 drop Pin --version 0.1
```

Locked and Released versions cannot be dropped.

## Configure web approval

Generate an Argon2id PHC hash interactively with an existing tool.

```sh
uv run --with argon2-cffi python -c 'from argon2 import PasswordHasher; from getpass import getpass; print(PasswordHasher().hash(getpass("Approver password: ")))'
```

Set `TRUS_APPROVER_NAME` and `TRUS_APPROVER_PASSWORD_HASH` in operator
configuration outside Git. Without both values, web approval remains disabled
and consumers can still read and submit through their existing routes.
