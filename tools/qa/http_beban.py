"""Local isolated release probe. No external host argument."""
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from math import ceil
from pathlib import Path
from time import perf_counter
from urllib.parse import urlsplit
import json
import sys

from catatan import fixture


def measure(url, path, clients, count):
    target = urlsplit(url)

    def request(i):
        start = perf_counter()
        conn = HTTPConnection("127.0.0.1", target.port, timeout=5)
        try:
            conn.request("GET", path)
            resp = conn.getresponse()
            data = resp.read()
            ok = (data == b"x" * 65536 if path.endswith(".txt")
                  else json.loads(data) == {"data": "x" * 1013})
            return ("ok" if ok and resp.status == 200 else "invalid",
                    (perf_counter()-start)*1000)
        except (OSError, ValueError) as exc:
            return type(exc).__name__, 0
        finally:
            conn.close()

    with ThreadPoolExecutor(clients) as pool:
        rows = list(pool.map(request, range(count)))
    ms = sorted(t for status, t in rows if status == "ok")
    def p(q):
        return round(ms[ceil(q*len(ms))-1], 2) if ms else None
    print(path, clients, len(ms), "errors", count-len(ms), "p95", p(.95), "p99", p(.99), flush=True)
    return len(ms) == count and not (clients == 32 and path == "/qa" and p(.95) >= 100)


def main():
    with fixture(Path(sys.argv[1]).resolve(), load=True) as url:
        results = [measure(url, path, c, 512) for path in ["/qa", "/fixture.txt"]
                   for c in [1, 8, 32, 64]]
        if not all(results):
            raise SystemExit("Performance gate failed")


if __name__ == "__main__":
    main()
