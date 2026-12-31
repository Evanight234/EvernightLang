use serde_json::{json, Value};

const KEYWORDS: &[&str] = &[
    "fungsi",
    "variabel",
    "tetap",
    "jika",
    "lainnya",
    "selama",
    "untuk",
    "dari",
    "sampai",
    "kembali",
    "cetak",
    "baca",
    "baca_angka",
    "bersihkan",
    "benar",
    "salah",
    "kosong",
    "impor",
    "sebagai",
    "coba",
    "tangkap",
    "lempar",
    "dan",
    "atau",
    "bukan",
    "cocok",
    "kasus",
    "bawaan",
    "berhenti",
    "lanjut",
    "hapus",
    "akhirnya",
    "pastikan",
];

const BUILTINS: &[&str] = &[
    "besar",
    "kecil",
    "bersih",
    "potong",
    "pecah",
    "gabung",
    "ganti",
    "mengandung",
    "mulai_dengan",
    "akhiri_dengan",
    "tambah",
    "sisip",
    "urutkan",
    "balik",
    "rata2",
    "jumlah",
    "cari",
    "ada",
    "range",
    "ke_teks",
    "ke_angka",
    "ke_bolean",
    "adalah",
    "jenis",
    "salin",
    "panjang",
    "waktu_sekarang",
    "selisih_waktu",
    "format_tanggal",
    "tunda",
    "argumen",
    "env",
    "atur_env",
    "baca_file",
    "tulis_file",
    "ada_file",
    "bersihkan",
];

const STDLIB: &[(&str, &[&str])] = &[
    (
        "math",
        &[
            "abs", "min", "max", "bulat", "ceil", "floor", "pangkat", "akar", "log", "sin", "cos",
            "tan", "pi", "e", "acak",
        ],
    ),
    (
        "string",
        &[
            "besar",
            "kecil",
            "bersih",
            "potong",
            "pecah",
            "gabung",
            "ganti",
            "mengandung",
            "ulang",
            "format",
        ],
    ),
    (
        "daftar",
        &[
            "tambah",
            "ambil",
            "bersihkan",
            "sisip",
            "hapus",
            "urutkan",
            "balik",
            "cari",
            "ada",
            "jumlah",
            "rata2",
        ],
    ),
    (
        "kamus",
        &["kunci", "nilai", "ada_kunci", "hapus", "ambil", "bersihkan"],
    ),
    ("json", &["urai", "tulis", "baca_file", "tulis_file"]),
    (
        "dom",
        &[
            "pilih",
            "pilih_semua",
            "akar",
            "kepala",
            "judul",
            "buat",
            "elemen",
            "teks_simpul",
            "pasang",
            "sinyal",
            "hitung",
            "efek",
            "ikat_teks",
            "ikat_atribut",
            "ikat_daftar",
            "tampilkan_jika",
            "ambil_api",
            "simpan_lokal",
            "baca_lokal",
            "hapus_lokal",
            "tunda_panggil",
            "ulang_tiap",
            "rute",
            "navigasi",
            "jalur_sekarang",
        ],
    ),
    (
        "gaya",
        &[
            "reset",
            "tema",
            "var",
            "aturan",
            "kelas",
            "saat_sorot",
            "saat_fokus",
            "saat_aktif",
            "responsif",
            "kunci_animasi",
            "gradien",
            "terapkan",
            "ke_css",
            "bersihkan",
        ],
    ),
    (
        "kanvas",
        &[
            "buat",
            "persegi",
            "kotak_bulat",
            "lingkaran",
            "bintang",
            "poligon",
            "garis",
            "teks",
            "gambar",
            "grup",
            "partikel",
        ],
    ),
    (
        "animasi",
        &[
            "kurva",
            "tween",
            "pegas",
            "urutan",
            "paralel",
            "langkah_semua",
            "aktif",
        ],
    ),
    (
        "web",
        &[
            "aplikasi",
            "teks",
            "html",
            "json",
            "alihkan",
            "kosong",
            "berkas",
            "render",
            "render_berkas",
            "cors",
            "pencatat",
            "ambil_url",
            "kirim_url",
            "urai_kueri",
            "encode_url",
            "decode_url",
            "escape_html",
        ],
    ),
    ("konsol", &["cetak", "bersihkan"]),
    (
        "utilitas",
        &["jenis", "salin", "ke_teks", "ke_angka", "adalah"],
    ),
    (
        "sistem",
        &[
            "argumen",
            "env",
            "atur_env",
            "baca_file",
            "tulis_file",
            "ada_file",
            "waktu_sekarang",
        ],
    ),
];

pub fn complete(text: &str, line: usize, col: usize) -> Vec<Value> {
    let current_line = text.lines().nth(line).unwrap_or("");
    let safe_col = crate::byte_col(current_line, col);
    let prefix = &current_line[..safe_col];

    if let Some(modul) = detect_import_module(text, line) {
        return complete_stdlib_module(&modul);
    }

    if prefix.ends_with('.') {
        return complete_property();
    }

    let mut items: Vec<Value> = Vec::new();

    for kw in KEYWORDS {
        items.push(json!({
            "label": kw,
            "kind": 14,
            "detail": "keyword"
        }));
    }

    for bi in BUILTINS {
        items.push(json!({
            "label": bi,
            "kind": 3,
            "detail": "built-in"
        }));
    }

    if !prefix.is_empty() {
        let last_word = prefix.split_whitespace().last().unwrap_or("");
        if !last_word.is_empty() {
            items.retain(|item| {
                item.get("label")
                    .and_then(|l| l.as_str())
                    .map(|l| l.starts_with(last_word))
                    .unwrap_or(false)
            });
        }
    }

    items
}

fn detect_import_module(text: &str, line: usize) -> Option<String> {
    let prev_line = if line > 0 {
        text.lines().nth(line - 1)?
    } else {
        text.lines().nth(line)?
    };
    let trimmed = prev_line.trim();
    if trimmed.starts_with("impor") {
        if let Some(start) = trimmed.find('"') {
            if let Some(end) = trimmed[start + 1..].find('"') {
                return Some(trimmed[start + 1..start + 1 + end].to_string());
            }
        }
    }
    None
}

fn complete_stdlib_module(modul: &str) -> Vec<Value> {
    for &(name, funcs) in STDLIB {
        if name == modul {
            return funcs
                .iter()
                .map(|f| {
                    json!({
                        "label": format!("{}.{}", modul, f),
                        "kind": 6,
                        "detail": format!("stdlib/{}", modul)
                    })
                })
                .collect();
        }
    }
    Vec::new()
}

fn complete_property() -> Vec<Value> {
    let mut items = vec![json!({
        "label": "panjang",
        "kind": 10,
        "detail": "property"
    })];
    for metode in [
        "tambah",
        "ambil",
        "bersihkan",
        "sisip",
        "hapus",
        "urutkan",
        "balik",
        "unik",
        "cari",
        "ada",
        "jumlah",
        "rata_rata",
        "iris",
        "peta",
        "saring",
        "lipat",
        "setiap",
        "gabung_larik",
        "besar",
        "kecil",
        "bersih",
        "potong",
        "pecah",
        "gabung",
        "ganti",
        "mengandung",
        "mulai_dengan",
        "akhir_dengan",
        "ulang",
        "format",
        "salin",
        "kunci",
        "nilai",
        "pasangan",
        "ada_kunci",
        "hapus_kunci",
        "dapatkan",
        "setel",
        "gabung_objek",
        "get",
        "post",
        "put",
        "patch",
        "delete",
        "options",
        "head",
        "kirim",
        "ubah",
        "sunting",
        "opsi",
        "kepala",
        "semua",
        "rute",
        "grup",
        "gunakan",
        "pakai",
        "statis",
        "saat_tidak_ditemukan",
        "saat_galat",
        "jalankan",
        "berhenti",
        "simulasikan",
        "daftar_rute",
        "status",
        "cookie",
        "hapus_cookie",
        "teks",
        "html",
        "json",
        "alihkan",
        "kosong",
        "berkas",
        "render",
        "render_berkas",
        "form",
        "ambil_kepala",
        "atur",
        "langganan",
        "pasang",
        "kosongkan",
        "kelas",
        "tambah_kelas",
        "hapus_kelas",
        "saat",
        "terapkan",
        "ke_css",
        "atur_posisi",
        "geser",
        "atur_sudut",
        "putar",
        "gerak_maju",
        "gerak_arah",
        "dorong",
        "hadapkan_ke",
        "jarak_ke",
        "arah_ke",
        "pantul_tepi",
        "tabrakan",
        "titik_di_dalam",
        "perbarui_fisika",
        "jalan",
        "langkah",
        "ledakan",
        "tombol_ditekan",
        "jeda",
        "lanjutkan",
    ] {
        items.push(json!({
            "label": metode,
            "kind": 2,
            "detail": "metode koleksi"
        }));
    }
    items
}
