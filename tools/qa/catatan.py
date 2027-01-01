"""Run against an isolated copy; never bind a fixed port or touch the user's notes."""
from contextlib import contextmanager
from pathlib import Path
import gzip
import json
import urllib.error
import urllib.request
import hashlib
import shutil
import subprocess
import sys
import tempfile
import time


@contextmanager
def fixture(exe, load=False, database=None, *, expose_dist=False):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        app = root / "app"
        shutil.copytree("examples/web/fullstack_app", app, ignore=shutil.ignore_patterns("dist"))
        manifests = []
        for folder in ["first", "dist"]:
            out = app / folder
            before = time.monotonic()
            subprocess.run([exe, "build", "web", app, "-o", out], check=True)
            manifest = {p.relative_to(out).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
                        for p in out.rglob("*") if p.is_file()}
            print(folder, manifest, "seconds", time.monotonic() - before,
                  "html.gz", len(gzip.compress((out / "index.html").read_bytes())))
            manifests.append(manifest)
        assert manifests[0] == manifests[1] and "index.html" in manifests[0]
        server = (app / "server.eve").read_text(encoding="utf8")
        assert server.count("app.jalankan()") == 1
        server = server.replace("app.jalankan()", """app.jalankan(0, "127.0.0.1", {
            "senyap": benar,
            "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
        })""")
        if load:
            (app / "dist" / "large.bin").write_bytes(bytes(range(256)) * 65539)
            (app / "dist" / "zero.txt").touch()
            (app / "dist" / "fixture.txt").write_bytes(b"x" * 65536)
            route = 'app.dapatkan("/qa", fungsi() { kembali { "data": "' + "x" * 1013 + '" } })'
            server = server.replace('app.jalankan(0,', route + chr(10) + 'app.jalankan(0,')
        (app / "qa.eve").write_text(server, encoding="utf8")
        command = [exe, "qa.eve"]
        db = app / "catatan.sqlite3"
        if database is not None:
            if database.exists():
                shutil.copyfile(database, db)
            command.extend(["--", "--sqlite"])
        proc = subprocess.Popen(command, cwd=app)
        try:
            for _ in range(200):
                if proc.poll() is not None:
                    raise RuntimeError("Server stopped")
                ready = app / "port.txt"
                if ready.exists() and ready.read_text().strip().isdigit():
                    address = "http://127.0.0.1:" + ready.read_text().strip()
                    yield (address, app / "dist") if expose_dist else address
                    return
                time.sleep(.05)
            raise TimeoutError("Server did not become ready")
        finally:
            proc.terminate()
            proc.wait(timeout=10)
            if database is not None and db.exists():
                shutil.copyfile(db, database)


@contextmanager
def inference(exe, url):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        src = Path("examples/web/fullstack_app")
        shutil.copyfile(src / "latih.eve", root / "latih.eve")
        script = (src / "inferensi.eve").read_text(encoding="utf8")
        script = script.replace("http://127.0.0.1:8080", url)
        script = script.replace('app.jalankan(8081, "127.0.0.1")', """
    app.jalankan(0, "127.0.0.1", {
        "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
    })""")
        (root / "inferensi.eve").write_text(script, encoding="utf8")
        subprocess.run([exe, "latih.eve"], cwd=root, check=True, timeout=10)
        cli = json.loads(subprocess.check_output([exe, "inferensi.eve", "--", "--uji"], cwd=root, timeout=10))
        assert cli == {"versi":"catatan-knn-1","label":"Tugas","aksi":1,"referensi":0}
        matrix = json.loads(subprocess.check_output(
            [exe, "inferensi.eve", "--", "--uji-semua"], cwd=root, timeout=10))
        assert len(matrix) == 9 and matrix[3] == cli
        proc = subprocess.Popen([exe, "inferensi.eve"], cwd=root, stdout=subprocess.DEVNULL)
        try:
            for _ in range(200):
                if proc.poll() is not None:
                    raise RuntimeError("Inference stopped early")
                ready = root / "port.txt"
                if ready.exists() and ready.read_text().strip().isdigit():
                    base = "http://127.0.0.1:" + ready.read_text().strip()
                    for index, expected in enumerate(matrix):
                        a, b = divmod(index, 3)
                        assert expected["versi"] == cli["versi"]
                        assert expected["label"] in ("Tugas", "Referensi")
                        assert (expected["aksi"], expected["referensi"]) == (a, b)
                        with urllib.request.urlopen(f"{base}/prediksi/{a}/{b}", timeout=5) as r:
                            assert json.load(r) == expected
                    for features in ("3/0", "0/-1", "1/1.5", "kata/2"):
                        try:
                            with urllib.request.urlopen(base + "/prediksi/" + features, timeout=5):
                                raise AssertionError("Invalid features accepted: " + features)
                        except urllib.error.HTTPError as err:
                            with err:
                                assert err.code == 400 and "galat" in json.load(err)
                    yield base
                    return
                time.sleep(.05)
            raise TimeoutError("Inference startup")
        finally:
            proc.terminate()
            proc.wait(timeout=10)


def test_browser(engine, url, exe):
    from playwright.sync_api import expect
    browser = engine.launch()
    try:
        page = browser.new_page()
        errors = []
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.goto(url)
        cards = page.locator(".kartu-catatan")
        expect(cards).to_have_count(2)
        field = page.get_by_role("textbox", name="Isi catatan")
        page.keyboard.press("Tab")
        expect(field).to_be_focused()
        field.fill("x" * 1001)
        field.press("Enter")
        expect(page.get_by_role("status")).to_contain_text("belum tersimpan")
        expect(field).to_have_value("x" * 1001)
        note = "Kirim Bulan 🌙 & <b>teks</b>"
        field.fill(note)
        field.press("Enter")
        expect(cards).to_have_count(3)
        expect(cards.last).to_contain_text(note)
        expect(field).to_be_focused()
        for _ in range(100):
            page.goto(url + "/api/catatan", wait_until="domcontentloaded")
            page.go_back(wait_until="domcontentloaded")
            expect(cards).to_have_count(3)
            expect(cards.last).to_contain_text(note)
        with inference(exe, url) as endpoint:
            page.route("http://127.0.0.1:8081/prediksi/**",
                       lambda route: route.continue_(url=route.request.url.replace("http://127.0.0.1:8081", endpoint)))
            suggest = cards.last.get_by_role("button", name="Saran lokal")
            suggest.press("Enter")
            expect(cards.last).to_contain_text("Tugas · catatan-knn-1")
        # A successful HTTP response is not necessarily a compatible prediction.
        pattern = "http://127.0.0.1:8081/prediksi/**"
        for patch in ({"versi": "catatan-knn-2"}, {"aksi": 0}, {"referensi": 1},
                      {"label": "Asing"}):
            invalid = {"versi": "catatan-knn-1", "aksi": 1, "referensi": 0,
                       "label": "Tugas", **patch}
            def mismatch(route):
                route.fulfill(json=invalid, headers={"Access-Control-Allow-Origin": url})
            page.route(pattern, mismatch, times=1)
            with page.expect_response(lambda r: r.url.endswith("/prediksi/1/0") and r.ok):
                suggest.press("Enter")
            expect(cards.last).to_contain_text("Saran tidak tersedia")
        suggest.press("Enter")
        expect(cards.last).to_contain_text("Saran tidak tersedia")
        cards.last.get_by_role("button", name="Hapus").press("Enter")
        expect(cards).to_have_count(2)
        page.reload()
        expect(cards).to_have_count(2)
        assert not errors, errors
        print(engine.name, "OK")
    finally:
        browser.close()


if __name__ == "__main__":
    from playwright.sync_api import sync_playwright
    with fixture(Path(sys.argv[1]).resolve()) as url, sync_playwright() as pw:
        for engine in [pw.chromium, pw.firefox]:
            test_browser(engine, url, Path(sys.argv[1]).resolve())
