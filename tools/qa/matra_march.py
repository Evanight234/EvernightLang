"""Independent score oracle across five fresh CLI / notebook processes."""
import http.client
import json
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

SOURCE = """impor "matra" sebagai mt
variabel X = mt.larik([[0,3],[1,100],[0,0],[2,2]])
variabel y = [1,1,0,1]
variabel m = mt.model.knn(1,"euclidean")
variabel sk = mt.pra.Standarisasi()
variabel p = mt.alur.PipaKerja([["skala",sk],["model",m]])
cetak(mt.latih.cross_val_score(p,X,y,2))
"""
EXE = Path(sys.argv[1]).resolve()


def kernel(tmp):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    p = subprocess.Popen([EXE, "march", "tes.emlbn", "--port", str(port), "--tanpa-browser"],
                         cwd=tmp, stdout=subprocess.DEVNULL)
    try:
        for _ in range(80):
            if p.poll() is not None:
                raise RuntimeError("Kernel stopped")
            conn = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
            try:
                conn.connect()
                break
            except ConnectionRefusedError:
                time.sleep(.05)
        else:
            raise TimeoutError("Kernel not ready")
        conn.request("POST", "/api/sel/jalankan", json.dumps({"id": "qa", "kode": SOURCE}),
                     {"Origin": f"http://127.0.0.1:{port}", "Content-Type": "application/json"})
        response = conn.getresponse()
        data = json.loads(response.read())
        conn.close()
        assert response.status == 200 and data["keluaran"]["tipe"] == "teks", data
        return json.loads(data["keluaran"]["konten"].strip())
    finally:
        p.terminate()
        p.wait(timeout=8)


for i in range(5):
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "tes.eve"
        src.write_text(SOURCE, encoding="utf8")
        cli = json.loads(subprocess.check_output([EXE, src], cwd=tmp, timeout=10))
        march = kernel(tmp)
        assert cli == march == [1, 0.5], (cli, march)
        print(i + 1, cli, march)
