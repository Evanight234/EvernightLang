use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Vm};
use evernight_web::{
    bundle_file, rakit_runtime, transpile_source, RuntimeOptions, TranspileOptions,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("evn_web_{}_{}_{}", prefix, std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("gagal membuat direktori temporer tes");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn jalankan_vm(sumber: &str, base_dir: Option<&Path>) -> Result<Vec<String>, String> {
    let tokens = Lexer::new(sumber)
        .scan_tokens()
        .map_err(|e| e.to_string())?;
    let ast = Parser::new(tokens).parse().map_err(|e| e.to_string())?;
    let mut compiler = Compiler::new();
    compiler.compile_checked(&ast).map_err(|e| e.to_string())?;
    let mut vm = match base_dir {
        Some(dir) => Vm::with_dir(dir.to_path_buf()),
        None => Vm::new(),
    };
    vm.set_capture_output(true);
    vm.run(compiler.chunk).map_err(|e| e.to_string())?;
    Ok(vm.take_captured_output())
}

fn eksekusi_node_js_script(script_body: &str) -> Result<Vec<String>, String> {
    let tmp = TempDir::new("node_run");
    let js_path = tmp.path().join("runner.js");
    fs::write(&js_path, script_body).expect("gagal menulis berkas runner.js");

    let output = Command::new("node")
        .arg(&js_path)
        .output()
        .expect("gagal menjalankan node — pastikan Node.js terpasang");

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        return Err(format!(
            "Node keluar dengan status {:?}\nSTDERR:\n{}\nSTDOUT:\n{}",
            output.status.code(),
            stderr,
            stdout
        ));
    }

    let parsed = evernight_core::json::parse(stdout.trim()).map_err(|e| {
        format!(
            "Gagal mengurai JSON stdout Node: {}\nSTDOUT:\n{}",
            e, stdout
        )
    })?;

    let ok = parsed.ambil_bolean("ok").unwrap_or(false);
    let mut lines = Vec::new();
    if let Some(arr) = parsed.ambil_larik("out") {
        for item in arr {
            if let Some(s) = item.sebagai_teks() {
                lines.push(s.to_string());
            }
        }
    }
    if ok {
        Ok(lines)
    } else {
        Err(parsed
            .ambil_teks("err")
            .unwrap_or("Galat JS tidak diketahui")
            .to_string())
    }
}

fn jalankan_js(sumber: &str) -> Result<Vec<String>, String> {
    let opts = TranspileOptions {
        sertakan_runtime: false,
        bungkus_iife: true,
        komentar_baris: false,
        mode_modul: false,
        sertakan_runtime_penuh: false,
        ..Default::default()
    };
    let out = transpile_source(sumber, &opts).map_err(|e| e.to_string())?;
    let rt = rakit_runtime(&RuntimeOptions::from_used_modules(&out.modul_terpakai));
    let runner = format!(
        "{rt}\nconst __evOut = [];\n__ev.onPrint = function (s) {{ __evOut.push(s); }};\ntry {{\n{prog}\n  process.stdout.write(JSON.stringify({{ ok: true, out: __evOut }}));\n}} catch (e) {{\n  const msg = (e && e.message) ? e.message : String(e);\n  process.stdout.write(JSON.stringify({{ ok: false, err: msg, out: __evOut }}));\n}}\n",
        rt = rt,
        prog = out.js
    );
    eksekusi_node_js_script(&runner)
}

fn bandingkan_vm_dan_js(sumber: &str) {
    let vm_out = jalankan_vm(sumber, None).unwrap_or_else(|e| {
        panic!("VM gagal pada program:\n{}\n\nGalat VM: {}", sumber, e);
    });
    let js_out = jalankan_js(sumber).unwrap_or_else(|e| {
        panic!("JS gagal pada program:\n{}\n\nGalat JS: {}", sumber, e);
    });
    assert_eq!(
        vm_out, js_out,
        "Keluaran VM dan JS berbeda untuk program:\n{}\nVM: {:?}\nJS: {:?}",
        sumber, vm_out, js_out
    );
}

fn bandingkan_galat_vm_dan_js(sumber: &str, kode_diharapkan: &str) {
    let tag = format!("BAHAYA [{}]", kode_diharapkan);
    let vm_err = jalankan_vm(sumber, None).expect_err(&format!(
        "VM seharusnya gagal dengan {} pada:\n{}",
        tag, sumber
    ));
    let js_err = jalankan_js(sumber).expect_err(&format!(
        "JS seharusnya gagal dengan {} pada:\n{}",
        tag, sumber
    ));
    assert!(
        vm_err.contains(&tag),
        "Galat VM tidak memuat {}:\n{}\nProgram:\n{}",
        tag,
        vm_err,
        sumber
    );
    assert!(
        js_err.contains(&tag),
        "Galat JS tidak memuat {}:\n{}\nProgram:\n{}",
        tag,
        js_err,
        sumber
    );
}

#[test]
fn test_parity_aritmatika_dan_matematika() {
    let prog = r#"
impor "matematika"

cetak(2 + 3 * 4)
cetak((2 + 3) * 4)
cetak(17 % 5)
cetak(2 ** 10)
cetak(-(-7 + 2))
cetak(pembulatan(2.5), "|", pembulatan(3.5), "|", pembulatan(-2.5), "|", pembulatan(-3.5))
cetak(bundar(2.49), "|", bundar(2.5))
cetak(bulat_bawah(3.9), "|", bulat_bawah(-3.1))
cetak(bulat_atas(3.1), "|", bulat_atas(-3.9))
cetak(mutlak(-42), "|", abs(-3.5))
cetak(akar(144), "|", pangkat(3, 4))
cetak(min(9, 3, 7, -2), "|", max(9, 3, 7, -2))
cetak(faktorial(0), "|", faktorial(5))
cetak(sin(0), "|", cos(0), "|", tan(0))
cetak(pembulatan(log(e) * 1000))
cetak(pembulatan(pi * 100))
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_error_ketat_dan_koersi_teks() {
    // Teks + nilai lain menggabung via Display di VM; operasi tak kompatibel (-, *, /, Daftar+Daftar) -> TYPE.
    bandingkan_vm_dan_js(
        r#"
cetak(10 + "5")
cetak("hasil=" + 42)
cetak("benar:" + benar + ":" + kosong)
"#,
    );

    bandingkan_galat_vm_dan_js("variabel x = 10 / 0", "DIVISION");
    bandingkan_galat_vm_dan_js("variabel x = 10 % 0", "DIVISION");
    bandingkan_galat_vm_dan_js("variabel x = \"teks\" - 5", "TYPE");
    bandingkan_galat_vm_dan_js("variabel x = \"teks\" / 2", "TYPE");
    bandingkan_galat_vm_dan_js("variabel x = [1, 2] + [3, 4]", "TYPE");
    bandingkan_galat_vm_dan_js("variabel d = [1, 2]\ncetak(d[5])", "INDEX");
    bandingkan_galat_vm_dan_js("variabel k = {\"a\": 1}\ncetak(k.tidak_ada)", "KEY");
    bandingkan_galat_vm_dan_js("pastikan(salah, \"wajib gagal\")", "ASSERT");
    bandingkan_galat_vm_dan_js("variabel n = angka(\"bukan_angka\")", "NaN");
    bandingkan_galat_vm_dan_js("tetap c = 1\nc = 2", "VARIABLE");
    bandingkan_galat_vm_dan_js("cetak(variabel_tak_terdefinisi)", "VARIABLE");
    bandingkan_galat_vm_dan_js("variabel_tak_terdefinisi += 1", "VARIABLE");
    bandingkan_galat_vm_dan_js(
        r#"
fungsi tes() {
    tetap lokal = 10
    lokal = 20
}
tes()
"#,
        "VARIABLE",
    );
}

#[test]
fn test_parity_kebenaran_dan_hubung_singkat() {
    let prog = r#"
cetak(ke_boolean([]), "|", ke_boolean({}), "|", ke_boolean(0), "|", ke_boolean(""))
cetak(ke_boolean([0]), "|", ke_boolean({"a": 1}), "|", ke_boolean("a"), "|", ke_boolean(-1))
cetak(bukan [], "|", bukan {}, "|", bukan kosong, "|", bukan benar)

variabel log = []
fungsi catat(nama, hasil) {
    log.tambah(nama)
    kembali hasil
}

variabel h1 = catat("a1", salah) dan catat("a2", benar)
variabel h2 = catat("b1", benar) atau catat("b2", salah)
variabel h3 = catat("c1", []) atau catat("c2", [1])
cetak(h1, "|", h2, "|", h3)
cetak(log)
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_closure_dan_tangkapan_loop() {
    let prog = r#"
variabel f_range = []
untuk i dari 0 sampai 4 {
    f_range.tambah(fungsi() { kembali i * 10 })
}
cetak([f() untuk f dalam f_range])

variabel f_coll = []
untuk x dalam [10, 20, 30] {
    f_coll.tambah(fungsi() { kembali x + 1 })
}
cetak([f() untuk f dalam f_coll])

fungsi buat_penghitung(awal) {
    variabel n = awal
    kembali {
        "naik": fungsi(step = 1) { n += step; kembali n },
        "nilai": fungsi() { kembali n },
    }
}
variabel c = buat_penghitung(5)
cetak(c.naik(), "|", c.naik(3), "|", c.nilai())
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_parameter_default_variadik_sebar() {
    let prog = r#"
fungsi buat(item, wadah = []) {
    wadah.tambah(item)
    kembali wadah
}
variabel w1 = buat(1)
variabel w2 = buat(2)
cetak(w1, "|", w2)

fungsi hitung(a, b = a * 2, c = b + 5) {
    kembali a + b + c
}
cetak(hitung(3), "|", hitung(3, 10))

fungsi cek_kosong(x = 99) {
    kembali x
}
cetak(cek_kosong(), "|", cek_kosong(kosong))

fungsi gabung_semua(kepala, ...ekor) {
    kembali [kepala, ekor.panjang, ekor.jumlah()]
}
cetak(gabung_semua(10, 1, 2, 3))

variabel angka_s = [4, 5, 6]
cetak(gabung_semua(99, ...angka_s))

variabel d1 = [1, 2]
variabel d2 = [0, ...d1, 3, ...[4]]
cetak(d2)

variabel k1 = {"a": 1, "b": 2}
variabel k2 = {"b": 20, ...k1, "c": 30}
cetak(k2.a, "|", k2.b, "|", k2.c)
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_destructuring_bersarang() {
    let prog = r#"
tetap [a, [b, c = 99], ...sisa] = [1, [2], 3, 4]
cetak(a, "|", b, "|", c, "|", sisa)

variabel [p, ..._] = [10, 20, 30]
cetak(p)

variabel {nama, profil: {kota = "Jakarta", peran}, ...lain} = {
    "nama": "Sinta",
    "profil": { "peran": "Insinyur" },
    "level": 5,
    "aktif": benar
}
cetak(nama, "|", kota, "|", peran, "|", lain.kunci())

variabel pasangan = [[1, 10], [2, 20], [3, 30]]
variabel akum = []
untuk [kunci_i, val_i] dalam pasangan {
    akum.tambah(kunci_i * val_i)
}
cetak(akum)
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_interpolasi_string_f() {
    let prog = r#"
variabel jejak = []
fungsi catat(v) {
    jejak.tambah(v)
    kembali v * 2
}
variabel nama = "Nusantara"
variabel teks_f = f"Halo {{{nama}}}: {catat(3)} & {catat(4)} & {[1, 2]} & {kosong}"
cetak(teks_f)
cetak(jejak)
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_jika_ekspresi_nullish_dan_rantai_opsional() {
    let prog = r#"
fungsi klasifikasi(x) {
    kembali jika x > 10 maka "besar" lainnya jika x > 0 maka "kecil" lainnya "nol/negatif"
}
cetak(klasifikasi(20), "|", klasifikasi(5), "|", klasifikasi(0))

variabel b_nilai = 7
variabel hasil_blok = jika b_nilai % 2 == 1 {
    variabel temp = b_nilai * 3
    temp + 1
} lainnya {
    b_nilai / 2
}
cetak(hasil_blok)

cetak(kosong ?? "cadangan", "|", 0 ?? "cadangan", "|", salah ?? "cadangan", "|", "" ?? "cadangan")

variabel pengguna = {
    "nama": "Bima",
    "daftar": ["satu", "dua", "tiga"],
    "sapa": fungsi(t) { kembali "Hai " + t },
}
variabel nihil = kosong
cetak(pengguna?.nama, "|", nihil?.nama)
cetak(pengguna?.daftar?.[1], "|", nihil?.daftar?.[1])
cetak(pengguna?.daftar?.[0:2], "|", nihil?.daftar?.[0:2])
cetak(pengguna?.sapa("Rama"), "|", nihil?.sapa("Rama"))
cetak(nihil?.["tidak_ada"] ?? "aman", "|", ({"a": kosong})?.a?.b ?? "aman")
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_komprehensi_daftar_dan_kamus() {
    let prog = r#"
variabel i = 777
variabel kuadrat = [i * i untuk i dari 1 sampai 6 jika i % 2 == 1]
cetak(kuadrat, "|", i)

variabel peta = {f"k{n}": n * 10 untuk n dalam [1, 2, 3, 4] jika n != 3}
cetak(peta.kunci(), "|", peta.pasangan())

variabel fns = [fungsi() { kembali x + 100 } untuk x dalam [1, 2, 3]]
cetak([f() untuk f dalam fns])
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_iris_slice_dan_utf8() {
    let prog = r#"
variabel d = [10, 20, 30, 40, 50]
cetak(d[1:4])
cetak(d[:3])
cetak(d[2:])
cetak(d[-3:-1])
cetak(d[::2])
cetak(d[::-1])
cetak(d[4:1:-2])

variabel s = "🔥ab😀cd"
cetak(s.panjang, "|", s[0], "|", s[-1])
cetak(s[1:4])
cetak(s[::-1])
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_repetisi_keanggotaan_dan_metode_koleksi() {
    let prog = r#"
cetak("ha" * 3, "|", 3 * "ha", "|", "x" * 0)
cetak([1, 2] * 3, "|", 2 * ["a"])

cetak(2 dalam [1, 2, 3], "|", [1, 2] dalam [[0], [1, 2]], "|", [9] bukan dalam [[0], [1, 2]])
cetak("na" dalam "nusantara", "|", "z" bukan dalam "nusantara")
cetak("a" dalam {"a": 1, "b": 2}, "|", "c" dalam {"a": 1, "b": 2})

variabel xs = [3, 1, 4, 1, 5]
cetak(panjang(xs), "|", xs.panjang, "|", xs.unik(), "|", xs.urutkan(), "|", xs.balik())
cetak(xs.jumlah(), "|", xs.rata_rata(), "|", xs.cari([1][0]), "|", xs.cari(99), "|", xs.ada(4))
cetak(xs.peta(fungsi(n) { kembali n * 2 }).saring(fungsi(n) { kembali n > 5 }).lipat(0, fungsi(a, b) { kembali a + b }))
xs.tambah(9)
xs.sisip(1, 99)
cetak(xs.ambil(), "|", xs)
xs.hapus(99)
cetak(xs)

variabel kata = "  Halo Dunia  "
cetak(kata.bersih().besar(), "|", kata.bersih().kecil())
cetak("a-b-c".pecah("-"), "|", "abc".pecah(""))
cetak("halo".balik(), "|", "satu dua satu".ganti("satu", "1"))
cetak("evernight".mulai_dengan("ever"), "|", "evernight".akhir_dengan("night"))

variabel k = {"kunci": "data_asli", "b": 2, "a": 1}
cetak(k.kunci)
cetak(kunci(k))
cetak(nilai(k))
cetak(k.dapatkan("tidak_ada", "fallback"), "|", k.ada_kunci("a"))
k.setel("c", 3)
k.hapus_kunci("b")
cetak(k.pasangan())
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_cocok_selama_kendali_dan_hapus() {
    let prog = r#"
fungsi cek_cocok(v) {
    cocok v {
        kasus 1 { kembali "satu" }
        kasus 2 { kembali "dua" }
        kasus _ { kembali "lainnya" }
    }
}
fungsi cek_bawaan(v) {
    cocok v {
        kasus "a" { kembali 10 }
        bawaan { kembali 99 }
    }
}
cetak(cek_cocok(1), "|", cek_cocok(2), "|", cek_cocok(5))
cetak(cek_bawaan("a"), "|", cek_bawaan("z"))

variabel n = 0
variabel hasil = []
selama n < 10 {
    n += 1
    jika n % 2 == 0 { lanjut }
    jika n > 7 { berhenti }
    hasil.tambah(n)
}
cetak(hasil)

variabel arr = [10, 20, 30, 40]
hapus arr[1]
cetak(arr)

variabel obj = {"x": 1, "y": 2, "z": 3}
hapus obj["x"]
hapus obj.y
cetak(obj.kunci(), "|", obj.z)
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_parity_coba_tangkap_lintas_fungsi() {
    let prog = r#"
variabel jejak = []

fungsi level_bawah(x) {
    jika x < 0 {
        lempar "negatif tidak diizinkan"
    }
    kembali x * 2
}

fungsi level_tengah(x) {
    kembali level_bawah(x) + 1
}

coba {
    cetak(level_tengah(5))
    cetak(level_tengah(-3))
} tangkap (e) {
    cetak("tertangkap:", e)
} akhirnya {
    jejak.tambah("akhirnya_luar")
}

coba {
    jejak.tambah("normal_coba")
} tangkap (_e) {
    jejak.tambah("tidak_terpanggil")
} akhirnya {
    jejak.tambah("akhirnya_normal")
}
cetak(jejak)
"#;
    bandingkan_vm_dan_js(prog);

    // JS menjaga semantik `finally` standar termasuk saat `kembali` atau `lempar` ulang.
    let prog_js_finally = r#"
variabel jejak = []
fungsi f(x) {
    coba {
        jika x < 0 { lempar "err" }
        kembali x * 2
    } tangkap (err) {
        jejak.tambah("tangkap_bawah")
        lempar err
    } akhirnya {
        jejak.tambah("akhirnya_bawah")
    }
}
coba {
    cetak(f(5))
    cetak(f(-1))
} tangkap (e) {
    cetak("tangkap_luar:", e)
} akhirnya {
    jejak.tambah("akhirnya_luar")
}
cetak(jejak)
"#;
    let out = jalankan_js(prog_js_finally).expect("JS finally harus berhasil");
    assert_eq!(
        out,
        vec![
            "10",
            "tangkap_luar:err",
            "[akhirnya_bawah, tangkap_bawah, akhirnya_bawah, akhirnya_luar]"
        ]
    );
}

#[test]
fn test_parity_modul_json() {
    let prog = r#"
impor "json"
impor "json" sebagai j

variabel data = {
    "zeta": 100,
    "alpha": [1, benar, kosong, "teks"],
    "dalam": { "b": 2, "a": 1 },
}
variabel kompak = json.tulis(data)
cetak(kompak)
cetak(j.tulis(data, benar))

variabel kembali_obj = json.urai(kompak)
cetak(kembali_obj.zeta, "|", kembali_obj.alpha, "|", kembali_obj.dalam.pasangan())
"#;
    bandingkan_vm_dan_js(prog);

    bandingkan_galat_vm_dan_js("impor \"json\"\nvariabel x = json.urai(\"{rusak\")", "JSON");
    bandingkan_galat_vm_dan_js(
        "impor \"json\"\nvariabel x = json.tulis(fungsi() { kembali 1 })",
        "JSON",
    );
    bandingkan_galat_vm_dan_js(
        "impor \"json\"\nvariabel x = json.tulis({\"a\": 1}, \"bukan_bolean\")",
        "TYPE",
    );
}

#[test]
fn test_parity_nama_tercadang_js_dan_forward_root() {
    let prog = r#"
fungsi hitung_maju(n) {
    kembali n + faktor_maju
}

variabel class = "kelas_A"
variabel let = 10
variabel default = 20
variabel switch = benar
variabel delete = "hapus_ok"
variabel null = kosong
variabel true = 1
tetap faktor_maju = 100

fungsi function(return_val) {
    kembali f"{class}:{let + default}:{switch}:{delete}:{null}:{true}:{return_val}"
}

cetak(function(99))
cetak(hitung_maju(5))
"#;
    bandingkan_vm_dan_js(prog);
}

#[test]
fn test_bundle_multi_berkas_dan_keamanan() {
    let tmp = TempDir::new("bundler");
    fs::write(
        tmp.path().join("util.eve"),
        r#"
variabel nilai_awal = 40
fungsi tambah_dua(x) {
    kembali x + 2
}
fungsi sapa(nama) {
    kembali "Halo, " + nama
}
"#,
    )
    .unwrap();

    fs::write(
        tmp.path().join("utama.eve"),
        r#"
impor "./util.eve" sebagai u
impor tambah_dua sebagai plus2, nilai_awal dari "./util.eve"

cetak(u.sapa("Dunia"))
cetak(plus2(nilai_awal))
"#,
    )
    .unwrap();

    let vm_sumber = fs::read_to_string(tmp.path().join("utama.eve")).unwrap();
    let vm_out = jalankan_vm(&vm_sumber, Some(tmp.path())).expect("VM gagal menjalankan utama.eve");

    let bundled = bundle_file(&tmp.path().join("utama.eve"), false).expect("bundle_file gagal");
    assert_eq!(bundled.berkas_terbundel.len(), 2);

    let rt = rakit_runtime(&RuntimeOptions::from_used_modules(&bundled.modul_terpakai));
    let runner = format!(
        "{rt}\nconst __evOut = [];\n__ev.onPrint = function (s) {{ __evOut.push(s); }};\ntry {{\n{prog}\n  process.stdout.write(JSON.stringify({{ ok: true, out: __evOut }}));\n}} catch (e) {{\n  process.stdout.write(JSON.stringify({{ ok: false, err: String(e), out: __evOut }}));\n}}\n",
        rt = rt,
        prog = bundled.js
    );
    let js_out = eksekusi_node_js_script(&runner).expect("JS bundle gagal");
    assert_eq!(vm_out, js_out);

    // Uji siklus impor -> BAHAYA [FILE]
    fs::write(
        tmp.path().join("siklus_a.eve"),
        "impor \"./siklus_b.eve\"\n",
    )
    .unwrap();
    fs::write(
        tmp.path().join("siklus_b.eve"),
        "impor \"./siklus_a.eve\"\n",
    )
    .unwrap();
    let err_siklus = bundle_file(&tmp.path().join("siklus_a.eve"), true)
        .expect_err("seharusnya menolak siklus impor");
    assert_eq!(err_siklus.code, "FILE");

    // Uji path traversal ../ -> BAHAYA [SECURITY]
    fs::write(tmp.path().join("jahat.eve"), "impor \"../rahasia.eve\"\n").unwrap();
    let err_sec =
        bundle_file(&tmp.path().join("jahat.eve"), true).expect_err("seharusnya menolak traversal");
    assert_eq!(err_sec.code, "SECURITY");
}
