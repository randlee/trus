# Submit and verify a type release

Use the default features with cron off. See the
[installed quickstart](../../README.md#installed-consumer-quickstart) for
installation and an isolated local instance. The configured database identifies
the project. Set `origin` to the daemon's reported loopback HTTP URL, without a
trailing slash, and derive the CLI endpoint from it.

```sh
endpoint="tcp:${origin#http://}"
```

Run the authoring workflow on trusted loopback. Keep submission and approval
on the same local HTTP origin. The approval UI currently does not support
sign-in through a TLS-terminating proxy because the daemon checks the browser
origin against the scheme it sees.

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

The recorded `schema_match` is the submitter's claim about the model and schema.
Trus checks the hashes against the submitted bytes. Consumers should regenerate
and compare the schema, check each example against the schema and consumer
implementation, and record their results as evidence.

When a consumer accepts an input alias, use the accepted spelling in the
sample's `input` and the canonical serialized spelling in `expected`. For
example, a model that reads both `"yes"` and `"pass"` and always writes
`"pass"` can record JSON text `"yes"` as input and `"pass"` as expected.
Describe input acceptance and output serialization in the consumer contract and
test both. A sample with `expected: null` does not specify an output.

If your contract requires whole numbers in integer notation, write them
without a decimal point or exponent, for example `1`. JSON Schema `integer`
also accepts integral values written as `1.0` or `1e0`. Verify the exact
input text against each consumer when notation matters.

Prefer limits the schema can express, such as Pydantic `Field(ge=0)`. A
custom validator can reject input the generated schema accepts. For each
custom validator that restricts inputs, record a synthetic example it must
reject with `valid: false`, the exact `input` text, and `expected: null`.
Run that input against the pinned model and the relevant consumers, and
report any difference from schema validation in the evidence.

For exact source captures and optional layout evidence, see the
[sitr review recipe](sitr-review.md).

Submit a Draft using its exact key name.

```sh
trus --endpoint "$endpoint" add Pin --definition fixtures/phase-a/pairs/pin.json > draft-pin.json
jq -n --slurpfile pin draft-pin.json \
  '{pin:$pin[0],outcome:"pass",notes:"Verified model, schema and examples"}' > first-review.json
```

Use the returned pin for the first sign-off. In a CLI first-review file,
include exactly `pin`, `outcome` and `notes`. A passing first review promotes
an eligible Draft to Proposed when its schema comparison passed and it has
required consumer cases.

```sh
ATM_IDENTITY=author ATM_TEAM=interop \
  trus --endpoint "$endpoint" add --review first-review.json
```

Each environment value must be 1–64 ASCII letters, digits, dots, underscores
or hyphens. CI can set both explicitly. The CLI joins them as
`<agent>@<team>` and refuses an explicit `reviewer` in either sign-off file.
For direct HTTP submission include `reviewer` in the first-review body for
POST `/trus/types/review` or in `evidence.data` for QA posted to
`/trus/evidence`. These are submitted identities. The approver who signs in
to the web interface is the trusted actor for lock, unlock and release.

For CLI definition add or replacement, drop and case reports, setting both
`ATM_IDENTITY` and `ATM_TEAM` is optional. When both are set, the CLI validates
them and submits `<agent>@<team>`; an invalid pair is refused before HTTP. If
either variable is absent, the CLI submits no actor, even if the other is set.
Definition and evidence files must omit `submitted_actor`; the CLI supplies it
from the environment. First-review and QA submissions still require both valid
values as described above.

The public History view and `GET /trus/history` show submitted identities
separately from signed-in approval actors. An event without an actor is shown as
unknown. History starts recording successful writes when the database is upgraded;
it does not backfill earlier activity.

## Reject or withdraw a proposed type

After signing in, open the exact Proposed type and version, then choose
**History**. Enter a rejection reason and choose **Reject proposal**. Trus
moves that exact pin back to Draft and records the rejection in its history.

An actively rejected pin cannot be promoted. Replacing it with the same
definition or submitting a passing first review for that same pin returns
`STATE_CONFLICT` with `pin is rejected`. Use one of these paths:

- Submit a corrected definition with `trus add NAME --definition FILE`. The
  corrected definition has a new digest. Read the rejected Draft's current
  digest with `trus show NAME --version VERSION --json`. For a guarded
  replacement, pass that digest to `--if-draft-digest`, not the corrected
  definition's digest. Then submit a fresh passing first review for the
  returned pin.
- Have the signed-in approver open the rejected Draft's **History**, enter a
  new withdrawal reason and choose **Withdraw rejection**. The original
  rejection remains in history. After withdrawal, submit a fresh passing first
  review for that pin.

## Submit several Drafts and inspect the catalogue

Put individually verified Draft files in `drafts/`. This loop runs one
submission per file, prints the type and version with its status, and returns
a failure if any submission fails. Successful submissions persist even if a
later file fails.

```sh
failed=0
for file in drafts/*.json; do
  if ! name=$(jq -er '.key.name' "$file") || ! version=$(jq -er '.key.version' "$file"); then
    printf 'invalid draft file (%s)\n' "$file" >&2
    failed=1
    continue
  fi
  if trus --endpoint "$endpoint" add "$name" --definition "$file"; then
    printf '%s %s submitted (%s)\n' "$name" "$version" "$file"
  else
    printf '%s %s submission failed (%s)\n' "$name" "$version" "$file" >&2
    failed=1
  fi
done
test "$failed" -eq 0
```

Use HTTP to list versions or show one exact type and version. The list has an
optional `version` filter.

```sh
curl -fsS --get "$origin/trus/types" --data-urlencode version=0.1
curl -fsS --get "$origin/trus/type" --data-urlencode name=Pin --data-urlencode version=0.1
```

Each JSON POST body can be at most **2,097,152 bytes (2 MiB)**. Count the
entire serialized request, including escaping and whitespace. A body above
the limit receives HTTP 400 with `INPUT_INVALID` and a length-limit message.

## Reproduce consumer evidence

After the approver locks the Proposed version, run the entire Bash or zsh
block below from a private working directory. It stages the response, exact
pin and canonical definition before replacing their output files. If fetch,
pin extraction, or export fails, the existing files keep their contents. The
block also refuses directories at any of the three output paths before fetching.
Read the live `lock_id` from `locked-type.json`.

```sh
(
  for output in pin.json definition.json locked-type.json; do
    if [ -d "$output" ]; then
      printf 'Export destination is a directory: %s\n' "$output" >&2
      exit 1
    fi
  done

  stage=$(mktemp -d ./.trus-export.XXXXXX) || exit 1
  trap 'rm -f "$stage/locked-type.json" "$stage/pin.json" "$stage/definition.json"; rmdir "$stage"' EXIT

  curl -fsS --get "$origin/trus/type" --data-urlencode name=Pin \
    --data-urlencode version=0.1 > "$stage/locked-type.json" &&
    jq -e 'select(.ok == true) | .data | select(.state == "locked")
           | .pin | select(.key == {"name":"Pin","version":"0.1"})
           | select(.digest | strings | test("^[0-9a-f]{64}$"))' \
      "$stage/locked-type.json" > "$stage/pin.json" &&
    digest=$(jq -er '.digest' "$stage/pin.json") &&
    trus --endpoint "$endpoint" export Pin --version 0.1 --digest "$digest" \
      > "$stage/definition.json" &&
    mv "$stage/pin.json" pin.json &&
    mv "$stage/definition.json" definition.json &&
    mv "$stage/locked-type.json" locked-type.json
)
```

For a direct HTTP export of the saved pin, the response carries the canonical
bytes as the JSON string `data.definition_json`. Decode the response once
to recover that string.

```sh
digest=$(jq -er '.digest' pin.json) &&
  curl -fsS --get "$origin/trus/export" \
    --data-urlencode name=Pin --data-urlencode version=0.1 --data-urlencode "digest=$digest"
```

For hosted CI, pass `pin.json` and `definition.json` through a trusted private
artifact channel. CI verifies the digest against the detached pin before
running the consumers, without access to the local authoring daemon. Keep the
definition bytes intact, including original source whitespace and array order.

```sh
python3 - <<'PYCODE'
import hashlib
import json
from pathlib import Path

pin = json.loads(Path("pin.json").read_bytes())
key = json.dumps(pin["key"], sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
definition = Path("definition.json").read_bytes()
frame = b'["trus-definition-v1",' + key + b"," + definition + b"]"
if hashlib.sha256(frame).hexdigest() != pin["digest"]:
    raise SystemExit("definition does not match the pinned digest")
PYCODE
```

Run both consumer languages against the verified pin and retain the exact
reproduction command and relevant artifact hashes.

For a Proposed type, a case-report manifest may omit `lock_id` and must name the current exact pin. Locking retains those reports; a failed or skipped case does not prevent locking, but it prevents release until passing evidence is submitted. Locked reports and QA require the current nonblank `lock_id`. A Draft or Released type refuses reports.

Reports for cases outside `required_cases` are optional and do not satisfy a
required case or block release on their own. Submit each report with `trus add --evidence report-request.json` using the
same endpoint. Use the exact tested repository commit (40 or 64 lowercase
hex characters) and an absolute Git remote URL with no credentials, query
or fragment. For a remote originally written `git@github.com:org/repo.git`,
submit `https://github.com/org/repo.git`. Do not place private test values
in submissions.

Have a reviewer other than the submitter do QA. Trus records the submitted
identity and does not enforce reviewer independence. The reviewer should check out the reported commit, verify the export, rerun
the command and inspect the retained artifacts. Read the current
`evidence_digest` from GET `/trus/type` or the type page. Put it in the CLI
QA file under `evidence.data` with `outcome` and `notes`. Set
`evidence.kind` to `qa` and use the same top-level `pin` and `lock_id`.
Use the reviewer’s own identity when submitting.

```sh
ATM_IDENTITY=qa-reviewer ATM_TEAM=interop \
  trus --endpoint "$endpoint" add --evidence qa.json
```

Every report submission clears all QA sign-offs for that lock, including a
first report for another case. Submit all consumer reports before QA. Unlocking
removes the lock's reports and QA sign-offs. An old locked manifest is refused after unlock, but a new no-lock report for the current Proposed pin is accepted, including an in-flight submission. Coordinate submissions when a fresh test run is required. Replacing or rejecting a proposal clears its reports; withdrawing rejection does not restore them.
The approver reviews the selected versions, their current evidence and any
omissions before asking the daemon to release the eligible group.

A Draft or Proposed version can be removed with:

```sh
trus --endpoint "$endpoint" drop Pin --version 0.1
```

Locked and Released versions cannot be dropped.

## Back up and verify a restore

While the source daemon is running, create a SQLite snapshot in a private backup
directory. Set `db`, `backup_dir`, and `pin_file` to absolute paths for the live
database, an existing private backup directory, and the pin saved before backup. Use a fresh snapshot filename. Open the source normally for the
snapshot so the system SQLite can open a WAL-mode database even when its WAL
files are absent. The backup requires a nonempty regular source file
and a fresh destination. The integrity check opens the snapshot read-only.

```sh
test -n "${backup_dir:-}" &&
  cd "$backup_dir" &&
  test -f "${db:-}" &&
  test -s "$db" &&
  test ! -e snapshot.db &&
  test ! -L snapshot.db &&
  sqlite3 "$db" "VACUUM INTO 'snapshot.db';" &&
  test "$(sqlite3 -readonly snapshot.db 'PRAGMA integrity_check;')" = ok
```

After the integrity check succeeds, restore a **copy** in a separate, inactive
instance. Leave the live instance running against its original database.

```sh
test -n "${backup_dir:-}" &&
  restore_root=$(mktemp -d "${TMPDIR:-/tmp}/trus-restore.XXXXXX") &&
  cd "$restore_root" &&
  restore_root=$(pwd -P) &&
  mkdir "$restore_root/home" &&
  cp "$backup_dir/snapshot.db" "$restore_root/trus.db" &&
  HOME="$restore_root/home" TRUS__INSTANCE_ROOT="$restore_root" \
    trus-daemon --endpoint tcp:127.0.0.1:0
```

In another shell, set `restored_origin` to the restored daemon's reported URL.
Set `pin_file` there as well. Confirm the restored type has the exact saved pin
before considering any operational replacement.

```sh
curl -fsS --get "$restored_origin/trus/type" \
  --data-urlencode name=Pin --data-urlencode version=0.1 |
  jq -e --slurpfile expected "$pin_file" '.ok and .data.pin == $expected[0]'
```

## Export and verify offline bundles

Export all locked types (or use `released`) to a new directory.

```sh
trus --endpoint "$endpoint" export --all --state locked --out ./bundle
trus verify ./bundle
```

Verify a single exported definition with `trus verify ./definition.json`
when its `pin.json` is alongside it. Verification runs locally.

For both bundle export and local verification, `--json` writes the success
envelope with `data: null` to stdout. An operation failure exits nonzero and
writes a failure envelope with the diagnostic to stderr. Bundle export preserves
the daemon fault code. Local failures use `UNAVAILABLE`.

## Comment on an exact pin

Set `ATM_IDENTITY` and `ATM_TEAM`, then run:

```sh
trus --endpoint "$endpoint" comment NAME --version VERSION --digest DIGEST --file comment.txt
trus --endpoint "$endpoint" show NAME --version VERSION
```

The file contains plain UTF-8 text. The show response includes the ordered
discussion, including entries for earlier pins.

## Configure web approval

Generate an Argon2id PHC hash interactively with an existing tool.

```sh
uv run --with argon2-cffi python -c 'from argon2 import PasswordHasher; from getpass import getpass; print(PasswordHasher().hash(getpass("Approver password: ")))'
```

Set `TRUS_APPROVER_NAME` and `TRUS_APPROVER_PASSWORD_HASH` in operator
configuration outside Git. Without both values, web approval remains disabled
and consumers can still read and submit through their existing routes.
