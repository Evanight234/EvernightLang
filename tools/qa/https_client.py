"""Linux/OpenSSL: real Evernight HTTPS with disposable loopback certificates."""
from http.server import BaseHTTPRequestHandler, HTTPServer
import os
from pathlib import Path
import ssl
import subprocess
import sys
import tempfile
import threading


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/ok":
            self.send_response(200)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")
        else:
            self.send_response(302)
            location = "http://127.0.0.1:1/" if self.path == "/downgrade" else "/ok"
            self.send_header("Location", location)
            self.send_header("Content-Length", "0")
            self.end_headers()


def check(exe, folder, valid):
    cert = folder / "cert.pem"
    key = folder / "key.pem"
    address = "127.0.0.1" if valid else "127.0.0.2"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                    "-days", "1", "-subj", "/CN=local.test",
                    "-addext", f"subjectAltName=IP:{address}",
                    "-keyout", key, "-out", cert], check=True)
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(cert, key)
    with HTTPServer(("127.0.0.1", 0), Handler) as server:
        server.socket = tls.wrap_socket(server.socket, server_side=True)
        origin = f"https://127.0.0.1:{server.server_port}"
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            def request(path, trusted, expected):
                env = os.environ.copy()
                if trusted:
                    env["SSL_CERT_FILE"] = str(cert)
                else:
                    env.pop("SSL_CERT_FILE", None)
                code = f"""impor "web"
coba {{
    variabel hasil = web.ambil_url("{origin}{path}")
    cetak(hasil.isi)
}} tangkap(err) {{
    cetak(err)
}}
"""
                (folder / "probe.eve").write_text(code, encoding="utf8")
                result = subprocess.run([exe, "probe.eve"], cwd=folder, capture_output=True,
                                        text=True, timeout=15, check=True, env=env)
                if expected == "ok":
                    assert result.stdout.strip() == "ok", result
                else:
                    assert expected in result.stdout, result

            if valid:
                request("/redirect", True, "ok")
                request("/ok", False, "Sambungan https:// gagal")
                request("/downgrade", True, "Pengalihan HTTPS ke HTTP ditolak")
            else:
                request("/ok", True, "Sambungan https:// gagal")
        finally:
            server.shutdown()
            thread.join(timeout=5)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        for valid in [True, False]:
            check(Path(sys.argv[1]).resolve(strict=True), Path(tmp), valid)
