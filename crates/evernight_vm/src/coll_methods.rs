//! Konstanta ID dan lookup metode bawaan untuk `Daftar`, `Teks`, dan `Kamus` (Paket B6).

use crate::value::Value;

// ID metode Daftar (100..=119)
pub const DAFTAR_METHOD_TAMBAH: u16 = 100;
pub const DAFTAR_METHOD_SISIP: u16 = 101;
pub const DAFTAR_METHOD_HAPUS: u16 = 102;
pub const DAFTAR_METHOD_AMBIL: u16 = 103;
pub const DAFTAR_METHOD_BERSIHKAN: u16 = 104;
pub const DAFTAR_METHOD_URUTKAN: u16 = 105;
pub const DAFTAR_METHOD_BALIK: u16 = 106;
pub const DAFTAR_METHOD_UNIK: u16 = 107;
pub const DAFTAR_METHOD_JUMLAH: u16 = 108;
pub const DAFTAR_METHOD_RATA_RATA: u16 = 109;
pub const DAFTAR_METHOD_GABUNG: u16 = 110;
pub const DAFTAR_METHOD_IRIS: u16 = 111;
pub const DAFTAR_METHOD_CARI: u16 = 112;
pub const DAFTAR_METHOD_ADA: u16 = 113;
pub const DAFTAR_METHOD_PETA: u16 = 114;
pub const DAFTAR_METHOD_SARING: u16 = 115;
pub const DAFTAR_METHOD_LIPAT: u16 = 116;
pub const DAFTAR_METHOD_SETIAP: u16 = 117;
pub const DAFTAR_METHOD_SALIN: u16 = 118;
pub const DAFTAR_METHOD_GABUNG_LARIK: u16 = 119;

// ID metode Teks (120..=139)
pub const TEKS_METHOD_BESAR: u16 = 120;
pub const TEKS_METHOD_KECIL: u16 = 121;
pub const TEKS_METHOD_BERSIH: u16 = 122;
pub const TEKS_METHOD_POTONG: u16 = 123;
pub const TEKS_METHOD_PECAH: u16 = 124;
pub const TEKS_METHOD_GANTI: u16 = 125;
pub const TEKS_METHOD_MENGANDUNG: u16 = 126;
pub const TEKS_METHOD_MULAI_DENGAN: u16 = 127;
pub const TEKS_METHOD_AKHIR_DENGAN: u16 = 128;
pub const TEKS_METHOD_ULANG: u16 = 129;
pub const TEKS_METHOD_FORMAT: u16 = 130;
pub const TEKS_METHOD_BALIK: u16 = 131;

// ID metode Kamus (140..=159)
pub const KAMUS_METHOD_KUNCI: u16 = 140;
pub const KAMUS_METHOD_NILAI: u16 = 141;
pub const KAMUS_METHOD_PASANGAN: u16 = 142;
pub const KAMUS_METHOD_ADA_KUNCI: u16 = 143;
pub const KAMUS_METHOD_HAPUS_KUNCI: u16 = 144;
pub const KAMUS_METHOD_DAPATKAN: u16 = 145;
pub const KAMUS_METHOD_SETEL: u16 = 146;
pub const KAMUS_METHOD_GABUNG: u16 = 147;
pub const KAMUS_METHOD_BERSIHKAN: u16 = 148;
pub const KAMUS_METHOD_SALIN: u16 = 149;

pub fn daftar_method_id(name: &str) -> Option<u16> {
    Some(match name {
        "tambah" => DAFTAR_METHOD_TAMBAH,
        "sisip" => DAFTAR_METHOD_SISIP,
        "hapus" => DAFTAR_METHOD_HAPUS,
        "ambil" => DAFTAR_METHOD_AMBIL,
        "bersihkan" => DAFTAR_METHOD_BERSIHKAN,
        "urutkan" => DAFTAR_METHOD_URUTKAN,
        "balik" => DAFTAR_METHOD_BALIK,
        "unik" => DAFTAR_METHOD_UNIK,
        "jumlah" => DAFTAR_METHOD_JUMLAH,
        "rata_rata" => DAFTAR_METHOD_RATA_RATA,
        "gabung" => DAFTAR_METHOD_GABUNG,
        "iris" => DAFTAR_METHOD_IRIS,
        "cari" => DAFTAR_METHOD_CARI,
        "ada" => DAFTAR_METHOD_ADA,
        "peta" => DAFTAR_METHOD_PETA,
        "saring" => DAFTAR_METHOD_SARING,
        "lipat" => DAFTAR_METHOD_LIPAT,
        "setiap" => DAFTAR_METHOD_SETIAP,
        "salin" => DAFTAR_METHOD_SALIN,
        "gabung_larik" => DAFTAR_METHOD_GABUNG_LARIK,
        _ => return None,
    })
}

pub fn teks_method_id(name: &str) -> Option<u16> {
    Some(match name {
        "besar" => TEKS_METHOD_BESAR,
        "kecil" => TEKS_METHOD_KECIL,
        "bersih" => TEKS_METHOD_BERSIH,
        "potong" => TEKS_METHOD_POTONG,
        "pecah" => TEKS_METHOD_PECAH,
        "ganti" => TEKS_METHOD_GANTI,
        "mengandung" => TEKS_METHOD_MENGANDUNG,
        "mulai_dengan" => TEKS_METHOD_MULAI_DENGAN,
        "akhir_dengan" => TEKS_METHOD_AKHIR_DENGAN,
        "ulang" | "ulang_teks" => TEKS_METHOD_ULANG,
        "format" => TEKS_METHOD_FORMAT,
        "balik" => TEKS_METHOD_BALIK,
        _ => return None,
    })
}

pub fn kamus_method_id(name: &str) -> Option<u16> {
    Some(match name {
        "kunci" => KAMUS_METHOD_KUNCI,
        "nilai" => KAMUS_METHOD_NILAI,
        "pasangan" => KAMUS_METHOD_PASANGAN,
        "ada_kunci" => KAMUS_METHOD_ADA_KUNCI,
        "hapus_kunci" => KAMUS_METHOD_HAPUS_KUNCI,
        "dapatkan" => KAMUS_METHOD_DAPATKAN,
        "setel" => KAMUS_METHOD_SETEL,
        "gabung" | "gabung_objek" => KAMUS_METHOD_GABUNG,
        "bersihkan" => KAMUS_METHOD_BERSIHKAN,
        "salin" => KAMUS_METHOD_SALIN,
        _ => return None,
    })
}

pub fn make_method(name: &str, id: u16, target: &Value) -> Value {
    Value::MetodeAsli {
        name: name.to_string(),
        id,
        target: Box::new(target.clone()),
    }
}
