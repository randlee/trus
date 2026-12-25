# trus

Trus records versioned JSON and C interop type definitions, review history, and release evidence. Definitions are addressed by exact name, version, and digest; released versions are immutable.

## Installed consumer quickstart

1. **Get both programs.** Once the release is published, open
   [GitHub Releases](https://github.com/randlee/trus/releases). Download the
   archive for your OS and CPU and `checksums.txt` from the same release.
   Run the commands from the download directory using your archive's exact
   filename. Each example verifies only the selected archive before extracting.

   On macOS, this example uses the Apple Silicon archive for version 0.1.1.
   On Linux, set `archive` to your Linux filename and replace
   `shasum -a 256 -c -` with `sha256sum -c -`.

   ```sh
   archive=trus_0.1.1_aarch64-apple-darwin.tar.gz
   if entry=$(awk -v name="$archive" '
     substr($0, 65) == "  " name && length($1) == 64 && $1 ~ /^[[:xdigit:]]+$/ {
       entry = $0
       count++
     }
     END { if (count != 1) exit 1; print entry }
   ' checksums.txt) &&
      printf '%s\n' "$entry" | shasum -a 256 -c - &&
      tar -xzf "$archive"; then
     export PATH="$PWD/${archive%.tar.gz}/bin:$PATH"
     trus --version
     trus-daemon --version
   else
     printf 'Could not verify and unpack %s. Check the archive and checksums.txt.\n' "$archive" >&2
     false
   fi
   ```

   On Windows, use PowerShell. This example uses the 64-bit Intel or AMD ZIP.
   After extraction, both programs are in the archive's `bin` directory.

   ```powershell
   $archive = 'trus_0.1.1_x86_64-pc-windows-msvc.zip'
   $pattern = '^([0-9a-fA-F]{64})  ' + [regex]::Escape($archive) + '$'
   $entries = @(Get-Content -LiteralPath checksums.txt -ErrorAction Stop |
     Select-String -Pattern $pattern -CaseSensitive)
   if ($entries.Count -ne 1) { throw "Expected one checksum for $archive" }
   $expected = $entries[0].Matches[0].Groups[1].Value
   $actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256 -ErrorAction Stop).Hash
   if ($actual -ine $expected) { throw "SHA-256 mismatch for $archive" }
   Expand-Archive -LiteralPath $archive -DestinationPath . -ErrorAction Stop
   ```

2. **Start a disposable instance.** Before starting the daemon, follow
   [Configure web approval](docs/user/type-release.md#configure-web-approval)
   to set the operator name and password hash. From a clean working directory,
   run the daemon and keep it running.

   ```sh
   mkdir trus-instance
   cd trus-instance
   trus-daemon --endpoint tcp:127.0.0.1:0
   ```

   Open the reported `http://127.0.0.1:<port>` address in your browser.
   In a second shell with the same `bin` on `PATH`, work from the instance
   directory and set `origin` to that reported HTTP URL, without a trailing
   slash. Set `source` to the absolute path of a checkout containing the
   [synthetic fixtures](fixtures/phase-a/FORMAT.md).

3. **Submit a Draft and sign it off.** For the synthetic `Pin` example, verify
   the model/schema pair, source hashes, and sample from the checkout. Save
   the live pin returned by `add`. The [type release guide](docs/user/type-release.md)
   describes how to prepare your own Draft payload.

   ```sh
   endpoint="tcp:${origin#http://}"
   (cd "$source" && uv run --with pydantic python fixtures/phase-a/verify_schema.py)
   trus --endpoint "$endpoint" add Pin \
     --definition "$source/fixtures/phase-a/pairs/pin.json" > pin.json
   jq -n --slurpfile pin pin.json \
     '{pin: $pin[0], outcome: "pass", notes: "Verified Pin model, schema, source hashes and sample"}' \
     > first-review.json
   ATM_IDENTITY=author ATM_TEAM=interop \
     trus --endpoint "$endpoint" add --review first-review.json
   ```

   A passing first sign-off moves an eligible Draft to **Proposed**. In the UI,
   sign in as the configured operator. In **Needs you**, select the exact
   `Pin` version returned in `pin.json` and click **Review to lock**. Check the
   version and digest on the approval page, acknowledge the changes, and
   click **Confirm lock**.

4. **Export the locked version and run your checks.** Use the version and
   digest from the live pin. Capture the current lock ID from the type
   response and check that the response still refers to that pin.

   ```sh
   version=$(jq -er '.key.version' pin.json)
   digest=$(jq -er '.digest' pin.json)
   curl -fsS "$origin/trus/type?name=Pin&version=$version" > locked.json
   jq -e --slurpfile pin pin.json \
     'select(.ok and .data.state == "locked" and .data.pin == $pin[0])
      | .data.lock_id | select(length > 0)' locked.json > lock-id.json
   trus --endpoint "$endpoint" export Pin --version "$version" --digest "$digest" > definition.json
   ```

   Verify the exported bytes as described in the
   [type release guide](docs/user/type-release.md#reproduce-consumer-evidence).
   Run the consumer checks yourself against that export. For each required
   case, prepare a `report.json` containing the report data described in the
   [fixture format](fixtures/phase-a/FORMAT.md). Record the actual outcome,
   reproduction command, repository URL, exact Git commit you tested, and
   relevant artifact digests. Keep private values and artifacts out of public
   instances. Wrap and submit each report using the captured pin and lock ID.

   ```sh
   jq -n --slurpfile pin pin.json --slurpfile lock lock-id.json \
     --slurpfile report report.json \
     '{pin: $pin[0], lock_id: $lock[0], evidence: {kind: "report", data: $report[0]}}' \
     > report-request.json
   trus --endpoint "$endpoint" add --evidence report-request.json
   ```

5. **Check evidence and readiness.** Under **Types**, open **All** and select
   that exact type version. Open **Evidence** to see the case reports. **Technical IDs** shows the pin
   digest, and **Commit and artifacts** on each report shows its provenance.
   Once all required cases pass, an independent QA reviewer reproduces the
   results and submits a passing sign-off on the current evidence digest.
   Subsequent reports clear QA sign-offs for the lock. Once the locked version
   is eligible, the operator can review it for release in the approval UI.

## Run and verify

The daemon serves the web application, readiness endpoint, contract HTTP API, OpenAPI description, and MCP endpoint. Configure `approver_name` and the Argon2id `approver_password_hash` in the daemon configuration to enable web approval sessions. The default configuration leaves approval disabled.

Run `just setup`, `just lint`, `SC_UI_NODE="$(command -v node)" just test`, `just build-cli`, and `just build-daemon`. The UI parity test uses the executable named by `SC_UI_NODE`.

## API and generated types

Contract routes are implemented in `crates/daemon/src/routes.rs` and the application boundary in `crates/api-types/src/contract.rs`. `trus add`, `trus export`, and the other contract CLI commands use those same request shapes. Refresh `api/openapi.json` and `api/mcp-tools.json` with `just api-bless`, then regenerate UI types with `npm --prefix ui run generate:types`.

## SQLite schema

SQLite opens and migrates the application database using SQL in `crates/store-sqlite/migrations/`. Contract types, sign-offs, reports, and history use the same database as daemon readiness and the optional cron scheduler. Refresh the schema snapshot with `just schema-bless`; `just schema-check` compares it with the migrated database.

The default database is `trus.db` under the instance root. An existing `widgets.db` is left untouched; to use it intentionally, set `"database": "widgets.db"` in `config/local.json` (or set an absolute path to its location). The existing migration history is retained. The active schema documentation is in `schema/trus`; it excludes the historical `widgets` table, which remains in the database for upgrades.

## Cargo packages

Cargo package names use `<project-name>-<crate-directory>`. For example, `cargo test -p trus-api-types` selects `crates/api-types`; its published Rust library is `trus_api_types`. Workspace manifests alias that dependency as `api-types`, so workspace consumers import it as `api_types`.
