from catatan import fixture
from http.client import HTTPConnection
from pathlib import Path
import sys
import json
import sqlite3
import subprocess
import tempfile


def api(method="GET", suffix="", text=None, status=200, origin=None):
    c = HTTPConnection(url.split("//")[1], timeout=6)
    body = json.dumps({"isi": text}) if text is not None else None
    headers = {"Content-Type": "application/json"}
    if origin:
        headers["Origin"] = origin
    c.request(method, "/api/catatan" + suffix, body, headers)
    r = c.getresponse()
    result = json.loads(r.read())
    c.close()
    assert r.status == status, (method, r.status, result)
    return result


exe = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    db = Path(tmp) / "live.sqlite3"
    backup = db.with_name("backup.sqlite3")
    with fixture(exe, database=db) as url:
        api("POST", text=123, status=400)
        api("POST", text="no", origin="https://example.org", status=403)
        assert api("POST", text="A", status=201)["id"] == 3
        assert api("PUT", "/3", "B")["isi"] == "B"
    src = sqlite3.connect(db)
    dst = sqlite3.connect(backup)
    assert src.execute("PRAGMA user_version").fetchone() == (1,)
    src.backup(dst)
    dst.close()
    src.close()
    with fixture(exe, database=db) as url:
        assert api()["data"][-1]["isi"] == "B"
        api("DELETE", "/3")
    with fixture(exe, database=db) as url:
        assert api()["jumlah"] == 2
    with fixture(exe, database=backup) as url:
        assert api()["data"][-1]["isi"] == "B"
    source = db.with_name("test.eve")
    def run(code):
        source.write_text('impor "sqlite" sebagai db\n' + code, encoding="utf8")
        return subprocess.run([exe,source],cwd=tmp,capture_output=True,timeout=10)
    assert run('cetak(db.daftar("live.sqlite3","other"))').stdout.strip() == b"{}"
    for i in range(3):
        rows = json.dumps([[str(k), "teks"] for k in range(i*100,i*100+100)])
        r = run('db.transaksi("live.sqlite3","other",' + rows + ')')
        assert (r.returncode == 0) == (i < 2), r.stderr
    with sqlite3.connect(db) as con:
        assert con.execute("SELECT count(*) FROM eve_kv WHERE owner=?", ("other",)).fetchone() == (200,)
    con.close()
    print("OK CRUD / restart / backup / restore / isolation / rollback")
