"""Exercise sequential HTTP keep-alive, close framing and socket rotation."""
import http.client
import json
from pathlib import Path
import sys
import time
from catatan import fixture


def test(url):
    def get(conn, mode, extra=None):
        headers = {"Connection": mode, **(extra or {})}
        conn.request("GET", "/qa", headers=headers)
        response = conn.getresponse()
        assert response.status == 200
        assert json.loads(response.read()) == {"data": "x" * 1013}
        return response.getheader("Connection")

    conn = http.client.HTTPConnection(url.split("//")[1], timeout=4)
    try:
        conn.connect()
        original = conn.sock
        for _ in range(255):
            assert get(conn, "keep-alive") == "keep-alive"
            assert conn.sock is original
        assert get(conn, "keep-alive") == "close"
        assert conn.sock is None
        assert get(conn, "close") == "close"
        assert get(conn, "keep-alive", {"Content-Length": "0"}) == "close"
        assert get(conn, "keep-alive") == "keep-alive"
        time.sleep(.6)
        assert conn.sock.recv(1) == b""
    finally:
        conn.close()


if __name__ == "__main__":
    with fixture(Path(sys.argv[1]).resolve(), load=True) as url:
        test(url)
    print("OK: reused, capped, explicit close, framing, idle")
