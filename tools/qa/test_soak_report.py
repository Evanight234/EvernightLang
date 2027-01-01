import tempfile
import unittest
from pathlib import Path

from soak_report import records, summarize


def trace(gap=False, leak=False):
    yield dict(event="start", sha256="test", clients=32, interval=5)
    for phase, duration in (("warmup", 600), ("load", 28800), ("cooldown", 60)):
        for t in range(0, duration + 1, 5):
            if phase == "load" and gap and 100 < t < 2450:
                continue
            yield dict(event="sample", phase=phase, seconds=t, counts={"ok": t},
                       private_bytes=3000000 + (500*t if leak else 0),
                       rss_mib=7, handles=100, p95=22, p99=37)
    yield dict(event="end", full_profile=True, problems=[], counts={"ok": 28800},
               p95=22, p99=37)


class ReportTests(unittest.TestCase):
    def test_complete(self):
        self.assertEqual(summarize(trace())["status"], "pass")

    def test_socket_pressure_blocks_even_below_error_threshold(self):
        rows = list(trace())
        rows[-1]["counts"]["connect:OSError:10055"] = 1
        result = summarize(rows)
        self.assertEqual(result["status"], "review")
        self.assertIn("socket 10055", result["issues"])

    def test_sleep(self):
        result = summarize(trace(gap=True))
        self.assertEqual(result["status"], "review")
        self.assertEqual(result["observed_s"], 26450)
        self.assertEqual(result["longest_s"], 26350)

    def test_growth(self):
        self.assertIn("private memory", summarize(trace(leak=True))["issues"])

    def test_partial(self):
        rows = list(trace())[:-1]
        self.assertEqual(summarize(rows)["status"], "incomplete")
        rows.append(dict(event="exit", reason="crash"))
        self.assertEqual(summarize(rows)["status"], "failed")

    def test_pending_flush(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "run.jsonl"
            path.write_bytes(b'{"event":"start"}\n{"event":"sa')
            self.assertEqual(list(records(path)), [{"event": "start"}])

    def test_quality_limits(self):
        rows = list(trace())
        rows[-1]["counts"] = {"ok": 29970, "408": 30}
        self.assertIn("response quality", summarize(rows)["issues"])
        rows[-1].update(counts={"ok": 30000}, p95=100)
        self.assertIn("response quality", summarize(rows)["issues"])


if __name__ == "__main__":
    unittest.main()
