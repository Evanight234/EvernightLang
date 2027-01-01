use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Value, Vm};

fn eksekusi_output(sumber: &str) -> (Result<Value, String>, Vec<String>) {
    let tokens = match Lexer::new(sumber).scan_tokens() {
        Ok(t) => t,
        Err(e) => return (Err(e.to_string()), Vec::new()),
    };
    let ast = match Parser::new(tokens).parse() {
        Ok(a) => a,
        Err(e) => return (Err(e.to_string()), Vec::new()),
    };
    let mut compiler = Compiler::new();
    if let Err(e) = compiler.compile(&ast) {
        return (Err(e.to_string()), Vec::new());
    }
    let mut vm = Vm::new();
    vm.set_capture_output(true);
    let res = vm.run(compiler.chunk).map_err(|e| e.to_string());
    let out = vm.take_captured_output();
    (res, out)
}

#[test]
fn test_pisah_data_dan_stratifikasi() {
    let kode = r##"
        impor "matra" sebagai mt

        # 10 sampel dengan 2 fitur
        variabel X = mt.larik([
            [1.0, 2.0], [2.0, 3.0], [3.0, 4.0], [4.0, 5.0], [5.0, 6.0],
            [6.0, 7.0], [7.0, 8.0], [8.0, 9.0], [9.0, 10.0], [10.0, 11.0]
        ])
        variabel y = [0, 0, 0, 0, 0, 1, 1, 1, 1, 1]

        variabel hasil = mt.pisah_data(X, y, 0.2, 42, benar)
        variabel X_latih = hasil[0]
        variabel X_uji = hasil[1]
        variabel y_latih = hasil[2]
        variabel y_uji = hasil[3]

        kembali [X_latih.bentuk, X_uji.bentuk, y_latih.panjang, y_uji.panjang]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal pisah_data: {:?}", res.err());
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        // X_latih bentuk [8, 2]
        if let Value::Daftar(b) = &list[0] {
            assert_eq!(b.borrow()[0], Value::Angka(8.0));
            assert_eq!(b.borrow()[1], Value::Angka(2.0));
        } else {
            panic!("X_latih.bentuk bukan daftar");
        }
        // X_uji bentuk [2, 2]
        if let Value::Daftar(b) = &list[1] {
            assert_eq!(b.borrow()[0], Value::Angka(2.0));
            assert_eq!(b.borrow()[1], Value::Angka(2.0));
        }
        // y_latih panjang 8
        assert_eq!(list[2], Value::Angka(8.0));
        // y_uji panjang 2
        assert_eq!(list[3], Value::Angka(2.0));
    } else {
        panic!("Hasil bukan daftar");
    }
}

#[test]
fn test_standarisasi_dan_invers() {
    let kode = r##"
        impor "matra" sebagai mt

        variabel X = mt.larik([
            [10.0, 100.0],
            [20.0, 200.0],
            [30.0, 300.0],
            [40.0, 400.0]
        ])

        variabel scaler = mt.pra.Standarisasi()
        scaler.sesuaikan(X)
        variabel X_scaled = scaler.transformasi(X)

        variabel X_pulih = scaler.invers_transformasi(X_scaled)
        kembali [X_scaled.bentuk, X_pulih[0][0], X_pulih[3][1]]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal standarisasi: {:?}", res.err());
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        // Bentuk [4, 2]
        if let Value::Daftar(b) = &list[0] {
            assert_eq!(b.borrow()[0], Value::Angka(4.0));
            assert_eq!(b.borrow()[1], Value::Angka(2.0));
        }
        // Pulih mendekati 10.0 dan 400.0
        if let Value::Angka(n) = list[1] {
            assert!((n - 10.0).abs() < 1e-4);
        }
        if let Value::Angka(n) = list[2] {
            assert!((n - 400.0).abs() < 1e-4);
        }
    }
}

#[test]
fn test_penskala_min_maks() {
    let kode = r##"
        impor "matra" sebagai mt

        variabel X = mt.larik([
            [10.0, 50.0],
            [20.0, 100.0],
            [30.0, 150.0]
        ])

        variabel scaler = mt.pra.PenskalaMinMaks(0, 1)
        variabel X_norm = scaler.sesuaikan_transformasi(X)

        # Baris pertama harus [0.0, 0.0] dan baris terakhir [1.0, 1.0]
        kembali [X_norm[0][0], X_norm[0][1], X_norm[2][0], X_norm[2][1]]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal min_maks: {:?}", res.err());
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        assert_eq!(list[0], Value::Angka(0.0));
        assert_eq!(list[1], Value::Angka(0.0));
        assert_eq!(list[2], Value::Angka(1.0));
        assert_eq!(list[3], Value::Angka(1.0));
    }
}

#[test]
fn test_pengekod_label() {
    let kode = r##"
        impor "matra" sebagai mt

        variabel label_teks = ["kucing", "anjing", "kelinci", "kucing", "anjing"]
        variabel encoder = mt.pra.PengekodLabel()
        variabel ids = encoder.sesuaikan_transformasi(label_teks)

        variabel label_balik = encoder.invers_transformasi(ids)
        kembali [ids.panjang, label_balik[0], label_balik[1], label_balik[2]]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal pengekod label: {:?}", res.err());
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        assert_eq!(list[0], Value::Angka(5.0));
        assert_eq!(list[1], Value::Teks("kucing".to_string()));
        assert_eq!(list[2], Value::Teks("anjing".to_string()));
        assert_eq!(list[3], Value::Teks("kelinci".to_string()));
    }
}

#[test]
fn test_smote_penyeimbang_data() {
    let kode = r##"
        impor "matra" sebagai mt

        # Kelas 0 ada 6 sampel, Kelas 1 hanya 2 sampel
        variabel X = mt.larik([
            [1.0, 2.0], [1.1, 2.1], [0.9, 1.9], [1.2, 2.2], [1.0, 2.0], [1.1, 2.0],
            [8.0, 9.0], [8.1, 9.1]
        ])
        variabel y = [0, 0, 0, 0, 0, 0, 1, 1]

        variabel hasil = mt.seimbang.SMOTE(X, y, 1, 1.0, 42)
        variabel X_seimbang = hasil[0]
        variabel y_seimbang = hasil[1]

        kembali [X_seimbang.bentuk, y_seimbang.panjang]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal SMOTE: {:?}", res.err());
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        // Total sampel sekarang harus 12 (6 kelas 0 + 6 kelas 1)
        if let Value::Daftar(b) = &list[0] {
            assert_eq!(b.borrow()[0], Value::Angka(12.0));
            assert_eq!(b.borrow()[1], Value::Angka(2.0));
        }
        assert_eq!(list[1], Value::Angka(12.0));
    }
}

#[test]
fn test_pipa_kerja_anti_leakage() {
    let kode = r##"
        impor "matra" sebagai mt

        variabel X_latih = mt.larik([
            [10.0, 20.0],
            [20.0, 30.0],
            [30.0, 40.0]
        ])
        variabel X_uji = mt.larik([
            [15.0, 25.0]
        ])

        variabel scaler = mt.pra.Standarisasi()
        variabel pipa = mt.alur.PipaKerja([
            ["penskala", scaler]
        ])

        pipa.latih(X_latih)
        variabel X_uji_trans = pipa.transformasi(X_uji)
        kembali X_uji_trans.bentuk
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal PipaKerja: {:?}", res.err());
    if let Value::Daftar(b_rc) = res.unwrap() {
        let b = b_rc.borrow();
        assert_eq!(b[0], Value::Angka(1.0));
        assert_eq!(b[1], Value::Angka(2.0));
    }
}

#[test]
fn test_deteksi_kebocoran_dan_drift() {
    let kode = r##"
        impor "matra" sebagai mt

        variabel X_latih = mt.larik([
            [1.0, 2.0],
            [3.0, 4.0],
            [5.0, 6.0]
        ])
        variabel X_uji_bocor = mt.larik([
            [3.0, 4.0], # Bocor! Persis baris ke-2 latih
            [7.0, 8.0]
        ])

        variabel hasil_bocor = mt.uji.cek_kebocoran(X_latih, X_uji_bocor)

        # Pergeseran distribusi (drift)
        variabel X_geser = mt.larik([
            [100.0, 200.0],
            [150.0, 250.0]
        ])
        variabel hasil_drift = mt.uji.cek_pergeseran(X_latih, X_geser, 0.25)

        kembali [hasil_bocor.ada_kebocoran, hasil_bocor.jumlah_kebocoran, hasil_drift.ada_pergeseran]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(
        res.is_ok(),
        "Gagal cek kebocoran dan drift: {:?}",
        res.err()
    );
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        assert_eq!(list[0], Value::Bolean(true)); // ada kebocoran
        assert_eq!(list[1], Value::Angka(1.0)); // 1 sampel bocor
        assert_eq!(list[2], Value::Bolean(true)); // ada pergeseran distribusi
    }
}

#[test]
fn test_pencarian_kisi_parameter() {
    let kode = r##"
        impor "matra" sebagai mt

        variabel kisi = mt.tala.PencarianKisi({
            "kecepatan_belajar": [0.01, 0.1],
            "kedalaman": [3, 5]
        })

        kembali [kisi.jumlah, kisi.kombinasi.panjang]
    "##;

    let (res, _) = eksekusi_output(kode);
    assert!(res.is_ok(), "Gagal PencarianKisi: {:?}", res.err());
    if let Value::Daftar(list_rc) = res.unwrap() {
        let list = list_rc.borrow();
        // 2 x 2 = 4 kombinasi
        assert_eq!(list[0], Value::Angka(4.0));
        assert_eq!(list[1], Value::Angka(4.0));
    }
}

#[test]
fn validasi_silang_sesuai_data_dan_tidak_mengubah_model() {
    let (r, out) = eksekusi_output(
        r#"
impor "matra" sebagai mt
variabel X = mt.larik([[0],[1],[2],[3],[4],[5]])
variabel m = mt.model.knn(1, "euclidean")
m.latih(X, mt.larik([9,9,9,9,9,9]))
variabel cv = mt.latih.KFold(3, salah, 17)
cetak(mt.latih.validasi_silang(m, X, [0,0,0,0,0,0], cv, "akurasi"))
cetak(mt.latih.cross_val_score(m, X, [0,1,0,1,0,1], 2, "akurasi"))
cetak(cv.seed)
kembali m.prediksi(X)[0]
"#,
    );
    assert_eq!(r.unwrap(), Value::Angka(9.));
    assert_eq!(out[0], "[1, 1, 1]");
    let target = 1.0 / 3.0;
    assert_eq!(out[1], format!("[{target}, {target}]"));
    assert_eq!(out[2], "17");
}

#[test]
fn validasi_silang_menolak_konfigurasi_rusak() {
    for arg in [
        "[0,1],2",
        "[0,1,0,1],5",
        "[0,1,0,1],1",
        "[0,1,0,1],2.5",
        "[0,1,0,1],2, \"mse\"",
        "[0,1,0,1],mt.latih.LipatanBerlapis(3)",
        "[0,1,\"x\",0,1],2",
    ] {
        let s = format!(
            r#"impor "matra" sebagai mt
kembali mt.validasi_silang(mt.model.knn(1,"euclidean"),mt.larik([[0],[1],[2],[3]]),{arg})"#
        );
        assert!(eksekusi_output(&s).0.is_err(), "{arg}");
    }
}

#[test]
fn validasi_pipa_dan_stratifikasi() {
    let (r, out) = eksekusi_output(
        r#"
impor "matra" sebagai mt
variabel X = mt.larik([[0],[1],[10],[11]])
variabel m = mt.model.knn(1, "euclidean")
variabel sc = mt.pra.Standarisasi()
variabel p = mt.alur.PipaKerja([["skala",sc],["model",m]])
cetak(mt.validasi_silang(p,X,[0,0,1,1],mt.latih.LipatanBerlapis(2)))
cetak(mt.validasi_silang(p,X,[0,0,1,1],mt.KLipat(2)))
"#,
    );
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(out, ["[1, 1]", "[0, 0]"]);
}

#[test]
fn regresi_konstan_memiliki_galat_nol_di_kedua_lipatan() {
    let (r, out) = eksekusi_output(
        r#"
impor "matra" sebagai mt
variabel X = mt.larik([[0],[1],[2],[3]])
cetak(mt.validasi_silang(mt.RegresiLinear(),X,[3,3,3,3],2,"mse"))
"#,
    );
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(out, ["[0, 0]"]);
}

#[test]
fn validasi_silang_membedakan_skala_global_dan_lokal() {
    // Lipatan pertama: jarak kuadrat (0,3) terhadap (0,0) dan (2,2)
    // setelah skala latih adalah 9 dan 5. Dengan skala global, pencilan
    // (1,100) membuat sumbu kedua nyaris tidak berpengaruh: kelas berbalik.
    let (r, out) = eksekusi_output(
        r#"
impor "matra" sebagai mt
variabel X = mt.larik([[0,3],[1,100],[0,0],[2,2]])
variabel y = [1,1,0,1]
variabel m = mt.model.knn(1,"euclidean")
variabel sk = mt.pra.Standarisasi()
sk.sesuaikan(X)
variabel global_x = sk.transformasi(X)
variabel p = mt.alur.PipaKerja([["skala",sk],["model",m]])
cetak(mt.latih.cross_val_score(p,X,y,2))
cetak(mt.validasi_silang(m,global_x,y,2))
cetak(mt.latih.validasi_silang(m,sk.transformasi(X),y,2))
"#,
    );
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(out, ["[1, 0.5]", "[0.5, 0.5]", "[0.5, 0.5]"]);
}

#[test]
fn pisah_berlapis_mengulang_seed() {
    let (r, out) = eksekusi_output(
        r#"
impor "matra" sebagai mt
untuk i dari 1 sampai 16 {
    cetak(mt.pisah_data([0,1,2,3,4,5,6,7,8],[0,0,0,1,1,1,2,2,2],0.33,13,benar)[1])
}
"#,
    );
    assert!(r.is_ok(), "{r:?}");
    assert!(
        out.len() > 1 && out.windows(2).all(|p| p[0] == p[1]),
        "{out:?}"
    );
}

#[test]
fn bundel_pipa_proses_baru() {
    let path = std::env::temp_dir().join(format!("eve-pipa-{}.txt", std::process::id()));
    if let Some(file) = std::env::var_os("EVE_TEST_BUNDEL") {
        let data = std::fs::read_to_string(file).unwrap();
        let p = evernight_vm::matra::PipaKerja::dari_bundel(&data).unwrap();
        let x = evernight_vm::MatraArray::dari_vektor_2d(vec![0., 0., 2., 2.], 2, 2);
        let Value::Larik(out) = p
            .prediksi(&Value::Larik(std::rc::Rc::new(std::cell::RefCell::new(x))))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(out.borrow().data, [0., 1.]);
        assert_eq!(p.bundel().unwrap(), data);
        return;
    }
    let (result, out) = eksekusi_output(
        r#"
impor "matra" sebagai mt
variabel p = mt.alur.PipaKerja([["skala",mt.pra.Standarisasi()],["model",mt.model.KNNKlasifikasi(1)]])
p.latih(mt.larik([[0,0],[1,1],[2,2]]),[0,1,1])
variabel s = mt.alur.ekspor(p)
variabel q = mt.alur.impor_bundel(s)
cetak(q.prediksi(mt.larik([[0,0]]))[0])
kembali s
"#,
    );
    let Value::Teks(s) = result.unwrap() else {
        panic!()
    };
    assert_eq!(out, ["0"]);
    for invalid in [
        s.replace("V1", "V2"),
        s.replace("\nz\n2\n", "\nz\n1\n"),
        s.replace("\nknn-class\n2\n3\n1\n", "\nknn-class\n2\n3\n9\n"),
        s.replacen("0.0", "NaN", 1),
        format!("{s}extra"),
    ] {
        assert!(evernight_vm::matra::PipaKerja::dari_bundel(&invalid).is_err());
    }
    std::fs::write(&path, s).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "bundel_pipa_proses_baru"])
        .env("EVE_TEST_BUNDEL", &path)
        .status()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(status.success());
}

#[test]
fn bundel_regresi_presisi() {
    let (result, _) = eksekusi_output(
        r#"
impor "matra" sebagai mt
variabel p = mt.alur.PipaKerja([["scale",mt.pra.Standarisasi()],["linear",mt.model.regresi_linear(0.01,100)]])
variabel X = mt.larik([[0],[1],[2],[3]])
p.latih(X,[1,3,5,7])
variabel q = mt.alur.impor_bundel(mt.alur.ekspor(p))
kembali p.prediksi(X)[2] == q.prediksi(X)[2]
"#,
    );
    assert_eq!(result.unwrap(), Value::Bolean(true));
}
