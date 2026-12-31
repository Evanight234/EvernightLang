# Siklus hidup antarmuka Evernight

## Lepas dan pindah elemen

Gunakan metode pembungkus DOM Evernight untuk mengelola umur komponen.
`hapus()` dan `ganti_dengan(elemen_baru)` menghentikan binding, handler
`saat` dan permintaan milik simpul lama serta anak-anaknya. `kosongkan()`,
`teks(nilai)` dan `html(nilai)` hanya melepaskan turunan yang diganti.
Untuk memindahkan elemen aktif, langsung gunakan `tujuan.pasang(elemen)`;
jangan hapus lebih dahulu. Penghapusan lewat DOM mentah (`.asli`) tidak
menjalankan pembersihan Evernight.

`ikat_teks`, `ikat_atribut`, `ikat_daftar` dan `tampilkan_jika` mengembalikan
fungsi penghenti yang tetap boleh dipanggil manual berkali-kali. Untuk
`dom.efek` dan `sinyal.langganan` mandiri, simpan dan panggil fungsi
penghentinya sendiri. Untuk sinyal turunan `dom.hitung`, panggil
`turunan.henti()` hanya bila semua pemakainya sudah selesai; nilai terakhir
tetap dapat dibaca. `sinyal.jumlah_pelanggan()` menghitung pelanggan langsung.

## Pencarian yang saling mendahului

~~~eve
impor "dom"
variabel hasil = dom.buat("p", {"aria-live":"polite"})
dom.akar().pasang(hasil)
fungsi cari(url) {
    kembali dom.ambil_api(url, {
        "pemilik": hasil,
        "kunci_terbaru": "cari"
    }).lalu(fungsi(res) { hasil.teks(res.isi) })
}
variabel pertama = cari("/cari?q=a")
variabel kedua = cari("/cari?q=ab")
~~~

Permintaan kedua membatalkan yang pertama dengan kunci dan pemilik sama.
Kunci tanpa pemilik berlaku di seluruh halaman. Tanpa kunci, permintaan
independen. Pemilik bersifat opsional. `kedua.batal()` menghentikan
pengiriman callback sukses maupun gagal; `hasil.hapus()` juga membatalkan
permintaan miliknya. Transport memakai AbortController bila tersedia; jika
tidak, respons diabaikan. Pembatalan bukan rollback perubahan pada server.
Gunakan fitur ini untuk pembacaan, bukan transaksi yang wajib selesai.

## Form dan navigasi

Berikan label yang dapat dibaca, gunakan `aria-live` pada hasil,
`e.cegah_bawaan()` pada kirim dan `kotak.fokus()` untuk memulihkan fokus.
Render daftar membangun ulang anak-anak; simpan input aktif di luar
wadah daftar. `dom.rute` mengganti tabel rute tanpa menambah listener
berulang. Perubahan hash dari `navigasi` tidak memicu render kedua.

## Uji

`cargo test --locked -p evernight_web --test test_frontend_runtime dom_siklus`
menjalankan 1.000 siklus pasang/lepas, urutan respons terbalik, pembatalan,
form dan simulasi navigasi kembali. Ini pengujian Node dengan DOM tiruan,
bukan bukti browser nyata atau audit aksesibilitas lengkap.
