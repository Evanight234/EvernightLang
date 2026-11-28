---
judul: "Fungsi, Parameter, dan Kembali"
grup: "Panduan"
urutan: 3
---

# Fungsi, Parameter, dan Kembali

Halaman ini menjelaskan cara mendeklarasikan fungsi dengan `fungsi`, meneruskan nilai lewat parameter, mengembalikan nilai dengan `kembali`, serta memakai fungsi sebagai nilai (lambda/closure).

## Deklarasi fungsi

```eve
fungsi nama_fungsi(a, b) {
    kembali a + b
}
```

- Kata kunci `fungsi` (bukan `fn`/`def`).
- Nama fungsi disarankan `snake_case` (aturan linter `WKHURUF`).
- Daftar parameter dipisah koma; tanpa parameter tetap ditulis `()`.
- Badan wajib memakai `{ ... }`.

## Mengembalikan nilai

```eve
fungsi tambah(a, b) {
    kembali a + b
}
```

- `kembali` adalah kata kunci pengembalian nilai (bukan `return`).
- Fungsi **tanpa `kembali`** akan mengembalikan `kosong`.
- `kembali` tanpa nilai (di dalam `{ }` terakhir) juga menghasilkan `kosong`.
- Kode setelah `kembali` tidak akan pernah jalan → peringatan `PERINGATAN [WKREACH]`.

## Parameter

```eve
fungsi sapa(nama, salam = "Halo") {
    kembali salam + ", " + nama + "!"
}
cetak(sapa("Budi"))                  # Halo, Budi!
cetak(sapa("Ani", "Selamat malam"))  # Selamat malam, Ani!
```

- Nilai bawaan (*default parameter*) dievaluasi penuh di akhir daftar parameter: argumen opsional boleh dilewati (`sapa("Budi")`), ekspresi default dievaluasi **ulang setiap kali fungsi dipanggil** (aman memakai `[]` atau memanggil parameter sebelumnya), dan argumen `kosong` yang dikirim eksplisit tetap dipertahankan.
- Parameter wajib tidak boleh diletakkan setelah parameter default (`BAHAYA [SYNTAX]`), begitu juga nama parameter duplikat.
- Jumlah argumen di luar rentang arity minimum–maksimum → `BAHAYA [FUNGSI]`.

## Rekursi

```eve
fungsi faktorial(n) {
    jika n <= 1 {
        kembali 1
    } lainnya {
        kembali n * faktorial(n - 1)
    }
}
```

## Fungsi sebagai nilai

Fungsi adalah nilai biasa: bisa disimpan di variabel, dimasukkan ke daftar, dan dikirim sebagai argumen (*first-class function*).

```eve
variabel kali_dua = fungsi(x) { kembali x * 2 }   # fungsi anonim / lambda
cetak(kali_dua(21))                                # 42
cetak(peta([1, 2, 3], kali_dua))                   # [2, 4, 6]
```

Fungsi tingkat tinggi yang tersedia: `peta`, `saring`, `lipat`, `setiap` (lihat [Panduan Percabangan](04-percabangan.md) dan STDLIB).

## Fungsi bersarang (closure)

```eve
fungsi buat_penghitung(awal = 0) {
    variabel hitungan = awal
    kembali fungsi(langkah = 1) {
        hitungan += langkah
        kembali hitungan
    }
}
variabel hitung = buat_penghitung(10)
cetak(hitung(), ", ", hitung(5))   # 11, 16
```

Sejak **v0.3.0**, EvernightLanguage mendukung **closure leksikal sejati**: fungsi dalam maupun lambda dapat menangkap dan mengubah variabel lokal (*upvalue*) milik fungsi pembungkus bertingkat, berbagi state mutable antar-closure, mendukung rekursi fungsi bersarang bernama, serta mengikat variabel loop `untuk` secara terpisah **per iterasi**.

## Contoh program lengkap

Simpan sebagai `fungsi.eve`, lalu jalankan: `evernight fungsi.eve`

```eve
# 03 - Fungsi, parameter default, dan closure

# Fungsi bernama dengan deklarasi 'fungsi'
fungsi tambah(a, b) {
    kembali a + b
}
cetak("tambah(4, 6) = ", tambah(4, 6))

# Parameter default: argumen opsional dievaluasi ulang tiap pemanggilan
fungsi sapa(nama, salam = "Halo") {
    kembali salam + ", " + nama + "!"
}
cetak(sapa("Budi"))
cetak(sapa("Ani", "Selamat malam"))

# Rekursi
fungsi faktorial(n) {
    jika n <= 1 {
        kembali 1
    } lainnya {
        kembali n * faktorial(n - 1)
    }
}
cetak("faktorial(6) = ", faktorial(6))

# Fungsi anonim (lambda) disimpan ke variabel
variabel kali_dua = fungsi(x) { kembali x * 2 }
cetak("kali_dua(21) = ", kali_dua(21))

# Fungsi sebagai nilai (first-class): dikirim sebagai argumen
cetak("peta: ", peta([1, 2, 3], kali_dua))
cetak("saring: ", saring([1, 2, 3, 4], fungsi(x) { kembali x % 2 == 0 }))
cetak("lipat: ", lipat([1, 2, 3, 4], 0, fungsi(acc, x) { kembali acc + x }))

# Fungsi tanpa 'kembali' mengembalikan kosong
fungsi sapa_langsung(nama) {
    cetak("Langsung: ", nama)
}
variabel hasil_kosong = sapa_langsung("Dunia")
cetak("Hasil fungsi tanpa kembali: ", hasil_kosong)

# Closure sejati: menangkap & mengingat variabel lokal fungsi pembungkus
fungsi buat_penghitung(awal = 0) {
    variabel hitungan = awal
    kembali fungsi(langkah = 1) {
        hitungan += langkah
        kembali hitungan
    }
}
variabel hitung = buat_penghitung(10)
cetak("closure: ", hitung(), ", ", hitung(5), ", ", hitung())
```

Output:

```text
tambah(4, 6) = 10
Halo, Budi!
Selamat malam, Ani!
faktorial(6) = 720
kali_dua(21) = 42
peta: [2, 4, 6]
saring: [2, 4]
lipat: 10
Langsung: Dunia
Hasil fungsi tanpa kembali: kosong
closure: 11, 16, 17
```

## Kesalahan umum

- **Jumlah argumen tidak pas** → `BAHAYA [FUNGSI]: Fungsi 'x' butuh ... argumen, diberikan ...`.
- **Memanggil yang bukan fungsi** (misal `variabel x = 10` lalu `x()`) → `BAHAYA [FUNGSI]: '10' bukan fungsi`.
- **Parameter wajib setelah default / duplikat** → `BAHAYA [SYNTAX]` saat kompilasi.
- **Lupa `kembali`** → fungsi mengembalikan `kosong`, bukan error. Ini sering bikin hasil "kosong".
- **Fungsi kosong** `fungsi f() { }` → `PERINGATAN [WKFUNG]`.
