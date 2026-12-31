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
