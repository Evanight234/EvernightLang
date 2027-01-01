# Batas server HTTP (cabang menuju 1.0)

Server menerima paling banyak 64 soket dalam antrean aplikasi di luar 8 pekerja.
Soket yang melampaui antrean ditutup tanpa respons. Ini bukan batas backlog OS.
Antrean menuju VM juga dibatasi 64; jika penuh atau ditutup, pekerja mencoba mengirim 503.

Contoh opsi: app.jalankan(8080, "127.0.0.1", {"batas_baca_ms":10000,"batas_respons_ms":30000}).
Keduanya bilangan bulat 1 sampai 86400000. Nilai contoh adalah default baru.

- Batas baca dihitung sejak accept, termasuk antrean, header dan body. Klien lambat menerima 408 bila soket masih dapat ditulis. Pembaca meninjau penghentian tiap 100 ms.
- Setelah parsing dimulai batas tunggu VM, termasuk waktu antre. Jika lewat, pekerja mencoba mengirim 504. Pekerjaan yang kedaluwarsa sebelum diambil VM dilewati dan tidak mengurangi maks_permintaan.
- Handler yang sudah mulai **tidak dihentikan paksa**. Efek samping masih mungkin terjadi setelah 504. Gunakan idempotensi untuk operasi tulis. VM tunggal tidak dapat menjalankan handler lain selama handler aktif memblokir; untuk batas keras gunakan isolasi proses.
- Pengiriman respons mendapat batas 10 detik terpisah. Saat shutdown, pembaca idle berhenti, pekerjaan yang belum diambil dibuang dan respons yang telah diproses mendapat kesempatan dikirim.

Uji: cargo test --locked -p evernight_vm --test test_web_backend

## Berkas statis

Untuk GET dan HEAD melalui app.statis tanpa middleware atau hanya web.cors(),
VM memeriksa rute lalu menyerahkan validasi jalur dan pembukaan berkas ke
pekerja HTTP. VM memeriksa kembali rute dan mount sesudah I/O, sebelum
middleware dijalankan. Kedua tahap berbagi deadline respons; operasi sistem
berkas yang sedang berlangsung tidak dapat dibatalkan di tengah jalan.
Pekerja HTTP mengirim maksimum panjang
awal dengan buffer 64 KiB. HEAD hanya mengirim header. Jika berkas dipotong
selama transfer, koneksi ditutup tanpa menambahkan respons kedua.

Middleware kustom dapat membaca dan mengganti isi, sehingga jalur tersebut,
simulasi, dan res.berkas tetap memakai buffer penuh. Jangan ubah berkas yang
sedang dikirim; terbitkan pembaruan dengan penggantian atomik.

Uji: python -B tools/qa/stream.py target/release/evernight
Bandingkan dua biner dengan tools/qa/banding_statis.py (psutil). Laporkan
p95 dan p99 pada 32 klien serta puncak memori tersampel, bukan batas mutlak.

## Profil beban tinggi

Aktifkan server-poll dengan cargo build --release --locked -p evernight_cli --features server-poll,sqlite.
Fitur ini menunggu kesiapan listener melalui mio alih-alih tidur tetap 5 ms saat idle.
Pengecekan shutdown saat menunggu dibatasi 50 ms. Mode tanpa fitur mempertahankan std.
Jika senyap salah, saat server berhenti normal, stderr merangkum koneksi diterima,
penolakan antrean aplikasi, dan permintaan yang diproses VM. Angka ini bukan seluruh backlog OS.

Uji pembanding: python -B tools/qa/load_local.py ACUAN KANDIDAT. Kompilasi penguji Rust
dilakukan sebelum pengukuran. Jangan bangun project bersamaan; gunakan beberapa putaran
dengan urutan bergantian. Setiap konfigurasi mengambil 512 sampel koneksi baru.

Uji campuran: 16 gelombang, masing-masing 32 GET JSON 1 KiB dan 32 GET
berkas 64 KiB. Setiap gelombang menunggu semua klien siap. Angka p95 dan
p99 dilaporkan terpisah per jenis respons. Untuk memeriksa variasi throughput
JSON, atur EVERNIGHT_QA_STEADY=1 pada proses penguji: hanya 32 dan 64 klien
JSON, masing-masing 8.192 permintaan, tanpa gelombang campuran. Uji tersebut
bukan pengganti soak 8 jam.

## Koneksi HTTP berulang

Klien dapat mengirim Connection: keep-alive untuk GET HTTP/1.1 berurutan
tanpa body. Server hanya menggunakan ulang koneksi untuk respons 200
buffered yang tidak menetapkan Connection sendiri. Berkas streaming, HEAD,
framing body, upgrade, dan byte tambahan saat membaca header tetap menutup
koneksi. Pipelining tidak didukung. Default tanpa permintaan eksplisit
adalah close.

Maksimum 256 permintaan per koneksi. Sesudah satu respons, socket kembali
ke antrean terbatas; batas tunggu awal permintaan berikutnya 250 ms
atau deadline baca bila lebih kecil. Antrean penuh, shutdown, atau idle
dapat menutup socket lebih awal. Uji: python -B tools/qa/session.py EXE.

Saat anggaran idle berakhir di antrean, pekerja memeriksa socket tanpa
menunggu. Jika data sudah tersedia, permintaan tetap dibaca dengan deadline
baca awal. Tanpa data socket ditutup. Klien sebaiknya tidak mengasumsikan
bahwa socket lama pasti masih terhubung.
