"""Exercise sequential HTTP keep-alive, close framing and socket rotation."""
import http.client
import json
import select
from pathlib import Path
import sys
import time
from catatan import fixture


def stale(sock, last_started, now):
    # Server idle budget is 250 ms. Reserve time for client scheduling.
    return now - last_started >= .100 or bool(select.select([sock], [], [], 0)[0])


class ProbeConnection(http.client.HTTPConnection):
    """Only for the soak probe's single-write, bodyless GET."""

    def get_sample(self, transport, previous):
        self.retired = False
        self.fresh = self.sock is None
        self.previous = previous
        self.send_age_ms = None
        self.stage = "connect" if self.fresh else "send"
        self.request("GET", "/qa", headers={"Connection": transport})

    def send(self, data):
        # Recheck after header preparation. Never replay a partially sent request.
        if self.previous is not None and self.sock is not None:
            now = time.monotonic()
            self.send_age_ms = round((now - self.previous) * 1000)
            if stale(self.sock, self.previous, now):
                # HTTPConnection.close() would also reset the in-flight HTTP state.
                self.sock.close()
                self.sock = None
                self.retired = self.fresh = True
        self.previous = None
        if self.sock is None:
            self.stage = "connect"
            self.connect()
        self.stage = "send"
        super().send(data)


def renew_idle(conn, last_started, now):
    """Retire an aging or already closed socket before sending, never retry."""
    sock = conn.sock
    if sock is None:
        return False
    # Conservative age from request start: the server may already have
    # finished while the client was descheduled before reading the response.
    if stale(sock, last_started, now):
        conn.close()
        return True
    return False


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
        assert renew_idle(conn, time.monotonic(), time.monotonic())
        started = time.monotonic()
        assert get(conn, "keep-alive") == "keep-alive"
        time.sleep(.32)
        assert renew_idle(conn, started, time.monotonic())
        assert get(conn, "close") == "close"
    finally:
        conn.close()


if __name__ == "__main__":
    with fixture(Path(sys.argv[1]).resolve(), load=True) as url:
        test(url)
    print("OK: reused, capped, explicit close, framing, idle")
