"""Check the pinned herd output protocol without compiling herd7."""
from pathlib import Path
from subprocess import CompletedProcess
import unittest
from unittest.mock import patch

from herd import run


class Observations(unittest.TestCase):
    def test_a_fast_reply_cannot_overwrite_a_normal_reply(self):
        normal = "Observation velc0 Always 1 0\n"
        fast = "Observation velc1 Never 0 0\n"
        injected = fast + "Observation velc0 Never 0 0\n"
        with patch("herd.subprocess.run", side_effect=[CompletedProcess([], 0, s, "") for s in (normal, injected, fast)]):
            self.assertEqual(run(["herd7"], [Path("velc0.litmus")], "."), {"velc0": (1, 0)})
            with self.assertRaisesRegex(SystemExit, "unexpected herd reports: .*velc0"):
                run(["herd7"], [Path("velc1.litmus")], ".", condition_only=True)
            self.assertEqual(run(["herd7"], [Path("velc1.litmus")], ".", condition_only=True), {"velc1": (0, 0)})

    def test_a_batch_requires_every_report_once(self):
        line = "Observation velc0 Always 1 0\n"
        for bad, message in (("", "missing or unexpected"), (line * 2, "bad herd observation")):
            with self.subTest(bad=bad), patch("herd.subprocess.run", return_value=CompletedProcess([], 0, bad, "")):
                with self.assertRaisesRegex(SystemExit, message):
                    run(["herd7"], [Path("velc0.litmus")], ".")

    def test_normal_listings_require_valid_counts(self):
        for line in ("Never 0 0", "Always 1 1", "Sometimes 1 0"):
            with self.subTest(line=line), patch("herd.subprocess.run", return_value=CompletedProcess([], 0, f"Observation velc0 {line}\n", "")):
                with self.assertRaisesRegex(SystemExit, "bad herd observation"):
                    run(["herd7"], [Path("velc0.litmus")], ".")

    def test_malformed_observation_is_not_ignored(self):
        stdout = "Observation velc0 Always 1 0\nObservation velc99 Never unexpected 0\n"
        with patch("herd.subprocess.run", return_value=CompletedProcess([], 0, stdout, "")):
            with self.assertRaisesRegex(SystemExit, "bad herd observation: Observation velc99"):
                run(["herd7"], [Path("velc0.litmus")], ".")


if __name__ == "__main__":
    unittest.main()
