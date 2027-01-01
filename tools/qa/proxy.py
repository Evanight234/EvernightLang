"""Local Linux CI smoke test: ephemeral certificate and actual Evernight server."""
from pathlib import Path
import socket
import subprocess as sp
import sys
import tempfile
import time

from catatan import fixture


def check(exe):
    with tempfile.TemporaryDirectory() as folder, fixture(exe, load=True) as upstream:
        root = Path(folder)
        (root / "logs").mkdir()
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        sp.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-days", "1", "-subj", "/CN=api.example.org",
                "-addext", "subjectAltName=DNS:api.example.org",
                "-keyout", "privkey.pem", "-out", "fullchain.pem"],
               cwd=root, check=True)
        template = Path("deploy/proxy/evernight.conf").read_text()
        site = (template.replace("/etc/nginx/evernight/", folder + "/")
                .replace("http://127.0.0.1:8080", upstream)
                .replace("listen 443 ", f"listen 127.0.0.1:{port} "))
        config = "daemon off; pid pid; events {} http { access_log off; "
        for kind in ("client_body", "proxy", "fastcgi", "scgi", "uwsgi"):
            config += f"{kind}_temp_path {folder}/{kind}; "
        (root / "nginx.conf").write_text(config + site + "\n}")
        cmd = ["/usr/sbin/nginx", "-p", folder + "/", "-c", str(root / "nginx.conf")]
        sp.run(cmd + ["-t"], check=True)
        proc = sp.Popen(cmd)
        try:
            def get(name, trusted=True):
                args = ["curl", "--noproxy", "*", "-fsS", "--max-time", "4",
                        "--resolve", f"{name}:{port}:127.0.0.1"]
                if trusted:
                    args.extend(["--cacert", str(root / "fullchain.pem")])
                return sp.run(args + [f"https://{name}:{port}/qa"], capture_output=True)

            for _ in range(40):
                result = get("api.example.org")
                if result.returncode != 7:
                    break
                time.sleep(.05)
            assert result.returncode == 0 and b"x"*1013 in result.stdout, result.stderr
            assert get("wrong.example.org").returncode in (35, 60)
            assert get("api.example.org", trusted=False).returncode == 60
        finally:
            proc.terminate()
            proc.wait(timeout=10)


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(strict=True))
