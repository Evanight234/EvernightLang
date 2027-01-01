"""Binary transfer, HEAD, zero-length files, and overlapping clients."""
import hashlib
import sys
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from pathlib import Path
from catatan import fixture

length = 256 * 65539
expected = hashlib.sha256(bytes(range(256)) * 65539).digest()


def transfer(url, method="GET", empty=False):
    c = HTTPConnection(url.split("//")[1], timeout=12)
    try:
        c.request(method, "/zero.txt" if empty else "/large.bin")
        r = c.getresponse()
        assert r.status == 200, r.status
        assert r.getheader("Access-Control-Allow-Origin") == "*"
        assert r.getheaders().count(("Content-Length", str(0 if empty else length))) == 1
        digest = hashlib.sha256()
        count = 0
        while block := r.read(65536):
            count += len(block)
            digest.update(block)
        if method == "HEAD" or empty:
            assert count == 0
        else:
            assert count == length and digest.digest() == expected
    finally:
        c.close()


with fixture(Path(sys.argv[1]).resolve(), load=True) as url:
    transfer(url, "HEAD")
    transfer(url, empty=True)
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(transfer, [url]*4))
    print("OK HEAD, CORS, empty, 4 x", length, "bytes")
