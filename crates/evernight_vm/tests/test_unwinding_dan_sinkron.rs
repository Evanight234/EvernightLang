use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Value, Vm};
use std::rc::Rc;

fn eval_prog(src: &str) -> Result<Value, String> {
    let tokens = Lexer::new(src).scan_tokens().map_err(|e| e.to_string())?;
    let ast = Parser::new(tokens).parse().map_err(|e| e.to_string())?;
    let mut compiler = Compiler::new();
    compiler.compile_checked(&ast).map_err(|e| e.to_string())?;
    let mut vm = Vm::new();
    vm.run(compiler.chunk).map_err(|e| e.to_string())
}

fn compile_only(src: &str) -> evernight_vm::Chunk {
    let tokens = Lexer::new(src).scan_tokens().unwrap();
    let ast = Parser::new(tokens).parse().unwrap();
    let mut compiler = Compiler::new();
    compiler.compile_checked(&ast).unwrap();
    compiler.chunk
}

#[test]
fn unwind_lintas_fungsi_dua_dan_tiga_tingkat() {
    let src = r#"
fungsi level3(bagi_nol) {
    jika bagi_nol {
        kembali 10 / 0
    }
    lempar "galat dari level 3"
}

fungsi level2(bagi_nol) {
    variabel tmp = [1, 2, 3]
    kembali level3(bagi_nol) + panjang(tmp)
}

fungsi level1(bagi_nol) {
    kembali level2(bagi_nol)
}

variabel tangkap1 = ""
coba {
    level1(salah)
} tangkap(err) {
    tangkap1 = err
}

variabel tangkap2 = ""
coba {
    level1(benar)
} tangkap(err) {
    tangkap2 = err
}

kembali [tangkap1, tangkap2]
"#;
    let Value::Daftar(d) = eval_prog(src).unwrap() else {
        panic!("bukan daftar");
    };
    let b = d.borrow();
    assert_eq!(b[0], Value::Teks("galat dari level 3".to_string()));
    assert!(
        b[1].to_string().contains("nol"),
        "seharusnya tangkap pembagian nol: {:?}",
        b[1]
    );
}

#[test]
fn unwind_rekursif_chunk_sama_menjaga_handler_luar() {
    let src = r#"
fungsi rekursif(n) {
    jika n == 0 {
        lempar "pecah di dasar"
    }
    variabel catatan = ""
    coba {
        catatan = rekursif(n - 1)
    } tangkap(e) {
        catatan = f"n={n}:{e}"
    }
    jika n == 1 {
        lempar catatan
    }
    kembali catatan
}

variabel akhir = ""
coba {
    akhir = rekursif(3)
} tangkap(e) {
    akhir = f"luar:{e}"
}
kembali akhir
"#;
    let res = eval_prog(src).unwrap();
    assert_eq!(res, Value::Teks("n=2:n=1:pecah di dasar".to_string()));
}

#[test]
fn unwind_dalam_hof_peta_saring_lipat_dan_pending_bersih() {
    let src = r#"
variabel sebelum = ""
coba {
    peta([1, 2, 3], fungsi(x) {
        jika x == 2 {
            lempar "berhenti di peta"
        }
        kembali x * 10
    })
} tangkap(e) {
    sebelum = e
}

variabel sesudah = lipat([1, 2, 3, 4], 0, fungsi(acc, x) {
    kembali acc + x
})
variabel peta_aman = peta([10, 20], fungsi(x) { kembali x + 1 })
kembali [sebelum, sesudah, peta_aman]
"#;
    let Value::Daftar(d) = eval_prog(src).unwrap() else {
        panic!("bukan daftar");
    };
    let b = d.borrow();
    assert_eq!(b[0], Value::Teks("berhenti di peta".to_string()));
    assert_eq!(b[1], Value::Angka(10.0));
    let Value::Daftar(p) = &b[2] else { panic!() };
    assert_eq!(*p.borrow(), vec![Value::Angka(11.0), Value::Angka(21.0)]);
}

#[test]
fn unwind_menutup_upvalue_lintas_fungsi() {
    let src = r#"
variabel getter = kosong
fungsi pembuat() {
    variabel rahasia = 123
    getter = fungsi() { kembali rahasia }
    rahasia = 456
    lempar "keluar lewat lempar"
}

variabel pesan = ""
coba {
    pembuat()
} tangkap(e) {
    pesan = e
}
kembali [pesan, getter()]
"#;
    let Value::Daftar(d) = eval_prog(src).unwrap() else {
        panic!("bukan daftar");
    };
    let b = d.borrow();
    assert_eq!(b[0], Value::Teks("keluar lewat lempar".to_string()));
    assert_eq!(b[1], Value::Angka(456.0));
}

#[test]
fn unwind_kunci_hilang_di_fungsi_dalam() {
    let src = r#"
fungsi ambil_dalam(k) {
    kembali k["tidak_ada"]
}

variabel ketangkap = ""
coba {
    ambil_dalam({"ada": 1})
} tangkap(e) {
    ketangkap = e
}
kembali ketangkap
"#;
    let res = eval_prog(src).unwrap();
    assert!(
        res.to_string().contains("tidak_ada"),
        "seharusnya tangkap key error: {:?}",
        res
    );
}

#[test]
fn sinkron_panggil_closure_variadic_dan_hof() {
    let src = r#"
fungsi buat_akumulator(awal) {
    variabel total = awal
    kembali fungsi(...nilai) {
        variabel baru = peta(nilai, fungsi(x) { kembali x * 2 })
        untuk v dalam baru {
            total += v
        }
        kembali total
    }
}
kembali buat_akumulator(10)
"#;
    let chunk = compile_only(src);
    let mut vm = Vm::new();
    let cb = vm.run(chunk).unwrap();

    let r1 = vm
        .panggil_nilai_sinkron(cb.clone(), vec![Value::Angka(1.0), Value::Angka(2.0)], 1)
        .unwrap();
    assert_eq!(r1, Value::Angka(16.0));

    let r2 = vm
        .panggil_nilai_sinkron(cb, vec![Value::Angka(5.0)], 1)
        .unwrap();
    assert_eq!(r2, Value::Angka(26.0));
}

#[test]
fn sinkron_tangkap_internal_berhasil_dan_luar_tidak_bocor() {
    let src_tangkap = r#"
fungsi aman(x) {
    coba {
        jika x == 0 { lempar "nol" }
        kembali x * 3
    } tangkap(e) {
        kembali f"ditangkap:{e}"
    }
}
kembali aman
"#;
    let mut vm = Vm::new();
    let f_aman = vm.run(compile_only(src_tangkap)).unwrap();
    let res_ok = vm
        .panggil_nilai_sinkron(f_aman.clone(), vec![Value::Angka(4.0)], 1)
        .unwrap();
    assert_eq!(res_ok, Value::Angka(12.0));
    let res_caught = vm
        .panggil_nilai_sinkron(f_aman, vec![Value::Angka(0.0)], 1)
        .unwrap();
    assert_eq!(res_caught, Value::Teks("ditangkap:nol".to_string()));

    let src_lepas = r#"
fungsi meledak() {
    lempar "ledakan tak tertangkap"
}
kembali meledak
"#;
    let f_boom = vm.run(compile_only(src_lepas)).unwrap();
    let err = vm
        .panggil_nilai_sinkron(f_boom, vec![], 1)
        .expect_err("seharusnya mengembalikan Err saat tidak ditangkap internal");
    assert!(err.to_string().contains("ledakan tak tertangkap"));

    // Pastikan VM masih sehat setelah Err pada panggil_nilai_sinkron
    let src_sehat = r#"fungsi halo(n) { kembali n + 1 } kembali halo"#;
    let f_sehat = vm.run_incremental(compile_only(src_sehat)).unwrap();
    let ok = vm
        .panggil_nilai_sinkron(f_sehat, vec![Value::Angka(41.0)], 1)
        .unwrap();
    assert_eq!(ok, Value::Angka(42.0));
}

#[test]
fn sinkron_panggil_metode_asli_hof_dan_teks() {
    let mut vm = Vm::new();
    let d_val = vm.run(compile_only("kembali [1, 2, 3]")).unwrap();
    let Value::Daftar(d_rc) = d_val.clone() else {
        panic!();
    };
    let cb = vm
        .run_incremental(compile_only("kembali fungsi(x) { kembali x * 10 }"))
        .unwrap();

    // Simulasi pemanggilan MetodeAsli lewat panggil_nilai_sinkron
    let metode = Value::MetodeAsli {
        name: "peta".to_string(),
        id: evernight_vm::coll_methods::DAFTAR_METHOD_PETA,
        target: Box::new(Value::Daftar(Rc::clone(&d_rc))),
    };
    let hasil = vm.panggil_nilai_sinkron(metode, vec![cb], 1).unwrap();
    let Value::Daftar(out_rc) = hasil else {
        panic!("bukan daftar");
    };
    assert_eq!(
        *out_rc.borrow(),
        vec![Value::Angka(10.0), Value::Angka(20.0), Value::Angka(30.0)]
    );
}
