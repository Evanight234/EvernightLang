mod common;

use common::{buat_fixture_impor, eksekusi_dir};
use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Value, Vm};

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

fn compile_error(sumber: &str) -> String {
    let tokens = Lexer::new(sumber).scan_tokens().unwrap();
    let ast = Parser::new(tokens).parse().unwrap();
    let mut compiler = Compiler::new();
    compiler
        .compile_checked(&ast)
        .expect_err("seharusnya gagal kompilasi")
        .to_string()
}

fn parse_error(sumber: &str) -> String {
    let tokens = Lexer::new(sumber).scan_tokens().unwrap();
    Parser::new(tokens)
        .parse()
        .expect_err("seharusnya gagal parse")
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
// A5: Short-Circuit Logika Boolean Murni (`dan` / `atau`)
// ============================================================================

#[test]
fn a5_short_circuit_hindari_pembagian_nol() {
    let r1 = compile_and_run("kembali salah dan (1 / 0 == 1)");
    assert!(matches!(r1, Ok(Value::Bolean(false))), "{:?}", r1);

    let r2 = compile_and_run("kembali benar atau (1 / 0 == 1)");
    assert!(matches!(r2, Ok(Value::Bolean(true))), "{:?}", r2);
}

#[test]
fn a5_short_circuit_tidak_panggil_efek_samping() {
    let src = r#"
variabel panggilan = 0
fungsi efek(hasil) {
    panggilan += 1
    kembali hasil
}
variabel r1 = salah dan efek(benar)
variabel r2 = benar atau efek(salah)
kembali [panggilan, r1, r2]
"#;
    let res = compile_and_run(src).unwrap();
    match res {
        Value::Daftar(d) => {
            let b = d.borrow();
            assert!(matches!(b[0], Value::Angka(0.0)), "{:?}", b[0]);
            assert!(matches!(b[1], Value::Bolean(false)), "{:?}", b[1]);
            assert!(matches!(b[2], Value::Bolean(true)), "{:?}", b[2]);
        }
        other => panic!("bukan Daftar: {:?}", other),
    }
}

#[test]
fn a5_kiri_dievaluasi_tepat_sekali() {
    let src = r#"
variabel hitung = 0
fungsi kiri(val) {
    hitung += 1
    kembali val
}
variabel r = kiri(salah) dan benar
kembali [hitung, r]
"#;
    let res = compile_and_run(src).unwrap();
    match res {
        Value::Daftar(d) => {
            let b = d.borrow();
            assert!(matches!(b[0], Value::Angka(1.0)), "{:?}", b[0]);
            assert!(matches!(b[1], Value::Bolean(false)), "{:?}", b[1]);
        }
        other => panic!("bukan Daftar: {:?}", other),
    }
}

#[test]
fn a5_hasil_boolean_murni() {
    let src = r#"
kembali [
    1 dan 2,
    0 atau "abc",
    "" atau 0,
    [1] dan {"k": 1},
    kosong dan "a"
]
"#;
    let res = compile_and_run(src).unwrap();
    match res {
        Value::Daftar(d) => {
            let bools: Vec<bool> = d
                .borrow()
                .iter()
                .map(|v| match v {
                    Value::Bolean(b) => *b,
                    other => panic!("harus Bolean murni, dapat: {:?}", other),
                })
                .collect();
            assert_eq!(bools, vec![true, true, false, true, false]);
        }
        other => panic!("{:?}", other),
    }
}

#[test]
fn a5_presedensi_dan_rantai_logika() {
    let r =
        compile_and_run("kembali (bukan salah dan benar) dan (benar atau salah dan (1 / 0 == 1))");
    assert!(matches!(r, Ok(Value::Bolean(true))), "{:?}", r);
}

// ============================================================================
// A3: Immutability Dangkal `tetap`
// ============================================================================

#[test]
fn a3_tetap_global_tolak_ubah_dan_compound() {
    for op in ["=", "+=", "-=", "*=", "/="] {
        let src = format!("tetap x = 10\nx {} 2\n", op);
        let err = compile_and_run(&src).expect_err("seharusnya gagal");
        assert!(err.contains("VARIABLE"), "op '{}': {}", op, err);
    }
}

#[test]
fn a3_tetap_global_tolak_redekarasi() {
    let err = compile_and_run("tetap x = 10\ntetap x = 20").expect_err("seharusnya gagal");
    assert!(err.contains("VARIABLE"), "{}", err);
}

#[test]
fn a3_tetap_lokal_tolak_ubah_dan_redekarasi() {
    let err1 = compile_error("fungsi f() {\n    tetap x = 10\n    x = 20\n    kembali x\n}");
    assert!(err1.contains("VARIABLE"), "{}", err1);

    let err2 = compile_error("fungsi f() {\n    tetap x = 10\n    x += 5\n    kembali x\n}");
    assert!(err2.contains("VARIABLE"), "{}", err2);

    let err3 = compile_error("fungsi f() {\n    tetap x = 10\n    tetap x = 20\n    kembali x\n}");
    assert!(err3.contains("VARIABLE"), "{}", err3);
}

#[test]
fn a3_tetap_upvalue_tolak_ubah_bersarang() {
    let err1 = compile_error(
        r#"
fungsi luar() {
    tetap n = 5
    kembali fungsi() {
        n = 6
        kembali n
    }
}
"#,
    );
    assert!(err1.contains("VARIABLE"), "{}", err1);

    let err2 = compile_error(
        r#"
fungsi luar() {
    tetap n = 5
    kembali fungsi() {
        kembali fungsi() {
            n += 1
            kembali n
        }
    }
}
"#,
    );
    assert!(err2.contains("VARIABLE"), "{}", err2);
}

#[test]
fn a3_tetap_run_incremental_lintas_sel() {
    let mut vm = Vm::new();

    let exec = |vm: &mut Vm, code: &str| -> Result<Value, String> {
        let tokens = Lexer::new(code).scan_tokens().map_err(|e| e.to_string())?;
        let ast = Parser::new(tokens).parse().map_err(|e| e.to_string())?;
        let mut compiler = Compiler::new();
        compiler.compile_checked(&ast).map_err(|e| e.to_string())?;
        vm.run_incremental(compiler.chunk)
            .map_err(|e| e.to_string())
    };

    exec(&mut vm, "tetap k = 42").unwrap();
    let e1 = exec(&mut vm, "k = 99").expect_err("sel 2 tidak boleh ubah tetap");
    assert!(e1.contains("VARIABLE"), "{}", e1);

    let e2 = exec(&mut vm, "tetap k = 100").expect_err("sel 3 tidak boleh re-deklarasi tetap");
    assert!(e2.contains("VARIABLE"), "{}", e2);

    let val = exec(&mut vm, "kembali k").unwrap();
    assert!(matches!(val, Value::Angka(42.0)), "{:?}", val);
}

#[test]
fn a3_tetap_shallow_koleksi_boleh_dimutasi() {
    let src = r#"
tetap d = [1, 2]
tambah(d, 3)
d[0] = 9
tetap k = {"a": 1}
k.b = 2
k["a"] = 5
kembali [d[0], d[2], k.a, k.b]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![9.0, 3.0, 5.0, 2.0]
    );
}

#[test]
fn a3_tetap_shadowing_blok_dalam_aman() {
    let src = r#"
tetap x = 10
variabel dalam_hasil = 0
jika benar {
    tetap x = 99
    dalam_hasil = x
}
kembali [x, dalam_hasil]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![10.0, 99.0]
    );
}

// ============================================================================
// A1: Slicing `a[awal:akhir:langkah]`
// ============================================================================

#[test]
fn a1_slicing_daftar_variasi() {
    let src = r#"
variabel a = [10, 20, 30, 40, 50]
kembali [
    a[1:4],
    a[:3],
    a[2:],
    a[::2],
    a[::-1],
    a[-3:],
    a[4:1:-1],
    a[-100:100],
    a[10:20],
    a[3:1]
]
"#;
    let res = compile_and_run(src).unwrap();
    let Value::Daftar(outer) = res else {
        panic!("bukan Daftar");
    };
    let rows: Vec<Vec<f64>> = outer
        .borrow()
        .iter()
        .map(|v| daftar_angka(v.clone()))
        .collect();
    assert_eq!(rows[0], vec![20.0, 30.0, 40.0]);
    assert_eq!(rows[1], vec![10.0, 20.0, 30.0]);
    assert_eq!(rows[2], vec![30.0, 40.0, 50.0]);
    assert_eq!(rows[3], vec![10.0, 30.0, 50.0]);
    assert_eq!(rows[4], vec![50.0, 40.0, 30.0, 20.0, 10.0]);
    assert_eq!(rows[5], vec![30.0, 40.0, 50.0]);
    assert_eq!(rows[6], vec![50.0, 40.0, 30.0]);
    assert_eq!(rows[7], vec![10.0, 20.0, 30.0, 40.0, 50.0]);
    assert!(rows[8].is_empty());
    assert!(rows[9].is_empty());
}

#[test]
fn a1_slicing_salinan_independen() {
    let src = r#"
variabel asli = [1, 2, 3]
variabel salin = asli[:]
salin[0] = 99
kembali [asli[0], salin[0]]
"#;
    assert_eq!(daftar_angka(compile_and_run(src).unwrap()), vec![1.0, 99.0]);
}

#[test]
fn a1_slicing_teks_ascii_dan_unicode() {
    let src = r#"
variabel s = "Evernight"
variabel u = "A✨B🚀C"
kembali [
    s[0:4],
    s[4:],
    s[::-1],
    u[1:4],
    u[::-1],
    u[::2]
]
"#;
    assert_eq!(
        daftar_teks(compile_and_run(src).unwrap()),
        vec!["Ever", "night", "thginrevE", "✨B🚀", "C🚀B✨A", "ABC"]
    );
}

#[test]
fn a1_slicing_larik_1d_dan_2d() {
    let src = r#"
dari "matra.larik" impor larik
variabel v = larik([10, 20, 30, 40, 50])
variabel v_iris = v[1:4]
variabel v_balik = v[::-1]

variabel m = larik([[1, 2], [3, 4], [5, 6]])
variabel m_iris = m[0:2]
variabel m_balik = m[::-1]

kembali [
    v_iris.ke_daftar(),
    v_balik.ke_daftar(),
    m_iris[1].ke_daftar(),
    m_balik[0].ke_daftar()
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![20.0, 30.0, 40.0]);
    assert_eq!(
        daftar_angka(r[1].clone()),
        vec![50.0, 40.0, 30.0, 20.0, 10.0]
    );
    assert_eq!(daftar_angka(r[2].clone()), vec![3.0, 4.0]);
    assert_eq!(daftar_angka(r[3].clone()), vec![5.0, 6.0]);
}

#[test]
fn a1_slicing_galat_step_nol_tipe_dan_assign() {
    let e_step = compile_and_run("kembali [1, 2, 3][::0]").expect_err("step 0 harus error");
    assert!(e_step.contains("INDEX"), "{}", e_step);

    let e_type = compile_and_run("kembali (123)[0:1]").expect_err("tipe bukan sekuens");
    assert!(e_type.contains("TYPE"), "{}", e_type);

    let e_assign = compile_error("variabel a = [1, 2, 3]\na[0:2] = [9, 8]");
    assert!(e_assign.contains("SYNTAX"), "{}", e_assign);
}

// ============================================================================
// A4: Selective Import Dua Gaya + Alias + Shadowing + Matra + Stdlib
// ============================================================================

#[test]
fn a4_selective_import_dua_gaya_dan_alias() {
    let dir = buat_fixture_impor();
    let r1 = eksekusi_dir(
        dir,
        "dari \"helper_a\" impor tambah, kali\nkembali tambah(2, 3) + kali(4, 5)",
    );
    assert!(matches!(r1, Ok(Value::Angka(25.0))), "{:?}", r1);

    let r2 = eksekusi_dir(
        dir,
        "impor tambah sebagai tmb, kali sebagai kl dari \"helper_a\"\nkembali tmb(7, 8) + kl(2, 3)",
    );
    assert!(matches!(r2, Ok(Value::Angka(21.0))), "{:?}", r2);

    let r3 = eksekusi_dir(
        dir,
        "dari \"sub/helper_b\" impor kurang sebagai krg\nkembali krg(10, 3)",
    );
    assert!(matches!(r3, Ok(Value::Angka(7.0))), "{:?}", r3);
}

#[test]
fn a4_selective_import_tidak_cemari_simbol_lain() {
    let dir = buat_fixture_impor();
    let err = eksekusi_dir(dir, "dari \"helper_a\" impor tambah\nkembali kali(2, 3)")
        .expect_err("kali tidak diimpor");
    assert!(err.contains("VARIABLE"), "{}", err);

    let r_mod = eksekusi_dir(dir, "dari \"helper_c\" impor lipat\nkembali lipat(3)");
    assert!(matches!(r_mod, Ok(Value::Angka(6.0))), "{:?}", r_mod);
}

#[test]
fn a4_selective_import_shadow_builtin_tambah() {
    let dir = buat_fixture_impor();
    let r = eksekusi_dir(
        dir,
        "dari \"helper_a\" impor tambah\nkembali tambah(10, 15)",
    );
    assert!(matches!(r, Ok(Value::Angka(25.0))), "{:?}", r);
}

#[test]
fn a4_selective_import_dalam_fungsi_lokal() {
    let dir = buat_fixture_impor();
    let r = eksekusi_dir(
        dir,
        r#"
fungsi hitung() {
    dari "helper_a" impor tambah sebagai tmb
    kembali tmb(4, 9)
}
kembali hitung()
"#,
    );
    assert!(matches!(r, Ok(Value::Angka(13.0))), "{:?}", r);
}

#[test]
fn a4_selective_import_matra_dan_stdlib() {
    let src = r#"
dari "matematika" impor akar sebagai ak, pi
dari "string" impor besar, pecah
dari "daftar" impor balik
impor kunci dari "kamus"
dari "utilitas" impor adalah_angka
dari "matra" impor tabel
dari "matra.larik" impor jumlah sebagai jml_larik, larik

variabel arr = larik([1, 2, 3])
variabel df = tabel({"x": [1, 2]})
kembali [
    ak(16),
    besar("ok"),
    pecah("a,b", ",").panjang,
    balik([1, 2])[0],
    kunci({"satu": 1})[0],
    adalah_angka(pi),
    jml_larik(arr),
    df.ke_daftar()[0].x
]
"#;
    let res = compile_and_run(src);
    assert!(res.is_ok(), "{:?}", res);
    let Value::Daftar(d) = res.unwrap() else {
        panic!("bukan Daftar");
    };
    let b = d.borrow();
    assert!(matches!(b[0], Value::Angka(4.0)), "{:?}", b[0]);
    assert!(matches!(&b[1], Value::Teks(s) if s == "OK"), "{:?}", b[1]);
    assert!(matches!(b[2], Value::Angka(2.0)), "{:?}", b[2]);
    assert!(matches!(b[3], Value::Angka(2.0)), "{:?}", b[3]);
    assert!(matches!(&b[4], Value::Teks(s) if s == "satu"), "{:?}", b[4]);
    assert!(matches!(b[5], Value::Bolean(true)), "{:?}", b[5]);
    assert!(matches!(b[6], Value::Angka(6.0)), "{:?}", b[6]);
    assert!(matches!(b[7], Value::Angka(1.0)), "{:?}", b[7]);
}

#[test]
fn a4_selective_import_simbol_hilang_key_error() {
    let dir = buat_fixture_impor();
    let err = eksekusi_dir(dir, "dari \"helper_a\" impor simbol_ghaib")
        .expect_err("simbol hilang harus KEY");
    assert!(err.contains("KEY"), "{}", err);
}

// ============================================================================
// A2: Parameter Default
// ============================================================================

#[test]
fn a2_parameter_default_dasar_dan_dependen() {
    let src = r#"
fungsi hitung(a, b = a * 2, c = b + 1) {
    kembali [a, b, c]
}
kembali [hitung(5), hitung(5, 3), hitung(5, 3, 9)]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![5.0, 10.0, 11.0]);
    assert_eq!(daftar_angka(r[1].clone()), vec![5.0, 3.0, 4.0]);
    assert_eq!(daftar_angka(r[2].clone()), vec![5.0, 3.0, 9.0]);
}

#[test]
fn a2_parameter_default_anonim_dan_kosong_eksplisit() {
    let src = r#"
variabel pangkat_fn = fungsi(x, n = 2) {
    kembali x ** n
}
fungsi cek_kosong(a = 99) {
    kembali a
}
kembali [pangkat_fn(3), pangkat_fn(3, 3), cek_kosong(), cek_kosong(kosong)]
"#;
    let Value::Daftar(d) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let b = d.borrow();
    assert!(matches!(b[0], Value::Angka(9.0)));
    assert!(matches!(b[1], Value::Angka(27.0)));
    assert!(matches!(b[2], Value::Angka(99.0)));
    assert!(matches!(b[3], Value::Kosong));
}

#[test]
fn a2_parameter_default_evaluasi_segar_tiap_panggilan() {
    let src = r#"
fungsi kumpul(x, wadah = []) {
    tambah(wadah, x)
    kembali wadah
}
variabel a = kumpul(1)
variabel b = kumpul(2)
kembali [a, b]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![1.0]);
    assert_eq!(daftar_angka(r[1].clone()), vec![2.0]);
}

#[test]
fn a2_parameter_default_arity_dan_hof() {
    let e_kurang = compile_and_run("fungsi f(a, b = 10) { kembali a + b }\nkembali f()")
        .expect_err("kurang argumen");
    assert!(e_kurang.contains("FUNGSI"), "{}", e_kurang);

    let e_lebih = compile_and_run("fungsi f(a, b = 10) { kembali a + b }\nkembali f(1, 2, 3)")
        .expect_err("kebanyakan argumen");
    assert!(e_lebih.contains("FUNGSI"), "{}", e_lebih);

    let hof_src = r#"
variabel p = peta([1, 2, 3], fungsi(x, k = 10) { kembali x + k })
variabel s = saring([1, 2, 3, 4], fungsi(x, batas = 2) { kembali x > batas })
variabel l = lipat([1, 2, 3], 0, fungsi(acc, x, pengali = 2) { kembali acc + x * pengali })
variabel total = 0
setiap([1, 2, 3], fungsi(x, tambah_v = 1) { total += x + tambah_v })
kembali [p, s, l, total]
"#;
    let Value::Daftar(res) = compile_and_run(hof_src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = res.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![11.0, 12.0, 13.0]);
    assert_eq!(daftar_angka(r[1].clone()), vec![3.0, 4.0]);
    assert!(matches!(r[2], Value::Angka(12.0)), "{:?}", r[2]);
    assert!(matches!(r[3], Value::Angka(9.0)), "{:?}", r[3]);
}

#[test]
fn a2_parameter_default_validasi_parse() {
    let e_urutan = parse_error("fungsi f(a = 1, b) { kembali a + b }");
    assert!(e_urutan.contains("SYNTAX"), "{}", e_urutan);

    let e_dup1 = parse_error("fungsi f(a, a = 1) { kembali a }");
    assert!(e_dup1.contains("SYNTAX"), "{}", e_dup1);

    let e_dup2 = parse_error("fungsi f(a, a) { kembali a }");
    assert!(e_dup2.contains("SYNTAX"), "{}", e_dup2);
}

// ============================================================================
// A6: Closure Leksikal Sejati
// ============================================================================

#[test]
fn a6_closure_factory_dan_shared_state() {
    let src = r#"
fungsi buat_akun(awal) {
    variabel saldo = awal
    fungsi setor(x) {
        saldo += x
        kembali saldo
    }
    fungsi cek() {
        kembali saldo
    }
    kembali [setor, cek]
}

variabel a1 = buat_akun(10)
variabel a2 = buat_akun(100)
variabel s1 = a1[0]
variabel c1 = a1[1]
variabel s2 = a2[0]
variabel c2 = a2[1]
kembali [s1(5), c1(), s2(20), c2(), c1()]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![15.0, 15.0, 120.0, 120.0, 15.0]
    );
}

#[test]
fn a6_closure_tiga_tingkat_dan_rekursi_bersarang() {
    let src = r#"
fungsi tingkat1(a) {
    variabel b = 2
    kembali fungsi(c) {
        kembali fungsi(d) {
            kembali a + b + c + d
        }
    }
}

fungsi hitung_fib(skala, n) {
    fungsi fib(k) {
        jika k <= 1 {
            kembali k
        }
        kembali fib(k - 1) + fib(k - 2)
    }
    kembali fib(n) * skala
}

kembali [tingkat1(1)(3)(4), hitung_fib(3, 6)]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![10.0, 24.0]
    );
}

#[test]
fn a6_closure_capture_per_iterasi_untuk_range_dan_koleksi() {
    let src = r#"
variabel fn_range = []
untuk i dari 1 sampai 3 {
    tambah(fn_range, fungsi() { kembali i })
}

variabel fn_koleksi = []
untuk nama dalam ["satu", "dua", "tiga"] {
    tambah(fn_koleksi, fungsi() { kembali nama })
}

kembali [
    [fn_range[0](), fn_range[1](), fn_range[2]()],
    [fn_koleksi[0](), fn_koleksi[1](), fn_koleksi[2]()]
]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![1.0, 2.0, 3.0]);
    assert_eq!(daftar_teks(r[1].clone()), vec!["satu", "dua", "tiga"]);
}

#[test]
fn a6_closure_untuk_dengan_lanjut_dan_berhenti() {
    let src = r#"
variabel fns = []
untuk i dari 1 sampai 5 {
    jika i == 2 {
        lanjut
    }
    jika i == 5 {
        berhenti
    }
    tambah(fns, fungsi() { kembali i })
}
kembali [fns[0](), fns[1](), fns[2]()]
"#;
    assert_eq!(
        daftar_angka(compile_and_run(src).unwrap()),
        vec![1.0, 3.0, 4.0]
    );
}

#[test]
fn a6_closure_hof_unwinding_dan_default_upvalue() {
    let src = r#"
# Closure menangkap variabel ke dalam HOF
variabel pengali = 4
variabel hasil_hof = peta([1, 2, 3], fungsi(x) { kembali x * pengali })

# Unwinding coba/tangkap menutup upvalue lokal sebelum stack dipotong
variabel f_err = kosong
variabel dari_tangkap = 0
coba {
    variabel rahasia = 77
    f_err = fungsi() { kembali rahasia }
    lempar "pecah"
} tangkap(e) {
    dari_tangkap = f_err()
}

# Closure + default parameter membaca upvalue secara dinamis
variabel basis = 10
variabel f_def = fungsi(x, y = basis + 5) { kembali x + y }
basis = 20

kembali [hasil_hof, dari_tangkap, f_err(), f_def(2)]
"#;
    let Value::Daftar(rows) = compile_and_run(src).unwrap() else {
        panic!("bukan Daftar");
    };
    let r = rows.borrow();
    assert_eq!(daftar_angka(r[0].clone()), vec![4.0, 8.0, 12.0]);
    assert!(matches!(r[1], Value::Angka(77.0)), "{:?}", r[1]);
    assert!(matches!(r[2], Value::Angka(77.0)), "{:?}", r[2]);
    assert!(matches!(r[3], Value::Angka(27.0)), "{:?}", r[3]);
}
