# SQLite eksperimen: Catatan lokal

Modul ini opsional, tidak tersedia dalam biner 0.5.2 yang dipublikasikan.
Jalankan dari akar cabang pengembangan dengan satu proses server saja:

~~~sh
cargo build --locked -p evernight_cli --features sqlite
target/debug/evernight build web examples/web/fullstack_app
target/debug/evernight run examples/web/fullstack_app/server.eve -- --sqlite
~~~

Buka http://127.0.0.1:8080. Tanpa --sqlite aplikasi kembali ke mode sementara.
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
