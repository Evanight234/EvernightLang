# Validasi silang Matra sejak 0.5.2

**Migrasi:** ulangi pengukuran dan perbarui laporan yang mengandalkan skor statis dari
validasi_silang atau cross_val_score versi 0.5.1. Ini tidak menyatakan bahwa semua metrik lama salah.

~~~eve
impor "matra" sebagai mt
variabel X = mt.larik([[0],[1],[2],[3],[4],[5]])
variabel m = mt.model.knn(1, "euclidean")
variabel cv = mt.latih.KFold(3, salah, 17)
cetak(cv)
cetak(mt.latih.validasi_silang(m, X, [0,0,0,0,0,0], cv, "akurasi"))
cetak(mt.latih.cross_val_score(m, X, [0,1,0,1,0,1], 2, "akurasi"))
~~~

Dua daftar skor di atas adalah [1, 1, 1] dan [1/3, 1/3] (ditampilkan desimal).
Gunakan mt.validasi_silang, mt.latih.validasi_silang atau mt.latih.cross_val_score
dengan argumen posisi (model, X, y, cv, metrik). X matriks numerik, y daftar
atau larik [n] atau [n,1]. Kelas berupa bilangan bulat aman. KMeans tidak didukung.

- cv: angka 2 sampai n (default 5), mt.KLipat, mt.latih.KLipat atau mt.latih.KFold.
  Konstruktor memakai (k, acak, seed), default (5, salah, 42). Seed berpengaruh bila acak benar.
- mt.latih.LipatanBerlapis memakai argumen sama, khusus klasifikasi, minimal k baris per kelas.
- Klasifikasi: akurasi (default), presisi, recall, f1. Regresi: mse (default),
  mae, rmse, r2 (minimal dua sampel uji per lipatan). Galat tidak dinegasikan.
- Masukkan transformer ke PipaKerja sebelum model, bukan menyesuaikannya ke seluruh X.
  Setiap lipatan melatih salinan dengan baris latih saja. Data urut waktu atau kelompok
  memerlukan pemisahan tersendiri; KFold biasa tidak menjamin pemisahan kelompok.

## Perubahan cabang pengembangan setelah 0.5.2

- Presisi, recall, dan F1 tanpa kelas target memakai rata-rata makro atas gabungan kelas aktual dan prediksi. F1 makro adalah rata-rata F1 tiap kelas, bukan F1 dari dua rata-rata. Contoh: untuk label [0,0,1] dan prediksi [0,0,0], F1 makro = (0,8 + 0)/2 = 0,4.
- Jika seluruh target konstan, R² bernilai 1 untuk prediksi sempurna, 0 untuk prediksi lainnya.
- Pemisahan berlapis dengan seed tetap mengunjungi kelas dalam urutan deterministik. Pembagian data dari versi lama bisa berbeda; simpan indeks latih dan uji untuk mereproduksi eksperimen.
- KLipat::split pada API Rust mengembalikan daftar kosong bila k di luar 2..=n; API validasi silang Evernight mengembalikan galat.
- Loss memerlukan bentuk yang sama, kecuali vektor [n] dan kolom [n,1] yang setara. Input kosong dan nilai tidak hingga ditolak.

### Kontrol kebocoran data

Untuk X = [[0,3],[1,100],[0,0],[2,2]], y = [1,1,0,1], KNN satu tetangga dan dua lipatan tanpa pengacakan, standardisasi per lipatan menghasilkan [1, 0.5]. Jika semua X dipakai untuk menghitung skala sebelum pemisahan, hasilnya [0.5, 0.5]. Pada lipatan pertama, data latih memiliki simpangan baku 1 di kedua sumbu. Titik (0,3) berjarak kuadrat 9 dan 5 dari titik latih. Memasukkan pencilan (1,100) saat menentukan skala akan membalik urutan jarak itu. Nilai lebih tinggi atau lebih rendah tidak cukup untuk mendeteksi kebocoran tanpa pembanding.

Uji ulang: cargo test --locked -p evernight_vm --test test_matra_latih --test test_matra_numerik. Gradien MSE, BCE dan cross-entropy dibandingkan terhadap beda tengah (langkah 1e-6, toleransi absolut 1e-7) pada titik interior, bukan titik batas penjepitan probabilitas.
