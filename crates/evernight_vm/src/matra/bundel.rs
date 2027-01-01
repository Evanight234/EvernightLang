//! Bundel numerik V1. Tidak memuat kode, lokasi berkas atau objek VM dari input.
use super::{JenisModel, JenisTransformer, MatraModel, MatraTransformer, PipaKerja};
use crate::value::Value;
use std::{cell::RefCell, fmt::Write, rc::Rc, str::Lines};

const TAG: &str = "EVERNIGHT_PIPELINE_V1";
const LIMIT: usize = 16 * 1024 * 1024;
const SIZE: &str = "Bundel melebihi batas 16 MiB";
const BAD: &str = "Bundel pipa tidak valid";
const UNSUPPORTED: &str =
    "V1 mendukung scaler numerik diikuti KNN euclidean atau regresi linear terlatih";

fn vector(out: &mut String, values: &[f64]) -> Result<(), String> {
    for x in values {
        if out.len() >= LIMIT {
            return Err(SIZE.into());
        }
        write!(out, "{x:?} ").unwrap();
    }
    out.push('\n');
    Ok(())
}

fn field<'a>(lines: &mut Lines<'a>) -> Result<&'a str, String> {
    lines.next().ok_or_else(|| BAD.into())
}
fn number(input: &str) -> Result<f64, String> {
    if input.len() > 40 {
        return Err(BAD.into());
    }
    input
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| BAD.into())
}
fn count(lines: &mut Lines<'_>, max: usize) -> Result<usize, String> {
    field(lines)?
        .parse::<usize>()
        .ok()
        .filter(|n| (1..=max).contains(n))
        .ok_or_else(|| BAD.into())
}
fn values(lines: &mut Lines<'_>, len: usize) -> Result<Vec<f64>, String> {
    // Jangan mengalokasikan berdasarkan ukuran deklaratif yang belum diperiksa.
    let text = field(lines)?;
    if text.split_ascii_whitespace().count() != len {
        return Err(BAD.into());
    }
    text.split_ascii_whitespace().map(number).collect()
}

impl PipaKerja {
    /// Ekspor teks versi 1. KNN menyertakan data latih numerik.
    pub fn bundel(&self) -> Result<String, String> {
        if !(1..=64).contains(&self.tahapan.len()) {
            return Err(BAD.into());
        }
        let mut s = format!("{TAG}\n{}\n", self.tahapan.len());
        for (nama, item) in &self.tahapan {
            if nama.len() > 256 || nama.contains(['\r', '\n']) {
                return Err(BAD.into());
            }
            writeln!(s, "{nama}").unwrap();
            match item {
                Value::Transformer(t) if t.borrow().fitted => {
                    let t = t.borrow();
                    match t.jenis {
                        JenisTransformer::Standarisasi => {
                            writeln!(s, "z\n{}", t.mean.len()).unwrap();
                            vector(&mut s, &t.mean)?;
                            vector(&mut s, &t.std)?;
                        }
                        JenisTransformer::PenskalaMinMaks => {
                            writeln!(s, "minmax\n{}", t.min.len()).unwrap();
                            vector(&mut s, &[t.rentang_bawah, t.rentang_atas])?;
                            vector(&mut s, &t.min)?;
                            vector(&mut s, &t.max)?;
                        }
                        _ => return Err(UNSUPPORTED.into()),
                    }
                }
                Value::Model(m) if m.borrow().fitted => match &m.borrow().jenis {
                    JenisModel::KNN {
                        k,
                        metrik_jarak,
                        data_x,
                        data_y,
                        rows,
                        cols,
                        is_klasifikasi,
                    } if metrik_jarak == "euclidean" => {
                        let tag = if *is_klasifikasi {
                            "knn-class"
                        } else {
                            "knn-reg"
                        };
                        writeln!(s, "{tag}\n{cols}\n{rows}\n{k}").unwrap();
                        vector(&mut s, data_x)?;
                        vector(&mut s, data_y)?;
                    }
                    JenisModel::RegresiLinear {
                        bobot,
                        intersep,
                        laju_belajar,
                        iterasi,
                    } => {
                        writeln!(s, "linear\n{}\n{iterasi}", bobot.len()).unwrap();
                        vector(&mut s, &[*intersep, *laju_belajar])?;
                        vector(&mut s, bobot)?;
                    }
                    _ => return Err(UNSUPPORTED.into()),
                },
                _ => return Err(UNSUPPORTED.into()),
            }
        }
        // Jangan terbitkan artefak yang ditolak pembaca, termasuk nilai nonfinite.
        Self::dari_bundel(&s)?;
        Ok(s)
    }

    /// Pulihkan objek independen tanpa memanggil fit atau mengubah pipa aktif.
    pub fn dari_bundel(input: &str) -> Result<Self, String> {
        if input.len() > LIMIT {
            return Err(SIZE.into());
        }
        let mut lines = input.lines();
        if field(&mut lines)? != TAG {
            return Err("Versi bundel tidak didukung".into());
        }
        let stages = count(&mut lines, 64)?;
        let mut width = None;
        let mut pipeline = Self::new(Vec::new());
        for i in 0..stages {
            let name = field(&mut lines)?;
            if name.len() > 256 || name.contains('\r') {
                return Err(BAD.into());
            }
            let kind = field(&mut lines)?;
            let cols = count(&mut lines, 65536)?;
            if width.replace(cols).is_some_and(|n| n != cols) {
                return Err(BAD.into());
            }
            let step = if i + 1 < stages {
                let mut t = match kind {
                    "z" => {
                        let mut t = MatraTransformer::standarisasi();
                        t.mean = values(&mut lines, cols)?;
                        t.std = values(&mut lines, cols)?;
                        if t.std.iter().any(|x| *x <= 0.) {
                            return Err(BAD.into());
                        }
                        t
                    }
                    "minmax" => {
                        let range = values(&mut lines, 2)?;
                        if range[0] >= range[1] {
                            return Err(BAD.into());
                        }
                        let mut t = MatraTransformer::min_maks(range[0], range[1]);
                        t.min = values(&mut lines, cols)?;
                        t.max = values(&mut lines, cols)?;
                        if t.min.iter().zip(&t.max).any(|(a, b)| a >= b) {
                            return Err(BAD.into());
                        }
                        t
                    }
                    _ => return Err(UNSUPPORTED.into()),
                };
                t.fitted = true;
                Value::Transformer(Rc::new(RefCell::new(t)))
            } else {
                let (nama, jenis) = match kind {
                    "knn-class" | "knn-reg" => {
                        let rows = count(&mut lines, 1_000_000)?;
                        let k = count(&mut lines, rows)?;
                        let data_x = values(&mut lines, rows.checked_mul(cols).ok_or(BAD)?)?;
                        let data_y = values(&mut lines, rows)?;
                        let is_klasifikasi = kind == "knn-class";
                        if is_klasifikasi
                            && data_y
                                .iter()
                                .any(|x| x.fract() != 0. || x.abs() > 9_007_199_254_740_991.)
                        {
                            return Err(BAD.into());
                        }
                        (
                            if is_klasifikasi {
                                "KNNKlasifikasi"
                            } else {
                                "KNNRegresi"
                            },
                            JenisModel::KNN {
                                k,
                                rows,
                                cols,
                                data_x,
                                data_y,
                                is_klasifikasi,
                                metrik_jarak: "euclidean".into(),
                            },
                        )
                    }
                    "linear" => {
                        let iterasi = count(&mut lines, 1_000_000)?;
                        let meta = values(&mut lines, 2)?;
                        let bobot = values(&mut lines, cols)?;
                        (
                            "RegresiLinear",
                            JenisModel::RegresiLinear {
                                bobot,
                                intersep: meta[0],
                                laju_belajar: meta[1],
                                iterasi,
                            },
                        )
                    }
                    _ => return Err(UNSUPPORTED.into()),
                };
                Value::Model(Rc::new(RefCell::new(MatraModel {
                    nama: nama.into(),
                    jenis,
                    fitted: true,
                })))
            };
            pipeline.tambah(name.to_owned(), step);
        }
        if lines.next().is_some() {
            return Err(BAD.into());
        }
        Ok(pipeline)
    }
}
