"""Verify stale socket rotation and no replay on send errors."""
import unittest
from unittest.mock import Mock, patch
from session import ProbeConnection


class ProbeTests(unittest.TestCase):
    def test_age_at_write(self):
        for age, replace in [(0.040, False), (0.118, True), (0.355, True)]:
            conn = ProbeConnection("localhost")
            old, new = Mock(), Mock()
            conn.sock = old
            conn.connect = lambda: setattr(conn, "sock", new)
            with patch("session.time.monotonic", return_value=age), patch(
                    "session.select.select", return_value=([], [], [])):
                conn.get_sample("keep-alive", 0.0)
            self.assertEqual(conn.retired, replace)
            self.assertEqual(old.sendall.call_count, int(not replace))
            self.assertEqual(new.sendall.call_count, int(replace))
            conn.close()

    def test_readable_socket_rotates_even_below_age_limit(self):
        conn = ProbeConnection("localhost")
        old, new = Mock(), Mock()
        conn.sock = old
        conn.connect = lambda: setattr(conn, "sock", new)
        with patch("session.time.monotonic", return_value=0.010), patch(
                "session.select.select", return_value=([old], [], [])):
            conn.get_sample("keep-alive", 0.0)
        self.assertTrue(conn.retired)
        old.close.assert_called_once()
        old.sendall.assert_not_called()
        new.sendall.assert_called_once()
        conn.close()

    def test_failed_send_is_not_replayed(self):
        conn = ProbeConnection("localhost")
        old = conn.sock = Mock()
        old.sendall.side_effect = ConnectionAbortedError()
        conn.connect = Mock()
        with self.assertRaises(ConnectionAbortedError):
            conn.get_sample("keep-alive", None)
        old.sendall.assert_called_once()
        conn.connect.assert_not_called()
        conn.close()
