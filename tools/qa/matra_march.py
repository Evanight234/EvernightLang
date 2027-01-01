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


def kernel(tmp, source=SOURCE):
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
        conn.request("POST", "/api/sel/jalankan", json.dumps({"id": "qa", "kode": source}),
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

# Train once, save to disk, reload both in a second process and in March.
train = """impor "matra" sebagai mt
variabel p = mt.alur.PipaKerja([["skala",mt.pra.Standarisasi()],["model",mt.model.KNNKlasifikasi(1)]])
p.latih(mt.larik([[0,0],[1,1],[2,2]]),[0,1,1])
tulis_file("pipa.txt", mt.alur.ekspor(p))
"""
restore = """impor "matra" sebagai mt
variabel p = mt.alur.impor_bundel(baca_file("pipa.txt"))
"""
predict = """
variabel x = p.prediksi(mt.larik([[0,0],[2,2]]))
cetak([x[0],x[1]])
"""
with tempfile.TemporaryDirectory() as tmp:
    results = []
    for i, script in enumerate([train, restore]):
        src = Path(tmp) / f"pipa{i}.eve"
        src.write_text(script + predict, encoding="utf8")
        results.append(json.loads(subprocess.check_output([EXE, src], cwd=tmp, timeout=10)))
    results.append(kernel(tmp, restore + predict))
    assert results == [[0, 1]] * 3, results
    print("trained, fresh CLI, fresh March:", results)
