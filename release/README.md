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
python3 .claude/skills/prerelease/scripts/prerelease.py --publish --dry-run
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

## Run an authorized prerelease

Use the exact approved commit on a clean branch outside the protected branch
list. If its version has already been tagged, prepare and review a version
bump, including Cargo.lock and any lockstep inputs, on a new candidate commit.
The tag adapter uses the committed version and leaves the candidate files intact.

After Rand approves the candidate and its tag, run the kit entry point with
`--publish --authorized`. The kit invokes the adapter, which checks local and
origin tags, pushes the branch and prerelease tag atomically, and records the
tag locally for the kit's archive check. On a push error or an uncertain
connection outcome, inspect both origin refs before retrying. If only the
local tag recording fails, recover the exact remote tag before proceeding.

Rehearse the adapter without external publication using
`python3 -m unittest discover -s scripts -p test_prerelease_tag.py`. The tests
perform all real pushes against disposable local bare repositories.

## Run the unpacked native binaries

From a directory with no Trus checkout or config, invoke the unpacked archive's
`bin/trus-daemon` by its absolute path. Invoke the matching `bin/trus` to
submit a definition with `trus add NAME --definition FILE`. On Windows the
binary filenames end in `.exe`. Both programs use
`tcp:127.0.0.1:4177` by default in an empty working directory. Open
[the local UI](http://127.0.0.1:4177/) after the daemon prints its listening
address. To use a different address, pass the same `--endpoint` to both
programs or set `SC_ENDPOINT`.

The daemon serves its embedded UI when no `ui_dir` is configured. The
checkout's `config/default.json` still points to the locally built `ui/dist`.
A working directory can provide `config/local.json` to override packaged
settings. A relative UI directory in a config file resolves from `config/`;
`TRUS__UI_DIR` takes an absolute directory. Explicit UI directories must
contain `index.html`. The daemon removes its extracted UI on graceful shutdown.
