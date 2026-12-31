# EvernightLanguage

<p align="center">
  <img src="https://res.cloudinary.com/dxdon9nfs/image/upload/v1780918590/wallpaperflare.com_wallpaper_4_zj37lq.jpg" alt="Portfolio Banner" width="100%" style="border-radius: 15px; box-shadow: 0 10px 30px rgba(224, 20, 60, 0.3); border: 2px solid #e0143c;" />
</p>

Bahasa pemrograman baru dengan sintaksis Bahasa Indonesia: *se-mudah Python, se-cepat C++, se-multifungsi JavaScript.*

```evernight
fungsi utama() {
    cetak("Halo Dunia dari EvernightLanguage!")
}
```

**Versi Aktif: v0.5.2**

**Matra:** hitung ulang hasil [validasi silang](docs/validasi-silang.md) dari v0.5.1. Skor lama dari fungsi ini tidak dihitung dari data.

[Catatan rilis](version/catatan-0.5.2.txt) · [Panduan instalasi](docs/instalasi.md) · [SHA-256](paket/SHA256SUMS.txt)

Untuk pengembangan dari USB, jalankan PowerShell: `.\dev-local.ps1 test --workspace --locked`. Cache build disimpan di komputer.

- **Ekosistem**: Compiler bytecode v3 + VM + isolasi modul `GlobalEnv` (inti bahasa dalam Rust).
- **Inti Bahasa (Paket A)**: Slicing `a[awal:akhir:langkah]`, parameter default per pemanggilan, *shallow immutability* konstanta `tetap`, impor selektif dua gaya + alias `sebagai`, logika *short-circuit* boolean murni, dan *closure* leksikal sejati (capture per iterasi loop `untuk`).
- **Pustaka Data Science & ML**: Pustaka `Matra` (`matra.larik`, `matra.tabel`, `matra.grafik`, `matra.model`, `matra.syaraf`, `matra.pelatih`).
- **Web**: backend HTTP dan kompilasi frontend HTML + Evernight ke JavaScript.
- **Web Notebook**: **March** (`evernight march`) interaktif dengan format `.emlbn` dan antarmuka web modern Colab Dark Mode.
- **Tooling**: REPL interaktif, Language Server (`evernight-lsp`), linter, formatter, package manager, GUI installer, ekstensi VS Code.

## Lisensi

Proyek EvernightLanguage dilisensikan di bawah **GNU Affero General Public License v3.0 (AGPL-3.0)** dengan **Evernight Runtime Library Exception**.

Hak cipta (C) 2026 **Satriyo**.

> **Evernight Runtime Library Exception:** Kode program, skrip (`.eve`), notebook (`.emlbn`), dan model dataset yang dibuat oleh pengguna menggunakan EvernightLanguage adalah karya independen milik pembuatnya dan **TIDAK** terinfeksi oleh ketentuan copyleft AGPLv3. Pengguna bebas melisensikan atau mendistribusikan kode ciptaannya sendiri secara komersial maupun tertutup.
