# Bundel pipeline numerik V1

~~~eve
impor "matra" sebagai mt
variabel p = mt.alur.PipaKerja([["skala",mt.pra.Standarisasi()],["model",mt.model.KNNKlasifikasi(1)]])
p.latih(mt.larik([[0,0],[1,1],[2,2]]),[0,1,1])
variabel s = mt.alur.ekspor(p)
variabel q = mt.alur.impor_bundel(s)
cetak(q.prediksi(mt.larik([[0,0]]))[0])
~~~

Hasil 0. Simpan string dengan tulis_file dan muat dengan baca_file. Pemulihan menghasilkan objek baru tanpa fit ulang. API Rust: PipaKerja::bundel dan PipaKerja::dari_bundel.

Format teks EVERNIGHT_PIPELINE_V1: jumlah tahap, lalu nama, jenis, lebar fitur dan parameter tiap tahap. Urutan kolom harus tetap sama. Transformer z-score atau minmax opsional diikuti tepat satu model regresi linear atau KNN euclidean terlatih. Maksimal 16 MiB UTF-8, 64 tahap, 256 byte per nama tanpa newline, 65536 kolom, sejuta baris KNN atau iterasi linear. Angka harus hingga. Data asing, jumlah salah dan versi lain ditolak; format ini bukan tanda tangan atau enkripsi.

KNN menyimpan contoh latih numerik dan label. Jangan publikasikan bundel dengan data sensitif. Tidak memuat callback, pengode label, pohon, neural network, atau pipeline arbitrer. Format bobot jaringan lama tetap terpisah.
