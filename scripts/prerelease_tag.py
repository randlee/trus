#!/usr/bin/env python3
"""Report the prerelease tag and version for the committed Trus source."""

import argparse
from pathlib import Path
import re
import subprocess
import tomllib


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true", required=True, help="print the plan")
    parser.parse_args()

    root = Path(__file__).resolve().parents[1]
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
    cargo = subprocess.check_output(["git", "show", f"{commit}:Cargo.toml"], cwd=root, text=True)
    version = tomllib.loads(cargo)["workspace"]["package"]["version"]
    if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
        parser.error("the committed workspace version must be X.Y.Z")
    print(f"version {version}\nsource {commit}\ntag prerelease/v{version}")


if __name__ == "__main__":
    main()
