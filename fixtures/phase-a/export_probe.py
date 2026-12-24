#!/usr/bin/env python3
"""Read a locked definition from a running Trus daemon and verify exact bytes."""

import argparse
import hashlib
import json
from urllib.parse import urlencode
from urllib.request import urlopen


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--origin", required=True)
    parser.add_argument("--name", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--digest", required=True)
    parser.add_argument("--expected", required=True)
    args = parser.parse_args()

    query = urlencode({"name": args.name, "version": args.version, "digest": args.digest})
    with urlopen(f"{args.origin}/trus/export?{query}") as response:
        envelope = json.loads(response.read())
    actual = envelope["data"]["definition_json"].encode("utf-8")
    with open(args.expected, "rb") as source:
        expected_fixture = json.load(source)
    expected = expected_fixture["export_response"]["data"]["definition_json"].encode("utf-8")
    if actual != expected:
        raise SystemExit("exported definition bytes differ from expected fixture")
    keyed_definition = [
        "trus-definition-v1",
        {"name": args.name, "version": args.version},
        json.loads(actual),
    ]
    pin_bytes = json.dumps(
        keyed_definition, ensure_ascii=False, sort_keys=True, separators=(",", ":")
    ).encode("utf-8")
    if hashlib.sha256(pin_bytes).hexdigest() != args.digest:
        raise SystemExit("exported definition digest does not match the pin")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
