---
judul: "Web Full-Stack (HTML + EvernightLanguage)"
grup: "Memulai"
urutan: 5
---

# Web Full-Stack (HTML + EvernightLanguage)

## Apa itu Ekosistem Web EvernightLanguage?

EvernightLanguage menghadirkan pengembangan web **full-stack** lengkap berbahasa Indonesia — mulai dari **backend server HTTP/1.1** berbasis Rust VM hingga **frontend browser** tanpa menulis JavaScript maupun CSS mentah.

- **Backend (`impor "web"` & `impor "json"`)**: Server REST API, routing parametrik, middleware bawang *re-entrant*, SSR HTML template XSS-safe, berkas statis bersandbox, dan HTTP client.
- **Frontend (`"HTML + EvernightLanguage"`)**: Sisipkan `<script type="text/evernight">` dan `<style type="text/evernight">` langsung di dalam HTML (atau berkas `.eve` terpisah) untuk memanipulasi DOM reaktif (`dom`), styling UI responsif (`gaya`), dan membuat objek + animasi 60 FPS (`kanvas` & `animasi`).
- **Tooling Terpadu (`evernight web`)**: Buat proyek (`buat`), server pengembangan + SSE Live Reload (`dev`), bundel produksi statis (`bangun`), dan transpilasi berkas tunggal (`kompilasi`).

## Backend Web Server (`impor "web"`)

Gunakan `web.aplikasi()` untuk membangun server API maupun penyaji berkas statis yang berjalan di atas pool thread Rust + Actor VM:

```eve
impor "web"
impor "json"

variabel app = web.aplikasi()
app.gunakan(web.cors())

app.dapatkan("/api/salam/:nama", fungsi(req, res) {
    variabel siapa = req.param.nama
    kembali res.status(200).json({
        "ok": benar,
        "pesan": f"Halo {siapa} dari server EvernightLanguage!"
    })
})

app.jalankan({ "port": 8080 })
```

Setiap rute dapat diuji secara otomatis tanpa membuka soket melalui `app.simulasikan("GET", "/api/salam/Budi")`.

## Frontend Reaktif (`dom` & `gaya`)

Di dalam HTML, tag `<style type="text/evernight">` dan `<script type="text/evernight">` dikompilasi oleh `evernight web` menjadi kode browser siap jalan lengkap dengan sinyal reaktif *glitch-free* dan pemetaan CSS berbahasa Indonesia:

```html
<!doctype html>
<html lang="id">
<head>
  <meta charset="utf-8" />
  <title>Aplikasi Evernight</title>
  <style type="text/evernight">
    impor "gaya"
    gaya.tema({ "latar": "#0B1120", "aksen": "#7F77DD", "teks": "#F1F5F9" })
    gaya.aturan("body", { "latar": gaya.var("latar"), "warna": gaya.var("teks"), "bantalan": "24px" })
    gaya.kelas("tombol", {
        "latar": gaya.var("aksen"),
        "warna": "#FFFFFF",
        "bantalan": "10px",
        "radius_sudut": "10px",
        "saat_sorot": { "opasitas": 0.9 }
    })
  </style>
</head>
<body>
  <div id="akar"></div>
  <script type="text/evernight" src="./app.eve"></script>
</body>
</html>
```

Komponen UI reaktif di dalam `app.eve`:

```eve
impor "dom"

variabel hitung = dom.sinyal(0)
variabel label = dom.hitung(fungsi() { kembali f"Total klik: {hitung.ambil()}" })

variabel tombol = dom.buat("button", {
    "kelas": "tombol",
    "saat_klik": fungsi() {
        hitung.ubah(fungsi(v) { kembali v + 1 })
    }
}, "Tambah +1")

dom.pilih("#akar").pasang(
    dom.buat("main", dom.buat("h1", label), tombol)
)
```

## Kanvas 2D & Animasi (`kanvas` & `animasi`)

Bangun gim, grafik interaktif, atau visualisasi gerak 60 FPS langsung menggunakan modul `kanvas` (arah sudut, vektor maju, grup hierarkis, tabrakan, kamera, dan partikel) serta `animasi` (12 kurva easing & fisika pegas):

```eve
impor "kanvas"
impor "animasi"

variabel panggung = kanvas.buat({
    "kanvas": "#kanvas-studio",
    "lebar": 640,
    "tinggi": 380,
    "latar": "#0B1020"
})

variabel kapal = kanvas.persegi({ "x": 140, "y": 190, "lebar": 40, "tinggi": 24, "warna": "#38BDF8" })
variabel bintang = kanvas.bintang({ "x": 460, "y": 190, "sisi": 5, "radius": 24, "warna": "#F59E0B" })
panggung.tambah(bintang, kapal)

animasi.tween(bintang, { "sudut": 360 }, 4.0, { "ulang": "selamanya" })

panggung.jalan(fungsi(dt) {
    jika panggung.tombol_ditekan("panah_kiri") { kapal.putar(-160 * dt) }
    jika panggung.tombol_ditekan("panah_kanan") { kapal.putar(160 * dt) }
    jika panggung.tombol_ditekan("panah_atas") { kapal.gerak_maju(160 * dt) }
    kapal.pantul_tepi(640, 380, 0.85)
})
```

## Alur Kerja CLI (`evernight run web` & `evernight web`)

```powershell
# 1. Buat proyek baru (jenis: web | kanvas | fullstack | api)
evernight buat fullstack situsku

# 2. Jalankan langsung dengan auto-deteksi (Frontend SSE, Backend, atau Full-Stack)
evernight run web situsku

# 3. Atau bangun berkas produksi statis secara eksplisit ke dist/
evernight build web situsku
```

Perintah eksplisit `evernight web buat | dev | bangun | kompilasi` tetap tersedia untuk kendali terperinci. Pada proyek **full-stack**, menjalankan `evernight run web situsku` akan otomatis membangun folder `publik/` ke `dist/` lalu menyalakan backend `server.eve` (melayani API `/api/...` dan UI sekaligus).
