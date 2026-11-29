# 🪐 PETA-KONSEP — Obsidian Vault EvernightLanguage

Selamat datang di **Vault Pengetahuan & Otak Proyek EvernightLanguage**!
Dokumen ini berfungsi sebagai **Map of Content (MOC)** utama yang menghubungkan seluruh arsitektur, memori, spesifikasi teknis, dan ekosistem bahasa menggunakan tautan dua arah (*bidirectional wikilinks*).

---

## 🧠 0. Otak & Muscle Memory AI Agent
Pusat memori kerja dan sistem pelacakan kontinuitas AI Agent:
- [[KONTEKS]] — Konteks aktif sesi berjalan, status terkini, dan log keputusan halus. *(Wajib diupdate setiap prompt)*
- [[RENCANA]] — Dokumen master rencana kerja (Fase 1 hingga Fase 9). Sumber kebenaran arah proyek.
- [[PROGRES]] — Checklist pencapaian fitur yang sudah selesai dan log kemajuan per tanggal.
- [[KONSEP]] — Filosofi pemrograman, paradigma (Fungsional + OOP), dan desain arsitektur VM.
- [[AGENTS]] — Aturan dan Standar Operasional Prosedur (SOP) kerja AI Agent.

---

## 📜 1. Spesifikasi Teknis Bahasa Evernight
Standar formal bahasa, tata bahasa, dan pustaka inti:
- [[KEYWORD]] / [[KEYWORD.en]] — Daftar lengkap kata kunci bahasa Indonesia (variabel, fungsi, jika, selama, cocok, dll).
- [[TIPE]] / [[TIPE.en]] — Sistem tipe data (Angka, Teks, Bolean, Kosong, Daftar, Kamus, Fungsi, Objek).
- [[FUNCTION]] / [[FUNCTION.en]] — Spesifikasi fungsi first-class, rekursi, lambda, closure, dan kontrol alur.
- [[ARRAY]] / [[ARRAY.en]] — Semantik daftar dinamis, method bawaan, dan manipulasi in-place.
- [[ERROR]] / [[ERROR.en]] — Sistem error berstandar Bahasa Indonesia (`BAHAYA [KODE]` / `PERINGATAN [KODE]`).
- [[GRAMMAR]] / [[GRAMMAR.en]] — Tata bahasa formal BNF / EBNF.
- [[STDLIB]] / [[STDLIB.en]] — Dokumentasi 7 modul pustaka standar murni Rust.
- [[LIFECYCLE]] — Siklus hidup eksekusi runtime program Evernight (.eve).

---

## 🔬 2. Ekosistem Sains Data & Machine Learning (Matra & March)
Ekosistem komputasi ilmiah dan web notebook interaktif:
- [[MATRA]] — Pustaka all-in-one Sains Data & Machine Learning:
  - `matra.larik` (Tensor & Aljabar Linear)
  - `matra.tabel` (DataFrame & Parser CSV)
  - `matra.grafik` (Engine Plot Vektor SVG)
  - `matra.latih` & `matra.alur` (Data split, K-Fold, SMOTE, Pipeline)
  - `matra.model` & `matra.metrik` (Klasifikasi, Regresi, KMeans, Evaluasi)
  - `matra.syaraf` & `matra.pelatih` (Autograd, Deep Learning, Adam Optimizer)
- [[MARCH]] — Web Notebook interaktif berbasis format `.emlbn` (*Evernight Machine Learning Notebook*):
  - Antarmuka Google Colab Dark Mode
  - Akses dataset & berkas lokal 100% dari harddisk laptop
  - Stateful VM Kernel execution & Rich Media capture

---

## 🎨 3. Identitas Visual & Desain
Identitas merek, tipografi, dan tema warna editor:
- [[BRAND]] — Kit merek (palet warna ungu Nusantara, slogan resmi, font).
- [[LOGO]] — Spesifikasi logo badge gaya JS & ikon berkas `.eve`.
- [[TEMA]] — Desain tema sintaksis "Nusantara" (Dark & Light) untuk keluarga VS Code.

---

## 🚀 4. Proyek, Rilis & Distribusi
Infrastruktur deployment, installer, dan standar komunitas:
- [[WEB]] — Arsitektur situs resmi Astro, i18n dwibahasa, dan target deployment Vercel (`evernight.my.id`).
- [[STRUKTUR]] — Peta pohon struktur direktori kode sumber Rust & modul pendukung.
- [[TESTING]] — Strategi pengujian unit test, fuzzing, dan integration golden test.
- [[KRITERIA_RILIS_1_0]] — Standar kelayakan rilis versi 1.0.
- [[CHANGELOG]] — Catatan perubahan semantik per versi rilis.
- [[CONTRIBUTING]] — Panduan kontribusi komunitas open source.
- [[CODE_OF_CONDUCT]] — Kode etik pengembang & komunitas.

---

## 📚 5. Panduan & Tutorial Pengguna
Materi pembelajaran langkah-demi-langkah bagi pengembang:
- **Tutorial (Tahap 1 - 9)**: Dari dasar cetak halo dunia hingga proyek mini komprehensif.
- **Panduan**: Panduan sintaksis, pemformat kode (`evernight format`), linter (`evernight lint`), dan package manager (`evernight pkg`).

---

## 🌐 6. Ekosistem Web Full-Stack (Fase 10)
Arsitektur web penuh *Everything Indonesian Language* (`Paket B` + `"HTML + EvernightLanguage"`):
- [[WEB_FULLSTACK]] — Arsitektur terpadu Backend HTTP/1.1 murni Rust (`impor "web"` + `impor "json"`), Frontend `crates/evernight_web` (AST→ES2022 JS, `<script type="text/evernight">`, `<style type="text/evernight">`, modul `dom`/`gaya`/`kanvas`/`animasi`), CLI `evernight web` (`buat`/`dev`/`bangun`/`kompilasi`), mekanisme sandbox keamanan, serta 4 aplikasi demo nyata (`examples/web/`).
