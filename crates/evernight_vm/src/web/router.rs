//! Router URL parametrik (`:param`), wildcard (`*sisa`), & grup bersarang untuk `web`.

use super::http::decode_url;
use crate::value::Value;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SegmenPola {
    Statik(String),
    Param(String),
    Wildcard(String),
}

#[derive(Debug, Clone)]
pub struct RuteWeb {
    pub metode: Option<String>, // None = SEMUA metode
    pub pola_asli: String,
    pub segmen: Vec<SegmenPola>,
    pub middlewares: Vec<Value>,
    pub handler: Value,
}

pub enum HasilRute {
    Cocok {
        indeks_rute: usize,
        params: HashMap<String, String>,
    },
    MetodeTidakDiizinkan {
        diizinkan: Vec<String>,
    },
    TidakDitemukan,
}

/// Gabungkan prefix grup dan pola jalur rute dengan normalisasi `/`.
pub fn gabung_jalur(prefix: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in prefix.split('/') {
        if !seg.is_empty() {
            parts.push(seg);
        }
    }
    let clean_path = path.split('?').next().unwrap_or("");
    for seg in clean_path.split('/') {
        if !seg.is_empty() {
            parts.push(seg);
        }
    }
    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

pub fn parse_pola(pola: &str) -> Result<(String, Vec<SegmenPola>), String> {
    let norm = gabung_jalur("", pola);
    let raw_segs: Vec<&str> = norm.split('/').filter(|s| !s.is_empty()).collect();
    let mut segmen = Vec::with_capacity(raw_segs.len());
    for (idx, raw) in raw_segs.iter().enumerate() {
        if let Some(param_name) = raw.strip_prefix(':') {
            if param_name.is_empty() {
                return Err(format!(
                    "Nama parameter rute tidak boleh kosong pada '{}'",
                    pola
                ));
            }
            segmen.push(SegmenPola::Param(param_name.to_string()));
        } else if let Some(wild_name) = raw.strip_prefix('*') {
            if idx + 1 != raw_segs.len() {
                return Err(format!(
                    "Wildcard '*' harus menjadi segmen terakhir pada rute '{}'",
                    pola
                ));
            }
            let name = if wild_name.is_empty() {
                "sisa".to_string()
            } else {
                wild_name.to_string()
            };
            segmen.push(SegmenPola::Wildcard(name));
        } else {
            segmen.push(SegmenPola::Statik((*raw).to_string()));
        }
    }
    Ok((norm, segmen))
}

#[derive(Clone, Eq, PartialEq)]
struct SkorRute {
    seg_ranks: Vec<u8>, // 3 = statik, 2 = param, 1 = wildcard
    has_wildcard: bool,
    method_rank: u8, // 2 = eksak, 1 = HEAD->GET fallback, 0 = SEMUA
    idx: usize,
}

impl SkorRute {
    fn lebih_baik_dari(&self, other: &Self) -> bool {
        let min_len = self.seg_ranks.len().min(other.seg_ranks.len());
        for i in 0..min_len {
            if self.seg_ranks[i] != other.seg_ranks[i] {
                return self.seg_ranks[i] > other.seg_ranks[i];
            }
        }
        if self.has_wildcard != other.has_wildcard {
            return !self.has_wildcard;
        }
        if self.seg_ranks.len() != other.seg_ranks.len() {
            return self.seg_ranks.len() > other.seg_ranks.len();
        }
        if self.method_rank != other.method_rank {
            return self.method_rank > other.method_rank;
        }
        self.idx < other.idx
    }
}

fn cocok_segmen(
    pola: &[SegmenPola],
    req_segs: &[&str],
) -> Option<(HashMap<String, String>, Vec<u8>, bool)> {
    let mut params = HashMap::new();
    let mut ranks = Vec::with_capacity(pola.len());
    let mut i = 0usize;

    for seg in pola {
        match seg {
            SegmenPola::Statik(expected) => {
                let actual = req_segs.get(i)?;
                let decoded = decode_url(actual);
                if decoded != *expected {
                    return None;
                }
                ranks.push(3);
                i += 1;
            }
            SegmenPola::Param(name) => {
                let actual = req_segs.get(i)?;
                params.insert(name.clone(), decode_url(actual));
                ranks.push(2);
                i += 1;
            }
            SegmenPola::Wildcard(name) => {
                let rest: Vec<String> = req_segs[i..].iter().map(|s| decode_url(s)).collect();
                params.insert(name.clone(), rest.join("/"));
                ranks.push(1);
                return Some((params, ranks, true));
            }
        }
    }

    if i == req_segs.len() {
        Some((params, ranks, false))
    } else {
        None
    }
}

pub fn cocokkan_rute(rute: &[RuteWeb], metode: &str, jalur_raw: &str) -> HasilRute {
    let metode_up = metode.to_ascii_uppercase();
    let clean_path = jalur_raw.split('?').next().unwrap_or("/");
    let req_segs: Vec<&str> = clean_path.split('/').filter(|s| !s.is_empty()).collect();

    let mut best: Option<(SkorRute, usize, HashMap<String, String>)> = None;
    let mut matched_methods: Vec<String> = Vec::new();

    for (idx, r) in rute.iter().enumerate() {
        let Some((params, ranks, has_wild)) = cocok_segmen(&r.segmen, &req_segs) else {
            continue;
        };

        let method_rank_opt = match &r.metode {
            None => Some(0u8),
            Some(m) if *m == metode_up => Some(2u8),
            Some(m) if metode_up == "HEAD" && m == "GET" => Some(1u8),
            Some(m) => {
                if !matched_methods.contains(m) {
                    matched_methods.push(m.clone());
                }
                if m == "GET" && !matched_methods.iter().any(|x| x == "HEAD") {
                    matched_methods.push("HEAD".to_string());
                }
                None
            }
        };

        if let Some(method_rank) = method_rank_opt {
            let skor = SkorRute {
                seg_ranks: ranks,
                has_wildcard: has_wild,
                method_rank,
                idx,
            };
            let replace = match &best {
                None => true,
                Some((prev_skor, _, _)) => skor.lebih_baik_dari(prev_skor),
            };
            if replace {
                best = Some((skor, idx, params));
            }
        }
    }

    if let Some((_, indeks_rute, params)) = best {
        HasilRute::Cocok {
            indeks_rute,
            params,
        }
    } else if !matched_methods.is_empty() {
        matched_methods.sort();
        HasilRute::MetodeTidakDiizinkan {
            diizinkan: matched_methods,
        }
    } else {
        HasilRute::TidakDitemukan
    }
}
