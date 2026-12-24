import json
import unittest
from types import SimpleNamespace
from check_crate_line_limits import check


def runner(rows=None, *, status=0, raw=None):
    result = SimpleNamespace(returncode=status, stderr="failed", stdout=raw if raw is not None else json.dumps({"ok": True, "data": {"crate_totals": rows}}))
    def run(args, **kwargs):
        assert args == ["sc-lint", "lint", "line-counts", "--json"]
        return result
    return run


class CrateLimitsTests(unittest.TestCase):
    def test_at_and_under_limit(self):
        self.assertEqual(check({"a": 5, "b": 3}, runner([{"crate": "a", "prod": 5}, {"crate": "b", "prod": 2}])), [])

    def test_over_missing_and_extra(self):
        errors = check({"a": 4, "missing": 1}, runner([{"crate": "a", "prod": 5}, {"crate": "extra", "prod": 0}]))
        self.assertEqual(len(errors), 3)
        self.assertTrue(any("exceeds" in e for e in errors))
        self.assertTrue(any("missing count" in e for e in errors))
        self.assertTrue(any("missing limit" in e for e in errors))

    def test_failed_runner(self):
        with self.assertRaisesRegex(ValueError, "sc-lint failed"):
            check({"a": 1}, runner(status=1))

    def test_bad_data(self):
        for rows in [None, [], [{"crate": "a"}], [{"crate": "a", "prod": True}], [{"crate": "a", "prod": -1}], [{"crate": "a", "prod": 1}, {"crate": "a", "prod": 2}]]:
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                check({"a": 1}, runner(rows))
        for raw in ["not json", "null", '{"ok":false}', '{"ok":true,"data":{}}']:
            with self.subTest(raw=raw), self.assertRaises(ValueError):
                check({"a": 1}, runner(raw=raw))

    def test_bad_limits(self):
        for limits in [{}, {"a": True}, {"a": -1}, {"a": "1"}]:
            with self.subTest(limits=limits), self.assertRaises(ValueError):
                check(limits, runner([]))


if __name__ == "__main__":
    unittest.main()
