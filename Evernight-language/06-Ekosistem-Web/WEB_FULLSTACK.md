# WEB_FULLSTACK.md — Arsitektur Ekosistem Web Full-Stack `"HTML + EvernightLanguage"`

> Dokumen arsitektur resmi **Fase 10** (*Everything Indonesian Language*): Backend Web Server Murni Rust, Frontend Reaktif `"HTML + EvernightLanguage"`, Grafis Kanvas 2D + Animasi 60 FPS, dan CLI `evernight web`.

---

## 1. Visi & Gambaran Menyeluruh

**Fase 10** memperluas EvernightLanguage (`v0.3.0+`) dari bahasa skrip CLI dan Machine Learning (`Matra` / `March`) menjadi bahasa pemrograman web **full-stack Bahasa Indonesia** tanpa bergantung pada JavaScript maupun CSS eksternal di sisi pengembang:

1. **Fondasi Bahasa Modern (`Paket B`: `B1`–`B6`, `json`, Bytecode v3)**
   - Interpolasi string `f"..."` / `f'...'`, destructuring daftar/kamus bersarang (`[a, b = 10, ...sisa]`, `{nama, ..._}`), `jika`-ekspresi (`jika kondisi maka a lainnya b` maupun blok), null-coalescing `??`, optional chaining `?.` / `?.[i]` / `?.()`, variadic & spread (`...args`), list & dict comprehension terisolasi, serta pengulangan koleksi (`[0] * 5`).
   - Engine JSON zero-dependency di `evernight_core::json` dan modul standar `impor "json"` (`urai`, `tulis`, `baca_file`, `tulis_file`).
   - `BYTECODE_VERSION = 3` (69 opcode) + sinkronisasi disassembler `printer.rs`, `evernight_fmt`, `evernight_lint`, `evernight-lsp`, dan `fuzz_parser.rs`.

2. **Backend Web Server Murni Rust (`impor "web"`)**
   - Unwinding `coba`/`tangkap` lintas fungsi dan pemanggilan sinkron Rust → closure Evernight via `Vm::panggil_nilai_sinkron` (`crates/evernight_vm/src/vm.rs`).
   - Engine HTTP/1.1 & Router nol-dependensi (`crates/evernight_vm/src/web/{mod,http,router,template,client,server}.rs` + `Value::Web`).

3. **Frontend `"HTML + EvernightLanguage"` (`crates/evernight_web`)**
   - Satu crate mandiri zero-dependency (`evernight_core` pada `[dependencies]`) yang mengompilasi `.eve` menjadi ES2022 JS dengan paritas semantik VM, memproses berkas `.html` (`<script type="text/evernight">`, `<style type="text/evernight">`), membundel impor relatif bersandbox, dan menyuntikkan modul runtime browser Bahasa Indonesia (`dom`, `gaya`, `kanvas`, `animasi`).

4. **Tooling CLI, Editor, & Demo Produksi (`Tahap 4`)**
   - Subkomando `evernight web buat | dev | bangun | kompilasi` di `crates/evernight_cli/src/web_cmd.rs`.
   - Sinkronisasi TextMate HTML injection (`text.html.basic` → `source.eve`), snippets VS Code, dan autocomplete kontekstual.

---

## 2. Arsitektur Backend (`crates/evernight_vm/src/web/`)

| Komponen | Lokasi | Tanggung Jawab |
|----------|--------|----------------|
| **HTTP Parser & Serializer** | `http.rs` | HTTP/1.1, dekoder `Transfer-Encoding: chunked`, validasi anti-CRLF/NUL (`BAHAYA [WEB]`), `Cookie`/`Set-Cookie`, batas header 64 KiB (`431`) & body 4 MiB (`413`), helper `urai_kueri`, `encode_url`, `decode_url`, `escape_html`. |
| **Router & Grup** | `router.rs` | Parameter `:param` (URL-decoded), wildcard `*sisa`, grup bersarang (`app.grup`), prioritas deterministik (`Statik > Param > Wildcard`), metode EN+ID (`get`/`dapatkan`, `post`/`kirim`, `put`/`ubah`, `patch`/`sunting`, `delete`/`hapus`, `options`/`opsi`, `head`/`kepala`, `semua`), `405` + `Allow`, fallback `HEAD → GET`. |
| **Hybrid Server Actor** | `server.rs`, `mod.rs` | Pool **8 TCP worker threads** melayani I/O soket lalu mengirim permintaan lewat `mpsc` + `oneshot` ke **Single-Owner VM Actor** agar `Rc`/`RefCell` VM tetap aman 100% tanpa mutex berat. Mendukung ephemeral port `0` (`saat_siap`), `maks_permintaan`, `app.berhenti()`, dan uji in-memory `app.simulasikan()`. |
| **Middleware Bawang** | `mod.rs`, `vm.rs` | Rantai *re-entrant* (`fungsi(req, res, berikutnya)`), `web.cors()` (`OPTIONS 204` preflight), `web.pencatat()`, penangkapan error terstruktur `coba { berikutnya() } tangkap (err)`, serta preservasi header/cookie pra-middleware saat handler mengembalikan kamus/teks langsung. |
| **SSR Template XSS-Safe** | `template.rs` | `{{ expr }}` (auto HTML escape), `{{{ expr }}}` (mentah), `{# komentar #}`, `{% jika %}` / `{% lainnya_jika %}` / `{% lainnya %}` / `{% akhir %}`, `{% untuk item dalam daftar %}` (`indeks`), serta `{% sisip "path" %}` bersandbox (batas kedalaman inklusi **16**). |
| **HTTP/1.1 Client** | `client.rs` | `web.ambil_url` & `web.kirim_url` mendukung `Content-Length`, `Transfer-Encoding: chunked`, timeout (`batas_waktu_ms`), redirect 5 hop (`ikuti_alihan`), dan penolakan eksplisit `https://` (`BAHAYA [WEB]`). |

---

## 3. Arsitektur Frontend `"HTML + EvernightLanguage"` (`crates/evernight_web`)

### 3.1 Pipeline Kompilasi & Bundling
- **Transpiler (`src/transpiler.rs`)**: Mengubah AST `.eve` menjadi ES2022 JS dengan menjaga paritas ketat terhadap perilaku VM (`DIVISION`, `TYPE`, `INDEX`, `KEY`, `ASSERT`, `NaN`, `VARIABLE`, slicing UTF-8, parameter default segar per panggilan + preservasi `kosong`, destruktur bersarang, interpolasi `f"..."`, `cetak` tanpa spasi, `json.tulis` deterministik, metode vs properti `Kamus`, forward declaration root variabel, escape identifier tercadang JS, `'use strict'`, `__ev.modulo` vs `__ev.mod`, serta deteksi `isHostObj` untuk objek DOM/Canvas asli).
  - Menolak eksplisit `impor "web"` pada kode browser (`BAHAYA [FILE]`) karena modul server tidak dapat dijalankan di browser.
- **Bundler (`src/bundler.rs`)**: Memecahkan impor berkas `.eve` relatif dalam satu berkas bundel IIFE, mendeteksi impor melingkar (`BAHAYA [FILE]`), dan mengunci jalur lewat `resolve_sandboxed_file`.
- **HTML Processor (`src/html.rs`)**: Memindai `<script type="text/evernight">` (inline maupun `src="..."`) dan `<style type="text/evernight">` (inline maupun `src="..."`), mengompilasi ke JS/CSS browser, meng-escape `'<'` → `\x3c` dan `</script` → `<\/script`, melakukan *tree-shaking* sehingga hanya runtime yang terpakai (`dom`/`gaya`/`kanvas`/`animasi`) yang disisipkan, dan menyuntikkan skrip SSE `/__evernight_reload` pada mode dev.

### 3.2 Empat Modul Runtime Browser Bahasa Indonesia (`src/runtime/`)
| Modul | Fokus Utama | API Inti |
|-------|-------------|----------|
| **`dom.js`** | DOM Builder, Reaktivitas Glitch-Free & SPA | `pilih`, `pilih_semua`, `buat`, `elemen`, `pasang`, `sinyal`, `hitung`, `efek` (batched via `batchDepth`/`pendingEffects`), `ikat_teks`, `ikat_atribut`, `ikat_daftar`, `tampilkan_jika`, `ambil_api`, `simpan_lokal`, `baca_lokal`, `hapus_lokal`, `rute`, `navigasi`, `jalur_sekarang`. |
| **`gaya.js`** | Styling CSS-Native Bahasa Indonesia | 70+ properti CSS terpetakan (`latar`, `warna`, `bantalan`, `radius_sudut`, `tampilan: "fleks" \| "kisi"`, `kolom_kisi`, `rata_silang`, auto-`px`), `tema`, `var`, `aturan`, `kelas`, `saat_sorot`, `saat_fokus`, `saat_aktif`, `responsif` (`@media`), `kunci_animasi` (`@keyframes` `dari`/`ke`), `gradien`, `terapkan`, `ke_css`. |
| **`kanvas.js`** | Grafis 2D & Game Loop 60 FPS | `kanvas.buat`, 10 bentuk (`persegi`, `kotak_bulat`, `lingkaran`, `bintang`, `poligon`, `garis`, `teks`, `gambar`, `grup`, `partikel`), vektor arah (`atur_sudut`, `putar`, `gerak_maju`, `gerak_arah`, `hadapkan_ke`, `dorong`, `jarak_ke`, `arah_ke`), fisika (`perbarui_fisika`, `pantul_tepi`, `tabrakan`, `titik_di_dalam`), kamera (`ikuti`, `guncang`), `ledakan`, dan normalisasi tombol huruf kecil (`panah_kiri`, `panah_kanan`, `panah_atas`, `spasi`). |
| **`animasi.js`** | Kurva Easing, Tween & Fisika Pegas | `kurva` (12 easing), `tween`, `pegas`, `urutan`, `paralel`, `langkah_semua`, `aktif`. |

---

## 4. Tooling CLI `evernight web` (`crates/evernight_cli/src/web_cmd.rs`)

| Perintah | Fungsi | Opsi Penting |
|----------|--------|--------------|
| `evernight web buat <nama>` | Scaffolding proyek web siap jalan | `--templat frontend \| fullstack \| kanvas` |
| `evernight web dev [dir]` | Dev server HTTP/1.1 lokal dengan kompilasi `.html`/`.eve` on-the-fly, overlay galat HTML 500, dan SSE Live Reload `/__evernight_reload` | `--port <n>`, `--tanpa-browser`, `--maks-permintaan <n>` |
| `evernight web bangun [dir]` | Build produksi ke folder `dist/` (HTML terkompilasi + menyalin aset statis non-`.eve`) | `-o, --keluar <dir>`, `--komentar` |
| `evernight web kompilasi <berkas>` | Transpilasi satu berkas `.eve` → JS atau `.html` → HTML terpaket | `-o, --keluar <berkas>`, `--tanpa-runtime`, `--komentar` |

---

## 5. Keamanan & Sandbox

- **Anti Path Traversal (`BAHAYA [SECURITY]`)**: Baik `bundler.rs`/`html.rs` (`resolve_sandboxed_file`), `evernight_vm/src/web/` (`berkas`/`app.statis`/`{% sisip %}`), maupun `web_cmd.rs` (`normalisasi_leksikal`) memblokir `../`, prefiks akar absolut yang keluar dari direktori proyek, dan symlink escape sebelum membaca berkas.
- **Anti Header Injection & Payload Terbatas**: Penolakan karakter `\r`, `\n`, dan `\0` pada seluruh header dan cookie backend HTTP; batas ukuran header/body di HTTP parser.
- **XSS-Safe by Default**: Interpolasi `{{ expr }}` SSR selalu melakukan *HTML entity escaping*, dan injeksi kode/JSON ke dalam tag `<script>` HTML di-escape (`\x3c`, `<\/script`) agar tidak bisa menutup tag skrip lebih awal.

---

## 6. Aplikasi Demo Terverifikasi (`examples/web/`)

1. **`examples/web_server_demo.eve`** & **`examples/web/api_tugas/server.eve`**: Server REST API CRUD berbasis `impor "web"` + `impor "json"` + middleware `coba/tangkap` + `web.cors()` (`-- --uji` 7/7 lulus).
2. **`examples/web/ui_modern/`**: Dashboard tugas reaktif murni `HTML + EvernightLanguage` memakai `dom` + `gaya` + SPA routing `#/tentang` + `localStorage` (terverifikasi nyata di browser pada `127.0.0.1:4173`).
3. **`examples/web/animasi_objek/`**: Studio kanvas 2D interaktif 60 FPS dengan kapal `persegi`, orbit `grup` (`bintang` + `lingkaran`), `animasi.pegas`, partikel `ledakan`, dan `kamera.guncang` (terverifikasi nyata di browser pada `127.0.0.1:4174`).
4. **`examples/web/fullstack_app/`**: Aplikasi catatan full-stack menyatukan server Rust `impor "web"` (API JSON + penyaji direktori `publik/`) dengan klien frontend `publik/app.eve` (`dom.ambil_api`) (`-- --uji` 4/4 lulus).
