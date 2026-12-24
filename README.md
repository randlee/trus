# trus
A versioned, immutable contract for JSON and C interop types that every consuming library must pass.

The runtime scaffold below uses sc-runtime v0.7.1 with SQLite, MCP and web enabled. Its Widget example verifies the scaffold while the trus contract core is planned.


## Verify the scaffold

Run `just setup`, `just lint`, `SC_UI_NODE="$(command -v node)" just test`,
`just build-cli`, and `just build-daemon`. The parity test uses the
executable named by `SC_UI_NODE`.

The UI uses the `runtime-ui` 0.7.1 archive from the sc-runtime v0.7.1
GitHub release. That release did not publish the package to npm.

## Operations and API documentation

Register each shared operation in `crates/daemon/src/ops.rs` and declare its
dotted name and request type in `crates/api-types`. The HTTP path, MCP tool and
CLI command derive their names from that constant. Change the operation's
`Surfaces` to omit HTTP or MCP. Add HTTP-only or MCP-only extensions to the
native router for that presentation.

`just setup` generates the OpenAPI and enabled MCP tool snapshots.
After changing a route, tool or schema, run `just api-bless` and commit the
files in `api/`. Run `just api-check` to compare them with the current code.
Set `POSTGRES_DATABASE_URL` or `MYSQL_DATABASE_URL` to run live
response-schema tests for the corresponding layout.

## SQLite schema

SQLite opens and migrates the application file using the SQL in
`crates/store-sqlite/migrations/`. The migration connection closes before
the shared SQLite writer opens that file. Widget operations and cron keep
using the shared runtime database adapter.

Set `SC_TBLS` to the tbls executable when running the schema membership
tests. They compare the live migrated schema with `crates/schema/membership.toml`.

## Cargo package names

Cargo package names use `<project-name>-<crate-directory>`. For example,
`cargo test -p widget-app-api-types` selects the package in
`crates/api-types`. Use `api_types` in Rust imports.
