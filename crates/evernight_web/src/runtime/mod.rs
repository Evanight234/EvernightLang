use std::collections::BTreeSet;

pub const CORE_JS: &str = include_str!("core.js");
pub const GAYA_JS: &str = include_str!("gaya.js");
pub const DOM_JS: &str = include_str!("dom.js");
pub const ANIMASI_JS: &str = include_str!("animasi.js");
pub const KANVAS_JS: &str = include_str!("kanvas.js");

/// Pilihan subsistem runtime JS yang disertakan dalam bundel browser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeOptions {
    pub gaya: bool,
    pub dom: bool,
    pub animasi: bool,
    pub kanvas: bool,
    pub penuh: bool,
}

impl RuntimeOptions {
    /// Hanya inti bahasa (`core.js`) tanpa modul frontend browser.
    pub fn core_only() -> Self {
        Self::default()
    }

    /// Menurunkan opsi runtime secara otomatis dari himpunan modul yang diimpor.
    pub fn from_used_modules(modul: &BTreeSet<String>) -> Self {
        let dom = modul.contains("dom");
        let gaya = modul.contains("gaya") || dom;
        let kanvas = modul.contains("kanvas");
        let animasi = modul.contains("animasi") || kanvas;
        Self {
            gaya,
            dom,
            animasi,
            kanvas,
            penuh: false,
        }
    }

    /// Menyertakan seluruh modul frontend (`gaya`, `dom`, `animasi`, `kanvas`).
    pub fn semua() -> Self {
        Self {
            gaya: true,
            dom: true,
            animasi: true,
            kanvas: true,
            penuh: true,
        }
    }
}

/// Merakit kode runtime JavaScript sesuai modul yang digunakan dalam urutan dependensi.
pub fn rakit_runtime(opts: &RuntimeOptions) -> String {
    let mut parts = Vec::with_capacity(5);
    parts.push(CORE_JS);
    if opts.penuh || opts.gaya || opts.dom {
        parts.push(GAYA_JS);
    }
    if opts.penuh || opts.dom {
        parts.push(DOM_JS);
    }
    if opts.penuh || opts.animasi || opts.kanvas {
        parts.push(ANIMASI_JS);
    }
    if opts.penuh || opts.kanvas {
        parts.push(KANVAS_JS);
    }
    parts.join("\n")
}
