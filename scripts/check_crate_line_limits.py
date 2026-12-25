"""Enforce configured per-crate ceilings using sc-lint's production counts."""
import json
from pathlib import Path
import subprocess
import sys
import tomllib


def check(limits, runner=subprocess.run):
    if not isinstance(limits, dict) or not limits or any(
        not isinstance(k, str) or not k or type(v) is not int or v < 0
        for k, v in limits.items()
    ):
        raise ValueError("invalid crate budgets")
    result = runner(["sc-lint", "lint", "line-counts", "--json"], capture_output=True, text=True, check=False)
    if result.returncode:
        raise ValueError(f"sc-lint failed: {result.stderr.strip()}")
    try:
        payload = json.loads(result.stdout)
        if payload.get("ok") is not True:
            raise ValueError("sc-lint reported failure")
        rows = payload["data"]["crate_totals"]
        if not isinstance(rows, list) or not rows:
            raise ValueError("empty crate totals")
        counts = {}
        for row in rows:
            name, count = row["crate"], row["prod"]
            if not isinstance(name, str) or not name or type(count) is not int or count < 0 or name in counts:
                raise ValueError("invalid or duplicate crate count")
            counts[name] = count
    except (ValueError, TypeError, KeyError, AttributeError) as error:
        raise ValueError(f"invalid sc-lint count data: {error}") from error
    errors = []
    for name in sorted(counts.keys() | limits.keys()):
        if name not in counts:
            errors.append(f"{name}: configured limit {limits[name]}, missing count")
        elif name not in limits:
            errors.append(f"{name}: {counts[name]} lines, missing limit")
        else:
            print(f"{name}: {counts[name]} / {limits[name]}")
            if counts[name] > limits[name]:
                errors.append(f"{name}: exceeds limit")
    return errors


def main():
    try:
        config = tomllib.loads(Path("sc-lint.toml").read_text())
        errors = check(config["line_counts"]["crate_budgets"])
        for error in errors:
            print(error, file=sys.stderr)
        return int(bool(errors))
    except (OSError, ValueError, KeyError, TypeError, tomllib.TOMLDecodeError) as error:
        print(f"crate line limits: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
