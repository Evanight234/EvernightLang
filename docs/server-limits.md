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
