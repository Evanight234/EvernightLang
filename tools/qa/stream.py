"""Binary transfer, HEAD, zero-length files, and overlapping clients."""
import hashlib
import sys
import urllib.error
import urllib.request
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


with fixture(Path(sys.argv[1]).resolve(), load=True, expose_dist=True) as (url, dist):
    # The worker must not cache handles or bytes across requests.
    with urllib.request.urlopen(url + "/fixture.txt", timeout=10) as res:
        assert res.read() == b"x"*65536
    file = dist / "fixture.txt"
    file.write_bytes(b"revision")
    with urllib.request.urlopen(url + "/fixture.txt", timeout=10) as res:
        assert res.read() == b"revision"
    file.unlink()
    if sys.platform != "win32":
        # A replaced symlink must not escape the static root.
        outside = dist.parent / "private.txt"
        outside.write_bytes(b"private")
        file.symlink_to(outside)
        try:
            urllib.request.urlopen(url + "/fixture.txt", timeout=10)
        except urllib.error.HTTPError as e:
            assert e.code == 403, e.code
            e.close()
        else:
            raise AssertionError("outside file was served")
    transfer(url, "HEAD")
    transfer(url, empty=True)
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(transfer, [url]*4))
    print("OK HEAD, CORS, empty, 4 x", length, "bytes")
