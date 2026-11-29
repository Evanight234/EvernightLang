#![allow(clippy::all)]

use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process;

use evernight_core::{Lexer, Parser};
use evernight_vm::{Compiler, Value, Vm};

pub use evernight_core::json;
mod march;
mod pkg;
mod printer;
mod repl;
mod web_cmd;

use printer::{disassemble_chunk, format_error};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn print_help() {
    println!("EvernightLanguage CLI (v{})", VERSION);
    println!("Bahasa pemrograman modern dengan sintaksis Bahasa Indonesia.\n");
    println!("PENGGUNAAN:");
    println!("    evernight                         Jalankan REPL interaktif");
    println!("    evernight run <berkas.eve> [opsi] Jalankan berkas .eve (subcommand eksplisit)");
    println!(
        "    evernight run web [target] [opsi] Jalankan proyek web (Frontend/Backend/Full-Stack)"
    );
    println!("    evernight run march [berkas.emlbn] Buka Web Notebook interaktif March");
    println!("    evernight <berkas.eve> [opsi]     Jalankan berkas .eve (default-run)");
    println!("    evernight <berkas.eve> -- [arg..] Jalankan berkas dengan argumen program\n");
    println!("SUBCOMMAND:");
    println!("    run <berkas|web|march> Jalankan skrip .eve, proyek web auto-deteksi, atau March");
    println!(
        "    buat <jenis> <nama>   Buat proyek: web | kanvas | fullstack | api | app | notebook"
    );
    println!("    build web [dir]       Bangun proyek web produksi ke dist/ (alias: bangun)");
    println!("    format <berkas.eve>   Rapikan format berkas (indentasi & spasi)");
    println!("    lint <berkas.eve>     Periksa gaya & kerapian kode (aturan WK*)");
    println!("    pkg <subperintah>     Kelola proyek: init | jalankan | daftar");
    println!("    web <subperintah>     Tooling web eksplisit: buat | dev | bangun | kompilasi");
    println!("    march [berkas.emlbn]  Buka Web Notebook interaktif March (.emlbn)");
    println!("    system <aksi>         Info instalasi sistem: info\n");
    println!("OPSI FORMAT:");
    println!(
        "    --cek                 Periksa saja; keluar dengan kode 1 bila belum rapi (untuk CI)"
    );
    println!("    --keluar <path>       Tulis hasil ke berkas lain (tidak menimpa aslinya)\n");
    println!("KODE PERINGATAN LINT:");
    println!("    WKHURUF   Nama bukan snake_case        WKIMPOR   Modul diimpor tapi tak dipakai");
    println!("    WKPANJANG Fungsi > 50 baris            WKPARAM   Fungsi > 4 parameter");
    println!("    WKSARANG  Blok kosong                  WKMATI    Kode tak terjangkau");
    println!("    WKMAGIS   Angka literal 'magic'        WKVAR/WKREACH/WKFUNG  (dari compiler)\n");
    println!("OPSI:");
    println!(
        "    --run             Jalankan program pada VM (opsi eksplisit, sama dengan default)"
    );
    println!("    --cek, --check    Periksa sintaksis dan kompilasi tanpa menjalankan VM");
    println!("    --tokens          Tampilkan daftar token hasil lexing");
    println!("    --ast             Tampilkan Pohon Sintaksis Abstrak (AST)");
    println!("    --bytecode        Tampilkan disassembly instruksi bytecode VM");
    println!("    --debug           Trace setiap instruksi bytecode saat eksekusi (ke stderr)");
    println!("    --waktu           Profil: hitung frekuensi opcode + waktu eksekusi");
    println!("    --tanpa-warna     Nonaktifkan output berwarna pada terminal");
    println!("    -v, --versi       Tampilkan versi EvernightLanguage");
    println!("    -h, --bantuan     Tampilkan panduan bantuan ini\n");
    println!("CONTOH:");
    println!("    evernight run program.eve");
    println!("    evernight program.eve");
    println!("    evernight program.eve --cek");
    println!("    evernight program.eve --tokens --ast");
    println!("    evernight program.eve -- arg1 arg2 arg3");
}

fn main() {
    let raw_args: Vec<String> = env::args().collect();

    // Zero args -> start REPL
    if raw_args.len() <= 1 {
        let use_color = env::var("NO_COLOR").is_err();
        repl::start_repl(use_color);
        return;
    }

    // Check for global flags like help and version.
    // Dilewati bila argumen pertama adalah subperintah, agar
    // `evernight pkg --bantuan` menampilkan bantuan pkg (bukan bantuan utama).
    let ada_subperintah = matches!(
        raw_args.get(1).map(|s| s.as_str()),
        Some(
            "run"
                | "buat"
                | "new"
                | "build"
                | "bangun"
                | "format"
                | "lint"
                | "pkg"
                | "system"
                | "march"
                | "web"
        )
    );
    if !ada_subperintah {
        for arg in raw_args.iter().skip(1) {
            if arg == "-h" || arg == "--bantuan" || arg == "--help" {
                print_help();
                return;
            }
            if arg == "-v" || arg == "--versi" || arg == "--version" {
                println!("EvernightLanguage v{}", VERSION);
                return;
            }
        }
    }

    let mut start_idx = 1;
    let mut explicit_run = false;

    // Handle `evernight run <file|web|march>` subcommand
    if raw_args.len() > 1 && raw_args[1] == "run" {
        match raw_args.get(2).map(|s| s.as_str()) {
            Some("-h" | "--bantuan" | "--help") => {
                cetak_bantuan_run();
                return;
            }
            Some("web") => match web_cmd::jalankan_run_web(&raw_args[3..]) {
                web_cmd::RunWebOutcome::Selesai(code) => process::exit(code),
                web_cmd::RunWebOutcome::JalankanEve {
                    berkas,
                    port_env,
                    debug,
                    waktu,
                    tanpa_warna,
                    program_args,
                } => {
                    let prev_port = env::var("EVERNIGHT_WEB_PORT").ok();
                    if let Some(p) = port_env {
                        env::set_var("EVERNIGHT_WEB_PORT", p.to_string());
                    }
                    let rc = jalankan_berkas_eve(RunFileConfig {
                        filepath: berkas.to_string_lossy().to_string(),
                        show_tokens: false,
                        show_ast: false,
                        show_bytecode: false,
                        check_only: false,
                        explicit_run: true,
                        debug_trace: debug,
                        profile_mode: waktu,
                        use_color: !tanpa_warna,
                        program_args,
                    });
                    if port_env.is_some() {
                        match prev_port {
                            Some(v) => env::set_var("EVERNIGHT_WEB_PORT", v),
                            None => env::remove_var("EVERNIGHT_WEB_PORT"),
                        }
                    }
                    process::exit(rc);
                }
            },
            Some("march") => {
                process::exit(march::jalankan(&raw_args[3..]));
            }
            None => {
                eprintln!("BAHAYA [ARG]: Subcommand 'run' membutuhkan path berkas .eve!");
                eprintln!("Penggunaan: evernight run <berkas.eve | web | march> [opsi]\n");
                print_help();
                process::exit(1);
            }
            Some(s) if s.starts_with("--") => {
                eprintln!("BAHAYA [ARG]: Subcommand 'run' membutuhkan path berkas .eve!");
                eprintln!("Penggunaan: evernight run <berkas.eve | web | march> [opsi]\n");
                print_help();
                process::exit(1);
            }
            Some(_) => {
                explicit_run = true;
                start_idx = 2;
            }
        }
    }

    // Subcommand `buat` / `new` — scaffolding proyek terpadu (v0.4.0)
    if raw_args.len() > 1 && matches!(raw_args[1].as_str(), "buat" | "new") {
        process::exit(perintah_buat_terpadu(&raw_args[2..]));
    }

    // Subcommand `build` / `bangun` — build web produksi cepat (v0.4.0)
    if raw_args.len() > 1 && matches!(raw_args[1].as_str(), "build" | "bangun") {
        process::exit(web_cmd::jalankan_build(&raw_args[2..]));
    }

    // Subcommand `format` — formatter berkas .eve (Fase 6D-3)
    if raw_args.len() > 1 && raw_args[1] == "format" {
        process::exit(perintah_format(&raw_args[2..]));
    }

    // Subcommand `lint` — pemeriksa gaya berkas .eve (Fase 6D-4)
    if raw_args.len() > 1 && raw_args[1] == "lint" {
        process::exit(perintah_lint(&raw_args[2..]));
    }

    // Subcommand `pkg` — package manager minimal (Fase 6D-6)
    if raw_args.len() > 1 && raw_args[1] == "pkg" {
        process::exit(pkg::jalankan(&raw_args[2..]));
    }

    // Subcommand `march` — Web Notebook interaktif (.emlbn) (Fase 9H)
    if raw_args.len() > 1 && raw_args[1] == "march" {
        process::exit(march::jalankan(&raw_args[2..]));
    }

    // Subcommand `web` — Tooling web full-stack HTML + EvernightLanguage (Fase 10 Tahap 4)
    if raw_args.len() > 1 && raw_args[1] == "web" {
        process::exit(web_cmd::jalankan(&raw_args[2..]));
    }

    // Subcommand `system` — info instalasi sistem (Fase 6I)
    if raw_args.len() > 1 && raw_args[1] == "system" {
        process::exit(perintah_system(&raw_args[2..]));
    }

    let mut filename: Option<String> = None;
    let mut show_tokens = false;
    let mut show_ast = false;
    let mut show_bytecode = false;
    let mut check_only = false;
    let mut use_color = env::var("NO_COLOR").is_err();
    let mut program_args: Vec<String> = Vec::new();
    let mut debug_trace = false;
    let mut profile_mode = false;

    let mut i = start_idx;
    while i < raw_args.len() {
        let arg = &raw_args[i];
        if arg == "--" {
            // Everything after -- is passed to the script as program arguments
            program_args.extend(raw_args.iter().skip(i + 1).cloned());
            break;
        } else if arg == "--tokens" {
            show_tokens = true;
        } else if arg == "--ast" {
            show_ast = true;
        } else if arg == "--bytecode" {
            show_bytecode = true;
        } else if arg == "--cek" || arg == "--check" {
            check_only = true;
        } else if arg == "--debug" {
            debug_trace = true;
        } else if arg == "--waktu" {
            profile_mode = true;
        } else if arg == "--run" {
            explicit_run = true;
        } else if arg == "--tanpa-warna" || arg == "--no-color" {
            use_color = false;
        } else if arg.starts_with("--") {
            eprintln!(
                "Opsi tidak dikenal: '{}'. Gunakan --bantuan untuk bantuan.",
                arg
            );
            process::exit(1);
        } else if filename.is_none() {
            filename = Some(arg.clone());
        } else {
            eprintln!(
                "Argumen berlebih: '{}'. Gunakan -- sebelum argumen program.",
                arg
            );
            process::exit(1);
        }
        i += 1;
    }

    let filepath = match filename {
        Some(f) => f,
        None => {
            print_help();
            process::exit(1);
        }
    };

    let rc = jalankan_berkas_eve(RunFileConfig {
        filepath,
        show_tokens,
        show_ast,
        show_bytecode,
        check_only,
        explicit_run,
        debug_trace,
        profile_mode,
        use_color,
        program_args,
    });
    if rc != 0 {
        process::exit(rc);
    }
}

struct RunFileConfig {
    filepath: String,
    show_tokens: bool,
    show_ast: bool,
    show_bytecode: bool,
    check_only: bool,
    explicit_run: bool,
    debug_trace: bool,
    profile_mode: bool,
    use_color: bool,
    program_args: Vec<String>,
}

fn jalankan_berkas_eve(cfg: RunFileConfig) -> i32 {
    let source = match fs::read_to_string(&cfg.filepath) {
        Ok(content) => content,
        Err(e) => {
            let err = evernight_core::errors::EvernightError::bahaya(
                "FILE",
                0,
                0,
                format!("Gagal membaca berkas '{}': {}", cfg.filepath, e),
            );
            eprint!("{}", format_error(&err, None, cfg.use_color));
            return 1;
        }
    };

    let mut lexer = Lexer::new(&source);
    let tokens = match lexer.scan_tokens() {
        Ok(t) => t,
        Err(err) => {
            eprint!("{}", format_error(&err, Some(&source), cfg.use_color));
            return 1;
        }
    };

    if cfg.show_tokens {
        println!("=== HASIL TOKENISASI ({}) ===", cfg.filepath);
        for token in &tokens {
            println!("{}", token);
        }
    }

    let mut parser = Parser::new(tokens);
    let ast = match parser.parse() {
        Ok(tree) => tree,
        Err(err) => {
            eprint!("{}", format_error(&err, Some(&source), cfg.use_color));
            return 1;
        }
    };

    if cfg.show_ast {
        println!("=== POHON SINTAKSIS ABSTRAK (AST) ({}) ===", cfg.filepath);
        for stmt in &ast {
            println!("{:#?}", stmt);
        }
    }

    let mut compiler = Compiler::new();
    if let Err(err) = compiler.compile_checked(&ast) {
        eprint!("{}", format_error(&err, Some(&source), cfg.use_color));
        return 1;
    }

    for warning in &compiler.warnings {
        eprint!("{}", format_error(warning, Some(&source), cfg.use_color));
    }

    if cfg.show_bytecode {
        println!("{}", disassemble_chunk(&compiler.chunk, &cfg.filepath));
    }

    if cfg.check_only {
        // Syntax and compilation check completed with no errors
        let green = if cfg.use_color { "\x1b[1;32m" } else { "" };
        let reset = if cfg.use_color { "\x1b[0m" } else { "" };
        println!(
            "{}Pemeriksaan berhasil: berkas '{}' valid.{}",
            green, cfg.filepath, reset
        );
        return 0;
    }

    // Default-run or explicit run:
    // If only inspection flags (--tokens, --ast, --bytecode) were requested and NOT run, do not run VM.
    // --debug / --waktu selalu menjalankan program (bukan sekadar inspeksi).
    let is_inspection_only = (cfg.show_tokens || cfg.show_ast || cfg.show_bytecode)
        && !cfg.explicit_run
        && !cfg.debug_trace
        && !cfg.profile_mode;
    if is_inspection_only {
        return 0;
    }

    let mut vm = Vm::new();
    if let Some(parent) = Path::new(&cfg.filepath).parent() {
        if !parent.as_os_str().is_empty() {
            vm = Vm::with_dir(parent);
        }
    }
    vm.set_args(cfg.program_args);
    vm.debug_trace = cfg.debug_trace;
    vm.profile_mode = cfg.profile_mode;

    match vm.run(compiler.chunk) {
        Ok(result) => {
            if !matches!(result, Value::Kosong) {
                println!("Hasil: {}", result);
            }
            if cfg.profile_mode {
                print_profile(&vm, cfg.use_color);
            }
            0
        }
        Err(err) => {
            eprint!("{}", format_error(&err, Some(&source), cfg.use_color));
            1
        }
    }
}

fn cetak_bantuan_run() {
    println!("evernight run — eksekusi skrip, proyek web, atau notebook March\n");
    println!("PENGGUNAAN:");
    println!("    evernight run <berkas.eve> [opsi] [-- arg...]");
    println!("    evernight run web [folder|berkas] [--port <n>] [--tanpa-browser] [-- arg...]");
    println!("    evernight run march [berkas.emlbn] [--port <n>]\n");
    println!("MODE `evernight run web`:");
    println!("    - Folder `server.eve` + `publik/` -> bangun `publik/` -> `dist/` lalu jalankan `server.eve`");
    println!("    - Folder `server.eve`             -> jalankan server backend");
    println!("    - Folder `index.html`             -> jalankan dev server HTML+Evernight SSE");
    println!("    - Berkas `.eve` / `.html`         -> jalankan server backend atau dev server");
}

fn jalur_aman_relatif(nama: &str) -> Result<PathBuf, i32> {
    if nama.trim().is_empty() || nama.contains(':') || Path::new(nama).is_absolute() {
        eprintln!(
            "BAHAYA [SECURITY]: Nama '{}' tidak aman atau mengandung path absolut.",
            nama
        );
        return Err(1);
    }
    if Path::new(nama).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        eprintln!(
            "BAHAYA [SECURITY]: Nama '{}' tidak boleh keluar dari direktori kerja.",
            nama
        );
        return Err(1);
    }
    let Ok(cwd) = env::current_dir() else {
        eprintln!("BAHAYA [FILE]: Gagal membaca direktori kerja saat ini.");
        return Err(1);
    };
    let canon_cwd = cwd.canonicalize().unwrap_or(cwd);
    Ok(canon_cwd.join(nama))
}

fn perintah_buat_terpadu(args: &[String]) -> i32 {
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--bantuan" | "--help") {
        println!("evernight buat (alias: new) — pembuat proyek terpadu\n");
        println!("PENGGUNAAN:");
        println!("    evernight buat <jenis> <nama>\n");
        println!("JENIS PROYEK:");
        println!("    web        Proyek frontend HTML + EvernightLanguage (alias: frontend)");
        println!("    kanvas     Proyek Kanvas 2D & Animasi 60 FPS");
        println!("    fullstack  Proyek Full-Stack (server.eve + publik/ frontend)");
        println!("    api        Proyek server backend REST API (alias: backend)");
        println!(
            "    app        Proyek CLI / skrip dengan eve.json + utama.eve (alias: cli, proyek)"
        );
        println!("    notebook   Berkas notebook sains data & ML March (.emlbn) (alias: march)");
        return if args.is_empty() { 1 } else { 0 };
    }

    if args.len() < 2 {
        eprintln!("BAHAYA [ARG]: Perintah 'buat' membutuhkan <jenis> dan <nama>.");
        eprintln!("Contoh: evernight buat web aplikasiku");
        return 1;
    }
    if args.len() > 2 {
        eprintln!(
            "BAHAYA [ARG]: Argumen berlebih '{}' pada perintah 'buat'.",
            args[2]
        );
        return 1;
    }

    let jenis = args[0].to_ascii_lowercase();
    let nama = &args[1];

    match jenis.as_str() {
        "web" | "frontend" => web_cmd::buat_dengan_templat(nama, "frontend"),
        "kanvas" => web_cmd::buat_dengan_templat(nama, "kanvas"),
        "fullstack" => web_cmd::buat_dengan_templat(nama, "fullstack"),
        "api" | "backend" => web_cmd::buat_dengan_templat(nama, "api"),
        "app" | "cli" | "proyek" => {
            let Ok(target_dir) = jalur_aman_relatif(nama) else {
                return 1;
            };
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
            if let Err(e) = fs::create_dir_all(&target_dir) {
                eprintln!("BAHAYA [FILE]: Gagal membuat folder '{}': {}", nama, e);
                return 1;
            }
            let bersih_nama = Path::new(nama)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("proyek-evernight");
            let manifest = format!(
                "{{\n  \"nama\": \"{}\",\n  \"versi\": \"0.1.0\",\n  \"utama\": \"utama.eve\",\n  \"berkas\": [\"utama.eve\"]\n}}\n",
                bersih_nama.replace('"', "")
            );
            let utama =
                "fungsi utama() {\n    cetak(\"Halo dari proyek Evernight!\")\n}\n\nutama()\n";
            if let Err(e) = fs::write(target_dir.join("eve.json"), manifest)
                .and_then(|_| fs::write(target_dir.join("utama.eve"), utama))
            {
                eprintln!("BAHAYA [FILE]: Gagal menulis berkas proyek: {}", e);
                return 1;
            }
            println!(
                "Proyek Evernight (app) berhasil dibuat di: {}",
                target_dir.display()
            );
            println!("Langkah berikutnya:");
            println!("  evernight run {}/utama.eve", nama);
            0
        }
        "notebook" | "march" => {
            let berkas_rel = if nama.ends_with(".emlbn") {
                nama.clone()
            } else {
                format!("{}.emlbn", nama)
            };
            let Ok(target_file) = jalur_aman_relatif(&berkas_rel) else {
                return 1;
            };
            if target_file.exists() {
                eprintln!(
                    "BAHAYA [FILE]: Berkas '{}' sudah ada.",
                    target_file.display()
                );
                return 1;
            }
            if let Some(parent) = target_file.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    eprintln!("BAHAYA [FILE]: Gagal membuat direktori: {}", e);
                    return 1;
                }
            }
            let judul = Path::new(&berkas_rel)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Notebook March");
            let nb = march::notebook::MarchNotebook::baru(judul, ".");
            if let Err(e) = fs::write(&target_file, nb.ke_json().tulis_rapi()) {
                eprintln!("BAHAYA [FILE]: Gagal menulis notebook: {}", e);
                return 1;
            }
            println!("Notebook March berhasil dibuat: {}", target_file.display());
            println!("Langkah berikutnya:");
            println!("  evernight run march {}", berkas_rel);
            0
        }
        lain => {
            eprintln!(
                "BAHAYA [ARG]: Jenis proyek '{}' tidak dikenal. Pilih: web, kanvas, fullstack, api, app, atau notebook.",
                lain
            );
            1
        }
    }
}

/// Laporan profil 6D-2: waktu eksekusi + frekuensi opcode.
fn print_profile(vm: &Vm, use_color: bool) {
    let (ms, total, daftar) = vm.profile_summary();
    let bold = if use_color { "\x1b[1m" } else { "" };
    let cyan = if use_color { "\x1b[36m" } else { "" };
    let reset = if use_color { "\x1b[0m" } else { "" };

    println!();
    println!("{}=== PROFIL EvernightLanguage ==={}", bold, reset);
    println!("Waktu eksekusi : {:.3} ms", ms);
    println!("Total instruksi: {}", total);
    if daftar.is_empty() {
        return;
    }
    println!();
    let lebar = daftar
        .iter()
        .map(|(n, _)| n.len())
        .max()
        .unwrap_or(4)
        .max(4);
    println!(
        "{:<lebar$} {:>10}  {:>6}",
        format!("{}Opcode{}", cyan, reset),
        "Hit",
        "%",
        lebar = lebar
    );
    println!("{}", "-".repeat(lebar + 20));
    for (nama, n) in &daftar {
        let persen = if total > 0 {
            (*n as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        println!(
            "{:<lebar$} {:>10}  {:>5.1}%",
            nama,
            n,
            persen,
            lebar = lebar
        );
    }
}

/// Subcommand `evernight format <berkas>` (Fase 6D-3).
///
/// - tanpa opsi      : rapikan lalu tulis kembali ke berkas
/// - `--cek`         : periksa saja; kode keluar 1 bila belum rapi (untuk CI)
/// - `--keluar PATH` : tulis hasil ke berkas lain
fn perintah_format(args: &[String]) -> i32 {
    let mut berkas: Option<String> = None;
    let mut cek = false;
    let mut keluar: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--cek" | "--check" => cek = true,
            "--tanpa-warna" | "--no-color" => {}
            "--keluar" | "--out" | "-o" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("BAHAYA [ARG]: Opsi '--keluar' membutuhkan path tujuan!");
                    return 1;
                }
                keluar = Some(args[i].clone());
            }
            a if a.starts_with("--") => {
                eprintln!(
                    "Opsi tidak dikenal: '{}'. Gunakan --bantuan untuk bantuan.",
                    a
                );
                return 1;
            }
            a => {
                if berkas.is_none() {
                    berkas = Some(a.to_string());
                } else {
                    eprintln!("Argumen berlebih: '{}'.", a);
                    return 1;
                }
            }
        }
        i += 1;
    }

    let path = match berkas {
        Some(p) => p,
        None => {
            eprintln!("BAHAYA [ARG]: Subcommand 'format' membutuhkan path berkas .eve!");
            eprintln!("Penggunaan: evernight format <berkas.eve> [--cek] [--keluar <path>]");
            return 1;
        }
    };

    let sumber = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            let err = evernight_core::errors::EvernightError::bahaya(
                "FILE",
                0,
                0,
                format!("Gagal membaca berkas '{}': {}", path, e),
            );
            eprint!("{}", format_error(&err, None, true));
            return 1;
        }
    };

    let hasil = match evernight_fmt::format(&sumber) {
        Ok(h) => h,
        Err(e) => {
            let err = evernight_core::errors::EvernightError::bahaya("FORMAT", 1, 0, e);
            eprint!("{}", format_error(&err, Some(&sumber), true));
            return 1;
        }
    };

    let berubah = hasil != sumber;

    if cek {
        if berubah {
            eprintln!(
                "PERINGATAN [FORMAT]: Berkas '{}' belum rapi. Jalankan 'evernight format {}'.",
                path, path
            );
            return 1;
        }
        println!("Sudah rapi: '{}'", path);
        return 0;
    }

    if let Some(tujuan) = keluar {
        if let Err(e) = fs::write(&tujuan, &hasil) {
            eprintln!("BAHAYA [FILE]: Gagal menulis '{}': {}", tujuan, e);
            return 1;
        }
        println!("Hasil format ditulis ke '{}'.", tujuan);
        return 0;
    }

    if !berubah {
        println!("Sudah rapi: '{}' (tidak ada perubahan).", path);
        return 0;
    }
    if let Err(e) = fs::write(&path, &hasil) {
        eprintln!("BAHAYA [FILE]: Gagal menulis '{}': {}", path, e);
        return 1;
    }
    println!("Diformat: '{}'", path);
    0
}

/// Subcommand `evernight lint <berkas>` (Fase 6D-4).
///
/// Menggabungkan peringatan compiler (WKVAR/WKREACH/WKFUNG) dengan aturan
/// gaya dari crate `evernight_lint`. Kode keluar 1 bila ada peringatan.
fn perintah_lint(args: &[String]) -> i32 {
    let mut berkas: Option<String> = None;
    let mut use_color = env::var("NO_COLOR").is_err();

    for a in args {
        match a.as_str() {
            "--tanpa-warna" | "--no-color" => use_color = false,
            "--bantuan" | "-h" | "--help" => {
                println!("Penggunaan: evernight lint <berkas.eve> [--tanpa-warna]");
                return 0;
            }
            s if s.starts_with("--") => {
                eprintln!(
                    "Opsi tidak dikenal: '{}'. Gunakan --bantuan untuk bantuan.",
                    s
                );
                return 1;
            }
            s => {
                if berkas.is_none() {
                    berkas = Some(s.to_string());
                } else {
                    eprintln!("Argumen berlebih: '{}'.", s);
                    return 1;
                }
            }
        }
    }

    let path = match berkas {
        Some(p) => p,
        None => {
            eprintln!("BAHAYA [ARG]: Subcommand 'lint' membutuhkan path berkas .eve!");
            eprintln!("Penggunaan: evernight lint <berkas.eve>");
            return 1;
        }
    };

    let sumber = match fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) => {
            let err = evernight_core::errors::EvernightError::bahaya(
                "FILE",
                0,
                0,
                format!("Gagal membaca berkas '{}': {}", path, e),
            );
            eprint!("{}", format_error(&err, None, use_color));
            return 1;
        }
    };

    // Peringatan compiler (WKVAR/WKREACH/WKFUNG) — bila parse/kompilasi berhasil.
    let mut semua: Vec<evernight_core::errors::EvernightError> = Vec::new();

    if let Ok(tokens) = Lexer::new(&sumber).scan_tokens() {
        if let Ok(program) = Parser::new(tokens).parse() {
            let mut compiler = Compiler::new();
            if compiler.compile(&program).is_ok() {
                semua.extend(compiler.warnings.iter().cloned());
            }
        }
    }

    match evernight_lint::lint(&sumber) {
        Ok(hasil) => semua.extend(hasil.peringatan),
        Err(e) => {
            eprint!("{}", format_error(&e, Some(&sumber), use_color));
            return 1;
        }
    }

    semua.sort_by_key(|p| p.line);

    if semua.is_empty() {
        let hijau = if use_color { "\x1b[32m" } else { "" };
        let reset = if use_color { "\x1b[0m" } else { "" };
        println!(
            "{}Bersih: '{}' tidak memiliki peringatan.{}",
            hijau, path, reset
        );
        return 0;
    }

    for p in &semua {
        eprint!("{}", format_error(p, Some(&sumber), use_color));
    }
    eprintln!("\n{} peringatan pada '{}'.", semua.len(), path);
    1
}

/// Subcommand `system` — info instalasi sistem (Fase 6I).
///
/// `evernight system info`: menampilkan versi terpasang (dari registri,
/// fallback versi biner ini), lokasi instalasi, ukuran exe, dan isi versi
/// (diambil live dari folder `version/` GitHub; fallback bila offline).
fn perintah_system(args: &[String]) -> i32 {
    match args.first().map(|s| s.as_str()) {
        Some("info") => info_sistem(),
        _ => {
            eprintln!("BAHAYA [ARG]: Subcommand 'system' membutuhkan aksi!");
            eprintln!("Penggunaan: evernight system info");
            1
        }
    }
}

fn info_sistem() -> i32 {
    let versi = reg_baca("DisplayVersion").unwrap_or_else(|| VERSION.to_string());
    let lokasi = reg_baca("InstallLocation").unwrap_or_default();

    println!("EvernightLanguage v{}", versi);
    if lokasi.is_empty() {
        println!("Lokasi: (tidak terdaftar di sistem — mungkin dijalankan portabel)");
    } else {
        println!("Lokasi: {}", lokasi);
        let exe = Path::new(&lokasi).join("bin").join("evernight.exe");
        if let Ok(m) = fs::metadata(&exe) {
            println!("Ukuran evernight.exe: {} KB", m.len() / 1024);
        }
    }

    println!("\nIsi versi {}:", versi);
    match unduh_catatan(&versi) {
        Some(t) if !t.is_empty() => println!("{}", t),
        _ => println!("(catatan tidak dapat diambil — offline?)"),
    }
    0
}

/// Baca satu nilai dari kunci uninstall EvernightLanguage di registri.
fn reg_baca(nama: &str) -> Option<String> {
    let keluar = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\EvernightLanguage",
            "/v",
            nama,
        ])
        .output()
        .ok()?;
    if !keluar.status.success() {
        return None;
    }
    let teks = String::from_utf8_lossy(&keluar.stdout);
    let baris = teks.lines().find(|l| l.contains(nama))?;
    let nilai = baris.split("REG_SZ").nth(1)?.trim();
    if nilai.is_empty() {
        None
    } else {
        Some(nilai.to_string())
    }
}

/// Unduh `version/catatan-<versi>.txt` dari GitHub. `None` bila gagal.
fn unduh_catatan(versi: &str) -> Option<String> {
    let url = format!(
        "https://raw.githubusercontent.com/Evanight234/EvernightLang/main/version/catatan-{}.txt",
        versi
    );
    let keluar = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &format!(
                "(New-Object System.Net.WebClient).DownloadString('{}')",
                url
            ),
        ])
        .output()
        .ok()?;
    if !keluar.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&keluar.stdout).trim().to_string())
}
