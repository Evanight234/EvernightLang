# S05: HTTPS masuk melalui Nginx

Profil [evernight.conf](../deploy/proxy/evernight.conf) untuk satu API HTTP biasa
pada host Linux khusus, IPv4, Nginx 1.19.4+ dengan modul SSL. Bukan konfigurasi
Vercel, WebSocket, atau TLS bawaan VM. Port 80 tidak dibuka.

1. Jalankan aplikasi dengan `app.jalankan(8080, "127.0.0.1")` pada host yang sama.
   Pastikan firewall menolak akses publik ke 8080. Gunakan endpoint GET /health
   yang mengembalikan 200 tanpa efek samping untuk pemeriksaan di bawah.
2. Arahkan DNS A ke host. Ganti api.example.org pada konfigurasi dengan nama
   domain sebenarnya. Pasang rantai sertifikat dan kunci sesuai lokasi konfigurasi.
   Batasi akses kunci ke proses induk Nginx. Jangan simpan kunci di repositori.
3. Sertakan berkas di dalam blok http Nginx, misalnya melalui conf.d/*.conf.
   Gunakan satu default_server untuk 443; jangan menimpa situs lain.
   Atur ssl_protocols TLSv1.2 TLSv1.3; di blok http dengan OpenSSL 1.1.1+.
4. Uji sebelum memuat ulang. Ulangi uji setelah pembaruan sertifikat.

```sh
curl -fsS http://127.0.0.1:8080/health
sudo nginx -t && sudo systemctl reload nginx
domain=api.example.org
curl -fsS --resolve "$domain:443:127.0.0.1" "https://$domain/health"
curl -fsS "https://$domain/health"
```

Jangan gunakan -k. Jika pengujian gagal, pulihkan konfigurasi sebelumnya,
validasi lalu muat ulang. Di mesin lain, akses langsung ke 8080 harus gagal.
Nginx menolak body di atas 1 MiB (413); sesuaikan dengan batas aplikasi.
Buffering dapat memakai disk. Pantau ruang sementara dan log. Timeout Nginx
untuk baca/tulis adalah batas antaroperasi, bukan tenggat total. Lihat
[batas server](server-limits.md). Respons 504 bukan bukti transaksi batal.

Profil ini mengasumsikan Nginx berhadapan langsung dengan klien. Gunakan hanya
header penerusan yang ditulis ulang di profil, dan hanya dari proxy tepercaya.
Autentikasi dan otorisasi tetap tanggung jawab aplikasi.

## Klien keluar

Klien bawaan di crates/evernight_vm/src/web/client.rs menggunakan TcpStream
dan menolak URL https://. Terminasi TLS masuk tidak mengubah perilaku itu.
Jangan menurunkan koneksi keluar ke HTTP publik. Implementasi HTTPS tersendiri
perlu memverifikasi rantai sertifikat dan nama host, menolak pengalihan dari
HTTPS ke HTTP, serta tidak meneruskan kredensial ke origin lain.

CI Linux menjalankan python3 -B tools/qa/proxy.py target/debug/evernight
dengan Nginx, OpenSSL dan curl. Port lokal dan sertifikat sekali pakai.
Uji ini memeriksa jalur masuk, penolakan nama yang salah dan rantai tidak
tepercaya oleh curl; bukan dukungan HTTPS pada klien bawaan Evernight.
