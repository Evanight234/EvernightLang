//! Modul standar `json` (`impor "json"`) untuk EvernightLanguage.
//!
//! Menggunakan parser & serializer zero-dependency dari `evernight_core::json`.

use crate::value::Value;
use evernight_core::json::{self, Json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub const JSON_FN_URAI: u16 = 500;
pub const JSON_FN_TULIS: u16 = 501;
pub const JSON_FN_BACA_FILE: u16 = 502;
pub const JSON_FN_TULIS_FILE: u16 = 503;

pub fn buat_modul_json() -> Value {
    let mut exports = HashMap::new();
    exports.insert(
        "urai".to_string(),
        Value::FungsiAsli {
            name: "urai".to_string(),
            id: JSON_FN_URAI,
        },
    );
    exports.insert(
        "tulis".to_string(),
        Value::FungsiAsli {
            name: "tulis".to_string(),
            id: JSON_FN_TULIS,
        },
    );
    exports.insert(
        "baca_file".to_string(),
        Value::FungsiAsli {
            name: "baca_file".to_string(),
            id: JSON_FN_BACA_FILE,
        },
    );
    exports.insert(
        "tulis_file".to_string(),
        Value::FungsiAsli {
            name: "tulis_file".to_string(),
            id: JSON_FN_TULIS_FILE,
        },
    );
    Value::Kamus(Rc::new(RefCell::new(exports)))
}

pub fn json_ke_value(j: &Json) -> Value {
    match j {
        Json::Null => Value::Kosong,
        Json::Bolean(b) => Value::Bolean(*b),
        Json::Angka(n) => Value::Angka(*n),
        Json::Teks(s) => Value::Teks(s.clone()),
        Json::Larik(items) => {
            let list: Vec<Value> = items.iter().map(json_ke_value).collect();
            Value::Daftar(Rc::new(RefCell::new(list)))
        }
        Json::Objek(pairs) => {
            let mut map = HashMap::new();
            for (k, v) in pairs {
                map.insert(k.clone(), json_ke_value(v));
            }
            Value::Kamus(Rc::new(RefCell::new(map)))
        }
    }
}

pub fn value_ke_json(v: &Value) -> Result<Json, String> {
    value_ke_json_depth(v, 0)
}

fn value_ke_json_depth(v: &Value, depth: usize) -> Result<Json, String> {
    if depth > 64 {
        return Err("Objek terlalu dalam atau mengandung referensi siklik untuk JSON!".to_string());
    }
    match v {
        Value::Kosong => Ok(Json::Null),
        Value::Bolean(b) => Ok(Json::Bolean(*b)),
        Value::Angka(n) => {
            if !n.is_finite() {
                return Err("Angka non-finite (NaN/Infinity) tidak valid dalam JSON!".to_string());
            }
            Ok(Json::Angka(*n))
        }
        Value::Teks(s) => Ok(Json::Teks(s.clone())),
        Value::Daftar(d) => {
            let mut items = Vec::with_capacity(d.borrow().len());
            for elem in d.borrow().iter() {
                items.push(value_ke_json_depth(elem, depth + 1)?);
            }
            Ok(Json::Larik(items))
        }
        Value::Kamus(k) => {
            let map = k.borrow();
            let mut pairs: Vec<(String, Json)> = Vec::with_capacity(map.len());
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for key in keys {
                let val = &map[key];
                pairs.push((key.clone(), value_ke_json_depth(val, depth + 1)?));
            }
            Ok(Json::Objek(pairs))
        }
        Value::Larik(arr) => {
            let flat: Vec<Json> = arr.borrow().data.iter().map(|&n| Json::Angka(n)).collect();
            Ok(Json::Larik(flat))
        }
        other => Err(format!(
            "Nilai '{}' tidak dapat diserialisasi menjadi JSON",
            other
        )),
    }
}

pub fn urai_teks_json(s: &str) -> Result<Value, String> {
    let parsed = json::parse(s).map_err(|e| format!("Gagal mengurai teks JSON: {}", e))?;
    Ok(json_ke_value(&parsed))
}

pub fn tulis_teks_json(v: &Value, rapi: bool) -> Result<String, String> {
    let j = value_ke_json(v)?;
    if rapi {
        Ok(j.tulis_rapi())
    } else {
        Ok(j.tulis_kompak())
    }
}
