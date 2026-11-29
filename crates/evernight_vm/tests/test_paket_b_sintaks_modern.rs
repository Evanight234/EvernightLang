mod common;

use common::{bolean_equal, eksekusi, eksekusi_dir, teks_equal};
use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Value, Vm};
use std::fs;

fn compile_and_run(sumber: &str) -> Result<Value, String> {
    let tokens = Lexer::new(sumber)
        .scan_tokens()
        .map_err(|e| e.to_string())?;
    let ast = Parser::new(tokens).parse().map_err(|e| e.to_string())?;
    let mut compiler = Compiler::new();
    compiler.compile_checked(&ast).map_err(|e| e.to_string())?;
    let mut vm = Vm::new();
    vm.run(compiler.chunk).map_err(|e| e.to_string())
}

fn jalankan_capture(sumber: &str) -> (Result<Value, String>, Vec<String>) {
    let tokens = Lexer::new(sumber).scan_tokens().unwrap();
    let ast = Parser::new(tokens).parse().unwrap();
    let mut compiler = Compiler::new();
    compiler.compile_checked(&ast).unwrap();
    let mut vm = Vm::new();
    vm.set_capture_output(true);
    let res = vm.run(compiler.chunk).map_err(|e| e.to_string());
    let out = vm.take_captured_output();
    (res, out)
}

fn parse_atau_lex_error(sumber: &str) -> String {
    let mut lexer = Lexer::new(sumber);
    let tokens = match lexer.scan_tokens() {
        Ok(t) => t,
        Err(e) => return e.to_string(),
    };
    Parser::new(tokens)
        .parse()
        .expect_err("seharusnya gagal lex/parse")
        .to_string()
}

fn daftar_angka(val: Value) -> Vec<f64> {
    match val {
        Value::Daftar(d) => d
            .borrow()
            .iter()
            .map(|v| match v {
                Value::Angka(n) => *n,
                other => panic!("bukan Angka: {:?}", other),
            })
            .collect(),
        other => panic!("bukan Daftar: {:?}", other),
    }
}

fn daftar_teks(val: Value) -> Vec<String> {
    match val {
        Value::Daftar(d) => d
            .borrow()
            .iter()
            .map(|v| match v {
                Value::Teks(s) => s.clone(),
                other => panic!("bukan Teks: {:?}", other),
            })
            .collect(),
        other => panic!("bukan Daftar: {:?}", other),
    }
}

// ============================================================================
// B1: String Interpolation (`f"..."` / `f'...'`)
// ============================================================================

#[test]
fn b1_fstring_dasar_ekspresi_dan_fungsi() {
    let src = r#"
fungsi kali(a, b) {
    kembali a * b
}
variabel nama = "Nusantara"
variabel aktif = benar
variabel kosong_nih = kosong
variabel angka = [1, 2]
kembali f"Halo {nama}: 1+2={1 + 2}, kali={kali(3, 4)}, bool={aktif}, none={kosong_nih}, list={angka}"
"#;
    let res = compile_and_run(src).unwrap();
    assert_eq!(
        res,
        Value::Teks(
            "Halo Nusantara: 1+2=3, kali=12, bool=benar, none=kosong, list=[1, 2]".to_string()
        )
    );
}

#[test]
fn b1_fstring_kutip_tunggal_dan_polos() {
    assert!(teks_equal(
        "Hai Sari 7",
        "variabel x = 7\nkembali f'Hai Sari {x}'"
    ));
    assert!(teks_equal("polos", "kembali f\"polos\""));
    assert!(teks_equal("tunggal polos", "kembali f'tunggal polos'"));
    assert!(teks_equal("", "kembali f\"\""));
}

#[test]
fn b1_fstring_escape_kurawal_dan_utf8() {
    let src = r#"
variabel x = "ok"
kembali f"{{literal}} \t {x} \n 🚀"
"#;
    assert!(teks_equal("{literal} \t ok \n 🚀", src));
}

#[test]
fn b1_fstring_bersarang_dan_kamus_dalam_ekspresi() {
    let src = r#"
variabel x = 5
variabel k = {"nilai": 99}
kembali f"luar: {f'dalam {x + 1}'} & { {'k': 9}['k'] } & {k['nilai']}"
"#;
    assert!(teks_equal("luar: dalam 6 & 9 & 99", src));
}

#[test]
fn b1_fstring_urutan_efek_samping_kiri_ke_kanan() {
    let src = r#"
variabel log = []
fungsi catat(n) {
    tambah(log, n)
    kembali n
}
variabel teks = f"{catat(1)}-{catat(2)}-{catat(3)}"
kembali [teks, log]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Teks("1-2-3".to_string()));
    assert_eq!(daftar_angka(r[1].clone()), vec![1.0, 2.0, 3.0]);
}

#[test]
fn b1_fstring_galat_sintaks() {
    assert!(parse_atau_lex_error(r#"f"halo {nama""#).contains("BAHAYA"));
    assert!(parse_atau_lex_error(r#"f"halo } dunia""#).contains("BAHAYA"));
    assert!(parse_atau_lex_error(r#"f"halo {}""#).contains("BAHAYA"));
    assert!(parse_atau_lex_error(r#"f"belum tutup"#).contains("BAHAYA"));
}

// ============================================================================
// B2: Destructuring (`[a, ...sisa]` & `{k: alias = default, ...lain}`)
// ============================================================================

#[test]
fn b2_destruktur_daftar_dasar_dan_wildcard() {
    let src = r#"
variabel [a, _, c] = [10, 20, 30]
kembali a + c
"#;
    assert_eq!(compile_and_run(src).unwrap(), Value::Angka(40.0));
}

#[test]
fn b2_destruktur_daftar_default_dan_sisa() {
    let src = r#"
variabel [x, y = 99, ...sisa] = [1]
variabel [p, q, ...rest] = [1, 2, 3, 4]
variabel [u, ..._] = [7, 8, 9]
kembali [x, y, sisa, p, q, rest, u]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Angka(1.0));
    assert_eq!(r[1], Value::Angka(99.0));
    assert_eq!(daftar_angka(r[2].clone()), vec![]);
    assert_eq!(r[3], Value::Angka(1.0));
    assert_eq!(r[4], Value::Angka(2.0));
    assert_eq!(daftar_angka(r[5].clone()), vec![3.0, 4.0]);
    assert_eq!(r[6], Value::Angka(7.0));
}

#[test]
fn b2_destruktur_kamus_shorthand_alias_default_sisa_kutip() {
    let src = r#"
variabel obj = {"nama": "Rani", "kunci khusus": 77, "ekstra": "ok"}
variabel {nama, umur: u = 18, "kunci khusus": kk, ...lain} = obj
kembali [nama, u, kk, lain["ekstra"], panjang(lain)]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Teks("Rani".to_string()));
    assert_eq!(r[1], Value::Angka(18.0));
    assert_eq!(r[2], Value::Angka(77.0));
    assert_eq!(r[3], Value::Teks("ok".to_string()));
    assert_eq!(r[4], Value::Angka(1.0));
}

#[test]
fn b2_destruktur_bersarang_campuran() {
    let src = r#"
variabel data = {"pengguna": ["Budi", "Santoso"], "meta": {"peran": "admin"}}
variabel {pengguna: [depan, belakang], meta: {peran, aktif = benar}} = data
kembali f"{depan} {belakang} ({peran}, {aktif})"
"#;
    assert_eq!(
        compile_and_run(src).unwrap(),
        Value::Teks("Budi Santoso (admin, benar)".to_string())
    );
}

#[test]
fn b2_destruktur_tetap_immutability_global_dan_lokal() {
    let err_global = eksekusi("tetap [a, b] = [1, 2]\na = 9").unwrap_err();
    assert!(err_global.contains("BAHAYA [VARIABLE]"), "{}", err_global);

    let err_local =
        eksekusi("fungsi uji() {\n  tetap {x} = {\"x\": 5}\n  x = 6\n}\nuji()").unwrap_err();
    assert!(err_local.contains("BAHAYA [VARIABLE]"), "{}", err_local);
}

#[test]
fn b2_destruktur_untuk_loop_dan_capture_closure() {
    let src = r#"
variabel hasil = []
variabel fns = []
untuk [k, v] dalam [["a", 1], ["b", 2], ["c", 3]] {
    tambah(hasil, f"{k}={v}")
    tambah(fns, fungsi() { kembali f"{k}:{v}" })
}
kembali [hasil, [fns[0](), fns[1](), fns[2]()]]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_teks(r[0].clone()), vec!["a=1", "b=2", "c=3"]);
    assert_eq!(daftar_teks(r[1].clone()), vec!["a:1", "b:2", "c:3"]);
}

#[test]
fn b2_destruktur_lokal_dan_shadowing() {
    let src = r#"
variabel x = 100
variabel y = 200
fungsi olah() {
    variabel [x, {y}] = [1, {"y": 2}]
    kembali x + y
}
variabel dalam_fx = olah()
kembali [dalam_fx, x, y]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![3.0, 100.0, 200.0]
    );
}

#[test]
fn b2_destruktur_galat_runtime() {
    let err_idx = eksekusi("variabel [a, b] = [1]").unwrap_err();
    assert!(err_idx.contains("BAHAYA [INDEX]"), "{}", err_idx);

    let err_list_type = eksekusi("variabel [a] = 42").unwrap_err();
    assert!(err_list_type.contains("BAHAYA [TYPE]"), "{}", err_list_type);

    let err_dict_type = eksekusi("variabel {a} = [1, 2]").unwrap_err();
    assert!(err_dict_type.contains("BAHAYA [TYPE]"), "{}", err_dict_type);

    let err_key = eksekusi("variabel {hilang} = {\"ada\": 1}").unwrap_err();
    assert!(err_key.contains("BAHAYA [KEY]"), "{}", err_key);
}

// ============================================================================
// B3: `jika`-Ekspresi, Null-Coalescing `??`, & Optional Chaining `?.`
// ============================================================================

#[test]
fn b3_jika_ekspresi_blok_dan_maka_sebaris() {
    let src = r#"
fungsi label(n) {
    kembali jika n > 0 {
        "positif"
    } lainnya_jika n < 0 {
        "negatif"
    } lainnya {
        "nol"
    }
}
fungsi ringkas(n) {
    kembali jika n > 0 maka "positif" lainnya_jika n < 0 maka "negatif" lainnya "nol"
}
kembali [label(5), label(-2), label(0), ringkas(3), ringkas(-1), ringkas(0)]
"#;
    assert_eq!(
        daftar_teks(compile_and_run(src).unwrap()),
        vec!["positif", "negatif", "nol", "positif", "negatif", "nol"]
    );
}

#[test]
fn b3_jika_ekspresi_variabel_lokal_bersarang_dan_ident_maka() {
    let src = r#"
variabel maka = 5
variabel hasil = jika maka > 3 {
    variabel sementara = maka * 2
    variabel f = fungsi() { kembali sementara + 1 }
    jika sementara == 10 maka f() lainnya 0
} lainnya {
    variabel sementara = 1
    sementara
}
kembali [maka, hasil]
"#;
    assert_eq!(daftar_angka(compile_and_run(src).unwrap()), vec![5.0, 11.0]);
}

#[test]
fn b3_jika_ekspresi_galat_tanpa_lainnya() {
    let err1 = parse_atau_lex_error("variabel x = jika benar { 1 }");
    assert!(err1.contains("BAHAYA [SYNTAX]"), "{}", err1);

    let err2 = parse_atau_lex_error("variabel x = jika benar maka 1");
    assert!(err2.contains("BAHAYA [SYNTAX]"), "{}", err2);
}

#[test]
fn b3_null_coalesce_hanya_kosong() {
    let src = r#"
kembali [
    kosong ?? 10,
    0 ?? 10,
    "" ?? "cadangan",
    salah ?? benar,
    panjang([] ?? [1, 2])
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Angka(10.0));
    assert_eq!(r[1], Value::Angka(0.0));
    assert_eq!(r[2], Value::Teks("".to_string()));
    assert_eq!(r[3], Value::Bolean(false));
    assert_eq!(r[4], Value::Angka(0.0));
}

#[test]
fn b3_null_coalesce_short_circuit_dan_rantai() {
    let src = r#"
variabel panggil = 0
fungsi efek() {
    panggil += 1
    kembali 99
}
variabel a = 7 ?? efek()
variabel b = kosong ?? kosong ?? 42 ?? efek()
kembali [a, b, panggil]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![7.0, 42.0, 0.0]
    );
}

#[test]
fn b3_optional_chaining_semua_langkah_dan_short_circuit() {
    let src = r#"
variabel panggil = 0
fungsi efek() {
    panggil += 1
    kembali 10
}
variabel n = kosong
variabel fn_kosong = kosong
variabel objek = {"items": [10, 20, 30, 40], "sapa": fungsi(x) { kembali x * 2 }}
kembali [
    n?.a?.b,
    n?.[0],
    n?.[1:3],
    fn_kosong?.(efek()),
    panggil,
    objek?.items?.[2],
    objek?.items?.[1:3],
    objek?.sapa?.(5)
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Kosong);
    assert_eq!(r[1], Value::Kosong);
    assert_eq!(r[2], Value::Kosong);
    assert_eq!(r[3], Value::Kosong);
    assert_eq!(r[4], Value::Angka(0.0));
    assert_eq!(r[5], Value::Angka(30.0));
    assert_eq!(daftar_angka(r[6].clone()), vec![20.0, 30.0]);
    assert_eq!(r[7], Value::Angka(10.0));
}

#[test]
fn b3_optional_chaining_gabung_coalesce_dan_ekor_non_optional() {
    let src = r#"
variabel n = kosong
variabel terisi = {"dalam": {"nilai": "siap"}}
kembali [
    n?.dalam.nilai ?? "aman",
    terisi?.dalam.nilai ?? "gagal",
    n?.["kunci"][0] ?? 123
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Teks("aman".to_string()));
    assert_eq!(r[1], Value::Teks("siap".to_string()));
    assert_eq!(r[2], Value::Angka(123.0));
}

#[test]
fn b3_optional_chaining_galat_basis_bukan_kosong() {
    let err_call = eksekusi("variabel x = 42\nkembali x?.()").unwrap_err();
    assert!(err_call.contains("BAHAYA [FUNGSI]"), "{}", err_call);

    let err_idx = eksekusi("variabel x = 42\nkembali x?.[0]").unwrap_err();
    assert!(err_idx.contains("BAHAYA [TYPE]"), "{}", err_idx);
}

// ============================================================================
// B4: Variadic (`...args`) & Spread (`[...a]`, `{...k}`, `f(...xs)`)
// ============================================================================

#[test]
fn b4_variadic_dasar_dan_nol_argumen() {
    let src = r#"
fungsi jumlah_semua(...xs) {
    variabel total = 0
    untuk v dalam xs {
        total += v
    }
    kembali [panjang(xs), total]
}
fungsi tag(label, ...nilai) {
    kembali f"{label}:{panjang(nilai)}"
}
kembali [jumlah_semua(), jumlah_semua(10), jumlah_semua(1, 2, 3, 4), tag("x"), tag("y", 1, 2)]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![0.0, 0.0]);
    assert_eq!(daftar_angka(r[1].clone()), vec![1.0, 10.0]);
    assert_eq!(daftar_angka(r[2].clone()), vec![4.0, 10.0]);
    assert_eq!(r[3], Value::Teks("x:0".to_string()));
    assert_eq!(r[4], Value::Teks("y:2".to_string()));
}

#[test]
fn b4_variadic_dengan_default_dan_lambda() {
    let src = r#"
fungsi gabung_info(a, b = 10, ...sisa) {
    kembali [a, b, sisa]
}
variabel l = fungsi(...xs) { kembali panjang(xs) }
kembali [gabung_info(1), gabung_info(1, 2, 3, 4), l(9, 8, 7)]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    let Value::Daftar(r0) = &r[0] else { panic!() };
    assert_eq!(r0.borrow()[0], Value::Angka(1.0));
    assert_eq!(r0.borrow()[1], Value::Angka(10.0));
    assert_eq!(daftar_angka(r0.borrow()[2].clone()), vec![]);
    let Value::Daftar(r1) = &r[1] else { panic!() };
    assert_eq!(r1.borrow()[0], Value::Angka(1.0));
    assert_eq!(r1.borrow()[1], Value::Angka(2.0));
    assert_eq!(daftar_angka(r1.borrow()[2].clone()), vec![3.0, 4.0]);
    assert_eq!(r[2], Value::Angka(3.0));
}

#[test]
fn b4_variadic_galat_urutan_dan_default() {
    let err_mid = parse_atau_lex_error("fungsi f(...a, b) { kembali b }");
    assert!(err_mid.contains("BAHAYA [SYNTAX]"), "{}", err_mid);

    let err_def = parse_atau_lex_error("fungsi f(...a = []) { kembali a }");
    assert!(err_def.contains("BAHAYA [SYNTAX]"), "{}", err_def);
}

#[test]
fn b4_spread_daftar_dan_kamus_immutability() {
    let src = r#"
variabel a = [2, 3]
variabel b = [4, 5]
variabel gabung_list = [1, ...a, ...b, 6]

variabel k1 = {"x": 1, "y": 2}
variabel k2 = {"y": 99, "z": 3}
variabel gabung_kamus = {"w": 0, ...k1, ...k2}

kembali [
    gabung_list,
    a,
    k1["y"],
    gabung_kamus["w"],
    gabung_kamus["x"],
    gabung_kamus["y"],
    gabung_kamus["z"]
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(
        daftar_angka(r[0].clone()),
        vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]
    );
    assert_eq!(daftar_angka(r[1].clone()), vec![2.0, 3.0]);
    assert_eq!(r[2], Value::Angka(2.0));
    assert_eq!(r[3], Value::Angka(0.0));
    assert_eq!(r[4], Value::Angka(1.0));
    assert_eq!(r[5], Value::Angka(99.0));
    assert_eq!(r[6], Value::Angka(3.0));
}

#[test]
fn b4_spread_panggil_fungsi_dan_builtin() {
    let src = r#"
fungsi jumlah4(a, b, c, d) {
    kembali a + b + c + d
}
fungsi bungkus(...xs) {
    kembali jumlah4(...xs)
}
variabel tengah = [2, 3]
variabel h1 = jumlah4(1, ...tengah, 4)
variabel h2 = bungkus(10, ...[20, 30, 40])
variabel mn = min(...[5, 2, 9])
variabel mx = max(...[5, 2, 9])
cetak(...["satu-", "dua-", 3])
kembali [h1, h2, mn, mx]
"#;
    let (res, out) = jalankan_capture(src);
    assert_eq!(daftar_angka(res.unwrap()), vec![10.0, 100.0, 2.0, 9.0]);
    assert_eq!(out, vec!["satu-dua-3".to_string()]);
}

#[test]
fn b4_spread_galat_tipe() {
    let err_list = eksekusi("variabel x = [...42]").unwrap_err();
    assert!(err_list.contains("BAHAYA [TYPE]"), "{}", err_list);

    let err_dict = eksekusi("variabel k = {...[1, 2]}").unwrap_err();
    assert!(err_dict.contains("BAHAYA [TYPE]"), "{}", err_dict);

    let err_call = eksekusi("fungsi f(x) { kembali x }\nkembali f(...123)").unwrap_err();
    assert!(err_call.contains("BAHAYA [TYPE]"), "{}", err_call);
}

// ============================================================================
// B5: List & Dict Comprehensions (`[... untuk ... jika ...]`)
// ============================================================================

#[test]
fn b5_komprehensi_daftar_range_koleksi_filter() {
    let src = r#"
variabel rentang = [x * 2 untuk x dari 1 sampai 4]
variabel genap_kuadrat = [x * x untuk x dalam [1, 2, 3, 4, 5, 6] jika x % 2 == 0]
kembali [rentang, genap_kuadrat]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![2.0, 4.0, 6.0, 8.0]);
    assert_eq!(daftar_angka(r[1].clone()), vec![4.0, 16.0, 36.0]);
}

#[test]
fn b5_komprehensi_daftar_destruktur_dan_bersarang() {
    let src = r#"
variabel pasangan = [[1, 2], [3, 4], [5, 6]]
variabel jumlah_p = [a + b untuk [a, b] dalam pasangan]
variabel matriks = [[i * 10 + j untuk j dari 1 sampai 2] untuk i dari 1 sampai 2]
kembali [jumlah_p, matriks[0], matriks[1]]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![3.0, 7.0, 11.0]);
    assert_eq!(daftar_angka(r[1].clone()), vec![11.0, 12.0]);
    assert_eq!(daftar_angka(r[2].clone()), vec![21.0, 22.0]);
}

#[test]
fn b5_komprehensi_kamus_dasar_destruktur_filter() {
    let src = r#"
variabel data = [["apel", 2], ["jeruk", 0], ["mangga", 5]]
variabel hasil = {k: v * 10 untuk [k, v] dalam data jika v > 0}
variabel indeks = {f"k{i}": i * i untuk i dari 1 sampai 3}
kembali [hasil["apel"], hasil["mangga"], ada_kunci(hasil, "jeruk"), indeks["k2"], panjang(hasil)]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Angka(20.0));
    assert_eq!(r[1], Value::Angka(50.0));
    assert_eq!(r[2], Value::Bolean(false));
    assert_eq!(r[3], Value::Angka(4.0));
    assert_eq!(r[4], Value::Angka(2.0));
}

#[test]
fn b5_komprehensi_isolasi_cakupan_dan_capture_closure() {
    let src = r#"
variabel x = 100
variabel fns = [fungsi() { kembali x } untuk x dalam [10, 20, 30]]
kembali [x, fns[0](), fns[1](), fns[2]()]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![100.0, 10.0, 20.0, 30.0]
    );
}

#[test]
fn b5_komprehensi_kamus_galat_kunci_bukan_teks() {
    let err = eksekusi("variabel k = {x: x untuk x dalam [1, 2]}").unwrap_err();
    assert!(err.contains("BAHAYA [TYPE]"), "{}", err);
}

// ============================================================================
// B6: Pengulangan, `dalam`/`bukan dalam`, `panjang()`, Metode & Keyword Props
// ============================================================================

#[test]
fn b6_pengulangan_daftar_dan_teks_serta_galat() {
    let src = r#"
kembali [
    [0] * 4,
    3 * [1, 2],
    "ha" * 3,
    3 * "ab",
    [1] * 0,
    "x" * 0,
    "a" * -1,
    [1] * -2
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![0.0, 0.0, 0.0, 0.0]);
    assert_eq!(
        daftar_angka(r[1].clone()),
        vec![1.0, 2.0, 1.0, 2.0, 1.0, 2.0]
    );
    assert_eq!(r[2], Value::Teks("hahaha".to_string()));
    assert_eq!(r[3], Value::Teks("ababab".to_string()));
    assert_eq!(daftar_angka(r[4].clone()), vec![]);
    assert_eq!(r[5], Value::Teks("".to_string()));
    assert_eq!(r[6], Value::Teks("".to_string()));
    assert_eq!(daftar_angka(r[7].clone()), vec![]);

    let err_frac = eksekusi("kembali [1] * 1.5").unwrap_err();
    assert!(err_frac.contains("BAHAYA [TYPE]"), "{}", err_frac);

    let err_big = eksekusi("kembali \"a\" * 20000000").unwrap_err();
    assert!(err_big.contains("BAHAYA [MEMORY]"), "{}", err_big);
}

#[test]
fn b6_operator_dalam_dan_bukan_dalam() {
    let src = r#"
kembali [
    "ai" dalam "baim",
    "zz" dalam "baim",
    "zz" bukan dalam "baim",
    2 dalam [1, 2, 3],
    9 bukan dalam [1, 2, 3],
    "nama" dalam {"nama": "Ayu"},
    "umur" bukan dalam {"nama": "Ayu"}
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    for v in rows.borrow().iter() {
        assert!(matches!(v, Value::Bolean(_)), "{:?}", v);
    }
    let vals: Vec<bool> = rows
        .borrow()
        .iter()
        .map(|v| matches!(v, Value::Bolean(true)))
        .collect();
    assert_eq!(vals, vec![true, false, true, true, true, true, true]);

    let err_type = eksekusi("kembali 1 dalam 123").unwrap_err();
    assert!(err_type.contains("BAHAYA [TYPE]"), "{}", err_type);
}

#[test]
fn b6_fungsi_global_panjang_dan_galat() {
    assert!(bolean_equal(
        true,
        r#"kembali panjang("halo 🎉") == 6 dan panjang([1, 2, 3]) == 3 dan panjang({"a": 1, "b": 2}) == 2"#
    ));

    let err_type = eksekusi("kembali panjang(42)").unwrap_err();
    assert!(err_type.contains("BAHAYA [TYPE]"), "{}", err_type);
}

#[test]
fn b6_metode_daftar_dan_teks_lengkap() {
    let src = r#"
variabel d = [3, 1, 2]
d.tambah(4)
d.sisip(0, 9)
variabel diambil_akhir = d.ambil()
variabel diambil_awal = d.ambil(0)
variabel terurut = d.urutkan()
variabel hasil_peta = terurut.peta(fungsi(x) { kembali x * 10 })
variabel hasil_saring = hasil_peta.saring(fungsi(x) { kembali x >= 20 })
variabel hasil_lipat = terurut.lipat(0, fungsi(acc, x) { kembali acc + x })
variabel teks_gabung = ["a", "b", "c"].gabung("-")
variabel rata = d.rata_rata()
variabel jml = d.jumlah()
variabel idx_cari = terurut.cari(2)
variabel ada_tiga = d.ada(3)
variabel terbalik = terurut.balik()
d.hapus(3)
variabel sisa_hapus = panjang(d)
d.bersihkan()
variabel sisa_bersih = panjang(d)

variabel s = "  Halo Dunia  ".bersih()
variabel kata = s.kecil().pecah(" ")
variabel ganti_s = s.besar().ganti("HALO", "HAI")
variabel pot = "abcdef".potong(1, 4)
variabel ada_du = s.mengandung("Dunia")
variabel ulg = "yo".ulang(2)

kembali [
    diambil_akhir,
    diambil_awal,
    hasil_saring,
    hasil_lipat,
    teks_gabung,
    rata,
    jml,
    idx_cari,
    ada_tiga,
    terbalik,
    sisa_hapus,
    sisa_bersih,
    kata,
    ganti_s,
    pot,
    ada_du,
    ulg
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Angka(4.0));
    assert_eq!(r[1], Value::Angka(9.0));
    assert_eq!(daftar_angka(r[2].clone()), vec![20.0, 30.0]);
    assert_eq!(r[3], Value::Angka(6.0));
    assert_eq!(r[4], Value::Teks("a-b-c".to_string()));
    assert_eq!(r[5], Value::Angka(2.0));
    assert_eq!(r[6], Value::Angka(6.0));
    assert_eq!(r[7], Value::Angka(1.0));
    assert_eq!(r[8], Value::Bolean(true));
    assert_eq!(daftar_angka(r[9].clone()), vec![3.0, 2.0, 1.0]);
    assert_eq!(r[10], Value::Angka(2.0));
    assert_eq!(r[11], Value::Angka(0.0));
    assert_eq!(daftar_teks(r[12].clone()), vec!["halo", "dunia"]);
    assert_eq!(r[13], Value::Teks("HAI DUNIA".to_string()));
    assert_eq!(r[14], Value::Teks("bcd".to_string()));
    assert_eq!(r[15], Value::Bolean(true));
    assert_eq!(r[16], Value::Teks("yoyo".to_string()));
}

#[test]
fn b6_metode_kamus_dan_prioritas_kunci_data() {
    let src = r#"
variabel k = {"a": 1, "b": 2}
k.setel("c", 3)
variabel ks = k.kunci()
variabel ns = k.nilai()
variabel ps = k.pasangan()
variabel dap = k.dapatkan("x", 99)
variabel ada_b = k.ada_kunci("b")
variabel di_hapus = k.hapus_kunci("b")
variabel setelah_hapus = k.ada_kunci("b")
k.bersihkan()
variabel panjang_setelah_bersih = panjang(k)

# Kunci data kamus harus menang di atas nama metode / properti
variabel konflik = {"hapus_kunci": 123, "kunci": 456, "panjang": 789}
kembali [
    panjang(ks),
    panjang(ns),
    panjang(ps),
    dap,
    ada_b,
    di_hapus,
    setelah_hapus,
    panjang_setelah_bersih,
    konflik.hapus_kunci,
    konflik.kunci,
    konflik.panjang
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Angka(3.0));
    assert_eq!(r[1], Value::Angka(3.0));
    assert_eq!(r[2], Value::Angka(3.0));
    assert_eq!(r[3], Value::Angka(99.0));
    assert_eq!(r[4], Value::Bolean(true));
    assert_eq!(r[5], Value::Kosong);
    assert_eq!(r[6], Value::Bolean(false));
    assert_eq!(r[7], Value::Angka(0.0));
    assert_eq!(r[8], Value::Angka(123.0));
    assert_eq!(r[9], Value::Angka(456.0));
    assert_eq!(r[10], Value::Angka(789.0));
}

#[test]
fn b6_properti_kata_kunci_titik_dan_tanya_titik() {
    let src = r#"
variabel m = {"hapus": "ok", "dalam": 42, "kembali": benar}
variabel n = kosong
variabel d = [10, 20, 30]
variabel terhapus = d.hapus(20)
kembali [m.hapus, m?.hapus, m.dalam, n?.kembali, terhapus, d]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Teks("ok".to_string()));
    assert_eq!(r[1], Value::Teks("ok".to_string()));
    assert_eq!(r[2], Value::Angka(42.0));
    assert_eq!(r[3], Value::Kosong);
    assert_eq!(r[4], Value::Kosong);
    assert_eq!(daftar_angka(r[5].clone()), vec![10.0, 30.0]);
}

// ============================================================================
// Modul JSON (`impor "json"`)
// ============================================================================

#[test]
fn json_urai_semua_tipe_dan_utf8() {
    let src = r#"
impor "json"
variabel data = json.urai("{\"kosong\":null,\"ya\":true,\"tidak\":false,\"int\":42,\"des\":3.5,\"sci\":1e2,\"arr\":[1,\"a\\nb\"],\"emoji\":\"\\uD83D\\uDE80\"}")
kembali [
    data["kosong"],
    data["ya"],
    data["tidak"],
    data["int"],
    data["des"],
    data["sci"],
    data["arr"][0],
    data["arr"][1],
    data["emoji"]
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Kosong);
    assert_eq!(r[1], Value::Bolean(true));
    assert_eq!(r[2], Value::Bolean(false));
    assert_eq!(r[3], Value::Angka(42.0));
    assert_eq!(r[4], Value::Angka(3.5));
    assert_eq!(r[5], Value::Angka(100.0));
    assert_eq!(r[6], Value::Angka(1.0));
    assert_eq!(r[7], Value::Teks("a\nb".to_string()));
    assert_eq!(r[8], Value::Teks("🚀".to_string()));
}

#[test]
fn json_tulis_kompak_rapi_dan_roundtrip() {
    let src = r#"
impor "json"
variabel awal = {"aktif": benar, "kosong_val": kosong, "daftar": [1, 2, "halo"]}
variabel kompak = json.tulis(awal)
variabel rapi = json.tulis(awal, benar)
variabel balik = json.urai(rapi)
kembali [
    "\n" bukan dalam kompak,
    "\n" dalam rapi,
    balik["aktif"],
    balik["kosong_val"],
    balik["daftar"]
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(r[0], Value::Bolean(true));
    assert_eq!(r[1], Value::Bolean(true));
    assert_eq!(r[2], Value::Bolean(true));
    assert_eq!(r[3], Value::Kosong);
    let Value::Daftar(arr) = &r[4] else { panic!() };
    assert_eq!(arr.borrow()[0], Value::Angka(1.0));
    assert_eq!(arr.borrow()[1], Value::Angka(2.0));
    assert_eq!(arr.borrow()[2], Value::Teks("halo".to_string()));
}

#[test]
fn json_impor_selektif_dan_alias() {
    let src1 = r#"
dari "json" impor urai, tulis sebagai ke_json
variabel t = ke_json({"x": 7})
kembali urai(t)["x"]
"#;
    assert_eq!(compile_and_run(src1).unwrap(), Value::Angka(7.0));

    let src2 = r#"
impor "json" sebagai j
kembali j.urai("[10, 20]")[1]
"#;
    assert_eq!(compile_and_run(src2).unwrap(), Value::Angka(20.0));
}

#[test]
fn json_baca_dan_tulis_file_serta_sandbox() {
    let dir = std::env::temp_dir().join(format!("evn_json_test_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let src = r#"
impor "json"
json.tulis_file("data.json", {"kota": "Bandung", "skor": [10, 20]}, benar)
variabel hasil = json.baca_file("data.json")
kembali f"{hasil['kota']}:{hasil['skor'][1]}"
"#;
    let res = eksekusi_dir(&dir, src).unwrap();
    assert_eq!(res, Value::Teks("Bandung:20".to_string()));

    let err_sandbox = eksekusi_dir(
        &dir,
        "impor \"json\"\njson.tulis_file(\"../luar.json\", {\"a\": 1})",
    )
    .unwrap_err();
    assert!(err_sandbox.contains("BAHAYA"), "{}", err_sandbox);

    let err_read_sandbox = eksekusi_dir(
        &dir,
        "impor \"json\"\nkembali json.baca_file(\"../luar.json\")",
    )
    .unwrap_err();
    assert!(err_read_sandbox.contains("BAHAYA"), "{}", err_read_sandbox);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn json_galat_format_dan_nilai_tak_valid() {
    let err_parse = eksekusi("impor \"json\"\nkembali json.urai(\"{rusak\")").unwrap_err();
    assert!(err_parse.contains("BAHAYA [JSON]"), "{}", err_parse);

    let err_fn =
        eksekusi("impor \"json\"\nkembali json.tulis(fungsi() { kembali 1 })").unwrap_err();
    assert!(err_fn.contains("BAHAYA [JSON]"), "{}", err_fn);

    let err_inf = eksekusi("impor \"json\"\nkembali json.tulis(10 ** 309)").unwrap_err();
    assert!(err_inf.contains("BAHAYA [JSON]"), "{}", err_inf);
}
