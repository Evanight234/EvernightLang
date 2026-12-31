//! Evaluasi terawasi. Setiap lipatan memiliki model dan prapemroses sendiri.
use super::{latih::AcakLcg, metrik, JenisModel, MatraArray, MatraModel, MatraTransformer};
use crate::value::Value;
use std::collections::{BTreeMap, HashMap};

fn bilangan(v: &Value, min: usize) -> Result<usize, String> {
    match v {
        Value::Angka(x)
            if x.fract() == 0.
                && *x >= min as f64
                && *x <= 9007199254740991.
                && *x < usize::MAX as f64 =>
        {
            Ok(*x as usize)
        }
        _ => Err(format!("Harus bilangan bulat aman minimal {min}")),
    }
}

pub fn konfigurasi(args: &[Value], berlapis: bool) -> Result<HashMap<String, Value>, String> {
    if args.len() > 3 {
        return Err("KLipat(k, acak, seed)".into());
    }
    let k = bilangan(args.first().unwrap_or(&Value::Angka(5.)), 2)?;
    let seed = bilangan(args.get(2).unwrap_or(&Value::Angka(42.)), 0)?;
    Ok(HashMap::from([
        ("k".into(), Value::Angka(k as f64)),
        (
            "acak".into(),
            Value::Bolean(args.get(1).is_some_and(Value::is_truthy)),
        ),
        ("seed".into(), Value::Angka(seed as f64)),
        ("berlapis".into(), Value::Bolean(berlapis)),
    ]))
}

fn indeks(
    y: &[f64],
    k: usize,
    acak: bool,
    seed: u64,
    berlapis: bool,
) -> Result<Vec<Vec<usize>>, String> {
    if k < 2 || k > y.len() {
        return Err("KLipat memerlukan 2 <= k <= jumlah sampel".into());
    }
    let mut rng = AcakLcg::new(seed);
    let mut grup = BTreeMap::new();
    for (i, label) in y.iter().enumerate() {
        let kelas = if berlapis { *label as i64 } else { 0 };
        grup.entry(kelas).or_insert_with(Vec::new).push(i);
    }
    let mut folds = vec![Vec::new(); k];
    let mut offset = 0;
    for mut ids in grup.into_values() {
        if ids.len() < k {
            return Err("Setiap kelas memerlukan minimal k sampel untuk LipatanBerlapis".into());
        }
        if acak {
            rng.acak_indeks(&mut ids);
        }
        let (size, extra) = (ids.len() / k, ids.len() % k);
        let mut start = 0;
        for j in 0..k {
            let end = start + size + usize::from(j < extra);
            folds[(offset + j) % k].extend_from_slice(&ids[start..end]);
            start = end;
        }
        offset = (offset + extra) % k;
    }
    Ok(folds)
}

fn estimator(v: &Value) -> Result<(MatraModel, Vec<MatraTransformer>), String> {
    match v {
        Value::Model(m) => Ok((m.borrow().clone(), vec![])),
        Value::Pipa(p) => {
            let p = p.borrow();
            let Some(((_, Value::Model(m)), rest)) = p.tahapan.split_last() else {
                return Err("Tahap terakhir pipa harus model".into());
            };
            let mut pre = vec![];
            for (_, s) in rest {
                let Value::Transformer(t) = s else {
                    return Err("Tahap sebelum model harus transformer".into());
                };
                pre.push(t.borrow().clone());
            }
            let model = m.borrow().clone();
            Ok((model, pre))
        }
        _ => Err("Gunakan model terawasi atau PipaKerja".into()),
    }
}
fn skor(m: &str, y: &[f64], p: &[f64]) -> Result<f64, String> {
    match m {
        "akurasi" | "accuracy" => metrik::akurasi(y, p),
        "presisi" | "precision" => metrik::presisi(y, p, None),
        "recall" => metrik::recall(y, p, None),
        "f1" | "f1_skor" => metrik::f1_skor(y, p, None),
        "mse" => metrik::mse(y, p),
        "mae" => metrik::mae(y, p),
        "rmse" => metrik::rmse(y, p),
        "r2" | "r2_skor" if y.len() >= 2 => metrik::r2_skor(y, p),
        _ => Err(format!("Metrik {m} tidak valid untuk lipatan ini")),
    }
}
pub fn evaluasi(args: &[Value]) -> Result<Vec<Value>, String> {
    if !(3..=5).contains(&args.len()) {
        return Err("validasi_silang(model, X, y, cv, metrik)".into());
    }
    let (base, pre) = estimator(&args[0])?;
    let klasifikasi = match base.jenis {
        JenisModel::RegresiLinear { .. } => false,
        JenisModel::RegresiLogistik { .. } => true,
        JenisModel::KNN { is_klasifikasi, .. }
        | JenisModel::PohonKeputusan { is_klasifikasi, .. }
        | JenisModel::HutanAcak { is_klasifikasi, .. } => is_klasifikasi,
        JenisModel::KMeans { .. } => return Err("KMeans tidak mendukung validasi terawasi".into()),
    };
    let Value::Larik(x) = &args[1] else {
        return Err("X harus larik dua dimensi".into());
    };
    let x = x.borrow();
    let &[n, d] = x.bentuk.as_slice() else {
        return Err("X harus matriks dua dimensi".into());
    };
    if d == 0 || n.checked_mul(d) != Some(x.data.len()) || !x.data.iter().all(|v| v.is_finite()) {
        return Err("Dimensi atau nilai X tidak valid".into());
    }
    if let Value::Larik(labels) = &args[2] {
        if !matches!(labels.borrow().bentuk.as_slice(), [r] | [r,1] if *r == n) {
            return Err("Bentuk y harus [n] atau [n,1]".into());
        }
    }
    let y = super::alur::target(&args[2])?.ok_or("y harus larik atau daftar angka")?;
    if y.len() != n
        || y.iter().any(|v| {
            !v.is_finite() || (klasifikasi && (v.fract() != 0. || v.abs() > 9007199254740991.))
        })
    {
        return Err("Jumlah atau nilai label tidak valid; kelas harus bilangan bulat aman".into());
    }
    let mut opts = HashMap::new();
    match args.get(3) {
        Some(Value::Kamus(m)) => opts = m.borrow().clone(),
        Some(k) => {
            opts.insert("k".into(), k.clone());
        }
        None => {}
    }
    if let Some(key) = opts.keys().find(|s| {
        !matches!(
            s.as_str(),
            "k" | "cv" | "acak" | "berlapis" | "seed" | "metrik"
        )
    }) {
        return Err(format!("Opsi validasi tidak dikenal: {key}"));
    }
    let k = bilangan(
        opts.get("k")
            .or_else(|| opts.get("cv"))
            .unwrap_or(&Value::Angka(5.)),
        2,
    )?;
    let seed = bilangan(opts.get("seed").unwrap_or(&Value::Angka(42.)), 0)? as u64;
    let strat = opts.get("berlapis").is_some_and(Value::is_truthy);
    if strat && !klasifikasi {
        return Err("Stratifikasi hanya untuk klasifikasi".into());
    }
    let metric = match args.get(4).or_else(|| opts.get("metrik")) {
        Some(Value::Teks(s)) => s.to_lowercase(),
        None => {
            if klasifikasi {
                "akurasi".into()
            } else {
                "mse".into()
            }
        }
        _ => return Err("Metrik harus teks".into()),
    };
    if !(if klasifikasi {
        matches!(
            metric.as_str(),
            "akurasi" | "accuracy" | "presisi" | "precision" | "recall" | "f1" | "f1_skor"
        )
    } else {
        matches!(metric.as_str(), "mse" | "mae" | "rmse" | "r2" | "r2_skor")
    }) {
        return Err(format!("Metrik {metric} tidak cocok dengan model"));
    }
    let folds = indeks(
        &y,
        k,
        opts.get("acak").is_some_and(Value::is_truthy),
        seed,
        strat,
    )?;
    let mut results = Vec::with_capacity(k);
    for (i, test) in folds.into_iter().enumerate() {
        let run = || -> Result<f64, String> {
            let mut mask = vec![false; n];
            for j in test {
                mask[j] = true;
            }
            let (mut a, mut b, mut ya, mut yb) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
            for (j, row) in x.data.chunks_exact(d).enumerate() {
                if mask[j] {
                    b.extend_from_slice(row);
                    yb.push(y[j]);
                } else {
                    a.extend_from_slice(row);
                    ya.push(y[j]);
                }
            }
            let mut train = MatraArray::baru(a, vec![ya.len(), d])?;
            let mut valid = MatraArray::baru(b, vec![yb.len(), d])?;
            for mut transform in pre.iter().cloned() {
                transform.sesuaikan(&train)?;
                train = transform.transformasi(&train)?;
                valid = transform.transformasi(&valid)?;
            }
            let mut model = base.clone();
            if matches!(model.jenis,JenisModel::KNN{k,..} if k==0||k>ya.len()) {
                return Err("k tetangga melebihi data latih atau nol".into());
            }
            model.latih(&train, Some(&ya))?;
            let pred = model.prediksi(&valid)?;
            if pred.data.iter().any(|x| !x.is_finite()) {
                return Err("Prediksi tidak hingga".into());
            }
            let value = skor(&metric, &yb, &pred.data)?;
            if !value.is_finite() {
                return Err("Skor tidak hingga".into());
            }
            Ok(value)
        };
        results.push(Value::Angka(
            run().map_err(|e| format!("Lipatan {}: {e}", i + 1))?,
        ));
    }
    Ok(results)
}

#[test]
fn lipatan_konsisten_dan_setiap_baris_diuji_sekali() {
    let y = [0., 0., 0., 0., 0., 1., 1., 1., 1., 1.];
    let a = indeks(&y, 3, true, 17, true).unwrap();
    assert_eq!(a, indeks(&y, 3, true, 17, true).unwrap());
    assert_ne!(a, indeks(&y, 3, true, 42, true).unwrap());
    for fold in &a {
        assert!(fold.iter().any(|&i| y[i] == 0.) && fold.iter().any(|&i| y[i] == 1.));
    }
    let mut all: Vec<_> = a.into_iter().flatten().collect();
    all.sort_unstable();
    assert_eq!(all, (0..y.len()).collect::<Vec<_>>());
}
