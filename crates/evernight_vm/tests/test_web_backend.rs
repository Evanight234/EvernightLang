mod common;

use common::eksekusi_dir;
use evernight_core::{Lexer, Parser};
use evernight_vm::web::http::{baca_permintaan_http, DEFAULT_MAX_BODY_BYTES};
use evernight_vm::{Compiler, Value, Vm};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::{Duration, Instant};

static TEST_SEQ: AtomicUsize = AtomicUsize::new(1);

struct TempSandbox {
    path: PathBuf,
}

impl TempSandbox {
    fn new(label: &str) -> Self {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "evernight_web_test_{}_{}_{}",
            label,
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn compile_and_run_capture(
    sumber: &str,
    dir: Option<&Path>,
) -> (Result<Value, String>, Vec<String>) {
    let tokens = Lexer::new(sumber)
        .scan_tokens()
        .map_err(|e| e.to_string())
        .unwrap();
    let ast = Parser::new(tokens).parse().unwrap();
    let mut compiler = Compiler::new();
    compiler.compile_checked(&ast).unwrap();
    let mut vm = match dir {
        Some(d) => Vm::with_dir(d.to_path_buf()),
        None => Vm::new(),
    };
    vm.set_capture_output(true);
    let res = vm.run(compiler.chunk).map_err(|e| e.to_string());
    let out = vm.take_captured_output();
    (res, out)
}

fn jalankan_uji_teks(sumber: &str) {
    let (res, _) = compile_and_run_capture(sumber, None);
    match res {
        Ok(Value::Teks(s)) => assert_eq!(s, "OK", "hasil bukan OK: {}", s),
        Ok(other) => panic!("harapan 'OK', dapat {:?}", other),
        Err(e) => panic!("eksekusi gagal: {}", e),
    }
}

fn jalankan_uji_teks_dir(dir: &Path, sumber: &str) {
    match eksekusi_dir(dir, sumber) {
        Ok(Value::Teks(s)) => assert_eq!(s, "OK", "hasil bukan OK: {}", s),
        Ok(other) => panic!("harapan 'OK', dapat {:?}", other),
        Err(e) => panic!("eksekusi_dir gagal: {}", e),
    }
}

fn tunggu_port(port_file: &Path) -> u16 {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok(txt) = fs::read_to_string(port_file) {
            if let Ok(p) = txt.trim().parse::<u16>() {
                if p > 0 {
                    return p;
                }
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("Timeout menunggu berkas port '{}'", port_file.display());
}

#[test]
fn http_chunked_request_body_decode() {
    let raw = b"POST /unggah HTTP/1.1\r\nHost: localhost\r\nTransfer-Encoding: chunked\r\n\r\n5\r\nHalo \r\n5\r\nDunia\r\n0\r\n\r\n";
    let mut cursor = Cursor::new(&raw[..]);
    let req = baca_permintaan_http(&mut cursor, "127.0.0.1".to_string(), DEFAULT_MAX_BODY_BYTES)
        .expect("parse chunked gagal")
        .expect("harus menghasilkan request");
    assert_eq!(req.method, "POST");
    assert_eq!(req.path, "/unggah");
    assert_eq!(req.body, b"Halo Dunia");
}

#[test]
fn http_oversized_body_413() {
    let raw = b"POST /besar HTTP/1.1\r\nHost: localhost\r\nContent-Length: 100\r\n\r\nabc";
    let mut cursor = Cursor::new(&raw[..]);
    let err = baca_permintaan_http(&mut cursor, "127.0.0.1".to_string(), 32)
        .expect_err("seharusnya menolak payload > max_body");
    assert_eq!(err.status, 413);
}

#[test]
fn web_query_url_html_helpers() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel enc = web.encode_url("kopi susu & gula!")
        pastikan(enc == "kopi%20susu%20%26%20gula%21")
        variabel dec = web.decode_url("kopi+susu%20%26%20gula%21")
        pastikan(dec == "kopi susu & gula!")
        variabel q = web.urai_kueri("nama=Budi%20S&kota=Jogja&aktif=1")
        pastikan(q.nama == "Budi S")
        pastikan(q.kota == "Jogja")
        pastikan(q.aktif == "1")
        variabel h = web.escape_html("<script>alert('x')</script>")
        pastikan(h == "&lt;script&gt;alert(&#x27;x&#x27;)&lt;/script&gt;")
        kembali "OK"
    "#,
    );
}

#[test]
fn web_crlf_injection_blocked() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/hdr", fungsi(req, res) {
            coba {
                res.kepala("X-Test", "ok\r\nSet-Cookie: jahat=1")
                kembali "GAGAL_lolos_header"
            } tangkap(err) {
                pastikan("terlarang" dalam err)
            }
            coba {
                res.cookie("sesi", "abc\r\njahat=1")
                kembali "GAGAL_lolos_cookie"
            } tangkap(err) {
                pastikan("terlarang" dalam err)
            }
            coba {
                kembali web.alihkan("/tujuan\r\nEvil: 1")
            } tangkap(err) {
                pastikan("terlarang" dalam err)
            }
            kembali "AMAN"
        })

        variabel r = app.simulasikan("GET", "/hdr")
        pastikan(r.isi == "AMAN")
        kembali "OK"
    "#,
    );
}

#[test]
fn web_cookie_parsing_multiple_and_empty_body() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/cek", fungsi(req) {
            kembali {
                "a": req.cookie.sesi ?? "",
                "b": req.cookie.tema ?? "",
                "isi": req.isi,
            }
        })

        variabel r = app.simulasikan("GET", "/cek", {
            "kepala": {"Cookie": "sesi=xyz; tema=nusantara"}
        })
        pastikan(r.status == 200)
        pastikan(r.json().a == "xyz")
        pastikan(r.json().b == "nusantara")
        pastikan(r.json().isi == "")
        kembali "OK"
    "#,
    );
}

#[test]
fn router_methods_dual_en_id() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/en", fungsi(req) { kembali "en_get" })
        app.post("/en", fungsi(req) { kembali "en_post" })
        app.put("/en", fungsi(req) { kembali "en_put" })
        app.patch("/en", fungsi(req) { kembali "en_patch" })
        app.delete("/en", fungsi(req) { kembali "en_delete" })

        app.dapatkan("/id", fungsi(req) { kembali "id_get" })
        app.kirim("/id", fungsi(req) { kembali "id_post" })
        app.ubah("/id", fungsi(req) { kembali "id_put" })
        app.sunting("/id", fungsi(req) { kembali "id_patch" })
        app.hapus("/id", fungsi(req) { kembali "id_delete" })

        pastikan(app.simulasikan("GET", "/en").isi == "en_get")
        pastikan(app.simulasikan("POST", "/en").isi == "en_post")
        pastikan(app.simulasikan("PUT", "/en").isi == "en_put")
        pastikan(app.simulasikan("PATCH", "/en").isi == "en_patch")
        pastikan(app.simulasikan("DELETE", "/en").isi == "en_delete")

        pastikan(app.simulasikan("GET", "/id").isi == "id_get")
        pastikan(app.simulasikan("POST", "/id").isi == "id_post")
        pastikan(app.simulasikan("PUT", "/id").isi == "id_put")
        pastikan(app.simulasikan("PATCH", "/id").isi == "id_patch")
        pastikan(app.simulasikan("DELETE", "/id").isi == "id_delete")
        kembali "OK"
    "#,
    );
}

#[test]
fn router_param_percent_decode_and_wildcard() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/pengguna/:nama/berkas/*sisa", fungsi(req) {
            kembali {
                "nama": req.param.nama,
                "sisa": req.param.sisa,
                "unduh": req.kueri.unduh ?? "0",
            }
        })

        variabel r = app.simulasikan("GET", "/pengguna/Budi%20Santoso/berkas/docs/panduan/awal.txt?unduh=ya")
        pastikan(r.status == 200)
        variabel d = r.json()
        pastikan(d.nama == "Budi Santoso")
        pastikan(d.sisa == "docs/panduan/awal.txt")
        pastikan(d.unduh == "ya")
        kembali "OK"
    "#,
    );
}

#[test]
fn router_specificity_priority() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        # Sengaja daftarkan rute umum lebih dulu sebelum spesifik.
        app.get("/a/*sisa", fungsi(req) { kembali f"wild:{req.param.sisa}" })
        app.get("/users/:id", fungsi(req) { kembali f"param:{req.param.id}" })
        app.get("/users/baru", fungsi(req) { kembali "statis:baru" })
        app.get("/a/:b", fungsi(req) { kembali f"param_b:{req.param.b}" })

        pastikan(app.simulasikan("GET", "/users/baru").isi == "statis:baru")
        pastikan(app.simulasikan("GET", "/users/42").isi == "param:42")
        pastikan(app.simulasikan("GET", "/a/satu").isi == "param_b:satu")
        pastikan(app.simulasikan("GET", "/a/satu/dua").isi == "wild:satu/dua")
        kembali "OK"
    "#,
    );
}

#[test]
fn router_nested_grup_and_daftar_rute() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()
        variabel jejak = []

        fungsi mw1(req, res, berikutnya) {
            jejak.tambah("mw1")
            kembali berikutnya()
        }
        fungsi mw2(req, res, berikutnya) {
            jejak.tambah("mw2")
            kembali berikutnya()
        }

        variabel api = app.grup("/api", mw1)
        variabel v1 = api.grup("/v1", mw2)
        v1.get("/status", fungsi(req) {
            jejak.tambah("handler")
            kembali {"aktif": benar}
        })
        v1.post("/item", fungsi(req) { kembali "ok" })

        variabel r = app.simulasikan("GET", "/api/v1/status")
        pastikan(r.status == 200)
        pastikan(r.json().aktif == benar)
        pastikan(gabung(jejak, "|") == "mw1|mw2|handler")

        variabel rute = app.daftar_rute()
        pastikan(panjang(rute) == 2)
        pastikan(rute[0].jalur == "/api/v1/status")
        pastikan(rute[1].jalur == "/api/v1/item")
        kembali "OK"
    "#,
    );
}

#[test]
fn router_route_middleware_plus_grup() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()
        variabel jejak = []

        variabel api = app.grup("/api", fungsi(req, res, berikutnya) {
            jejak.tambah("grup")
            kembali berikutnya()
        })
        api.get("/khusus", fungsi(req, res, berikutnya) {
            jejak.tambah("rute_mw")
            kembali berikutnya()
        }, fungsi(req) {
            jejak.tambah("aksi")
            kembali "ok"
        })

        variabel r = app.simulasikan("GET", "/api/khusus")
        pastikan(r.status == 200)
        pastikan(gabung(jejak, "|") == "grup|rute_mw|aksi")
        kembali "OK"
    "#,
    );
}

#[test]
fn router_404_405_head_semua_rute() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/salam", fungsi(req) { kembali "Halo Dunia!" })
        app.semua("/semua", fungsi(req) { kembali req.metode })
        app.rute("POST", "/kustom", fungsi(req) { kembali "terkirim" })

        variabel r404 = app.simulasikan("GET", "/tidak_ada")
        pastikan(r404.status == 404)
        pastikan(r404.ok == salah)

        variabel r405 = app.simulasikan("POST", "/salam")
        pastikan(r405.status == 405)
        pastikan("GET" dalam (r405.ambil_kepala("allow") ?? ""))

        variabel r_head = app.simulasikan("HEAD", "/salam")
        pastikan(r_head.status == 200)
        pastikan(r_head.isi == "")
        pastikan(r_head.ambil_kepala("content-length") == "11")

        pastikan(app.simulasikan("DELETE", "/semua").isi == "DELETE")
        pastikan(app.simulasikan("POST", "/kustom").isi == "terkirim")

        app.saat_tidak_ditemukan(fungsi(req, res) {
            kembali res.status(404).json({"kosong": req.jalur})
        })
        variabel r404_kustom = app.simulasikan("GET", "/hilang")
        pastikan(r404_kustom.status == 404)
        pastikan(r404_kustom.json().kosong == "/hilang")
        kembali "OK"
    "#,
    );
}

#[test]
fn middleware_onion_order() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()
        variabel urutan = []

        app.gunakan(fungsi(req, res, berikutnya) {
            urutan.tambah("mw1:sebelum")
            variabel out = berikutnya()
            urutan.tambah("mw1:sesudah")
            kembali out
        })
        app.gunakan(fungsi(req, res, berikutnya) {
            urutan.tambah("mw2:sebelum")
            variabel out = berikutnya()
            urutan.tambah("mw2:sesudah")
            kembali out
        })
        app.get("/uji", fungsi(req) {
            urutan.tambah("handler")
            kembali "selesai"
        })

        variabel r = app.simulasikan("GET", "/uji")
        pastikan(r.isi == "selesai")
        pastikan(gabung(urutan, "|") == "mw1:sebelum|mw2:sebelum|handler|mw2:sesudah|mw1:sesudah")
        kembali "OK"
    "#,
    );
}

#[test]
fn middleware_short_circuit_401() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()
        variabel tercapai = salah

        app.gunakan(fungsi(req, res, berikutnya) {
            jika (req.ambil_kepala("authorization") ?? "") != "Bearer rahasia" {
                kembali res.status(401).json({"galat": "tidak diizinkan"})
            }
            kembali berikutnya()
        })
        app.get("/rahasia", fungsi(req) {
            tercapai = benar
            kembali "data aman"
        })

        variabel r1 = app.simulasikan("GET", "/rahasia")
        pastikan(r1.status == 401)
        pastikan(tercapai == salah)

        variabel r2 = app.simulasikan("GET", "/rahasia", {
            "kepala": {"Authorization": "Bearer rahasia"}
        })
        pastikan(r2.status == 200)
        pastikan(r2.isi == "data aman")
        pastikan(tercapai == benar)
        kembali "OK"
    "#,
    );
}

#[test]
fn middleware_konteks_dan_header_terjaga() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.gunakan(fungsi(req, res, berikutnya) {
            req.konteks.user = "Sari"
            res.kepala("X-Trace", "tr-99")
            res.cookie("jejak", "ok")
            kembali berikutnya()
        })

        # Mengembalikan respons baru via web.json harus tetap mewarisi X-Trace & cookie.
        app.get("/profil", fungsi(req) {
            kembali web.json({"user": req.konteks.user})
        })

        variabel r = app.simulasikan("GET", "/profil")
        pastikan(r.status == 200)
        pastikan(r.ambil_kepala("x-trace") == "tr-99")
        pastikan(r.cookie.jejak == "ok")
        pastikan(r.json().user == "Sari")
        kembali "OK"
    "#,
    );
}

#[test]
fn middleware_try_catch_reentrant_error() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.gunakan(fungsi(req, res, berikutnya) {
            coba {
                kembali berikutnya()
            } tangkap(err) {
                kembali res.status(422).json({"tertangkap": err})
            }
        })

        app.get("/rusak", fungsi(req) {
            lempar "data tidak sah"
        })

        variabel r = app.simulasikan("GET", "/rusak")
        pastikan(r.status == 422)
        pastikan("data tidak sah" dalam r.json().tertangkap)
        kembali "OK"
    "#,
    );
}

#[test]
fn middleware_cors_preflight_and_get() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()
        variabel dipanggil = salah

        app.gunakan(web.cors({"asal": "https://evernight.id", "kredensial": benar}))
        app.get("/data", fungsi(req) {
            dipanggil = benar
            kembali {"ok": benar}
        })

        variabel opt = app.simulasikan("OPTIONS", "/data")
        pastikan(opt.status == 204)
        pastikan(opt.ambil_kepala("access-control-allow-origin") == "https://evernight.id")
        pastikan(opt.ambil_kepala("access-control-allow-credentials") == "true")
        pastikan(dipanggil == salah)

        variabel get_r = app.simulasikan("GET", "/data")
        pastikan(get_r.status == 200)
        pastikan(get_r.ambil_kepala("access-control-allow-origin") == "https://evernight.id")
        pastikan(dipanggil == benar)
        kembali "OK"
    "#,
    );
}

#[test]
fn middleware_pencatat_capture() {
    let (res, out) = compile_and_run_capture(
        r#"
        impor "web"
        variabel app = web.aplikasi()
        app.gunakan(web.pencatat())
        app.get("/ping", fungsi(req) { kembali "pong" })
        variabel r = app.simulasikan("GET", "/ping")
        pastikan(r.isi == "pong")
        kembali "OK"
    "#,
        None,
    );
    assert_eq!(res.unwrap(), Value::Teks("OK".to_string()));
    assert!(
        out.iter().any(|b| b.contains("[web] GET /ping -> 200")),
        "log pencatat tidak ditemukan: {:?}",
        out
    );
}

#[test]
fn req_paket_b_destructuring_json_form_header() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.post("/json/:id", fungsi(req) {
            variabel { metode, jalur, param, kueri, konteks } = req
            konteks.cek = "ya"
            variabel body = req.json()
            variabel token = req.ambil_kepala("X-Token", "bawaan")
            kembali {
                "metode": metode,
                "jalur": jalur,
                "id": param.id,
                "v": kueri.v ?? "0",
                "nama": body.nama,
                "token": token,
                "cek": konteks.cek,
            }
        })

        app.post("/form", fungsi(req) {
            variabel f = req.form()
            kembali {"buah": f.buah, "kota": f.kota}
        })

        variabel r1 = app.simulasikan("POST", "/json/77?v=2", {
            "kepala": {"X-Token": "rahasia-123"},
            "json": {"nama": "Nusantara"}
        })
        pastikan(r1.status == 200)
        variabel j = r1.json()
        pastikan(j.metode == "POST")
        pastikan(j.jalur == "/json/77")
        pastikan(j.id == "77")
        pastikan(j.v == "2")
        pastikan(j.nama == "Nusantara")
        pastikan(j.token == "rahasia-123")

        variabel r2 = app.simulasikan("POST", "/form", {
            "isi": "buah=Mangga%20Harum&kota=Malang"
        })
        pastikan(r2.json().buah == "Mangga Harum")
        pastikan(r2.json().kota == "Malang")
        kembali "OK"
    "#,
    );
}

#[test]
fn res_fluent_status_kirim_cookies() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.post("/masuk", fungsi(req, res) {
            kembali res.status(201)
                .kepala("X-Ver", "1")
                .cookie("sesi", "abc", {"http_only": benar, "max_age": 60, "samesite": "Lax", "path": "/"})
                .json({"dibuat": benar})
        })

        app.post("/keluar", fungsi(req, res) {
            kembali res.hapus_cookie("sesi", "/").kosong(204)
        })

        app.get("/csv", fungsi(req, res) {
            kembali res.kepala("Content-Type", "text/csv; charset=utf-8").kirim("a,b\n1,2")
        })

        app.post("/koersi", fungsi(req, res) {
            res.status(201)
            kembali {"id": 1}
        })

        variabel r1 = app.simulasikan("POST", "/masuk")
        pastikan(r1.status == 201)
        pastikan(r1.ok == benar)
        pastikan(r1.teks_status == "Created")
        pastikan(r1.ambil_kepala("x-ver") == "1")
        pastikan(r1.cookie.sesi == "abc")
        pastikan(r1.json().dibuat == benar)

        variabel r2 = app.simulasikan("POST", "/keluar")
        pastikan(r2.status == 204)
        pastikan(r2.ok == benar)
        pastikan(r2.cookie.sesi == "")

        variabel r3 = app.simulasikan("GET", "/csv")
        pastikan(r3.ambil_kepala("content-type") == "text/csv; charset=utf-8")
        pastikan(r3.isi == "a,b\n1,2")

        variabel r4 = app.simulasikan("POST", "/koersi")
        pastikan(r4.status == 201)
        pastikan(r4.json().id == 1)
        kembali "OK"
    "#,
    );
}

#[test]
fn response_auto_coercion_dan_meta() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/teks", fungsi(req) { kembali "halo" })
        app.get("/daftar", fungsi(req) { kembali [1, 2, 3] })
        app.get("/html", fungsi(req) { kembali web.html("<h1>Hai</h1>") })
        app.get("/pindah", fungsi(req) { kembali web.alihkan("/tujuan", 301) })
        app.get("/kosong", fungsi(req) { kembali web.kosong() })

        variabel rt = app.simulasikan("GET", "/teks")
        pastikan(rt.ok == benar)
        pastikan(rt.teks_status == "OK")
        pastikan("text/plain" dalam rt.ambil_kepala("content-type"))

        variabel rd = app.simulasikan("GET", "/daftar")
        variabel arr = rd.json()
        pastikan(panjang(arr) == 3 dan arr[0] == 1 dan arr[1] == 2 dan arr[2] == 3)

        variabel rh = app.simulasikan("GET", "/html")
        pastikan("text/html" dalam rh.ambil_kepala("content-type"))
        pastikan(rh.isi == "<h1>Hai</h1>")

        variabel rp = app.simulasikan("GET", "/pindah")
        pastikan(rp.status == 301)
        pastikan(rp.ok == salah)
        pastikan(rp.ambil_kepala("location") == "/tujuan")

        variabel rk = app.simulasikan("GET", "/kosong")
        pastikan(rk.status == 204)
        pastikan(rk.ok == benar)
        kembali "OK"
    "#,
    );
}

#[test]
fn static_files_dan_traversal() {
    let sandbox = TempSandbox::new("statis");
    let pub_dir = sandbox.path().join("public");
    fs::create_dir_all(&pub_dir).unwrap();
    fs::write(pub_dir.join("index.html"), "<h1>Beranda</h1>").unwrap();
    fs::write(pub_dir.join("gaya.css"), "body { color: #111; }").unwrap();
    fs::write(pub_dir.join("app.js"), "console.log('hai');").unwrap();
    fs::write(pub_dir.join("data.json"), r#"{"v":1}"#).unwrap();
    fs::write(sandbox.path().join("rahasia.txt"), "RAHASIA").unwrap();

    jalankan_uji_teks_dir(
        sandbox.path(),
        r#"
        impor "web"
        variabel app = web.aplikasi()
        app.statis("/aset", "public")

        variabel r_idx = app.simulasikan("GET", "/aset/")
        pastikan(r_idx.status == 200)
        pastikan("text/html" dalam r_idx.ambil_kepala("content-type"))
        pastikan(r_idx.isi == "<h1>Beranda</h1>")

        variabel r_css = app.simulasikan("GET", "/aset/gaya.css")
        pastikan(r_css.status == 200)
        pastikan("text/css" dalam r_css.ambil_kepala("content-type"))

        variabel r_js = app.simulasikan("GET", "/aset/app.js")
        pastikan("javascript" dalam r_js.ambil_kepala("content-type"))

        variabel r_json = app.simulasikan("GET", "/aset/data.json")
        pastikan(r_json.json().v == 1)

        variabel r_trav = app.simulasikan("GET", "/aset/../rahasia.txt")
        pastikan(r_trav.status == 403)
        kembali "OK"
    "#,
    );
}

#[test]
fn sandbox_rejection_berkas_dan_statis() {
    let sandbox = TempSandbox::new("sandbox_block");
    let app_dir = sandbox.path().join("proyek");
    fs::create_dir_all(&app_dir).unwrap();
    fs::write(sandbox.path().join("luar.txt"), "TERLARANG").unwrap();

    jalankan_uji_teks_dir(
        &app_dir,
        r#"
        impor "web"
        variabel app = web.aplikasi()

        coba {
            variabel _x = web.berkas("../luar.txt")
            kembali "GAGAL_web_berkas"
        } tangkap(e1) {
            pastikan("ditolak" dalam e1 atau "luar" dalam e1)
        }

        app.get("/stat", fungsi(req, res) {
            coba {
                kembali res.berkas("../luar.txt")
            } tangkap(e2) {
                kembali "AMAN_RES"
            }
        })
        pastikan(app.simulasikan("GET", "/stat").isi == "AMAN_RES")

        coba {
            app.statis("/x", "../luar")
            kembali "GAGAL_statis"
        } tangkap(e3) {
            pastikan("ditolak" dalam e3 atau "luar" dalam e3)
        }
        kembali "OK"
    "#,
    );
}

#[test]
fn ssr_render_xss_loops_conditions() {
    jalankan_uji_teks(
        r#"
        impor "web"
        variabel tpl = "{# komentar rahasia #}<div>{{ user.profil.nama }}</div><div class='raw'>{{{ html_mentah }}}</div>{% jika skor >= 8 dan bukan diblokir %}<p>LULUS</p>{% lainnya_jika skor >= 5 %}<p>CUKUP</p>{% lainnya %}<p>ULANG</p>{% akhir %}<ul>{% untuk item dalam daftar %}<li>{{ indeks }}:{{ item }}</li>{% akhir %}</ul>"

        variabel r = web.render(tpl, {
            "user": {"profil": {"nama": "<script>alert(1)</script>"}},
            "html_mentah": "<b>Tebal</b>",
            "skor": 9,
            "diblokir": salah,
            "daftar": ["Satu", "Dua"]
        })
        pastikan(r.status_angka == 200)
        variabel html = r.isi_teks
        pastikan("&lt;script&gt;alert(1)&lt;/script&gt;" dalam html)
        pastikan("komentar rahasia" bukan dalam html)
        pastikan("<b>Tebal</b>" dalam html)
        pastikan("<p>LULUS</p>" dalam html)
        pastikan("<li>0:Satu</li><li>1:Dua</li>" dalam html)
        kembali "OK"
    "#,
    );
}

#[test]
fn ssr_render_berkas_sisip_traversal_dan_siklus() {
    let sandbox = TempSandbox::new("ssr_sisip");
    let app_dir = sandbox.path().join("web");
    let views = app_dir.join("views");
    let parts = views.join("bagian");
    fs::create_dir_all(&parts).unwrap();
    fs::write(sandbox.path().join("rahasia.html"), "SECRETS").unwrap();
    fs::write(parts.join("header.html"), "<header>{{ judul }}</header>").unwrap();
    fs::write(
        views.join("halaman.html"),
        r#"{% sisip "bagian/header.html" %}<main>{{ isi }}</main>"#,
    )
    .unwrap();
    fs::write(
        views.join("jahat.html"),
        r#"{% sisip "../../rahasia.html" %}"#,
    )
    .unwrap();
    fs::write(views.join("cycle_a.html"), r#"{% sisip "cycle_b.html" %}"#).unwrap();
    fs::write(views.join("cycle_b.html"), r#"{% sisip "cycle_a.html" %}"#).unwrap();

    jalankan_uji_teks_dir(
        &app_dir,
        r#"
        impor "web"
        variabel app = web.aplikasi()

        app.get("/beranda", fungsi(req, res) {
            kembali res.render_berkas("views/halaman.html", {"judul": "Halo SSR", "isi": "Aman & Cepat"})
        })

        variabel r = app.simulasikan("GET", "/beranda")
        pastikan(r.status == 200)
        pastikan("<header>Halo SSR</header><main>Aman &amp; Cepat</main>" == r.isi)

        variabel r2 = web.render_berkas("views/halaman.html", {"judul": "Langsung", "isi": "OK"})
        pastikan("<header>Langsung</header>" dalam r2.isi_teks)

        coba {
            variabel _j = web.render_berkas("views/jahat.html", {})
            kembali "GAGAL_traversal"
        } tangkap(e1) {
            pastikan("ditolak" dalam e1 atau "luar" dalam e1)
        }

        coba {
            variabel _c = web.render_berkas("views/cycle_a.html", {})
            kembali "GAGAL_siklus"
        } tangkap(e2) {
            pastikan("Kedalaman" dalam e2 atau "sisip" dalam e2)
        }
        kembali "OK"
    "#,
    );
}

#[test]
fn live_server_crud_dan_client() {
    let sandbox = TempSandbox::new("live_crud");
    let port_file = sandbox.path().join("port.txt");
    let srv_dir = sandbox.path().to_path_buf();

    let server_thread = thread::spawn(move || {
        eksekusi_dir(
            &srv_dir,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            variabel catatan = {"1": {"id": 1, "judul": "Awal"}}

            app.get("/items", fungsi(req, res) {
                kembali res.cookie("sesi", "s123").json({"daftar": catatan})
            })
            app.post("/items", fungsi(req, res) {
                variabel data = req.json()
                catatan["2"] = {"id": 2, "judul": data.judul}
                kembali res.status(201).json(catatan["2"])
            })
            app.put("/items/:id", fungsi(req) {
                variabel id = req.param.id
                variabel data = req.json()
                catatan[id] = {"id": id, "judul": data.judul}
                kembali {"diubah": id, "judul": data.judul}
            })
            app.delete("/items/:id", fungsi(req) {
                variabel id = req.param.id
                hapus catatan[id]
                kembali {"dihapus": id}
            })

            app.jalankan(0, "127.0.0.1", {
                "senyap": benar,
                "maks_permintaan": 5,
                "saat_siap": fungsi(info) {
                    tulis_file("port.txt", f"{info.port}")
                }
            })
        "#,
        )
        .expect("server thread gagal");
    });

    let port = tunggu_port(&port_file);
    let client_src = format!(
        r#"
        impor "web"
        variabel base = "http://127.0.0.1:{port}"

        variabel r1 = web.ambil_url(f"{{base}}/items")
        pastikan(r1.status == 200)
        pastikan(r1.ok == benar)
        pastikan(r1.cookie.sesi == "s123")
        pastikan(r1.json().daftar["1"].judul == "Awal")

        variabel r2 = web.kirim_url("POST", f"{{base}}/items", {{
            "json": {{"judul": "Buku Baru"}}
        }})
        pastikan(r2.status == 201)
        pastikan(r2.json().judul == "Buku Baru")

        variabel r3 = web.kirim_url("PUT", f"{{base}}/items/2", {{
            "json": {{"judul": "Buku Revisi"}}
        }})
        pastikan(r3.status == 200)
        pastikan(r3.json().judul == "Buku Revisi")

        variabel r4 = web.kirim_url("DELETE", f"{{base}}/items/2")
        pastikan(r4.status == 200)
        pastikan(r4.json().dihapus == "2")

        variabel r5 = web.kirim_url("HEAD", f"{{base}}/items")
        pastikan(r5.status == 200)
        pastikan(r5.isi == "")
        variabel cl = angka(r5.ambil_kepala("content-length") ?? "0")
        pastikan(cl > 0)
        kembali "OK"
    "#,
        port = port
    );

    jalankan_uji_teks(&client_src);
    server_thread.join().unwrap();
}

#[test]
fn live_server_concurrent_6_threads() {
    let sandbox = TempSandbox::new("live_conc");
    let port_file = sandbox.path().join("port.txt");
    let srv_dir = sandbox.path().to_path_buf();

    let server_thread = thread::spawn(move || {
        eksekusi_dir(
            &srv_dir,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            variabel total = 0

            app.get("/hitung", fungsi(req) {
                total += 1
                kembali {"total": total}
            })

            app.jalankan(0, "127.0.0.1", {
                "senyap": benar,
                "maks_permintaan": 6,
                "saat_siap": fungsi(info) {
                    tulis_file("port.txt", f"{info.port}")
                }
            })
        "#,
        )
        .expect("server konkuren gagal");
    });

    let port = tunggu_port(&port_file);
    let barrier = Arc::new(Barrier::new(6));
    let mut handles = Vec::new();
    for _ in 0..6 {
        let b = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            b.wait();
            let kode = format!(
                r#"
                impor "web"
                variabel r = web.ambil_url("http://127.0.0.1:{port}/hitung")
                pastikan(r.status == 200)
                kembali r.json().total
            "#,
                port = port
            );
            let (res, _) = compile_and_run_capture(&kode, None);
            match res.unwrap() {
                Value::Angka(n) => n as usize,
                other => panic!("bukan angka: {:?}", other),
            }
        }));
    }

    let mut hasil: Vec<usize> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    hasil.sort_unstable();
    assert_eq!(hasil, vec![1, 2, 3, 4, 5, 6]);
    server_thread.join().unwrap();
}

#[test]
fn live_server_error_resilience_default_dan_kustom() {
    let sandbox_a = TempSandbox::new("err_def");
    let pf_a = sandbox_a.path().join("port.txt");
    let dir_a = sandbox_a.path().to_path_buf();
    let srv_a = thread::spawn(move || {
        eksekusi_dir(
            &dir_a,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            app.get("/pecah", fungsi(req) { lempar "boom" })
            app.get("/sehat", fungsi(req) { kembali {"sehat": benar} })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar,
                "maks_permintaan": 2,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
        "#,
        )
        .unwrap();
    });
    let port_a = tunggu_port(&pf_a);
    jalankan_uji_teks(&format!(
        r#"
        impor "web"
        variabel r1 = web.ambil_url("http://127.0.0.1:{p}/pecah")
        pastikan(r1.status == 500)
        pastikan(r1.ok == salah)
        pastikan("boom" dalam r1.json().pesan)

        variabel r2 = web.ambil_url("http://127.0.0.1:{p}/sehat")
        pastikan(r2.status == 200)
        pastikan(r2.json().sehat == benar)
        kembali "OK"
    "#,
        p = port_a
    ));
    srv_a.join().unwrap();

    let sandbox_b = TempSandbox::new("err_custom");
    let pf_b = sandbox_b.path().join("port.txt");
    let dir_b = sandbox_b.path().to_path_buf();
    let srv_b = thread::spawn(move || {
        eksekusi_dir(
            &dir_b,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            app.saat_galat(fungsi(err, req, res) {
                kembali {"terpulih": err.pesan}
            })
            app.get("/pecah", fungsi(req) { lempar "boom_kustom" })
            app.get("/sehat", fungsi(req) { kembali "masih_hidup" })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar,
                "maks_permintaan": 2,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
        "#,
        )
        .unwrap();
    });
    let port_b = tunggu_port(&pf_b);
    jalankan_uji_teks(&format!(
        r#"
        impor "web"
        variabel r1 = web.ambil_url("http://127.0.0.1:{p}/pecah")
        pastikan(r1.status == 500)
        pastikan("boom_kustom" dalam r1.json().terpulih)

        variabel r2 = web.ambil_url("http://127.0.0.1:{p}/sehat")
        pastikan(r2.status == 200)
        pastikan(r2.isi == "masih_hidup")
        kembali "OK"
    "#,
        p = port_b
    ));
    srv_b.join().unwrap();
}

#[test]
fn live_server_menunggu_header_terpisah() {
    let sandbox = TempSandbox::new("split_header");
    let dir = sandbox.path().to_path_buf();
    let srv = thread::spawn(move || {
        eksekusi_dir(
            &dir,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            app.get("/cek", fungsi(req) { kembali "siap" })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar, "maks_permintaan": 1,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
            "#,
        )
        .unwrap();
    });
    let port = tunggu_port(&sandbox.path().join("port.txt"));
    let mut client = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    client.write_all(b"GET /cek HTTP/1.1\r\n").unwrap();
    thread::sleep(Duration::from_millis(50));
    client
        .write_all(b"Host: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    client.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    assert!(response.ends_with("siap"));
    srv.join().unwrap();
}

#[test]
fn live_server_berhenti_graceful() {
    let sandbox = TempSandbox::new("live_stop");
    let port_file = sandbox.path().join("port.txt");
    let srv_dir = sandbox.path().to_path_buf();

    let srv = thread::spawn(move || {
        eksekusi_dir(
            &srv_dir,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            app.get("/matikan", fungsi(req, res) {
                app.berhenti()
                kembali "mati"
            })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
        "#,
        )
        .unwrap();
    });

    let port = tunggu_port(&port_file);
    jalankan_uji_teks(&format!(
        r#"
        impor "web"
        variabel r = web.ambil_url("http://127.0.0.1:{p}/matikan")
        pastikan(r.status == 200)
        pastikan(r.isi == "mati")
        kembali "OK"
    "#,
        p = port
    ));
    srv.join().unwrap();
}

#[test]
fn http_client_redirect_302_chunked_dan_https_tolak() {
    let sandbox = TempSandbox::new("redir");
    let pf = sandbox.path().join("port.txt");
    let srv_dir = sandbox.path().to_path_buf();
    let srv = thread::spawn(move || {
        eksekusi_dir(
            &srv_dir,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            app.get("/lama", fungsi(req) { kembali web.alihkan("/baru", 302) })
            app.get("/baru", fungsi(req) { kembali {"tiba": benar} })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar,
                "maks_permintaan": 3,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
        "#,
        )
        .unwrap();
    });
    let port = tunggu_port(&pf);

    let chunk_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let chunk_port = chunk_listener.local_addr().unwrap().port();
    let chunk_srv = thread::spawn(move || {
        if let Ok((mut stream, _)) = chunk_listener.accept() {
            let mut buf = [0u8; 512];
            let _ = stream.read(&mut buf);
            let resp = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\nCepat\r\n1\r\n!\r\n0\r\n\r\n";
            let _ = stream.write_all(resp);
            let _ = stream.flush();
        }
    });

    jalankan_uji_teks(&format!(
        r#"
        impor "web"
        variabel r_ikut = web.ambil_url("http://127.0.0.1:{p}/lama")
        pastikan(r_ikut.status == 200)
        pastikan(r_ikut.json().tiba == benar)

        variabel r_tahan = web.ambil_url("http://127.0.0.1:{p}/lama", {{"ikuti_alihan": salah}})
        pastikan(r_tahan.status == 302)
        pastikan(r_tahan.ambil_kepala("location") == "/baru")

        variabel r_chunk = web.ambil_url("http://127.0.0.1:{cp}/")
        pastikan(r_chunk.status == 200)
        pastikan(r_chunk.isi == "Cepat!")

        coba {{
            variabel _s = web.ambil_url("{https_test}")
            kembali "GAGAL_https"
        }} tangkap(err) {{
            pastikan("https://" dalam err)
        }}
        kembali "OK"
    "#,
        p = port,
        https_test = if cfg!(feature = "https") {
            "https://"
        } else {
            "https://contoh.id"
        },
        cp = chunk_port
    ));

    srv.join().unwrap();
    chunk_srv.join().unwrap();
}

#[test]
fn http_client_timeout_stalled_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let stalled = thread::spawn(move || {
        if let Ok((_stream, _)) = listener.accept() {
            thread::sleep(Duration::from_millis(350));
        }
    });

    jalankan_uji_teks(&format!(
        r#"
        impor "web"
        coba {{
            variabel _r = web.ambil_url("http://127.0.0.1:{port}/lambat", {{"timeout_ms": 80}})
            kembali "GAGAL_timeout"
        }} tangkap(err) {{
            pastikan("Gagal" dalam err atau "HTTP" dalam err)
        }}
        kembali "OK"
    "#,
        port = port
    ));

    stalled.join().unwrap();
}

#[test]
fn live_deadline_dan_shutdown_pembaca_idle() {
    let sandbox = TempSandbox::new("idle_deadline");
    let dir = sandbox.path().to_path_buf();
    let srv = thread::spawn(move || {
        eksekusi_dir(
            &dir,
            r#"
            impor "web"
            variabel app = web.aplikasi()
            app.get("/cek", fungsi(req) { kembali "ok" })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar, "maks_permintaan": 1,"batas_baca_ms":1500,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
        "#,
        )
        .unwrap();
    });
    let port = tunggu_port(&sandbox.path().join("port.txt"));
    let connect = || {
        let s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s
    };
    let mut slow = connect();
    slow.write_all(b"GET /cek HTTP/1.1\r\n").unwrap();
    let mut r = String::new();
    slow.read_to_string(&mut r).unwrap();
    assert!(r.starts_with("HTTP/1.1 408"));
    let _idle = connect();
    let mut client = connect();
    client
        .write_all(b"GET /cek HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    r.clear();
    client.read_to_string(&mut r).unwrap();
    assert!(r.ends_with("ok"));
    let start = Instant::now();
    srv.join().unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn live_job_kedaluwarsa_tidak_mengubah_state() {
    let sandbox = TempSandbox::new("expired_job");
    let dir = sandbox.path().to_path_buf();
    let slow = TcpListener::bind("127.0.0.1:0").unwrap();
    let target = slow.local_addr().unwrap();
    let srv = thread::spawn(move || {
        let source = r#"
            impor "web"
            variabel app = web.aplikasi()
            variabel data = {"n":0}
            app.get("/lambat", fungsi(req) {
                web.ambil_url("http://TARGET/")
                kembali "selesai"
            })
            app.get("/ubah", fungsi(req) { data.n = 1
                kembali "diubah" })
            app.get("/akhir", fungsi(req) {
                app.berhenti()
                kembali f"{data.n}"
            })
            app.jalankan(0, "127.0.0.1", {
                "senyap": benar, "batas_respons_ms":350,
                "saat_siap": fungsi(info) { tulis_file("port.txt", f"{info.port}") }
            })
        "#
        .replace("TARGET", &target.to_string());
        eksekusi_dir(&dir, &source).unwrap();
    });
    let port = tunggu_port(&sandbox.path().join("port.txt"));
    let request = |path: &str| {
        let mut c = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        write!(c, "GET /{path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        c
    };
    let mut first = request("lambat");
    slow.set_nonblocking(true).unwrap();
    let start = Instant::now();
    let mut upstream = loop {
        if let Ok((s, _)) = slow.accept() {
            break s;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(10));
    };
    let mut second = request("ubah");
    for s in [&mut first, &mut second] {
        let mut r = String::new();
        s.read_to_string(&mut r).unwrap();
        assert!(r.starts_with("HTTP/1.1 504"), "{r}");
    }
    upstream
        .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
        .unwrap();
    let mut r = String::new();
    request("akhir").read_to_string(&mut r).unwrap();
    assert!(r.ends_with("\r\n\r\n0"), "{r}");
    srv.join().unwrap();
}
