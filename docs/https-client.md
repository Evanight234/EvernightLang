# HTTPS keluar (fitur Cargo opsional)

Bangun CLI dengan cargo build --locked --release --bin evernight --features https.
API web.ambil_url dan metode klien lain tetap sama. Build tanpa fitur
menolak URL HTTPS sebelum DNS. Fitur ini tidak mengubah listener HTTP.

Koneksi memakai native-tls dengan TLS minimum 1.2 dan pemeriksaan rantai
sertifikat serta identitas host bawaan platform. Linux memerlukan OpenSSL
dan CA tepercaya. Windows memakai Schannel. Tidak ada opsi lewati verifikasi.
Timeout berlaku per operasi I/O, bukan batas waktu total termasuk DNS.

Alihan relatif mempertahankan HTTPS. Alihan ke HTTP dari HTTPS ditolak.
Untuk alihan lintas origin (perubahan skema, host atau port), header khusus
pemanggil tidak diteruskan dan isi permintaan tidak dikirim ulang. Nonaktifkan
ikuti_alihan untuk aplikasi yang perlu memeriksa setiap tujuan sendiri.

Uji Linux: python3 -B tools/qa/https_client.py target/release/evernight.
Uji menggunakan sertifikat sementara yang dipercaya hanya oleh proses anak.
Skenario: alihan relatif berhasil, sertifikat tidak tepercaya ditolak, IP tidak
sesuai ditolak, dan penurunan HTTPS ke HTTP ditolak.
