"""Run from repo root: python -B tools/qa/load_local.py path/to/evernight"""
from pathlib import Path
import subprocess
import sys
import tempfile
from urllib.parse import urlsplit
from catatan import fixture

with tempfile.TemporaryDirectory() as tmp:
    runner = Path(tmp) / ("probe.exe" if sys.platform == "win32" else "probe")
    subprocess.run(["rustc", "--edition=2021", "-O", str(Path(__file__).with_suffix(".rs")),
                    "-o", runner], check=True)
    status = 0
    for arg in sys.argv[1:]:
        exe = Path(arg).resolve()
        with fixture(exe, load=True) as url:
            print(exe.name, flush=True)
            r = subprocess.run([runner, str(urlsplit(url).port)], timeout=240)
            status |= r.returncode
    sys.exit(status)
