# Catatan Pintar: demo lokal dua proses

Jalankan perintah berikut dari folder examples/web/fullstack_app dengan CLI
cabang menuju-1.0 di PATH. Untuk paket pratinjau Windows gunakan .\evernight.exe
di folder ekstraksi. Jangan arahkan ke instalasi 0.5.2 lama.

~~~sh
evernight build web publik -o dist
evernight run latih.eve
evernight run inferensi.eve -- --uji
evernight run inferensi.eve
~~~

Di terminal kedua, dari folder yang sama:

~~~sh
evernight run server.eve -- --sqlite
~~~

Buka http://127.0.0.1:8080, simpan "Kirim laporan", pilih **Saran lokal**.
Contoh menampilkan Tugas, versi catatan-knn-1, aksi 1, referensi 0. Matikan
proses inferensi, ulangi klik, lalu hapus catatan. CRUD tetap berjalan tanpa ML.

- Fitur dihitung di browser hanya atas permintaan. Dua hitungan kata (0–2)
  dikirim ke 127.0.0.1:8081, bukan isi catatan. Akses langsung: /status
  dan /prediksi/1/0. Origin demo harus persis http://127.0.0.1:8080.
- Latih sekali sebelum menjalankan inferensi. prioritas.json menyimpan
  contoh numerik KNN, urutan fitur, label, k, dan versi, di luar dist.
  Muat ulang dengan memulai ulang proses. Jangan buat ulang sambil berjalan.
- Delapan contoh sintetis hanya untuk menguji integrasi. Tidak ada pelatihan
  dari catatan pribadi, estimasi akurasi lapangan, atau pengenalan bahasa umum.
  Format ini khusus demo KNN, bukan format universal pipeline Matra.
- Layanan ini tidak memiliki autentikasi multi-pengguna. Hanya untuk loopback.
