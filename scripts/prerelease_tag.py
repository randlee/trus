#!/usr/bin/env python3
"""Plan or push a prerelease for the committed Trus source."""

import argparse
from pathlib import Path
import re
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]


def git(*args: str) -> str:
    try:
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    except subprocess.CalledProcessError as error:
        raise SystemExit(f"git {args[0]} failed (exit {error.returncode})") from error


def candidate_branch(protected: list[str]) -> str:
    branch = git("branch", "--show-current")
    if not branch:
        raise SystemExit("Refusing to publish from detached HEAD.")
    if branch in protected:
        raise SystemExit(f"Refusing to publish from protected branch {branch}.")
    if git("--no-optional-locks", "status", "--porcelain=v1", "--untracked-files=all"):
        raise SystemExit("Refusing to publish from a dirty working tree.")
    return branch


def push_prerelease(commit: str, version: str, tag: str) -> None:
    manifest = tomllib.loads(git("show", f"{commit}:release/publish-artifacts.toml"))
    protected = manifest["prerelease"]["protected_branches"]
    branch = candidate_branch(protected)
    tag_ref = f"refs/tags/{tag}"
    version_refs = (tag_ref, f"refs/tags/v{version}")
    if git("for-each-ref", "--format=%(refname)", *version_refs):
        raise SystemExit(f"Version {version} is already used by a local tag.")
    push_urls = git("remote", "get-url", "--push", "--all", "origin").splitlines()
    if len(push_urls) != 1:
        raise SystemExit("Prerelease requires exactly one origin push destination.")
    origin = push_urls[0]
    if git("ls-remote", "--refs", "--", origin, *version_refs):
        raise SystemExit(f"Version {version} is already used by a remote tag.")
    if candidate_branch(protected) != branch or git("rev-parse", "HEAD") != commit:
        raise SystemExit("The reviewed branch or commit changed during prerelease checks.")

    pushed = git(
        "push", "--atomic", "--porcelain", "--no-follow-tags", "--recurse-submodules=no",
        "--", origin, f"{commit}:refs/heads/{branch}", f"{commit}:{tag_ref}",
    )
    if not any(line.startswith("*\t") and line.split("\t")[1].endswith(f":{tag_ref}")
               for line in pushed.splitlines()):
        raise SystemExit(f"The push did not report a new {tag}; inspect origin.")
    try:
        git("update-ref", tag_ref, commit, "")
    except SystemExit as error:
        raise SystemExit(f"Pushed {tag}, but could not record its local ref: {error}") from error
    print(f"created and pushed {tag} from {commit}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", help="print the plan without Git writes")
    args = parser.parse_args()

    commit = git("rev-parse", "HEAD")
    cargo = git("show", f"{commit}:Cargo.toml")
    version = tomllib.loads(cargo)["workspace"]["package"]["version"]
    if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
        parser.error("the committed workspace version must be X.Y.Z")
    tag = f"prerelease/v{version}"
    if args.dry_run:
        print(f"version {version}\nsource {commit}\ntag {tag}")
    else:
        push_prerelease(commit, version, tag)


if __name__ == "__main__":
    main()
