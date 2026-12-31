"""Exercise the prerelease adapter with a disposable local Git origin."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
TAG = f"prerelease/v{VERSION}"
BRANCH = "release/fixture"
SUCCESS = f"created and pushed {TAG} from "


class PrereleaseTagTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.env = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
        self.origin = root / "origin.git"
        self.clone = root / "candidate"
        subprocess.run(["git", "init", "--bare", str(self.origin)], capture_output=True, check=True, env=self.env)
        subprocess.run(["git", "clone", str(self.origin), str(self.clone)], capture_output=True, check=True, env=self.env)
        self.git("switch", "-c", BRANCH)
        self.git("config", "user.email", "fixture@example.test")
        self.git("config", "user.name", "Release fixture")
        self.git("config", "commit.gpgsign", "false")
        for path in [
            "scripts/prerelease_tag.py",
            "release/publish-artifacts.toml",
            "Cargo.toml",
        ]:
            self.copy(path)
        for pattern in ("crates/*/Cargo.toml", ".github/scripts/*.py"):
            for path in ROOT.glob(pattern):
                self.copy(path.relative_to(ROOT))
        self.copy("release/publish-channel-contracts.toml")
        self.git("add", ".")
        self.git("commit", "-m", "Reviewed fixture")
        self.git("push", "origin", BRANCH)
        (self.clone / "candidate.txt").write_text("reviewed candidate\n")
        self.git("add", "candidate.txt")
        self.git("commit", "-m", "Candidate")
        self.commit = self.git("rev-parse", "HEAD")

    def copy(self, path):
        destination = self.clone / path
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / path, destination)

    def git(self, *args, repo=None):
        return subprocess.check_output(["git", "-C", str(repo or self.clone), *args], text=True, stderr=subprocess.PIPE, env=self.env).strip()

    def run_adapter(self, *args):
        return subprocess.run(
            [sys.executable, "scripts/prerelease_tag.py", *args], cwd=self.clone,
            text=True, capture_output=True, env=self.env,
        )

    def refs(self):
        return tuple(self.git("show-ref", repo=repo) for repo in (self.clone, self.origin))

    def assert_refused(self, error):
        before = self.refs()
        result = self.run_adapter()
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(error, result.stderr)
        self.assertNotIn(SUCCESS, result.stdout)
        self.assertEqual(before, self.refs())

    def test_dry_run_has_no_writes_and_does_not_contact_origin(self):
        self.git("remote", "set-url", "origin", str(self.origin / "missing"))
        (self.clone / "Cargo.toml").write_text("[workspace.package]\nversion = '9.9.9'\n")
        before = self.refs()
        status = self.git("--no-optional-locks", "status", "--porcelain=v1")
        index = (self.clone / ".git/index").read_bytes()
        cargo = (self.clone / "Cargo.toml").read_bytes()
        result = self.run_adapter("--dry-run")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, f"version {VERSION}\nsource {self.commit}\ntag {TAG}\n")
        self.assertEqual(before, self.refs())
        self.assertEqual(status, self.git("--no-optional-locks", "status", "--porcelain=v1"))
        self.assertEqual(index, (self.clone / ".git/index").read_bytes())
        self.assertEqual(cargo, (self.clone / "Cargo.toml").read_bytes())

    def test_pushes_exact_head_and_tag_and_reports_kit_success(self):
        result = self.run_adapter()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout, f"{SUCCESS}{self.commit}\n")
        self.assertEqual(self.git("rev-list", "-n", "1", TAG), self.commit)
        for ref in (f"refs/heads/{BRANCH}", f"refs/tags/{TAG}"):
            self.assertEqual(self.git("rev-parse", ref, repo=self.origin), self.commit)
        for check in ("validate-manifest", "verify-version-lockstep"):
            checked = subprocess.run(
                [sys.executable, ".github/scripts/release_artifacts.py", check,
                 "--manifest", "release/publish-artifacts.toml", "--workspace-toml", "Cargo.toml"],
                cwd=self.clone, capture_output=True, text=True,
            )
            self.assertEqual(checked.returncode, 0, checked.stderr)

    def test_refuses_protected_branch(self):
        self.git("switch", "-c", "main")
        self.assert_refused("protected")

    def test_refuses_detached_head(self):
        self.git("switch", "--detach")
        self.assert_refused("detached")

    def test_refuses_dirty_tree(self):
        (self.clone / "extra.txt").write_text("unreviewed\n")
        self.assert_refused("dirty")

    def test_refuses_locally_used_prerelease_version(self):
        self.git("tag", TAG, "HEAD^")
        self.assert_refused("already used")

    def test_refuses_remotely_used_stable_version(self):
        self.git("tag", f"v{VERSION}", f"refs/heads/{BRANCH}", repo=self.origin)
        self.assert_refused("already used")

    def test_refuses_when_remote_check_fails(self):
        self.git("remote", "set-url", "origin", str(self.origin / "missing"))
        self.assert_refused("ls-remote")

    def test_rejected_atomic_push_leaves_branch_and_tags_untouched(self):
        hook = self.origin / "hooks" / "update"
        hook.write_text('#!/bin/sh\ncase "$1" in refs/tags/*) exit 1;; esac\n')
        hook.chmod(0o755)
        self.assert_refused("push")


if __name__ == "__main__":
    unittest.main()
