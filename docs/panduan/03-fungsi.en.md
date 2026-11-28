---
judul: "Functions, Parameters, and Return"
grup: "Panduan"
urutan: 3
---

# Functions, Parameters, and Return

This page explains how to declare functions with `fungsi`, pass values through
parameters, return values with `kembali`, and use functions as values
(lambda/closure).

## Function declaration

```eve
fungsi nama_fungsi(a, b) {
    kembali a + b
}
```

- The keyword `fungsi` (not `fn`/`def`).
- Function names should use `snake_case` (linter rule `WKHURUF`).
- The parameter list is comma-separated; with no parameters still write `()`.
- The body must use `{ ... }`.

## Returning a value

```eve
fungsi tambah(a, b) {
    kembali a + b
}
```

- `kembali` is the keyword for returning a value (not `return`).
- A function **without `kembali`** returns `kosong`.
- `kembali` without a value (in the last `{ }`) also produces `kosong`.
- Code after `kembali` never runs → warning `PERINGATAN [WKREACH]`.

## Parameters

```eve
fungsi sapa(nama, salam = "Halo") {
    kembali salam + ", " + nama + "!"
}
cetak(sapa("Budi"))                  # Halo, Budi!
cetak(sapa("Ani", "Selamat malam"))  # Selamat malam, Ani!
```

- Default parameter values go at the end of the parameter list and are fully
  evaluated **per call**: optional arguments may be omitted (`sapa("Budi")`),
  default expressions evaluate fresh on every invocation (safe for `[]` or
  referencing earlier parameters), and explicit `kosong` values are preserved.
- Placing a required parameter after a default parameter or declaring duplicate
  parameter names raises `BAHAYA [SYNTAX]`.
- Providing an argument count outside the `[min, max]` arity range raises
  `BAHAYA [FUNGSI]`.

## Recursion

```eve
fungsi faktorial(n) {
    jika n <= 1 {
        kembali 1
    } lainnya {
        kembali n * faktorial(n - 1)
    }
}
```

## Functions as values

Functions are ordinary values: they can be stored in a variable, put into a
list, and passed as arguments (*first-class functions*).

```eve
variabel kali_dua = fungsi(x) { kembali x * 2 }   # fungsi anonim / lambda
cetak(kali_dua(21))                                # 42
cetak(peta([1, 2, 3], kali_dua))                   # [2, 4, 6]
```

Higher-order functions available: `peta`, `saring`, `lipat`, `setiap` (see the
[Branching Guide](04-percabangan.md) and STDLIB).

## Nested functions (closure)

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

Since **v0.3.0**, EvernightLanguage supports **true lexical closures**: nested
functions and lambdas capture and mutate local variables (*upvalues*) from
multi-level enclosing functions, share mutable state across sibling closures,
support named nested recursion, and bind `untuk` loop variables **per iteration**.

## Full program example

Save it as `fungsi.eve`, then run: `evernight fungsi.eve`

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

## Common mistakes

- **Argument count mismatch** →
  `BAHAYA [FUNGSI]: Fungsi 'x' butuh ... argumen, diberikan ...`.
- **Calling something that is not a function** (e.g. `variabel x = 10` then `x()`)
  → `BAHAYA [FUNGSI]: '10' bukan fungsi`.
- **Required parameter after a default / duplicate parameter name** →
  compile-time `BAHAYA [SYNTAX]`.
- **Forgetting `kembali`** → the function returns `kosong`, not an error. This
  is a common cause of "empty" results.
- **Empty function** `fungsi f() { }` → `PERINGATAN [WKFUNG]`.
