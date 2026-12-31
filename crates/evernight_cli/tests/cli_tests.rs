use std::fs;
use std::process::Command;

fn get_bin() -> &'static str {
    env!("CARGO_BIN_EXE_evernight")
}

#[test]
fn test_cli_versi() {
    let output = Command::new(get_bin())
        .arg("--versi")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&format!("EvernightLanguage v{}", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn test_cli_bantuan() {
    let output = Command::new(get_bin())
        .arg("--bantuan")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("PENGGUNAAN:"));
    assert!(stdout.contains("run <berkas.eve>"));
    assert!(stdout.contains("--run"));
    assert!(stdout.contains("--cek"));
    assert!(stdout.contains("--debug"));
    assert!(stdout.contains("--waktu"));
}

#[test]
fn test_cli_cek_valid() {
    let temp_dir = std::env::temp_dir().join("eve_test_cek");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("valid.eve");
    fs::write(&file, "variabel x = 10\ncetak(x)").unwrap();

    let output = Command::new(get_bin())
        .arg(&file)
        .arg("--cek")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Pemeriksaan berhasil"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_default_run() {
    let temp_dir = std::env::temp_dir().join("eve_test_run");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("run.eve");
    fs::write(&file, "cetak(\"Hello dari default-run!\")").unwrap();

    let output = Command::new(get_bin())
        .arg(&file)
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello dari default-run!"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_subcommand_run() {
    let temp_dir = std::env::temp_dir().join("eve_test_sub_run");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("sub_run.eve");
    fs::write(&file, "cetak(\"Hello dari evernight run!\")").unwrap();

    let output = Command::new(get_bin())
        .arg("run")
        .arg(&file)
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Hello dari evernight run!"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_subcommand_run_tanpa_berkas() {
    let output = Command::new(get_bin())
        .arg("run")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BAHAYA [ARG]"));
    assert!(stderr.contains("Subcommand 'run' membutuhkan path berkas .eve!"));
}

#[test]
fn test_cli_argumen() {
    let temp_dir = std::env::temp_dir().join("eve_test_args");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("args.eve");
    fs::write(
        &file,
        "variabel args = argumen()\ncetak(args[0], \" \", args[1])",
    )
    .unwrap();

    let output = Command::new(get_bin())
        .arg(&file)
        .arg("--")
        .arg("satu")
        .arg("dua")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("satu dua"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_bytecode() {
    let temp_dir = std::env::temp_dir().join("eve_test_bc");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("bc.eve");
    fs::write(&file, "kembali 10 + 20").unwrap();

    let output = Command::new(get_bin())
        .arg(&file)
        .arg("--bytecode")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("BYTECODE DISASSEMBLY"));
    assert!(stdout.contains("Konstanta"));
    assert!(stdout.contains("Tambah"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_profiler() {
    let temp_dir = std::env::temp_dir().join("eve_test_profil");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("profil.eve");
    fs::write(&file, "variabel x = 2\ncetak(x * 3)").unwrap();

    let output = Command::new(get_bin())
        .arg("run")
        .arg(&file)
        .arg("--waktu")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("=== PROFIL EvernightLanguage ==="));
    assert!(stdout.contains("Total instruksi:"));
    assert!(stdout.contains("Opcode"));
    assert!(stdout.contains("Kali"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_debug_trace() {
    let temp_dir = std::env::temp_dir().join("eve_test_debug");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("debug.eve");
    fs::write(&file, "cetak(1 + 2)").unwrap();

    let output = Command::new(get_bin())
        .arg("run")
        .arg(&file)
        .arg("--debug")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("[0000]"));
    assert!(stderr.contains("Tambah"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("3"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_format_merapikan() {
    let dir = std::env::temp_dir().join("eve_test_format");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("rapikan.eve");
    fs::write(&f, "variabel x=1+2\ncetak(x)\n").unwrap();

    let out = Command::new(get_bin())
        .arg("format")
        .arg(&f)
        .output()
        .expect("gagal jalankan biner");
    assert!(out.status.success());
    let isi = fs::read_to_string(&f).unwrap();
    assert_eq!(isi, "variabel x = 1 + 2\ncetak(x)\n");
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_format_cek_gagal_bila_belum_rapi() {
    let dir = std::env::temp_dir().join("eve_test_format_cek");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("kotor.eve");
    fs::write(&f, "variabel x=1\n").unwrap();

    let out = Command::new(get_bin())
        .arg("format")
        .arg(&f)
        .arg("--cek")
        .output()
        .expect("gagal jalankan biner");
    assert!(
        !out.status.success(),
        "harus exit 1 untuk berkas belum rapi"
    );
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_format_cek_lolos_bila_rapi() {
    let dir = std::env::temp_dir().join("eve_test_format_rapi");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("rapi.eve");
    fs::write(&f, "variabel x = 1\ncetak(x)\n").unwrap();

    let out = Command::new(get_bin())
        .arg("format")
        .arg(&f)
        .arg("--cek")
        .output()
        .expect("gagal jalankan biner");
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Sudah rapi"));
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_format_keluar_ke_berkas_lain() {
    let dir = std::env::temp_dir().join("eve_test_format_keluar");
    let _ = fs::create_dir_all(&dir);
    let asal = dir.join("asal.eve");
    let tujuan = dir.join("tujuan.eve");
    fs::write(&asal, "variabel x=1\n").unwrap();

    let out = Command::new(get_bin())
        .arg("format")
        .arg(&asal)
        .arg("--keluar")
        .arg(&tujuan)
        .output()
        .expect("gagal jalankan biner");
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(&asal).unwrap(),
        "variabel x=1\n",
        "asal tidak boleh berubah"
    );
    assert_eq!(fs::read_to_string(&tujuan).unwrap(), "variabel x = 1\n");
    let _ = fs::remove_file(asal);
    let _ = fs::remove_file(tujuan);
}

#[test]
fn test_cli_format_pertahankan_komentar() {
    let dir = std::env::temp_dir().join("eve_test_format_komentar");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("komentar.eve");
    fs::write(&f, "# catatan atas\nvariabel x = 1  # ekor\n").unwrap();

    let out = Command::new(get_bin())
        .arg("format")
        .arg(&f)
        .output()
        .expect("gagal jalankan biner");
    assert!(out.status.success());
    let isi = fs::read_to_string(&f).unwrap();
    assert!(isi.contains("# catatan atas"), "isi: {}", isi);
    assert!(isi.contains("# ekor"), "isi: {}", isi);
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_format_tanpa_argumen() {
    let out = Command::new(get_bin())
        .arg("format")
        .output()
        .expect("gagal jalankan biner");
    assert!(!out.status.success());
    let s = String::from_utf8_lossy(&out.stderr);
    assert!(s.contains("BAHAYA [ARG]"));
}

#[test]
fn test_cli_lint_bersih() {
    let dir = std::env::temp_dir().join("eve_test_lint_bersih");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("bersih.eve");
    fs::write(
        &f,
        "fungsi tambah(a, b) {\n    kembali a + b\n}\ncetak(tambah(1, 2))\n",
    )
    .unwrap();

    let out = Command::new(get_bin())
        .arg("lint")
        .arg(&f)
        .arg("--tanpa-warna")
        .output()
        .expect("gagal jalankan biner");
    assert!(
        out.status.success(),
        "harus bersih: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Bersih"));
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_lint_menemukan_pelanggaran() {
    let dir = std::env::temp_dir().join("eve_test_lint_kotor");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("kotor.eve");
    fs::write(&f, "variabel namaSaya = 1\ncetak(namaSaya)\n").unwrap();

    let out = Command::new(get_bin())
        .arg("lint")
        .arg(&f)
        .arg("--tanpa-warna")
        .output()
        .expect("gagal jalankan biner");
    assert!(!out.status.success(), "harus exit 1 bila ada peringatan");
    let s = String::from_utf8_lossy(&out.stderr);
    assert!(s.contains("WKHURUF"), "stderr: {}", s);
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_lint_berkas_ber_bom() {
    // Regresi: editor Windows sering menambah BOM UTF-8.
    let dir = std::env::temp_dir().join("eve_test_lint_bom");
    let _ = fs::create_dir_all(&dir);
    let f = dir.join("bom.eve");
    let mut isi = vec![0xEF, 0xBB, 0xBF];
    isi.extend_from_slice(b"cetak(1)\n");
    fs::write(&f, &isi).unwrap();

    let out = Command::new(get_bin())
        .arg("lint")
        .arg(&f)
        .arg("--tanpa-warna")
        .output()
        .expect("gagal jalankan biner");
    let s = String::from_utf8_lossy(&out.stderr);
    assert!(
        !s.contains("Karakter tidak dikenal"),
        "BOM harus diabaikan: {}",
        s
    );
    let _ = fs::remove_file(f);
}

#[test]
fn test_cli_pkg_help() {
    let out = Command::new(get_bin())
        .args(["pkg", "--bantuan"])
        .output()
        .expect("gagal jalankan biner");
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("ever pkg"));
    assert!(s.contains("init"));
    assert!(s.contains("jalankan"));
    assert!(s.contains("daftar"));
}

#[test]
fn test_cli_pkg_init_dan_jalankan() {
    let dir = std::env::temp_dir().join("eve_test_pkg_init");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let out = Command::new(get_bin())
        .args(["pkg", "init", "proyek-uji"])
        .current_dir(&dir)
        .output()
        .expect("gagal jalankan biner");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(dir.join("eve.json").exists());
    assert!(dir.join("utama.eve").exists());

    let isi = fs::read_to_string(dir.join("eve.json")).unwrap();
    assert!(isi.contains("proyek-uji"), "manifest: {}", isi);

    let out = Command::new(get_bin())
        .args(["pkg", "jalankan"])
        .current_dir(&dir)
        .output()
        .expect("gagal jalankan biner");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Halo dari proyek-uji"), "stdout: {}", s);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_cli_pkg_init_menolak_duplikat() {
    let dir = std::env::temp_dir().join("eve_test_pkg_dobel");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let _ = Command::new(get_bin())
        .args(["pkg", "init"])
        .current_dir(&dir)
        .output()
        .unwrap();
    let out = Command::new(get_bin())
        .args(["pkg", "init"])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(!out.status.success(), "init kedua harus gagal");
    let e = String::from_utf8_lossy(&out.stderr);
    assert!(e.contains("BAHAYA [PKG]"), "stderr: {}", e);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_cli_pkg_daftar_tanpa_berkas() {
    let dir = std::env::temp_dir().join("eve_test_pkg_kosong");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let out = Command::new(get_bin())
        .args(["pkg", "daftar"])
        .current_dir(&dir)
        .output()
        .expect("gagal jalankan biner");
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("Tidak ada berkas .eve"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_cli_pkg_subperintah_tidak_dikenal() {
    let out = Command::new(get_bin())
        .args(["pkg", "ngawur"])
        .output()
        .expect("gagal jalankan biner");
    assert!(!out.status.success());
    let e = String::from_utf8_lossy(&out.stderr);
    assert!(e.contains("BAHAYA [PKG]"));
}

#[test]
fn test_cli_file_not_found() {
    let output = Command::new(get_bin())
        .arg("berkas_khayalan_tidak_ada.eve")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BAHAYA [FILE]"));
}

#[test]
fn test_cli_syntax_error_snippet() {
    let temp_dir = std::env::temp_dir().join("eve_test_err");
    let _ = fs::create_dir_all(&temp_dir);
    let file = temp_dir.join("err.eve");
    fs::write(&file, "variabel 123invalid = 1").unwrap();

    let output = Command::new(get_bin())
        .arg(&file)
        .arg("--tanpa-warna")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BAHAYA"));
    assert!(stderr.contains("1 | variabel 123invalid = 1"));
    assert!(stderr.contains("^"));
    let _ = fs::remove_file(file);
}

#[test]
fn test_cli_system_info() {
    let output = Command::new(get_bin())
        .args(["system", "info"])
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("EvernightLanguage v"));
    assert!(stdout.contains("Lokasi:"));
    assert!(stdout.contains("Isi versi"));
}

#[test]
fn test_cli_system_tanpa_aksi() {
    let output = Command::new(get_bin())
        .arg("system")
        .output()
        .expect("Gagal menjalankan biner");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("BAHAYA [ARG]"));
    assert!(stderr.contains("evernight system info"));
}

#[test]
fn test_cli_march_help() {
    let output = Command::new(get_bin())
        .args(["march", "--help"])
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("evernight march — Web Notebook Interaktif"));
    assert!(stdout.contains("PENGGUNAAN:"));
    assert!(stdout.contains("ekspor"));
}

#[test]
fn test_cli_march_ekspor_dan_eksekusi() {
    let temp_dir = std::env::temp_dir().join("eve_test_march");
    let _ = fs::create_dir_all(&temp_dir);
    let nb_path = temp_dir.join("test_nb.emlbn");
    let out_eve = temp_dir.join("hasil_ekspor.eve");

    let raw_emlbn = "{\n\
  \"march_versi\": \"1.0\",\n\
  \"bahasa\": \"EvernightLanguage\",\n\
  \"nama_notebook\": \"Uji Ekspor\",\n\
  \"waktu_dibuat\": \"2026-10-28T12:00:00Z\",\n\
  \"waktu_diubah\": \"2026-10-28T12:00:00Z\",\n\
  \"metadata\": {\n\
    \"penulis\": \"Satriyo\",\n\
    \"folder_kerja\": \".\",\n\
    \"kernel\": { \"nama\": \"evernight\", \"versi\": \"0.1.0\" }\n\
  },\n\
  \"sel\": [\n\
    {\n\
      \"id\": \"sel_01\",\n\
      \"tipe\": \"markdown\",\n\
      \"sumber\": \"# Catatan Uji\\nTesting ekspor notebook\",\n\
      \"urutan_eksekusi\": null,\n\
      \"keluaran\": null\n\
    },\n\
    {\n\
      \"id\": \"sel_02\",\n\
      \"tipe\": \"kode\",\n\
      \"urutan_eksekusi\": 1,\n\
      \"sumber\": \"variabel nilai = 50 * 2\\ncetak(\\\"NILAI:\\\", nilai)\",\n\
      \"keluaran\": null\n\
    }\n\
  ]\n\
}";
    fs::write(&nb_path, raw_emlbn).unwrap();

    let output_ekspor = Command::new(get_bin())
        .args([
            "march",
            "ekspor",
            nb_path.to_str().unwrap(),
            "-o",
            out_eve.to_str().unwrap(),
        ])
        .output()
        .expect("Gagal menjalankan perintah ekspor");

    assert!(output_ekspor.status.success());
    assert!(out_eve.exists());

    // Jalankan skrip .eve hasil ekspor untuk verifikasi eksekusinya
    let output_run = Command::new(get_bin())
        .args(["run", out_eve.to_str().unwrap()])
        .output()
        .expect("Gagal menjalankan file hasil ekspor");

    assert!(output_run.status.success());
    let run_stdout = String::from_utf8_lossy(&output_run.stdout);
    assert!(run_stdout.contains("NILAI:100"));

    let _ = fs::remove_file(nb_path);
    let _ = fs::remove_file(out_eve);
    let _ = fs::remove_dir_all(temp_dir);
}

struct TempWebDir(std::path::PathBuf);

impl TempWebDir {
    fn new(label: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("eve_cli_web_{}_{}", label, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempWebDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn test_cli_web_help() {
    let output = Command::new(get_bin())
        .args(["web", "--bantuan"])
        .output()
        .expect("Gagal menjalankan biner");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("evernight web"));
    assert!(stdout.contains("buat"));
    assert!(stdout.contains("dev"));
    assert!(stdout.contains("bangun"));
    assert!(stdout.contains("kompilasi"));
}

#[test]
fn test_cli_web_buat_kompilasi_dan_bangun() {
    let base = TempWebDir::new("scaffold_build");

    // 1. Scaffold 3 templat
    for (dir_name, tmpl) in [
        ("proj_fe", "frontend"),
        ("proj_kanvas", "kanvas"),
        ("proj_fs", "fullstack"),
    ] {
        let out = Command::new(get_bin())
            .current_dir(&base.0)
            .args(["web", "buat", dir_name, "--templat", tmpl])
            .output()
            .expect("Gagal menjalankan evernight web buat");
        assert!(
            out.status.success(),
            "buat '{}' gagal: {}",
            tmpl,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    assert!(base.0.join("proj_fe/index.html").is_file());
    assert!(base.0.join("proj_fe/app.eve").is_file());
    assert!(base.0.join("proj_fe/eve.json").is_file());
    assert!(base.0.join("proj_kanvas/app.eve").is_file());
    assert!(base.0.join("proj_fs/server.eve").is_file());
    assert!(base.0.join("proj_fs/publik/index.html").is_file());
    assert!(base.0.join("proj_fs/publik/app.eve").is_file());

    // Tolak path traversal pada `buat`
    let bad_buat = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["web", "buat", "../jahat_luar"])
        .output()
        .unwrap();
    assert!(!bad_buat.status.success());
    assert!(String::from_utf8_lossy(&bad_buat.stderr).contains("BAHAYA [SECURITY]"));

    // 2. Uji `kompilasi` (.eve ke stdout & .html ke berkas -o)
    let komp_eve = Command::new(get_bin())
        .args([
            "web",
            "kompilasi",
            base.0.join("proj_fe/app.eve").to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(komp_eve.status.success());
    let js_out = String::from_utf8_lossy(&komp_eve.stdout);
    assert!(js_out.contains("registerMod(\"dom\""));
    assert!(js_out.contains("registerMod(\"gaya\""));

    let out_html_single = base.0.join("tunggal.html");
    let komp_html = Command::new(get_bin())
        .args([
            "web",
            "kompilasi",
            base.0.join("proj_fe/index.html").to_str().unwrap(),
            "-o",
            out_html_single.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(komp_html.status.success());
    let single_str = fs::read_to_string(&out_html_single).unwrap();
    assert!(single_str.contains("data-evernight-runtime=\"true\""));
    assert!(single_str.contains("data-evernight=\"true\""));
    assert!(!single_str.contains("data-evernight-livereload"));

    // 3. Uji `bangun` produksi dengan aset statis
    fs::write(base.0.join("proj_fe/ikon.svg"), "<svg></svg>").unwrap();
    let dist_dir = base.0.join("proj_fe/dist");
    let build_out = Command::new(get_bin())
        .args([
            "web",
            "bangun",
            base.0.join("proj_fe").to_str().unwrap(),
            "-o",
            dist_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "{}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    assert!(dist_dir.join("index.html").is_file());
    assert!(dist_dir.join("ikon.svg").is_file());
    assert!(!dist_dir.join("app.eve").exists());
    let built_html = fs::read_to_string(dist_dir.join("index.html")).unwrap();
    assert!(built_html.contains("data-evernight-runtime=\"true\""));
    assert!(!built_html.contains("registerMod(\"kanvas\""));
}

#[test]
fn test_cli_web_dev_live_http_traversal_dan_sse() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;

    let base = TempWebDir::new("dev_server");
    let make_out = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["web", "buat", "appku", "--templat", "frontend"])
        .output()
        .unwrap();
    assert!(make_out.status.success());

    let app_dir = base.0.join("appku");
    let mut child = Command::new(get_bin())
        .args([
            "web",
            "dev",
            app_dir.to_str().unwrap(),
            "--port",
            "0",
            "--tanpa-browser",
            "--maks-permintaan",
            "3",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Gagal menjalankan evernight web dev");

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut port: Option<u16> = None;
    let mut line = String::new();
    for _ in 0..20 {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if let Some(pos) = line.find("http://127.0.0.1:") {
            let tail = &line[pos + "http://127.0.0.1:".len()..];
            let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(p) = digits.parse::<u16>() {
                port = Some(p);
                break;
            }
        }
    }
    let port = port.expect("Gagal membaca port dev server dari stdout");
    let addr = format!("127.0.0.1:{}", port);

    // 1) GET / -> 200 HTML terkompilasi + Live Reload
    {
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "resp={}", resp);
        assert!(resp.contains("data-evernight-runtime=\"true\""));
        assert!(resp.contains("data-evernight-livereload=\"true\""));
    }

    // 2) GET /../rahasia -> 403 Forbidden
    {
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET /../rahasia HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 403 Forbidden"), "resp={}", resp);
    }

    // 3) GET /__evernight_reload -> text/event-stream + : terhubung
    {
        let mut s = TcpStream::connect(&addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET /__evernight_reload HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut buf = [0u8; 512];
        let mut collected = String::new();
        for _ in 0..10 {
            match s.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    collected.push_str(&String::from_utf8_lossy(&buf[..n]));
                    if collected.contains(": terhubung") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        assert!(collected.contains("HTTP/1.1 200 OK"), "sse={}", collected);
        assert!(collected.contains("text/event-stream"), "sse={}", collected);
        assert!(collected.contains(": terhubung"), "sse={}", collected);
    }

    let status = child.wait().expect("Gagal menunggu dev server selesai");
    assert!(
        status.success(),
        "Dev server keluar tidak sukses: {:?}",
        status
    );
}

#[test]
fn test_cli_run_web_auto_deteksi_frontend_backend_dan_fullstack() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpStream;
    use std::process::Stdio;
    use std::time::Duration;

    let base = TempWebDir::new("run_web_auto");

    // 1) Frontend (`index.html` -> dev server live HTTP)
    let mk_fe = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["buat", "web", "fe_run"])
        .output()
        .unwrap();
    assert!(mk_fe.status.success());

    let mut child = Command::new(get_bin())
        .current_dir(&base.0)
        .args([
            "run",
            "web",
            "fe_run",
            "--port",
            "0",
            "--tanpa-browser",
            "--maks-permintaan",
            "1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut port: Option<u16> = None;
    let mut line = String::new();
    for _ in 0..20 {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if let Some(pos) = line.find("http://127.0.0.1:") {
            let tail = &line[pos + "http://127.0.0.1:".len()..];
            let digits: String = tail.chars().take_while(|c| c.is_ascii_digit()).collect();
            if let Ok(p) = digits.parse::<u16>() {
                port = Some(p);
                break;
            }
        }
    }
    let port = port.expect("Port run web frontend tidak terbaca");
    {
        let mut s = TcpStream::connect(format!("127.0.0.1:{}", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        s.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        s.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "resp={}", resp);
        assert!(resp.contains("data-evernight-runtime=\"true\""));
    }
    assert!(child.wait().unwrap().success());

    // 2) Backend (`api` template -> lint bersih + run web -- --uji)
    let mk_api = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["buat", "api", "api_run"])
        .output()
        .unwrap();
    assert!(
        mk_api.status.success(),
        "{}",
        String::from_utf8_lossy(&mk_api.stderr)
    );

    let lint_api = Command::new(get_bin())
        .args(["lint", base.0.join("api_run/server.eve").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        lint_api.status.success(),
        "lint stderr: {}",
        String::from_utf8_lossy(&lint_api.stderr)
    );

    let run_api = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["run", "web", "api_run", "--", "--uji"])
        .output()
        .unwrap();
    assert!(
        run_api.status.success(),
        "run api stderr: {}",
        String::from_utf8_lossy(&run_api.stderr)
    );
    assert!(String::from_utf8_lossy(&run_api.stdout).contains("API uji mandiri lulus (3/3)."));

    // 3) Full-Stack (salin examples/web/fullstack_app -> auto-build publik/ -> dist/ + uji)
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let src_fs = manifest_dir.join("../../examples/web/fullstack_app");
    let dst_fs = base.0.join("fs_copy");
    fs::create_dir_all(dst_fs.join("publik")).unwrap();
    fs::copy(src_fs.join("server.eve"), dst_fs.join("server.eve")).unwrap();
    fs::copy(
        src_fs.join("publik/index.html"),
        dst_fs.join("publik/index.html"),
    )
    .unwrap();
    fs::copy(src_fs.join("publik/app.eve"), dst_fs.join("publik/app.eve")).unwrap();

    let run_fs = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["run", "web", "fs_copy", "--", "--uji"])
        .output()
        .unwrap();
    assert!(
        run_fs.status.success(),
        "run fullstack stderr: {}",
        String::from_utf8_lossy(&run_fs.stderr)
    );
    assert!(dst_fs.join("dist/index.html").is_file());
    assert!(String::from_utf8_lossy(&run_fs.stdout)
        .contains("Demo fullstack_app lulus uji mandiri backend (4/4)."));

    // 4) Folder kosong harus gagal dengan BAHAYA [WEB]
    fs::create_dir_all(base.0.join("kosong")).unwrap();
    let empty_out = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["run", "web", "kosong"])
        .output()
        .unwrap();
    assert!(!empty_out.status.success());
    assert!(String::from_utf8_lossy(&empty_out.stderr).contains("BAHAYA [WEB]"));
}

#[test]
fn test_cli_run_march_bantuan() {
    let out = Command::new(get_bin())
        .args(["run", "march", "--bantuan"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("march"));
}

#[test]
fn test_cli_buat_dan_build_terpadu() {
    let base = TempWebDir::new("buat_build_terpadu");

    // 1) `buat app`
    let app_out = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["buat", "app", "cli_app"])
        .output()
        .unwrap();
    assert!(app_out.status.success());
    let run_app = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["run", "cli_app/utama.eve"])
        .output()
        .unwrap();
    assert!(run_app.status.success());
    assert!(String::from_utf8_lossy(&run_app.stdout).contains("Halo dari proyek Evernight!"));

    // 2) `buat notebook`
    let nb_out = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["buat", "notebook", "catatan_ml"])
        .output()
        .unwrap();
    assert!(nb_out.status.success());
    let nb_text = fs::read_to_string(base.0.join("catatan_ml.emlbn")).unwrap();
    assert!(nb_text.contains("\"EvernightLanguage\""));
    assert!(nb_text.contains("\"sel\""));

    // 3) `new api` (alias bahasa Inggris) + `build web` pada fullstack
    let new_api = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["new", "api", "rest_baru"])
        .output()
        .unwrap();
    assert!(new_api.status.success());
    assert!(base.0.join("rest_baru/server.eve").is_file());

    let mk_fs = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["buat", "fullstack", "fs_build"])
        .output()
        .unwrap();
    assert!(mk_fs.status.success());

    let build_out = Command::new(get_bin())
        .current_dir(&base.0)
        .args(["build", "web", "fs_build"])
        .output()
        .unwrap();
    assert!(
        build_out.status.success(),
        "build stderr: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    let built_html = fs::read_to_string(base.0.join("fs_build/dist/index.html")).unwrap();
    assert!(built_html.contains("data-evernight-runtime=\"true\""));
}

#[test]
fn produksi_deterministik_dan_memisahkan_aset_privat() {
    let dir = TempWebDir::new("aset_privat");
    let src = dir.0.join("publik");
    for name in [
        "index.html",
        "assets/data.json",
        "server.eve",
        ".env.txt",
        "privat/data.csv",
        ".cache/test.js",
        "credentials.json",
    ] {
        let path = src.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            path,
            if name == "index.html" {
                "<main>Catatan</main>"
            } else {
                "{}"
            },
        )
        .unwrap();
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(src.join("privat/data.csv"), src.join("bocor.csv")).unwrap();
    for out in ["satu", "dua"] {
        assert!(Command::new(get_bin())
            .current_dir(&dir.0)
            .args(["build", "web", "publik", "-o", out])
            .status()
            .unwrap()
            .success());
        let dst = dir.0.join(out);
        assert_eq!(std::fs::read_dir(&dst).unwrap().count(), 2);
        for name in ["index.html", "assets/data.json"] {
            assert_eq!(
                std::fs::read(dst.join(name)).unwrap(),
                std::fs::read(dir.0.join("satu").join(name)).unwrap()
            );
        }
    }
    assert!(!Command::new(get_bin())
        .current_dir(&dir.0)
        .args(["build", "web", "publik", "-o", "publik"])
        .status()
        .unwrap()
        .success());
}
