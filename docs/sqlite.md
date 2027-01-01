# SQLite eksperimen: Catatan lokal

Modul ini opsional, tidak tersedia dalam biner 0.5.2 yang dipublikasikan.
Jalankan dari akar cabang pengembangan dengan satu proses server saja:

~~~sh
cargo build --locked -p evernight_cli --features sqlite
target/debug/evernight build web examples/web/fullstack_app
target/debug/evernight run examples/web/fullstack_app/server.eve -- --sqlite
~~~

Buka http://127.0.0.1:8080. Tanpa --sqlite, --multi maupun konfigurasi pengguna, aplikasi kembali ke mode sementara.
Berkas catatan.sqlite3 disimpan di direktori program, di luar publik dan dist.
Jangan gunakan nama berkas database untuk database lain.

~~~eve
impor "sqlite" sebagai db
db.transaksi("demo.sqlite3", "lokal", [["kunci", "isi"]])
cetak(db.daftar("demo.sqlite3", "lokal"))
db.transaksi("demo.sqlite3", "lokal", [["kunci", kosong]])
~~~

- Skema versi 1 untuk penyimpanan teks. Pemilik dan kunci 1–128 byte, nilai hingga 16 KiB. Maksimal 100 perubahan per transaksi dan 256 kunci per pemilik. Gunakan teks untuk ID besar. Tidak menerima SQL mentah.
- Pemilik adalah namespace yang dipilih program, **bukan autentikasi**. Contoh Catatan satu pengguna menyimpan seluruh daftar sebagai satu nilai. Jika penulisan gagal, state sebelumnya tetap aktif. Sesudah timeout periksa isi sebelum mengulang.
- Operasi sinkron menahan VM saat berkas dibuka. Batas tunggu kunci 750 ms dan tenggat operasi asinkron 5 detik; bukan jaminan pembatalan commit yang sudah berjalan. Belum untuk penggunaan multi-server.
- Hentikan proses sebelum mengganti berkas. Gunakan backup SQLite ke berkas terpisah. Tes tools/qa/sqlite_catatan.py memeriksa migrasi awal, rollback, isolasi namespace, CRUD setelah restart dan pemulihan salinan dengan data sementara.

## API lokal dengan akun terpisah

Gunakan CLI hasil build fitur SQLite. Mode ini tidak menyediakan login browser:
UI demo anonim dinonaktifkan dan hanya API yang dipasang. Contoh PowerShell
membuat dua token acak yang berbeda tanpa menuliskannya ke berkas atau URL:

~~~powershell
$users = @{
    alice = (python -c "import secrets; print(secrets.token_hex(32))")
    bob = (python -c "import secrets; print(secrets.token_hex(32))")
}
$env:EVN_CATATAN_USERS = $users | ConvertTo-Json -Compress
target/debug/evernight.exe run examples/web/fullstack_app/server.eve -- --multi
~~~

Konfigurasi adalah kamus JSON nama pengguna ke token. Nama 1–30 karakter
ASCII kecil, digit, garis bawah atau tanda hubung. Tiap token harus unik dan
berupa 64 digit heksadesimal kecil. Sediakan token ke klien masing-masing
melalui penyimpanan rahasia. Setiap GET/POST `/api/catatan` dan PUT/DELETE
`/api/catatan/:id` memerlukan header `Authorization: Bearer <token>`.
Token tidak valid menghasilkan 401. ID hanya dicari dalam akun pemanggil;
ID yang tidak ada di sana menghasilkan 404 meski akun lain memilikinya.

`--multi` mengaktifkan SQLite dan menolak startup tanpa konfigurasi yang
valid. `EVN_CATATAN_USERS` yang tidak kosong juga mengaktifkan mode ini.
Sesudah pengujian, hapus variabel dari sesi dengan
`Remove-Item Env:EVN_CATATAN_USERS`. Untuk mengganti token, ganti nilai
konfigurasi dan mulai ulang server. Nama yang sama membuka data lama; jangan
daur ulang nama untuk orang lain. Data demo `lokal` tetap terpisah.

Batas: hanya satu proses di loopback, semua akun dimuat di awal. Bukan
sistem identitas produksi: belum ada masa berlaku, TLS, manajemen sesi,
atau pembatasan laju per akun. Jangan masukkan token ke kode, log, atau
berkas statis. Verifikasi dengan `python -B tools/qa/sqlite_catatan.py target/debug/evernight.exe`.
