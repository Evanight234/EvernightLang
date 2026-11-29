---
judul: "Full-Stack Web (HTML + EvernightLanguage)"
grup: "Memulai"
urutan: 5
---

# Full-Stack Web (HTML + EvernightLanguage)

## What is the EvernightLanguage Web Ecosystem?

EvernightLanguage brings full Indonesian-first **full-stack web development** — from a pure Rust **HTTP/1.1 backend server** to a **browser frontend** without writing raw JavaScript or CSS.

- **Backend (`impor "web"` & `impor "json"`)**: REST API server, parameterized routing, re-entrant onion middleware, XSS-safe SSR HTML templates, sandboxed static files, and an HTTP client.
- **Frontend (`"HTML + EvernightLanguage"`)**: Embed `<script type="text/evernight">` and `<style type="text/evernight">` directly inside HTML (or external `.eve` files) for reactive DOM updates (`dom`), responsive UI styling (`gaya`), and 60 FPS 2D objects + animations (`kanvas` & `animasi`).
- **Unified CLI (`evernight web`)**: Scaffold new apps (`buat`), run the live-reloading SSE dev server (`dev`), build production static bundles (`bangun`), or compile individual files (`kompilasi`).

## Backend Web Server (`impor "web"`)

Use `web.aplikasi()` to run an API server or static file host powered by a Rust TCP worker pool and Single-Owner VM Actor:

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

Routes can also be verified in automated tests without opening sockets using `app.simulasikan("GET", "/api/salam/Budi")`.

## Reactive Frontend (`dom` & `gaya`)

Inside HTML files, `evernight web` compiles `<style type="text/evernight">` and `<script type="text/evernight">` into browser bundles with glitch-free reactive signals and Indonesian-mapped CSS:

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

Reactive UI component inside `app.eve`:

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

## 2D Canvas & Animations (`kanvas` & `animasi`)

Create 60 FPS games, interactive stages, and motion graphics using `kanvas` (rotation, forward heading, hierarchical groups, collisions, camera shake, particles) and `animasi` (12 easing curves and spring physics):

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

## CLI Workflow (`evernight run web` & `evernight web`)

```powershell
# 1. Buat proyek baru (jenis: web | kanvas | fullstack | api)
evernight buat fullstack situsku

# 2. Jalankan langsung dengan auto-deteksi (Frontend SSE, Backend, atau Full-Stack)
evernight run web situsku

# 3. Atau bangun berkas produksi statis secara eksplisit ke dist/
evernight build web situsku
```

The explicit `evernight web buat | dev | bangun | kompilasi` subcommands remain available for fine-grained control. For **fullstack** projects, `evernight run web situsku` automatically builds `publik/` into `dist/` and starts `server.eve` (serving both `/api/...` routes and the compiled frontend UI).
