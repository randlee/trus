# Trus release setup

The prerelease uses GitHub archives only. Each configured target packages
`trus` and `trus-daemon` under `bin/`. Stable release preparation declares the
six Cargo packages below; prereleases do not publish them.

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

## Regenerate the reference

Run `bash scripts/generate-cli-docs.sh` from the repository root. The adapter reads
the shipped default-feature CLI tree. The generator uses the pinned sc-docli version
and installs it in a temporary directory if needed. Release preflight checks for drift
in `site/cli/`.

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
changes. At workspace version `0.1.3` the planned tag is `prerelease/v0.1.3`.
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

## Stable crates.io preparation

The workspace releases all six crates at the same version. Cargo metadata
shows this publication order (normal dependencies are shown; CLI also has
daemon and service development dependencies):

1. `trus-schema`
2. `trus-api-types` → schema
3. `trus-store-sqlite` → schema
4. `trus-service` → schema, api-types, store-sqlite
5. `trus-daemon` → api-types, service
6. `trus-cli` → api-types; development dependencies daemon and service

The kit waits 30 seconds after each package except the last; this is not proof
that the registry index has propagated. Check the actual registry before
continuing or retrying a dependent package. Package lists must include the
daemon's `config/packaged-default.json` and `release-ui/` assets, and the
store's migrations. The daemon source archive's tests also reference files
outside its package; running its full tests from the isolated archive is not
covered by the package/install rehearsal.

A first-version rehearsal may create archives with `cargo package --no-verify
--exclude-lockfile`, extract all six into a temporary directory, and use a
Cargo `[patch.crates-io]` configuration pointing to those extracted archives
for dependency-ordered checks and binary installs. This tests the packaged
source, but does not establish registry ownership, token permissions, index
propagation, the exact registry-generated lockfiles, or a successful remote
`cargo publish`/`cargo install`. The kit's dependency-aware preflight likewise
uses local checks and unverified archives where earlier siblings are missing.
Run Release Preflight on the final release candidate and resolve every failed
check; a local rehearsal is not a replacement for it.

As observed on 2026-12-24, the required GitHub environment `crates-io` and
repository secret `CARGO_REGISTRY_TOKEN` were absent, and immutable releases
were disabled. The existing `crates.io` environment has a different name.
An authorized administrator must establish the exact environment and secret,
enable immutable releases, and verify the runtime identity can read the
setting. Secret presence alone cannot prove token validity or permission to
publish all six first-time crate names. Establish crate ownership and any
first-publish prerequisites separately, and confirm name and version
availability before an explicitly authorized publication. Never print token
values. The kit installer does not change these settings.

## Stable installer channels

The stable release manifest configures one Homebrew formula at `Formula/trus.rb` to install both
`trus` and `trus-daemon`. Homebrew supports x86-64 Linux and both macOS targets (Apple silicon and
Intel). Linux ARM64 users should download the matching archive directly from the GitHub release.
The Scoop manifest at `bucket/trus.json` declares both binaries so the bucket update creates a shim
for each command. Both channels use the platform archives from the stable GitHub release.

WinGet uses package id `randlee.trus`. The first submission is manual because the pinned kit
workflow updates an existing `winget-pkgs` entry. After an authorized stable GitHub release has
published, render `release/winget/installer.yaml.j2` with that release's exact Windows ZIP URL and
SHA-256, then submit the version, locale, and installer manifests through the owner fork. Do not
submit the PR rehearsal archive or its test hash. The installer manifest has portable aliases for
both `bin/trus.exe` and `bin/trus-daemon.exe`, including their versioned archive-root paths.

Later WinGet updates use the kit's pinned Komac 2.16.0. It resolves versioned nested file paths
from each new archive; keep both portable aliases in the first submission so later updates retain
both commands.

On x64 Windows, the Scoop package and direct ZIP installs require the Microsoft Visual C++ v14
Redistributable (x64). Install the [latest supported version from Microsoft Learn](
https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist/).
