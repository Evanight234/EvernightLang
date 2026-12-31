# Fondasi 0.6: batas kemampuan yang diuji

Acuan rilis: 0.5.2 (b6e9d23). Cabang pengembangan ini tidak mengubah nomor rilis.

| Crate | API atau perintah | Kontrak dan batas |
|---|---|---|
| evernight_core | Lexer::scan_tokens, Parser::parse | Sintaks Indonesia; lokasi kesalahan dimulai dari 1 |
| evernight_vm | Compiler::compile_checked, Vm::run_incremental | Bytecode v3, pemulihan setelah callback gagal, siklus, batas ulang_teks. Bukan sandbox |
| evernight_cli | run, format, --cek, build web, march | Contoh lama harus lolos pemeriksaan sintaks dan format; build web terpisah dari server |
| evernight_fmt | format, sudah_rapi | Format ulang bersifat idempoten untuk korpus uji |
| evernight_lint | lint | Bedakan peringatan WKPARAM dari kegagalan parsing |
| evernight-lsp | initialize, didOpen, didChange, didClose, hover, completion, definition, documentSymbol, shutdown, exit | Dokumen penuh dan edit berurutan, kolom UTF-16; diagnostik lexer/parser, bukan pemeriksa tipe |
| evernight_web | dom.buat, dom.sinyal, dom.efek | Tes runtime Node dengan DOM tiruan bukan pengganti uji lintas browser |

## Gerbang kandidat

- Jalankan cargo fmt --all --check, cargo clippy --workspace --locked --all-targets -- -D warnings dan cargo test --locked --workspace. CI menyimpan log dan korpus pada Windows/Linux dengan Node 22 dan 24.
- Bytecode: opcode_v3_daftar_lengkap serta bytecode_version_sama_dengan_3. Perubahan inkompatibel harus menaikkan versi dan menjelaskan migrasi.
- [Matra](validasi-silang.md): skor per lipatan dari data uji. Jangan pakai skor tetap 0.5.1. Server web: 8 worker dan antrean 64, bukan klaim kapasitas produksi.
- Bandingkan dua biner release pada SSD yang sama dengan dependensi terkunci. Pasang psutil di lingkungan Python terpisah. Perintah dari akar repo (tambahkan .exe di Windows):

~~~sh
cargo build --release --locked --bin evernight
cargo build --release --locked -p evernight_vm --example probe_memori
python tools/baseline/ukur.py /path/to/baseline/evernight target/release/evernight target/release/examples/probe_memori > baseline.json
~~~

Dua pasangan pemanasan, 30 pasangan selang-seling termasuk startup CLI, ukuran biner dan SHA-256, lalu 120 detik VM dengan siklus. Bandingkan median per beban dan tren memori setelah 10 detik. Private adalah byte privat bila tersedia; RSS bukan heap. Ulangi saat selisih median melebihi 5%; jangan menyimpulkan kebocoran atau percepatan dari satu sampel.
