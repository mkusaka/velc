import tempfile
import unittest
from pathlib import Path

from run import Context


class ReferenceReplay(unittest.TestCase):
    def test_only_reference_failures_can_recover(self):
        passed = [("features/output-sync", "ok     (18 passed)"), ("exit", "0")]
        failed = [("features/output-sync", "FAILED (17/18 passed)"), ("exit", "1")]
        other_pass = [("features/output-sync", "ok     (17 passed)"), ("exit", "0")]
        for first, velc, replay, green in (
            (failed, passed, passed, True),
            (passed, failed, None, False),
            (failed, passed, failed, False),
            (failed, passed, other_pass, False),
            (other_pass, passed, None, False),
            (failed[:1] + [("exit", "139")], passed[:1] + [("exit", "139")], None, False),
            ([("cp", "FAIL")], [("cp", "UNTESTED")], None, False),
            ([("cp", "FAIL")], [("cp", "SKIPPED")], None, False),
            ([("cp", "FAIL")], [("cp", "(absent)")], None, False),
            ([("cp", "FAIL")], [("cp", "PASS")], [("cp", "PASS")], True),
            ([("a.lua", "Error exit 1: x")], [("a.lua", "exit 0: OK")], [("a.lua", "exit 0: OK")], True),
            ([("a.lua", "Error exit 1: x"), ("b.lua", "Error exit 139: ")],
             [("a.lua", "exit 0: OK"), ("b.lua", "Error exit 139: ")], None, False),
        ):
            with self.subTest(first=first, velc=velc, replay=replay), tempfile.TemporaryDirectory() as temp:
                ctx = Context.__new__(Context)
                ctx.work = Path(temp)
                ctx.source = ctx.work / "src"
                ctx.source.mkdir()
                ctx.dynamic = True
                selected = []
                ctx.select = selected.append
                observations = iter((first, velc, replay))

                def run(tree):
                    marker = tree / "used"
                    self.assertFalse(marker.exists())
                    marker.touch()
                    return next(observations)

                row = ctx.compare(run, "make")
                self.assertEqual(not row["different"], green)
                self.assertEqual("musl_replay" in row, replay is not None)
                self.assertEqual(selected, ["musl", "velc"] + (["musl"] if replay is not None else []))


if __name__ == "__main__":
    unittest.main()
