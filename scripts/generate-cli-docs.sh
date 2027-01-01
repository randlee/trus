#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(python3 -c 'import tomllib; print(tomllib.load(open("release/docli-pin.toml", "rb"))["sc_docli_version"])')
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

if ! command -v docli >/dev/null || [[ "$(docli --version)" != "docli $version" ]]; then
    cargo install --locked --version "=$version" --root "$stage/tool" sc-docli
    export PATH="$stage/tool/bin:$PATH"
fi

cargo run --quiet --locked --manifest-path tools/docli/Cargo.toml > "$stage/model.json"
docli generate --input "$stage/model.json" --html "$stage/site" --strict-links \
    --up-href index.html --up-label "Trus reference" \
    --error-catalog tools/docli/trus.errors.json \
    --schema trus/sqlite=schema/trus/sqlite.tbls.json \
    --schema-membership crates/schema/membership.toml
mv "$stage/site/index.html" "$stage/site/commands.html"
# Keep the public payload components separate from storage documentation.
jq -S '{components: {schemas: .components.schemas}}' api/openapi.json > "$stage/site/contract-payloads.json"
cp tools/docli/index.html "$stage/site/index.html"
mkdir -p site
rm -rf site/cli
mv "$stage/site" site/cli
