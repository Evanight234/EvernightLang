"""Usage: python -B tools/qa/banding_statis.py OLD_EXE NEW_EXE (requires psutil)."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
import psutil
import sys
import time
from http.client import HTTPConnection
from urllib.parse import urlsplit
from catatan import fixture
from http_beban import measure


def download(url):
    c = HTTPConnection("127.0.0.1", urlsplit(url).port, timeout=10)
    try:
        c.request("GET", "/large.bin")
        r = c.getresponse()
        assert r.status == 200
        size = 0
        while block := r.read(65536):
            size += len(block)
        assert size == 256 * 65539
    finally:
        c.close()


paths = [Path(p).resolve() for p in sys.argv[1:]]
assert len(paths) == 2
for i in [0, 1, 1, 0, 0, 1]:
    with fixture(paths[i], load=True) as url:
        proc, = [p for p in psutil.Process().children() if Path(p.exe()) == paths[i]]
        print("candidate" if i else "baseline", proc.pid, flush=True)
        assert measure(url, "/fixture.txt", 32, 1024)
        peak = 0
        with ThreadPoolExecutor(4) as pool:
            futures = [pool.submit(download, url) for _ in range(4)]
            while not all(f.done() for f in futures):
                info = proc.memory_info()
                peak = max(peak, getattr(info, "private", info.rss))
                time.sleep(.002)
            for f in futures:
                f.result()
        print("sampled peak MiB (private on Windows, RSS elsewhere)", round(peak / 2**20, 2), flush=True)
