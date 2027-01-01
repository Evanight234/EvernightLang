from catatan import fixture
from http.client import HTTPConnection
from pathlib import Path
import os
import secrets
import sys
from unittest.mock import patch
import json
import sqlite3
import subprocess
import tempfile


def api(method="GET", suffix="", text=None, status=200, origin=None, token=None):
    c = HTTPConnection(url.split("//")[1], timeout=6)
    body = json.dumps({"isi": text}) if text is not None else None
    headers = {"Content-Type": "application/json"}
    if token is not None:
        headers["Authorization"] = "Bearer " + token
    if origin:
        headers["Origin"] = origin
    c.request(method, "/api/catatan" + suffix, body, headers)
    r = c.getresponse()
    result = json.loads(r.read())
    c.close()
    assert r.status == status, (method, r.status, result)
    return result


exe = Path(sys.argv[1]).resolve()
os.environ.pop("EVN_CATATAN_USERS", None)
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

    alice, bob = secrets.token_hex(32), secrets.token_hex(32)
    users = {"alice":alice, "bob":bob}
    with patch.dict(os.environ, {"EVN_CATATAN_USERS": json.dumps(users)}):
        with fixture(exe, database=db) as url:
            for method, suffix in [("GET",""), ("POST",""), ("PUT","/1"), ("DELETE","/1")]:
                api(method, suffix, status=401)
                api(method, suffix, status=401, token=secrets.token_hex(32))
            assert api(token=alice)["jumlah"] == 0
            assert api("POST", text="Alice", status=201, token=alice)["id"] == 1
            assert api(token=bob)["jumlah"] == 0
            api("PUT", "/1", "replace", status=404, token=bob)
            api("DELETE", "/1", status=404, token=bob)
            assert api("POST", text="Bob", status=201, token=bob)["id"] == 1
            api("PUT", "/1", "Bob edited", token=bob)
        with fixture(exe, database=db) as url:
            assert api(token=alice)["data"] == [{"id":1, "isi":"Alice"}]
            assert api(token=bob)["data"] == [{"id":1, "isi":"Bob edited"}]
            api("DELETE", "/1", token=bob)
            assert api(token=alice)["jumlah"] == 1
    with fixture(exe, database=db) as url:
        assert api()["jumlah"] == 2
    rotated = secrets.token_hex(32)
    with patch.dict(os.environ, {"EVN_CATATAN_USERS": json.dumps({"alice": rotated})}):
        with fixture(exe, database=db) as url:
            api(status=401, token=alice)
            api(status=401, token=bob)
            assert api(token=rotated)["data"] == [{"id":1, "isi":"Alice"}]

    source.write_bytes(Path("examples/web/fullstack_app/server.eve").read_bytes())
    for config in ["", "{}", "bad-json", json.dumps({"alice": "short"}),
                   json.dumps({"alice": alice, "bob": alice})]:
        result = subprocess.run([exe,source,"--","--multi"], cwd=tmp, timeout=10,
                                env={**os.environ, "EVN_CATATAN_USERS":config}, capture_output=True)
        assert result.returncode != 0
        assert alice.encode() not in result.stdout + result.stderr
    print("OK authenticated isolation / overlapping IDs / restart / key rotation / fail closed")
