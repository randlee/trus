import argparse
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "ui/dist"
DEST = ROOT / "crates/daemon/release-ui"

def files(directory):
    result = {}
    for path in sorted(directory.rglob("*")):
        if path.is_symlink():
            raise SystemExit(f"UI.PAYLOAD.SYMLINK: {path.relative_to(ROOT)}")
        if path.is_file():
            result[path.relative_to(directory).as_posix()] = path.read_bytes()
    return result


def expected_files():
    result = files(SOURCE)
    if "index.html" not in result or not any(path.startswith("assets/") for path in result):
        raise SystemExit("UI.PAYLOAD.INCOMPLETE: build must contain index.html and assets")
    licenses = (
        ("Vue.js license (MIT)", ROOT / "ui/node_modules/vue/LICENSE"),
        ("Highlight.js license (BSD-3-Clause)", ROOT / "ui/node_modules/highlight.js/LICENSE"),
    )
    sections = []
    for package, license_path in licenses:
        if not license_path.is_file():
            raise SystemExit(f"UI.PAYLOAD.LICENSE: missing {license_path.relative_to(ROOT)}")
        sections.append(package.encode() + b"\n\n" + license_path.read_bytes())
    result["THIRD_PARTY_NOTICES.txt"] = b"\n\n".join(sections)
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="replace the staged payload")
    parser.add_argument("--check", action="store_true", help="compare staged paths and bytes")
    args = parser.parse_args()
    if args.write == args.check:
        parser.error("choose exactly one of --write or --check")
    expected = expected_files()
    if args.write:
        DEST.mkdir(parents=True, exist_ok=True)
        for path in sorted(DEST.rglob("*")):
            if path.is_file() or path.is_symlink():
                path.unlink()
        for name, data in expected.items():
            target = DEST / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        return
    if not DEST.is_dir():
        raise SystemExit("UI.PAYLOAD.MISSING: generate crates/daemon/release-ui first")
    actual = files(DEST)
    if actual != expected:
        missing = sorted(expected.keys() - actual.keys())
        stale = sorted(actual.keys() - expected.keys())
        changed = sorted(name for name in expected.keys() & actual.keys() if expected[name] != actual[name])
        raise SystemExit(f"UI.PAYLOAD.MISMATCH: missing={missing} stale={stale} changed={changed}")
    tracked = set(subprocess.check_output(["git", "ls-files", "--cached", "--", "crates/daemon/release-ui"], cwd=ROOT, text=True).splitlines())
    expected_tracked = {f"crates/daemon/release-ui/{name}" for name in expected}
    if tracked != expected_tracked:
        raise SystemExit("UI.PAYLOAD.TRACKING: stage generated files and remove stale tracked payload")
    print(f"UI.PAYLOAD.OK: {len(actual)} sorted files match")


if __name__ == "__main__":
    main()
