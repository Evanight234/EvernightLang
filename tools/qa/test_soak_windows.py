"""Simulate sleep and unplugging without changing host power settings."""
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch
import soak_windows as sw


class SupervisorTest(unittest.TestCase):
    def test_sleep_starts_new_log_and_releases_power_request(self):
        kernel = Mock()
        kernel.kernel32.SetThreadExecutionState.return_value = 0x80000001
        logs = []

        def launch(args):
            path = Path(args[-3])
            path.write_text("test\n")
            logs.append(path.name)
            return Mock(pid=123, returncode=0, poll=lambda: 0)

        with tempfile.TemporaryDirectory() as tmp, \
                patch.object(sw.ctypes, "windll", kernel, create=True), \
                patch.object(sw, "reserve_power", return_value=False), \
                patch.object(sw, "sleep_seconds", side_effect=[0, 6, 6, 6]), \
                patch.object(sw.subprocess, "Popen", side_effect=launch), \
                patch.object(sw, "summarize", side_effect=lambda _: {"status": "pass"}):
            folder = Path(tmp) / "out"
            exe = Path(__file__)
            result = sw.run(exe, hashlib.sha256(exe.read_bytes()).hexdigest(), folder)
            self.assertEqual(result, 0)
            self.assertEqual(logs, ["attempt-1.jsonl", "attempt-2.jsonl"])
            self.assertEqual(json.loads((folder / "interrupted-1.json").read_text())["reason"],
                             "sleep detected")
            self.assertEqual(kernel.kernel32.SetThreadExecutionState.call_args.args, (0x80000000,))

    def test_battery_reserve(self):
        for power, level, expected in [(False, 25, True), (False, 50, False), (True, 15, False)]:
            with patch.object(sw.psutil, "sensors_battery",
                              return_value=Mock(power_plugged=power, percent=level)):
                self.assertEqual(sw.reserve_power(), expected)
