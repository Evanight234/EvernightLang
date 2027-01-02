# Soak server dan rollback ZIP

Jalankan dari akar repo, dengan Python 3 dan psutil. Pilih biner release lokal
yang tidak sedang dibangun ulang. Beban hanya ke server anak di loopback dengan
port dinamis. Folder Catatan dan aset disalin ke direktori sementara.

~~~powershell
python -B tools/qa/soak.py target/release/evernight.exe smoke.jsonl --warmup 2 --duration 10 --clients 4 --interval 2 --cooldown 2
python -B tools/qa/soak.py target/release/evernight.exe kandidat.jsonl --transport keep-alive
~~~

Perintah kedua berjalan sekitar 8 jam 11 menit: pemanasan 600 detik, 28.800
detik beban 32 klien membaca JSON 1 KiB secara bersamaan, lalu 60 detik idle.
Pengukuran 5 detik sekali. Setiap sampel JSONL mencatat RSS, private bytes
jika tersedia, handle/FD, jumlah respons dan latensi kumulatif per fase;
angka cooldown mempertahankan hitungan beban. Berkas baru wajib dipakai.
Latensi dalam milidetik dibulatkan ke atas termasuk koneksi dan validasi JSON.
Jika tidak ada baris end, pengujian belum lengkap. full_profile hanya menyatakan
konfigurasi, bukan hasil lulus. Periksa exit code dan daftar problems.

Watchdog sampel membatasi memori server anak 384 MiB dan 512 handle/FD.
Berhenti pula jika tidak ada respons sukses pada interval setelah 10 detik.
Galat mulai 0,1% dan p95 mulai 100 ms pada 32 klien memblokir kelulusan.
Di atas satu jam, tren linear private bytes di atas 1 MiB/jam atau metrik
private tidak tersedia perlu ditinjau. Ini bukan pembuktian bebas kebocoran
dan bukan uji endurance CRUD, model ML atau instalasi GUI.

## Pemulihan paket portabel Windows

Gunakan hanya ZIP tepercaya. Tiap ZIP memerlukan SHA256SUMS.txt tepercaya di
folder yang sama, dengan satu baris berisi SHA-256 dan nama ZIP. Contoh:

~~~powershell
python -B tools/qa/rollback_zip.py ../../outputs/v0.5.2/evernight-0.5.2-windows-x64.zip ../../outputs/catatan-pintar/Evernight-dac0fea-preview-win64.zip
~~~

Skrip mengekstrak dua paket ke direktori sementara, memeriksa versi dan hasil
skrip pengguna, mengganti folder aktif dengan kandidat dan memulihkan versi
lama. Hash semua berkas lama serta sumber pengguna harus sama persis.
Kesamaan teks versi tidak berarti kedua biner identik. Ini tidak menjalankan
Setup.exe dan tidak menguji integrasi PATH, VSIX atau migrasi database.

## Verifikasi durasi kontinu

Jalankan python -B tools/qa/soak_report.py kandidat.jsonl pada log aktif
atau selesai. Kode keluar 0 hanya untuk profil penuh yang lulus. Status
incomplete berarti belum ada end; cek proses penulis untuk membedakan proses
aktif dari proses yang terhenti. Status failed berarti ada exit; review
berarti ada masalah atau profil pendek. Untuk log lama gunakan pemeriksaan
ini walau problems kosong. Jalankan python -B tools/qa/test_soak_report.py
untuk menguji pemeriksa.

Jeda lebih dari tiga interval (15 detik pada profil penuh) membuat hasil
tidak memenuhi syarat. observed_s menjumlahkan selang yang terpantau dengan
kemajuan respons; longest_s adalah rentang terpanjang tanpa putus. Jangan
menyambung dua sesi untuk memenuhi delapan jam. Tren memakai waktu berlalu,
termasuk jeda, sehingga tidak andal bila ada gap. Median 60 sampel pertama
dan terakhir hanya indikator, bukan bukti bebas kebocoran. Periksa juga
handle dan private bytes saat cooldown. Uji ulang dengan daya stabil tanpa
mode tidur, simpan hash biner dan gunakan nama log baru.

Pada Windows dan Linux, listener mencoba kembali kegagalan sementara akibat
keterbatasan deskriptor atau buffer socket hingga delapan kali (total jeda
395 ms). Kegagalan permanen tetap dikembalikan. Ini bukan perbaikan untuk
komputer tidur dan tidak memperpanjang deadline permintaan.

## Profil koneksi

Profil keep-alive meminta penggunaan ulang TCP secara eksplisit. JSONL
mencantumkan connections.new (upaya koneksi baru) dan connections.reused
(permintaan melalui socket yang sudah ada). Setiap kegagalan tetap dihitung,
tanpa mengulangi permintaan. Kode socket 10055 selama beban memblokir
kelulusan terlepas dari persentase. Prefiks connect/send/headers/body
menandai tahap gagal. Bandingkan hanya hasil dengan profil transport sama.

Profil close tetap default untuk kompatibilitas dan pengujian koneksi baru.
Gunakan terpisah: koneksi per permintaan dapat menumpuk TIME_WAIT dan
menghabiskan sumber daya jaringan lokal. Jangan menafsirkan TIME_WAIT
sebagai RAM yang ditahan oleh VM.

Semua thread penguji dilepas sesudah pengajuan pekerjaan terakhir. Sebelum
mengirim GET, penguji mengganti koneksi berumur >= 100 ms sejak awal
permintaan sebelumnya atau yang telah menerima tanda penutupan. Penghitung
retired_before_send adalah bagian dari new, bukan respons atau percobaan
ulang. Lima contoh galat per fase mencatat tahap, umur, dan durasi. Galat
setelah pengiriman tetap dihitung tanpa retry.

Pemeriksaan dilakukan saat header GET sudah dirakit, sebelum penulisan pertama. send_age_ms mencatat usia koneksi dari awal permintaan sebelumnya saat pemeriksaan. Tidak ada retry sesudah pengiriman. Bandingkan penghitung koneksi dan latensi dengan kebijakan umur yang sama.

## Windows: sesi tanpa jeda

Dari direktori proyek di PowerShell, sambungkan daya dan biarkan tutup laptop terbuka.
Gunakan direktori keluaran baru untuk setiap peluncuran. Jangan ganti biner saat tes.

    $exe = (Resolve-Path .\target\release\evernight.exe).Path
    $hash = (Get-FileHash $exe).Hash.ToLowerInvariant()
    python -B tools/qa/soak_windows.py $exe $hash ..\soak-run-01

Supervisor meminta ES_SYSTEM_REQUIRED tanpa menahan layar atau mengubah power plan.
Jika sistem tidur lebih dari satu detik atau baterai tanpa AC turun ke 25%,
sesi ditandai terputus dan sesi baru dimulai dari awal (maksimal tiga upaya).
Tidak ada penyambungan durasi atau pengulangan permintaan yang gagal.
Sleep eksplisit, shutdown, logout, dan penutupan proses tetap bisa menghentikan uji.
Periksa status.json, waktu pembaruan dan PID; hanya status pass yang lulus.
