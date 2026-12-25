# trus

Trus records versioned JSON and C interop type definitions, review history, and release evidence. Definitions are addressed by exact name, version, and digest; released versions are immutable.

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
