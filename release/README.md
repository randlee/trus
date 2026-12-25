# Trus GitHub prerelease setup

The first prerelease uses GitHub archives only. Each configured target packages
`trus` and `trus-daemon` under `bin/`. Cargo publication is disabled for all
six crates and the consumer input declares no downstream channels.

## Reproduce the kit installation

Use a fresh local clone at the exact revision in [the pin](sc-publish-pin.toml).
The installer manages the files listed by its inventory. Review the preview for
collisions before installing into an existing repository.

```sh
git clone --no-checkout https://github.com/randlee/sc-publish.git .sc-publish-kit
git -C .sc-publish-kit checkout --detach cf99ce83934e404427489947080c17a53e69960a
kit=.sc-publish-kit/plugins/sc-publish
publish_python="$(python3 "$kit/.github/scripts/bootstrap_sc_compose.py" --venv .sc-publish-venv)"
"$publish_python" "$kit/install.py" --dry-run --input release/sc-publish-consumer-input.json .
"$publish_python" "$kit/install.py" --input release/sc-publish-consumer-input.json .
"$publish_python" "$kit/install.py" --dry-run --input release/sc-publish-consumer-input.json .
```

The initial preview exits 1 when files would change. The repeat preview exits 0
when the installed files match. For this setup the pre-install inventory showed
112 destinations and no collisions, including with the existing project CI.
The installer produced 109 copied assets and three rendered manifests.

## Review the planned prerelease

```sh
manifest=release/publish-artifacts.toml
python3 .github/scripts/release_artifacts.py validate-manifest --manifest "$manifest" --workspace-toml Cargo.toml
python3 .github/scripts/release_artifacts.py build-plan --manifest "$manifest"
python3 .github/scripts/release_artifacts.py verify-version-lockstep --manifest "$manifest" --workspace-toml Cargo.toml
python3 .github/scripts/release_artifacts.py release-target-matrix --manifest "$manifest"
python3 scripts/prerelease_tag.py --dry-run
cargo metadata --locked --format-version 1 --no-deps
```

The tag planner reads the workspace version from the committed `HEAD`, prints
its source SHA and the corresponding `prerelease/vX.Y.Z` tag, and makes no
changes. At workspace version `0.1.1` the planned tag is `prerelease/v0.1.1`.
Run the planner again on the final candidate commit for its exact source SHA.

The matrix declares x86-64 and ARM64 Linux, Intel and Apple silicon macOS, and
x86-64 Windows. It uses the corresponding [GitHub-hosted runner labels](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
The install verifier reads the version from the installed `trus --version`.
The packaged UI, fresh-directory daemon startup, both installed version flags,
and archive execution remain first-prerelease acceptance gates.
