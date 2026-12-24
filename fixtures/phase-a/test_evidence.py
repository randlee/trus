"""Reference readers and round-trip tests for the checked-in evidence."""

import json
from pathlib import Path
import re
import unittest
from urllib.parse import urlsplit

FIXTURES = Path(__file__).resolve().parent / "evidence"


def record(value, schema):
    if not isinstance(value, dict) or value.keys() != schema.keys():
        raise ValueError("unexpected record fields")
    for field, kind in schema.items():
        if not isinstance(value[field], kind):
            raise ValueError(f"invalid {field}")
    return value


def outcome(value):
    if value not in ("pass", "fail", "skip"):
        raise ValueError("invalid outcome")


def digest(value):
    if re.fullmatch(r"[0-9a-f]{64}", value) is None:
        raise ValueError("invalid digest")


def read_report(text):
    value = record(json.loads(text), {
        "case": dict, "outcome": str, "repo_url": str, "commit": str,
        "command": str, "artifacts": list,
    })
    record(value["case"], dict.fromkeys(("repo", "language", "suite", "case_id"), str))
    outcome(value["outcome"])
    url = urlsplit(value["repo_url"])
    if (
        url.scheme not in ("http", "https", "ssh", "git")
        or not url.hostname
        or not url.path.strip("/")
        or url.username is not None
        or url.password is not None
        or any(char in value["repo_url"] for char in "?#")
    ):
        raise ValueError("repository URL must identify a credential-free Git remote")
    if re.fullmatch(r"(?:[0-9a-f]{40}|[0-9a-f]{64})", value["commit"]) is None:
        raise ValueError("invalid commit")
    for artifact in value["artifacts"]:
        digest(record(artifact, {"path": str, "digest": str})["digest"])
    return value


def read_qa(text):
    value = record(json.loads(text), dict.fromkeys(("reviewer", "evidence_digest", "outcome", "notes"), str))
    if re.fullmatch(r"[A-Za-z0-9._-]{1,64}@[A-Za-z0-9._-]{1,64}", value["reviewer"]) is None:
        raise ValueError("invalid reviewer")
    digest(value["evidence_digest"])
    outcome(value["outcome"])
    return value


def write_report(report):
    text = json.dumps(report, separators=(",", ":"))
    read_report(text)
    return text


def write_qa(review):
    text = json.dumps(review, separators=(",", ":"))
    read_qa(text)
    return text


def read_fixture(name):
    return (FIXTURES / name).read_text(encoding="utf-8")


class EvidenceTests(unittest.TestCase):
    def test_first_batch_inputs_and_both_commit_lengths(self):
        pin = record(json.loads(read_fixture("pin.json")), {"key": dict, "digest": str})
        record(pin["key"], {"name": str, "version": str})
        digest(pin["digest"])
        self.assertEqual(json.loads(read_fixture("status.json")), "proposed")
        for length in (40, 64):
            report = read_report(read_fixture(f"report-{length}.json"))
            self.assertEqual(len(report["commit"]), length)
            self.assertEqual(report["repo_url"], "https://example.invalid/org/consumer.git")
            self.assertEqual(read_report(write_report(report)), report)
        review = read_qa(read_fixture("qa.json"))
        self.assertEqual(read_qa(write_qa(review)), review)
        attached = json.loads(read_fixture("report-request.json"))
        qa = json.loads(read_fixture("qa-http.json"))
        self.assertEqual((attached["pin"], attached["lock_id"]), (pin, qa["lock_id"]))
        self.assertEqual(qa["pin"], pin)
        self.assertEqual(attached["evidence"]["data"], read_report(read_fixture("report-40.json")))
        self.assertEqual(qa["evidence"]["data"], review)

    def test_reject_malformed_evidence(self):
        report = read_report(read_fixture("report-40.json"))
        review = read_qa(read_fixture("qa.json"))
        for change in (
            {"command": None},
            {"commit": "a" * 39},
            {"commit": "A" * 40},
            {"repo_url": "https://user:password@example.invalid/org/consumer.git"},
            {"repo_url": "ssh://example.invalid/"},
            {"repo_url": "https://example.invalid/org/consumer.git?x=1"},
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                write_report({**report, **change})
        for change in ({"reviewer": "agent"}, {"evidence_digest": "x" * 64}, {"outcome": "unknown"}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                write_qa({**review, **change})
