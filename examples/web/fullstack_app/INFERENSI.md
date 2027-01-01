# Prediksi Catatan

Jalankan dari direktori contoh:

    evernight latih.eve
    evernight inferensi.eve -- --uji
    evernight inferensi.eve -- --uji-semua

Mode pertama menguji masukan (1, 0); mode kedua menghasilkan sembilan objek
JSON dalam satu daftar, berurutan (0, 0), (0, 1), ..., (2, 2).
Tanpa opsi, layanan mendengarkan di 127.0.0.1:8081, terpisah dari CRUD
di 127.0.0.1:8080. Hanya hitungan dua fitur yang dikirim, bukan teks catatan.

Tombol Saran lokal menerima label Tugas atau Referensi dari catatan-knn-1
dengan dua nilai fitur yang sama persis dengan permintaan. Versi yang lain,
label di luar kontrak, hasil untuk fitur berbeda, dan kegagalan jaringan
menampilkan Saran tidak tersedia. Pengguna tetap dapat menghapus catatan.
Saat model berganti versi, sesuaikan kontrak klien dan tes bersama layanan.

Dari akar repositori, python -B tools/qa/catatan.py <path-biner> menguji
CLI, HTTP dan browser dalam direktori sementara. Diperlukan Playwright
dengan Chromium dan Firefox. Tes menyandingkan seluruh kombinasi fitur antara
CLI dan HTTP, memeriksa empat input tidak sah, lalu menyimulasikan empat
ketidakcocokan respons HTTP 200 dan layanan mati di browser.
