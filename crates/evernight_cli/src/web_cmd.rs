//! Subkomando CLI `evernight web` untuk pengembangan frontend & full-stack `"HTML + EvernightLanguage"`.
//!
//! Perintah:
//! - `evernight web buat <nama> [--templat frontend|fullstack|kanvas]`
//! - `evernight web kompilasi <berkas> [-o <keluar>] [--tanpa-runtime] [--komentar]`
//! - `evernight web bangun [dir_sumber] [-o <dir_dist>] [--komentar]`
//! - `evernight web dev [dir_sumber] [--port <port>] [--tanpa-browser] [--maks-permintaan <n>]`

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, UNIX_EPOCH};

use evernight_core::errors::EvernightError;
use evernight_web::{bundle_file, proses_berkas_html, HtmlProcessOptions};

use crate::printer::format_error;

/// Titik masuk subkomando `evernight web <args>`.
pub fn jalankan(args: &[String]) -> i32 {
    let Some((sub, sisa)) = args.split_first() else {
        cetak_bantuan();
        return 0;
    };

    match sub.as_str() {
        "-h" | "--bantuan" | "--help" => {
            cetak_bantuan();
            0
        }
        "buat" | "init" => perintah_buat(sisa),
        "kompilasi" | "compile" => perintah_kompilasi(sisa),
        "bangun" | "build" => perintah_bangun(sisa),
        "dev" => perintah_dev(sisa),
        lain => {
            eprintln!("BAHAYA [ARG]: Subperintah web '{}' tidak dikenal.", lain);
            cetak_bantuan();
            1
        }
    }
}

fn cetak_bantuan() {
    println!("evernight web — tooling HTML + EvernightLanguage\n");
    println!("PENGGUNAAN:");
    println!("    evernight web buat <nama> [--templat frontend|kanvas|fullstack|api]");
    println!("    evernight web dev [dir_sumber] [--port <port>] [--tanpa-browser]");
    println!("    evernight web bangun [dir_sumber] [-o <dir_dist>] [--komentar]");
    println!("    evernight web kompilasi <berkas> [-o <keluar>] [--tanpa-runtime] [--komentar]\n");
    println!("SUBPERINTAH:");
    println!("    buat (init)        Buat proyek web baru dari templat siap jalan");
    println!("    dev                Jalankan server pengembangan lokal + Live Reload SSE");
    println!("    bangun (build)     Kompilasi proyek ke berkas HTML statis siap produksi (dist)");
    println!("    kompilasi          Transpilasi satu berkas .eve -> JS atau .html -> HTML\n");
    println!("OPSI UMUM:");
    println!("    -h, --bantuan      Tampilkan panduan bantuan ini");
    println!("    --templat <jenis>  Templat 'buat': frontend (bawaan) | kanvas | fullstack | api");
    println!("    -o, --keluar <p>   Path keluaran berkas/folder");
    println!("    --komentar         Sertakan komentar nomor baris sumber .eve");
    println!("    --tanpa-runtime    Keluaran .js murni tanpa menyisipkan runtime browser __ev");
    println!("    --port <n>         Port server dev lokal (bawaan: 3000; 0 untuk port acak)");
    println!("    --tanpa-browser    Jangan otomatis membuka browser pada 'dev'");
    println!("    --maks-permintaan  Berhenti otomatis setelah melayani N permintaan (untuk uji)");
}

fn normalisasi_leksikal(path: &Path) -> PathBuf {
    let mut stack: Vec<Component<'_>> = Vec::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(stack.last(), Some(Component::Normal(_))) {
                    stack.pop();
                } else if !matches!(
                    stack.last(),
                    Some(Component::RootDir | Component::Prefix(_))
                ) {
                    stack.push(comp);
                }
            }
            other => stack.push(other),
        }
    }
    stack.iter().collect()
}

fn cetak_galat(err: &EvernightError, src: Option<&str>) {
    let use_color = env::var("NO_COLOR").is_err();
    eprint!("{}", format_error(err, src, use_color));
}

// ---------------------------------------------------------------------------
// 1. `evernight web buat <nama>`
// ---------------------------------------------------------------------------

fn perintah_buat(args: &[String]) -> i32 {
    let mut nama_proyek: Option<String> = None;
    let mut templat = "frontend".to_string();

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-h" | "--bantuan" | "--help" => {
                println!(
                    "Penggunaan: evernight web buat <nama> [--templat frontend|kanvas|fullstack|api]"
                );
                return 0;
            }
            "--templat" | "-t" => {
                if i + 1 < args.len() {
                    i += 1;
                    templat = args[i].to_ascii_lowercase();
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '--templat' membutuhkan nilai (frontend | kanvas | fullstack | api).");
                    return 1;
                }
            }
            s if !s.starts_with('-') => {
                if nama_proyek.is_none() {
                    nama_proyek = Some(s.to_string());
                } else {
                    eprintln!("BAHAYA [ARG]: Argumen ekstra '{}' tidak diharapkan.", s);
                    return 1;
                }
            }
            lain => {
                eprintln!("BAHAYA [ARG]: Opsi '{}' tidak dikenal untuk 'buat'.", lain);
                return 1;
            }
        }
        i += 1;
    }

    let Some(nama) = nama_proyek else {
        eprintln!("BAHAYA [ARG]: Subperintah 'buat' membutuhkan nama proyek.");
        return 1;
    };

    buat_dengan_templat(&nama, &templat)
}

/// Membuat proyek web baru memakai templat standar (`frontend`, `kanvas`, `fullstack`, `api`).
pub(crate) fn buat_dengan_templat(nama: &str, templat_awal: &str) -> i32 {
    let templat = match templat_awal.to_ascii_lowercase().as_str() {
        "web" | "frontend" => "frontend".to_string(),
        "kanvas" => "kanvas".to_string(),
        "fullstack" => "fullstack".to_string(),
        "api" | "backend" => "api".to_string(),
        lain => {
            eprintln!(
                "BAHAYA [ARG]: Templat '{}' tidak dikenal. Pilih: frontend (web), kanvas, fullstack, atau api.",
                lain
            );
            return 1;
        }
    };

    if nama.trim().is_empty() || nama.contains(':') || Path::new(nama).is_absolute() {
        eprintln!(
            "BAHAYA [SECURITY]: Nama proyek '{}' tidak aman atau mengandung path absolut.",
            nama
        );
        return 1;
    }
    if Path::new(nama).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        eprintln!(
            "BAHAYA [SECURITY]: Nama proyek '{}' tidak boleh keluar dari direktori kerja.",
            nama
        );
        return 1;
    }

    let Ok(cwd) = env::current_dir() else {
        eprintln!("BAHAYA [FILE]: Gagal membaca direktori kerja saat ini.");
        return 1;
    };
    let canon_cwd = cwd.canonicalize().unwrap_or(cwd);
    let target_dir = normalisasi_leksikal(&canon_cwd.join(nama));
    if !target_dir.starts_with(&canon_cwd) {
        eprintln!("BAHAYA [SECURITY]: Jalur proyek berada di luar direktori kerja.");
        return 1;
    }

    if target_dir.exists() {
        match fs::read_dir(&target_dir) {
            Ok(mut rd) => {
                if rd.next().is_some() {
                    eprintln!(
                        "BAHAYA [FILE]: Direktori '{}' sudah ada dan tidak kosong!",
                        target_dir.display()
                    );
                    return 1;
                }
            }
            Err(e) => {
                eprintln!(
                    "BAHAYA [FILE]: Gagal memeriksa '{}': {}",
                    target_dir.display(),
                    e
                );
                return 1;
            }
        }
    }

    let bersih_nama = Path::new(nama)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("proyek-evernight");

    let tulis_berkas = |rel: &str, isi: &str| -> Result<(), String> {
        let p = target_dir.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&p, isi).map_err(|e| e.to_string())
    };

    let berkas_utama = if matches!(templat.as_str(), "fullstack" | "api") {
        "server.eve"
    } else {
        "app.eve"
    };
    let manifest = format!(
        "{{\n  \"nama\": \"{}\",\n  \"versi\": \"0.1.0\",\n  \"templat\": \"{}\",\n  \"utama\": \"{}\"\n}}\n",
        bersih_nama.replace('"', ""),
        templat,
        berkas_utama
    );

    if let Err(e) = tulis_berkas("eve.json", &manifest) {
        eprintln!("BAHAYA [FILE]: Gagal menulis eve.json: {}", e);
        return 1;
    }

    match templat.as_str() {
        "frontend" => {
            if let Err(e) = tulis_berkas("index.html", TEMPLAT_FRONTEND_HTML)
                .and_then(|_| tulis_berkas("app.eve", TEMPLAT_FRONTEND_EVE))
            {
                eprintln!("BAHAYA [FILE]: Gagal membuat templat frontend: {}", e);
                return 1;
            }
        }
        "kanvas" => {
            if let Err(e) = tulis_berkas("index.html", TEMPLAT_KANVAS_HTML)
                .and_then(|_| tulis_berkas("app.eve", TEMPLAT_KANVAS_EVE))
            {
                eprintln!("BAHAYA [FILE]: Gagal membuat templat kanvas: {}", e);
                return 1;
            }
        }
        "fullstack" => {
            if let Err(e) = tulis_berkas("server.eve", TEMPLAT_FULLSTACK_SERVER_EVE)
                .and_then(|_| tulis_berkas("publik/index.html", TEMPLAT_FULLSTACK_HTML))
                .and_then(|_| tulis_berkas("publik/app.eve", TEMPLAT_FULLSTACK_FRONTEND_EVE))
            {
                eprintln!("BAHAYA [FILE]: Gagal membuat templat fullstack: {}", e);
                return 1;
            }
        }
        "api" => {
            if let Err(e) = tulis_berkas("server.eve", TEMPLAT_API_SERVER_EVE) {
                eprintln!("BAHAYA [FILE]: Gagal membuat templat api: {}", e);
                return 1;
            }
        }
        _ => {}
    }

    println!(
        "Proyek Evernight Web ({}) berhasil dibuat di: {}",
        templat,
        target_dir.display()
    );
    println!("Langkah berikutnya:");
    println!("  cd {}", nama);
    if templat == "api" {
        println!("  evernight run web -- --uji");
        println!("  evernight run web");
    } else if templat == "fullstack" {
        println!("  evernight run web");
        println!("  (atau build produksi saja: evernight build web)");
    } else {
        println!("  evernight run web");
    }
    0
}

// ---------------------------------------------------------------------------
// 2. `evernight web kompilasi <berkas>`
// ---------------------------------------------------------------------------

fn perintah_kompilasi(args: &[String]) -> i32 {
    let mut berkas: Option<String> = None;
    let mut keluar: Option<String> = None;
    let mut tanpa_runtime = false;
    let mut komentar_baris = false;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-h" | "--bantuan" | "--help" => {
                println!(
                    "Penggunaan: evernight web kompilasi <berkas.eve|.html> [-o <keluar>] [--tanpa-runtime] [--komentar]"
                );
                return 0;
            }
            "-o" | "--keluar" => {
                if i + 1 < args.len() {
                    i += 1;
                    keluar = Some(args[i].clone());
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '-o' membutuhkan jalur keluaran.");
                    return 1;
                }
            }
            "--tanpa-runtime" => tanpa_runtime = true,
            "--komentar" => komentar_baris = true,
            s if !s.starts_with('-') => {
                if berkas.is_none() {
                    berkas = Some(s.to_string());
                } else {
                    eprintln!("BAHAYA [ARG]: Argumen ekstra '{}' tidak diharapkan.", s);
                    return 1;
                }
            }
            lain => {
                eprintln!("BAHAYA [ARG]: Opsi '{}' tidak dikenal.", lain);
                return 1;
            }
        }
        i += 1;
    }

    let Some(path_str) = berkas else {
        eprintln!("BAHAYA [ARG]: Subperintah 'kompilasi' membutuhkan path berkas .eve atau .html.");
        return 1;
    };
    let in_path = PathBuf::from(&path_str);
    if !in_path.is_file() {
        eprintln!(
            "BAHAYA [FILE]: Berkas '{}' tidak ditemukan.",
            in_path.display()
        );
        return 1;
    }

    let is_html = in_path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"));

    let hasil = if is_html {
        let opts = HtmlProcessOptions {
            sisipkan_live_reload: false,
            komentar_baris,
            sertakan_runtime_penuh: false,
        };
        match proses_berkas_html(&in_path, &opts) {
            Ok(out) => out.html,
            Err(e) => {
                let src = fs::read_to_string(&in_path).ok();
                cetak_galat(&e, src.as_deref());
                return 1;
            }
        }
    } else {
        match bundle_file(&in_path, !tanpa_runtime) {
            Ok(out) => out.js,
            Err(e) => {
                let src = fs::read_to_string(&in_path).ok();
                cetak_galat(&e, src.as_deref());
                return 1;
            }
        }
    };

    if let Some(out_path_str) = keluar {
        let out_path = PathBuf::from(&out_path_str);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = fs::create_dir_all(parent) {
                    eprintln!(
                        "BAHAYA [FILE]: Gagal membuat folder '{}': {}",
                        parent.display(),
                        e
                    );
                    return 1;
                }
            }
        }
        if let Err(e) = fs::write(&out_path, hasil) {
            eprintln!(
                "BAHAYA [FILE]: Gagal menulis '{}': {}",
                out_path.display(),
                e
            );
            return 1;
        }
        println!(
            "Berhasil mengompilasi {} -> {}",
            in_path.display(),
            out_path.display()
        );
    } else {
        print!("{}", hasil);
    }
    0
}

// ---------------------------------------------------------------------------
// 3. `evernight web bangun [dir_sumber]`
// ---------------------------------------------------------------------------

fn perintah_bangun(args: &[String]) -> i32 {
    let mut dir_sumber = ".".to_string();
    let mut punya_sumber = false;
    let mut dir_dist = "dist".to_string();
    let mut komentar_baris = false;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-h" | "--bantuan" | "--help" => {
                println!(
                    "Penggunaan: evernight web bangun [dir_sumber] [-o <dir_dist>] [--komentar]"
                );
                return 0;
            }
            "-o" | "--keluar" => {
                if i + 1 < args.len() {
                    i += 1;
                    dir_dist = args[i].clone();
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '-o' membutuhkan jalur folder keluaran.");
                    return 1;
                }
            }
            "--komentar" => komentar_baris = true,
            s if !s.starts_with('-') => {
                if !punya_sumber {
                    dir_sumber = s.to_string();
                    punya_sumber = true;
                } else {
                    eprintln!("BAHAYA [ARG]: Argumen ekstra '{}' tidak diharapkan.", s);
                    return 1;
                }
            }
            lain => {
                eprintln!("BAHAYA [ARG]: Opsi '{}' tidak dikenal.", lain);
                return 1;
            }
        }
        i += 1;
    }

    bangun_direktori(
        &PathBuf::from(&dir_sumber),
        &PathBuf::from(&dir_dist),
        komentar_baris,
    )
}

/// Hasil eksekusi `evernight run web`: selesai langsung atau perlu menjalankan berkas `.eve` di VM.
pub(crate) enum RunWebOutcome {
    Selesai(i32),
    JalankanEve {
        berkas: PathBuf,
        port_env: Option<u16>,
        debug: bool,
        waktu: bool,
        tanpa_warna: bool,
        program_args: Vec<String>,
    },
}

/// Menjalankan `evernight build [web] [dir] [-o <dist>] [--komentar]` (dan alias `bangun`).
pub(crate) fn jalankan_build(args: &[String]) -> i32 {
    let efektif = if args.first().is_some_and(|s| s == "web") {
        &args[1..]
    } else {
        args
    };

    let mut dir_target = ".".to_string();
    let mut punya_target = false;
    let mut dir_dist: Option<String> = None;
    let mut komentar_baris = false;

    let mut i = 0;
    while i < efektif.len() {
        let a = &efektif[i];
        match a.as_str() {
            "-h" | "--bantuan" | "--help" => {
                println!(
                    "Penggunaan: evernight build web [dir_proyek] [-o <dir_dist>] [--komentar]"
                );
                println!("            evernight bangun [web] [dir_proyek] [-o <dir_dist>]\n");
                println!("Jika proyek berisi server.eve + publik/ dan -o tidak diisi,");
                println!("otomatis membangun <dir>/publik -> <dir>/dist.");
                return 0;
            }
            "-o" | "--keluar" => {
                if i + 1 < efektif.len() {
                    i += 1;
                    dir_dist = Some(efektif[i].clone());
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '-o' membutuhkan jalur folder keluaran.");
                    return 1;
                }
            }
            "--komentar" => komentar_baris = true,
            s if !s.starts_with('-') => {
                if !punya_target {
                    dir_target = s.to_string();
                    punya_target = true;
                } else {
                    eprintln!("BAHAYA [ARG]: Argumen ekstra '{}' tidak diharapkan.", s);
                    return 1;
                }
            }
            lain => {
                eprintln!("BAHAYA [ARG]: Opsi '{}' tidak dikenal untuk 'build'.", lain);
                return 1;
            }
        }
        i += 1;
    }

    let root = PathBuf::from(&dir_target);
    let is_fullstack = root.join("server.eve").is_file() && root.join("publik").is_dir();
    let (src_path, dist_path) = if let Some(out) = dir_dist {
        let s = if is_fullstack {
            root.join("publik")
        } else {
            root
        };
        (s, PathBuf::from(out))
    } else if is_fullstack {
        (root.join("publik"), root.join("dist"))
    } else {
        (root.clone(), root.join("dist"))
    };

    bangun_direktori(&src_path, &dist_path, komentar_baris)
}

/// Menjalankan `evernight run web [target] [opsi]` dengan auto-deteksi proyek web penuh.
pub(crate) fn jalankan_run_web(args: &[String]) -> RunWebOutcome {
    let mut target_arg: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut tanpa_browser = false;
    let mut maks_permintaan: Option<usize> = None;
    let mut komentar = false;
    let mut debug = false;
    let mut waktu = false;
    let mut tanpa_warna = env::var("NO_COLOR").is_ok();
    let mut program_args: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "--" => {
                program_args.extend(args.iter().skip(i + 1).cloned());
                break;
            }
            "-h" | "--bantuan" | "--help" => {
                println!(
                    "Penggunaan: evernight run web [folder|berkas] [--port <n>] [--tanpa-browser] [-- arg...]\n"
                );
                println!("Mode Auto-Deteksi:");
                println!("  1. Folder dengan server.eve + publik/ -> build publik/ ke dist/ lalu jalankan server.eve");
                println!("  2. Folder dengan server.eve           -> jalankan server backend");
                println!("  3. Folder dengan index.html           -> jalankan dev server HTML+Evernight + Live Reload SSE");
                println!(
                    "  4. Berkas .eve                        -> jalankan server backend di VM"
                );
                println!(
                    "  5. Berkas .html / .htm                -> jalankan dev server pada foldernya"
                );
                return RunWebOutcome::Selesai(0);
            }
            "--port" => {
                if i + 1 < args.len() {
                    i += 1;
                    match args[i].parse::<u16>() {
                        Ok(p) => port = Some(p),
                        Err(_) => {
                            eprintln!("BAHAYA [ARG]: Nomor port '{}' tidak valid.", args[i]);
                            return RunWebOutcome::Selesai(1);
                        }
                    }
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '--port' membutuhkan nomor port.");
                    return RunWebOutcome::Selesai(1);
                }
            }
            "--tanpa-browser" => tanpa_browser = true,
            "--maks-permintaan" => {
                if i + 1 < args.len() {
                    i += 1;
                    match args[i].parse::<usize>() {
                        Ok(n) if n > 0 => maks_permintaan = Some(n),
                        _ => {
                            eprintln!(
                                "BAHAYA [ARG]: Nilai '--maks-permintaan' harus bilangan bulat > 0."
                            );
                            return RunWebOutcome::Selesai(1);
                        }
                    }
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '--maks-permintaan' membutuhkan angka.");
                    return RunWebOutcome::Selesai(1);
                }
            }
            "--komentar" => komentar = true,
            "--debug" => debug = true,
            "--waktu" => waktu = true,
            "--tanpa-warna" | "--no-color" => tanpa_warna = true,
            s if !s.starts_with('-') => {
                if target_arg.is_none() {
                    target_arg = Some(s.to_string());
                } else {
                    eprintln!("BAHAYA [ARG]: Argumen ekstra '{}' tidak diharapkan.", s);
                    return RunWebOutcome::Selesai(1);
                }
            }
            lain => {
                eprintln!(
                    "BAHAYA [ARG]: Opsi '{}' tidak dikenal untuk 'run web'.",
                    lain
                );
                return RunWebOutcome::Selesai(1);
            }
        }
        i += 1;
    }

    let target_str = target_arg.unwrap_or_else(|| ".".to_string());
    let target_path = PathBuf::from(&target_str);

    if !target_path.exists() {
        eprintln!(
            "BAHAYA [FILE]: Jalur web '{}' tidak ditemukan.",
            target_path.display()
        );
        return RunWebOutcome::Selesai(1);
    }

    let teruskan_dev = |dev_dir: &Path| -> RunWebOutcome {
        let mut dev_args = vec![dev_dir.to_string_lossy().to_string()];
        if let Some(p) = port {
            dev_args.push("--port".to_string());
            dev_args.push(p.to_string());
        }
        if tanpa_browser {
            dev_args.push("--tanpa-browser".to_string());
        }
        if let Some(m) = maks_permintaan {
            dev_args.push("--maks-permintaan".to_string());
            dev_args.push(m.to_string());
        }
        RunWebOutcome::Selesai(perintah_dev(&dev_args))
    };

    if target_path.is_file() {
        let ext = target_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if ext == "eve" {
            return RunWebOutcome::JalankanEve {
                berkas: target_path,
                port_env: port,
                debug,
                waktu,
                tanpa_warna,
                program_args,
            };
        }
        if ext == "html" || ext == "htm" {
            let parent = target_path.parent().unwrap_or_else(|| Path::new("."));
            return teruskan_dev(parent);
        }
        eprintln!(
            "BAHAYA [WEB]: Berkas '{}' bukan berkas .eve maupun .html.",
            target_path.display()
        );
        return RunWebOutcome::Selesai(1);
    }

    let server_eve = target_path.join("server.eve");
    let publik_dir = target_path.join("publik");
    let index_html = target_path.join("index.html");
    let publik_index = publik_dir.join("index.html");

    if server_eve.is_file() && publik_dir.is_dir() {
        println!("[Mode Full-Stack] Membangun frontend publik/ -> dist/...");
        let dist_dir = target_path.join("dist");
        let rc = bangun_direktori(&publik_dir, &dist_dir, komentar);
        if rc != 0 {
            return RunWebOutcome::Selesai(rc);
        }
        println!(
            "[Mode Full-Stack] Menjalankan server backend '{}'...",
            server_eve.display()
        );
        return RunWebOutcome::JalankanEve {
            berkas: server_eve,
            port_env: port,
            debug,
            waktu,
            tanpa_warna,
            program_args,
        };
    }

    if server_eve.is_file() {
        println!("[Mode Backend] Menjalankan '{}'...", server_eve.display());
        return RunWebOutcome::JalankanEve {
            berkas: server_eve,
            port_env: port,
            debug,
            waktu,
            tanpa_warna,
            program_args,
        };
    }

    if index_html.is_file() || publik_index.is_file() {
        let dev_dir = if index_html.is_file() {
            target_path
        } else {
            publik_dir
        };
        println!("[Mode Frontend] Menjalankan server dev HTML + EvernightLanguage...");
        return teruskan_dev(&dev_dir);
    }

    eprintln!(
        "BAHAYA [WEB]: Tidak menemukan proyek web di '{}' (tidak ada server.eve maupun index.html).",
        target_path.display()
    );
    eprintln!("Gunakan 'evernight buat web <nama>' atau 'evernight buat fullstack <nama>'.");
    RunWebOutcome::Selesai(1)
}

/// Inti kompilasi folder HTML+EvernightLanguage beserta penyalinan aset statis ke `dist_path`.
pub(crate) fn bangun_direktori(src_path: &Path, dist_path: &Path, komentar_baris: bool) -> i32 {
    if !src_path.is_dir() {
        eprintln!(
            "BAHAYA [FILE]: Direktori sumber '{}' tidak ditemukan.",
            src_path.display()
        );
        return 1;
    }
    let canon_src = match src_path.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            eprintln!(
                "BAHAYA [FILE]: Gagal mengakses '{}': {}",
                src_path.display(),
                e
            );
            return 1;
        }
    };

    if let Err(e) = fs::create_dir_all(dist_path) {
        eprintln!(
            "BAHAYA [FILE]: Gagal membuat folder '{}': {}",
            dist_path.display(),
            e
        );
        return 1;
    }
    let canon_dist = dist_path
        .canonicalize()
        .unwrap_or_else(|_| dist_path.to_path_buf());

    if canon_src.starts_with(&canon_dist) {
        eprintln!("BAHAYA [FILE]: Output tidak boleh sama dengan atau menaungi sumber");
        return 1;
    }
    let mut berkas = Vec::new();
    kumpulkan_berkas(&canon_src, &canon_src, Some(&canon_dist), &mut berkas);

    let mut jml_html = 0usize;
    let mut jml_aset = 0usize;
    let html_opts = HtmlProcessOptions {
        sisipkan_live_reload: false,
        komentar_baris,
        sertakan_runtime_penuh: false,
    };

    for abs_path in berkas {
        let Ok(rel) = abs_path.strip_prefix(&canon_src) else {
            continue;
        };
        let target = canon_dist.join(rel);
        if target
            .ancestors()
            .take_while(|p| *p != canon_dist)
            .any(|p| p.is_symlink())
        {
            eprintln!(
                "BAHAYA [FILE]: Tautan di jalur keluaran: {}",
                target.display()
            );
            return 1;
        }
        let ext = abs_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        if ext == "html" || ext == "htm" {
            match proses_berkas_html(&abs_path, &html_opts) {
                Ok(res) => {
                    if let Some(p) = target.parent() {
                        let _ = fs::create_dir_all(p);
                    }
                    if let Err(e) = fs::write(&target, res.html) {
                        eprintln!("BAHAYA [FILE]: Gagal menulis '{}': {}", target.display(), e);
                        return 1;
                    }
                    jml_html += 1;
                }
                Err(e) => {
                    let src = fs::read_to_string(&abs_path).ok();
                    cetak_galat(&e, src.as_deref());
                    return 1;
                }
            }
        } else if adalah_aset_statis(&ext) {
            if let Some(p) = target.parent() {
                let _ = fs::create_dir_all(p);
            }
            if let Err(e) = fs::copy(&abs_path, &target) {
                eprintln!(
                    "BAHAYA [FILE]: Gagal menyalin aset '{}': {}",
                    abs_path.display(),
                    e
                );
                return 1;
            }
            jml_aset += 1;
        }
    }

    println!(
        "Build produksi selesai: {} halaman HTML dikompilasi, {} aset statis disalin -> {}",
        jml_html,
        jml_aset,
        dist_path.display()
    );
    0
}

fn adalah_aset_statis(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "css"
            | "js"
            | "mjs"
            | "json"
            | "svg"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "ico"
            | "txt"
            | "woff"
            | "woff2"
            | "ttf"
            | "otf"
            | "wasm"
            | "map"
            | "mp3"
            | "wav"
            | "mp4"
            | "webm"
            | "csv"
    )
}

fn kumpulkan_berkas(dir: &Path, _root: &Path, skip_dir: Option<&Path>, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let nama = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if p.is_symlink()
            || nama.starts_with('.')
            || matches!(
                nama.as_str(),
                "private"
                    | "privat"
                    | "secrets"
                    | "credentials.json"
                    | "secrets.json"
                    | "package-lock.json"
                    | "package.json"
            )
        {
            continue;
        }
        if p.is_dir() {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if matches!(name, "dist" | ".git" | "target" | "node_modules") {
                continue;
            }
            if let Some(skip) = skip_dir {
                if p.canonicalize().ok().as_deref() == Some(skip) {
                    continue;
                }
            }
            kumpulkan_berkas(&p, _root, skip_dir, out);
        } else if p.is_file() {
            out.push(p);
        }
    }
}

// ---------------------------------------------------------------------------
// 4. `evernight web dev [dir_sumber]`
// ---------------------------------------------------------------------------

fn perintah_dev(args: &[String]) -> i32 {
    let mut dir_sumber = ".".to_string();
    let mut punya_sumber = false;
    let mut port_awal: u16 = 3000;
    let mut port_kustom = false;
    let mut buka_browser = true;
    let mut maks_permintaan: Option<usize> = None;

    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "-h" | "--bantuan" | "--help" => {
                println!(
                    "Penggunaan: evernight web dev [dir_sumber] [--port <port>] [--tanpa-browser] [--maks-permintaan <n>]"
                );
                return 0;
            }
            "--port" => {
                if i + 1 < args.len() {
                    i += 1;
                    match args[i].parse::<u16>() {
                        Ok(p) => {
                            port_awal = p;
                            port_kustom = true;
                        }
                        Err(_) => {
                            eprintln!("BAHAYA [ARG]: Nomor port '{}' tidak valid.", args[i]);
                            return 1;
                        }
                    }
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '--port' membutuhkan nomor port.");
                    return 1;
                }
            }
            "--tanpa-browser" => buka_browser = false,
            "--maks-permintaan" => {
                if i + 1 < args.len() {
                    i += 1;
                    match args[i].parse::<usize>() {
                        Ok(n) if n > 0 => maks_permintaan = Some(n),
                        _ => {
                            eprintln!(
                                "BAHAYA [ARG]: Nilai '--maks-permintaan' harus bilangan bulat > 0."
                            );
                            return 1;
                        }
                    }
                } else {
                    eprintln!("BAHAYA [ARG]: Opsi '--maks-permintaan' membutuhkan angka.");
                    return 1;
                }
            }
            s if !s.starts_with('-') => {
                if !punya_sumber {
                    dir_sumber = s.to_string();
                    punya_sumber = true;
                } else {
                    eprintln!("BAHAYA [ARG]: Argumen ekstra '{}' tidak diharapkan.", s);
                    return 1;
                }
            }
            lain => {
                eprintln!("BAHAYA [ARG]: Opsi '{}' tidak dikenal.", lain);
                return 1;
            }
        }
        i += 1;
    }

    let root_path = PathBuf::from(&dir_sumber);
    if !root_path.is_dir() {
        eprintln!(
            "BAHAYA [FILE]: Direktori '{}' tidak ditemukan.",
            root_path.display()
        );
        return 1;
    }
    let canon_root = match root_path.canonicalize() {
        Ok(p) => p,
        Err(e) => {
            eprintln!(
                "BAHAYA [FILE]: Gagal mengakses '{}': {}",
                root_path.display(),
                e
            );
            return 1;
        }
    };

    let listener = if port_kustom && port_awal == 0 {
        match TcpListener::bind(("127.0.0.1", 0)) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("BAHAYA [WEB]: Gagal mengikat port acak: {}", e);
                return 1;
            }
        }
    } else {
        let mut p = port_awal;
        loop {
            match TcpListener::bind(("127.0.0.1", p)) {
                Ok(l) => break l,
                Err(_) if p < port_awal.saturating_add(20) => p = p.saturating_add(1),
                Err(e) => {
                    eprintln!(
                        "BAHAYA [WEB]: Gagal mengikat port pada rentang {}..={}: {}",
                        port_awal, p, e
                    );
                    return 1;
                }
            }
        }
    };

    let bound_port = match listener.local_addr() {
        Ok(addr) => addr.port(),
        Err(e) => {
            eprintln!("BAHAYA [WEB]: Gagal membaca alamat port lokal: {}", e);
            return 1;
        }
    };
    let url = format!("http://127.0.0.1:{}", bound_port);

    println!("==================================================================");
    println!("  EVERNIGHT WEB DEV SERVER (HTML + EvernightLanguage)");
    println!("==================================================================");
    println!("  Alamat lokal : {}", url);
    println!("  Direktori    : {}", canon_root.display());
    println!("  Live Reload  : SSE /__evernight_reload aktif");
    println!("  Tekan Ctrl + C untuk menghentikan server.");
    println!("==================================================================");
    let _ = std::io::stdout().flush();

    if buka_browser {
        buka_peramban(&url);
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let gen_counter = Arc::new(AtomicU64::new(1));

    let watch_root = canon_root.clone();
    let watch_stop = Arc::clone(&stop_flag);
    let watch_gen = Arc::clone(&gen_counter);
    let watcher_handle = thread::spawn(move || {
        let mut prev_fp = sidik_jari_direktori(&watch_root);
        while !watch_stop.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(250));
            if watch_stop.load(Ordering::Relaxed) {
                break;
            }
            let cur_fp = sidik_jari_direktori(&watch_root);
            if cur_fp != prev_fp {
                prev_fp = cur_fp;
                watch_gen.fetch_add(1, Ordering::SeqCst);
            }
        }
    });

    let _ = listener.set_nonblocking(true);
    let mut dilayani = 0usize;
    let mut sse_handles = Vec::new();

    while !stop_flag.load(Ordering::Relaxed) {
        if let Some(limit) = maks_permintaan {
            if dilayani >= limit {
                break;
            }
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_nonblocking(false);
                if let Some(h) =
                    tangani_permintaan_dev(stream, &canon_root, &gen_counter, &stop_flag)
                {
                    sse_handles.push(h);
                }
                dilayani += 1;
                if let Some(limit) = maks_permintaan {
                    if dilayani >= limit {
                        break;
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(20));
            }
        }
    }

    stop_flag.store(true, Ordering::SeqCst);
    thread::sleep(Duration::from_millis(30));
    let _ = watcher_handle.join();
    for h in sse_handles {
        let _ = h.join();
    }
    0
}

fn tangani_permintaan_dev(
    mut stream: TcpStream,
    canon_root: &Path,
    gen_counter: &Arc<AtomicU64>,
    stop_flag: &Arc<AtomicBool>,
) -> Option<thread::JoinHandle<()>> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let reader_clone = stream.try_clone().ok()?;
    let mut reader = BufReader::new(reader_clone);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line).ok()? == 0 {
        return None;
    }

    // Habiskan header hingga baris kosong.
    let mut hdr_line = String::new();
    for _ in 0..128 {
        hdr_line.clear();
        match reader.read_line(&mut hdr_line) {
            Ok(0) => break,
            Ok(_) => {
                if hdr_line == "\r\n" || hdr_line == "\n" {
                    break;
                }
            }
            Err(_) => break,
        }
    }

    let parts: Vec<&str> = req_line.split_whitespace().collect();
    if parts.len() < 2 {
        kirim_teks(
            &mut stream,
            400,
            "Bad Request",
            "Permintaan HTTP tidak valid.",
        );
        return None;
    }
    let method = parts[0];
    let raw_target = parts[1];
    let raw_path = raw_target.split('?').next().unwrap_or("/");

    if method == "GET" && raw_path == "/__evernight_reload" {
        let sse_head = "HTTP/1.1 200 OK\r\n\
Content-Type: text/event-stream; charset=utf-8\r\n\
Cache-Control: no-cache\r\n\
Connection: keep-alive\r\n\
Access-Control-Allow-Origin: *\r\n\
\r\n\
: terhubung\n\n";
        if stream.write_all(sse_head.as_bytes()).is_err() || stream.flush().is_err() {
            return None;
        }
        let gen_ref = Arc::clone(gen_counter);
        let stop_ref = Arc::clone(stop_flag);
        return Some(thread::spawn(move || {
            let mut last_gen = gen_ref.load(Ordering::SeqCst);
            let mut ticks = 0u32;
            while !stop_ref.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(200));
                if stop_ref.load(Ordering::Relaxed) {
                    break;
                }
                let cur = gen_ref.load(Ordering::SeqCst);
                if cur != last_gen {
                    last_gen = cur;
                    if stream.write_all(b"data: reload\n\n").is_err() || stream.flush().is_err() {
                        break;
                    }
                    ticks = 0;
                } else {
                    ticks += 1;
                    if ticks >= 50 {
                        ticks = 0;
                        if stream.write_all(b": ping\n\n").is_err() || stream.flush().is_err() {
                            break;
                        }
                    }
                }
            }
        }));
    }

    if method != "GET" && method != "HEAD" {
        kirim_teks(
            &mut stream,
            405,
            "Method Not Allowed",
            "Hanya GET/HEAD didukung oleh dev server.",
        );
        return None;
    }

    let decoded = decode_url_path(raw_path).replace('\\', "/");
    let trimmed = decoded.trim_start_matches('/');
    if trimmed.split('/').any(|seg| seg == "..") {
        kirim_teks(
            &mut stream,
            403,
            "Forbidden",
            "Akses jalur di luar direktori proyek ditolak!",
        );
        return None;
    }

    let mut rel_path = PathBuf::from(trimmed);
    let lexical = normalisasi_leksikal(&canon_root.join(&rel_path));
    if !lexical.starts_with(canon_root) {
        kirim_teks(
            &mut stream,
            403,
            "Forbidden",
            "Akses jalur di luar direktori proyek ditolak!",
        );
        return None;
    }

    if trimmed.is_empty() || lexical.is_dir() {
        rel_path.push("index.html");
    }

    let candidate = canon_root.join(&rel_path);
    let Ok(canon_file) = candidate.canonicalize() else {
        kirim_teks(
            &mut stream,
            404,
            "Not Found",
            &format!("Berkas '{}' tidak ditemukan.", raw_path),
        );
        return None;
    };
    if !canon_file.starts_with(canon_root) {
        kirim_teks(&mut stream, 403, "Forbidden", "Akses berkas ditolak!");
        return None;
    }

    let ext = canon_file
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "html" || ext == "htm" {
        let opts = HtmlProcessOptions {
            sisipkan_live_reload: true,
            komentar_baris: true,
            sertakan_runtime_penuh: false,
        };
        match proses_berkas_html(&canon_file, &opts) {
            Ok(out) => {
                kirim_bytes(
                    &mut stream,
                    200,
                    "OK",
                    "text/html; charset=utf-8",
                    if method == "HEAD" {
                        b""
                    } else {
                        out.html.as_bytes()
                    },
                    Some(out.html.len()),
                );
            }
            Err(err) => {
                let err_html = format!(
                    "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Galat Evernight</title></head>\
<body style=\"font-family:monospace;background:#181024;color:#fda4af;padding:24px;\">\
<h2>BAHAYA [{}] (Baris {})</h2><pre style=\"white-space:pre-wrap;color:#fde68a;\">{}</pre>\
<script data-evernight-livereload=\"true\">(function(){{try{{var s=new EventSource('/__evernight_reload');\
s.onmessage=function(e){{if(e.data==='reload')location.reload();}};}}catch(_){{}}}})();</script>\
</body></html>",
                    escape_html_minimal(&err.code),
                    err.line,
                    escape_html_minimal(&err.message)
                );
                kirim_bytes(
                    &mut stream,
                    500,
                    "Internal Server Error",
                    "text/html; charset=utf-8",
                    if method == "HEAD" {
                        b""
                    } else {
                        err_html.as_bytes()
                    },
                    Some(err_html.len()),
                );
            }
        }
    } else {
        match fs::read(&canon_file) {
            Ok(bytes) => {
                let mime = mime_dari_ext(&ext);
                let len = bytes.len();
                kirim_bytes(
                    &mut stream,
                    200,
                    "OK",
                    mime,
                    if method == "HEAD" { b"" } else { &bytes },
                    Some(len),
                );
            }
            Err(_) => {
                kirim_teks(
                    &mut stream,
                    500,
                    "Internal Server Error",
                    "Gagal membaca berkas statis.",
                );
            }
        }
    }
    None
}

fn kirim_teks(stream: &mut TcpStream, code: u16, status: &str, body: &str) {
    kirim_bytes(
        stream,
        code,
        status,
        "text/plain; charset=utf-8",
        body.as_bytes(),
        Some(body.len()),
    );
}

fn kirim_bytes(
    stream: &mut TcpStream,
    code: u16,
    status: &str,
    ctype: &str,
    body: &[u8],
    len_override: Option<usize>,
) {
    let clen = len_override.unwrap_or(body.len());
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        code, status, ctype, clen
    );
    let _ = stream.write_all(head.as_bytes());
    if !body.is_empty() {
        let _ = stream.write_all(body);
    }
    let _ = stream.flush();
}

fn mime_dari_ext(ext: &str) -> &'static str {
    match ext {
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "application/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "txt" | "eve" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        _ => "application/octet-stream",
    }
}

fn decode_url_path(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn escape_html_minimal(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn sidik_jari_direktori(root: &Path) -> u64 {
    let mut paths = Vec::new();
    kumpulkan_berkas(root, root, None, &mut paths);
    let mut hash: u64 = 1469598103934665603;
    let watched: HashSet<&str> = ["html", "htm", "eve", "css"].into_iter().collect();
    for p in paths {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !watched.contains(ext.as_str()) {
            continue;
        }
        let meta = fs::metadata(&p).ok();
        let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let mtime = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        for &b in p.to_string_lossy().as_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(1099511628211);
        }
        hash ^= len;
        hash = hash.wrapping_mul(1099511628211);
        hash ^= mtime;
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

fn buka_peramban(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

// ---------------------------------------------------------------------------
// Templat proyek `evernight web buat`
// ---------------------------------------------------------------------------

const TEMPLAT_FRONTEND_HTML: &str = r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Aplikasi HTML + EvernightLanguage</title>
</head>
<body>
  <div id="akar"></div>
  <script type="text/evernight" src="./app.eve"></script>
</body>
</html>
"#;

const TEMPLAT_FRONTEND_EVE: &str = r##"impor "dom"
impor "gaya"

gaya.reset()
gaya.tema({
    "utama": "#7F77DD",
    "latar": "#0F172A",
    "kartu": "#1E293B",
    "teks": "#F8FAFC",
})

gaya.aturan("body", {
    "latar": gaya.var("latar"),
    "warna": gaya.var("teks"),
    "huruf": "system-ui, sans-serif",
    "bantalan": 32,
})

variabel kls_kartu = gaya.kelas("kartu", {
    "latar": gaya.var("kartu"),
    "radius_sudut": 16,
    "bantalan": 24,
    "lebar_maks": 480,
    "tampilan": "fleks",
    "arah_fleks": "kolom",
    "celah": 16,
})

variabel kls_tombol = gaya.kelas("tombol", {
    "latar": gaya.var("utama"),
    "warna": "#ffffff",
    "garis_tepi": "none",
    "radius_sudut": 10,
    "bantalan": 12,
    "kursor": "tunjuk",
    "tebal_huruf": 600,
    "saat_sorot": { "opasitas": 0.9 },
})

variabel hitungan = dom.sinyal(0)
variabel akar = dom.pilih("#akar")
akar.pasang(
    dom.buat("section", {"kelas": kls_kartu},
        dom.buat("h1", "Halo dari HTML + EvernightLanguage"),
        dom.buat("p", "Nilai saat ini: ", hitungan),
        dom.buat("button", {
            "kelas": kls_tombol,
            "saat_klik": fungsi(_e) {
                hitungan.ubah(fungsi(v) { kembali v + 1 })
            },
        }, "Tambah Hitungan")
    )
)
"##;

const TEMPLAT_KANVAS_HTML: &str = r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Kanvas 2D EvernightLanguage</title>
</head>
<body>
  <div id="info" style="font-family:sans-serif;padding:12px;">Gunakan panah / klik kanvas!</div>
  <script type="text/evernight" src="./app.eve"></script>
</body>
</html>
"#;

const TEMPLAT_KANVAS_EVE: &str = r##"impor "kanvas"
impor "animasi"

variabel panggung = kanvas.buat({
    "lebar": 640,
    "tinggi": 400,
    "latar": "#111827",
})

variabel pesawat = kanvas.persegi({
    "x": 320,
    "y": 200,
    "lebar": 36,
    "tinggi": 24,
    "warna": "#7F77DD",
})

variabel bintang = kanvas.bintang({
    "x": 160,
    "y": 140,
    "sisi": 5,
    "radius": 22,
    "warna": "#F59E0B",
})

panggung.tambah(bintang, pesawat)
animasi.tween(bintang, {"sudut": 360}, 4.0, {"ulang": "selamanya"})

panggung.saat_klik(fungsi(mx, my) {
    pesawat.hadapkan_ke(mx, my)
    panggung.ledakan(mx, my, {"jumlah": 14, "warna": "#38BDF8"})
})

panggung.jalan(fungsi(dt) {
    jika panggung.tombol_ditekan("panah_kiri") { pesawat.putar(-180 * dt) }
    jika panggung.tombol_ditekan("panah_kanan") { pesawat.putar(180 * dt) }
    jika panggung.tombol_ditekan("panah_atas") { pesawat.gerak_maju(180 * dt) }
    pesawat.pantul_tepi(640, 400, 0.8)
})
"##;

const TEMPLAT_FULLSTACK_SERVER_EVE: &str = r#"impor "web"

variabel app = web.aplikasi()
app.gunakan(web.cors())
app.statis("/", "dist")

app.dapatkan("/api/salam", fungsi(_req, res) {
    kembali res.json({
        "pesan": "Halo dari server EvernightLanguage!",
        "arsitektur": "HTML + Evernight Full-Stack",
    })
})

app.jalankan({"port": 8080})
"#;

const TEMPLAT_FULLSTACK_HTML: &str = r#"<!DOCTYPE html>
<html lang="id">
<head>
  <meta charset="utf-8">
  <title>Full-Stack EvernightLanguage</title>
</head>
<body>
  <div id="akar"></div>
  <script type="text/evernight" src="./app.eve"></script>
</body>
</html>
"#;

const TEMPLAT_FULLSTACK_FRONTEND_EVE: &str = r##"impor "dom"

variabel status_teks = dom.sinyal("Menghubungi server...")
variabel akar = dom.pilih("#akar")
akar.pasang(
    dom.buat("h1", "Aplikasi Full-Stack EvernightLanguage"),
    dom.buat("p", status_teks)
)

dom.ambil_api("/api/salam").lalu(fungsi(res) {
    jika res.ok {
        variabel data = res.json()
        status_teks.atur(data.pesan)
    } lainnya {
        status_teks.atur("Gagal memuat data server")
    }
})
"##;

const TEMPLAT_API_SERVER_EVE: &str = r#"impor "web"
impor "json"

tetap status_ok = angka("200")
tetap status_dibuat = angka("201")
tetap status_buruk = angka("400")

fungsi buat_app_api() {
    variabel app = web.aplikasi()
    variabel pesan_list = ["Halo dari REST API EvernightLanguage"]

    app.gunakan(web.cors())

    app.dapatkan("/kesehatan", fungsi(req, res) {
        variabel ringkas = json.tulis({
            "jalur": req.jalur,
            "status": "sehat",
            "total": panjang(pesan_list),
        })
        kembali res.status(status_ok).kepala("Content-Type", "application/json; charset=utf-8").kirim(ringkas)
    })

    app.dapatkan("/api/halo/:nama", fungsi(req, res) {
        variabel siapa = req.param.nama
        kembali res.status(status_ok).json({
            "pesan": f"Halo {siapa}, selamat datang di API Evernight!",
        })
    })

    app.dapatkan("/api/pesan", fungsi() {
        kembali { "data": pesan_list, "jumlah": panjang(pesan_list) }
    })

    app.kirim("/api/pesan", fungsi(req, res) {
        variabel muatan = kosong
        coba {
            muatan = req.json()
        } tangkap (err) {
            kembali res.status(status_buruk).json({ "galat": f"JSON tidak valid: {err}" })
        }
        variabel teks_baru = muatan?.dapatkan("pesan", "") ?? ""
        jika teks_baru == "" {
            kembali res.status(status_buruk).json({ "galat": "Kolom 'pesan' wajib diisi" })
        }
        pesan_list.tambah(teks_baru)
        kembali res.status(status_dibuat).json({ "pesan": teks_baru, "jumlah": panjang(pesan_list) })
    })

    kembali app
}

fungsi uji_api(app) {
    variabel r_sehat = app.simulasikan("GET", "/kesehatan")
    pastikan (r_sehat.ok)
    pastikan (r_sehat.json().status == "sehat")

    variabel r_halo = app.simulasikan("GET", "/api/halo/Nusantara")
    pastikan (r_halo.ok)
    pastikan ("Nusantara" dalam r_halo.json().pesan)

    variabel r_post = app.simulasikan("POST", "/api/pesan", { "json": { "pesan": "Tes v0.4.0" } })
    pastikan (r_post.status == status_dibuat)
    pastikan (r_post.json().jumlah == 2)

    cetak("API uji mandiri lulus (3/3).")
}

variabel app = buat_app_api()
jika "--uji" dalam argumen() {
    uji_api(app)
} lainnya {
    app.jalankan()
}
"#;
