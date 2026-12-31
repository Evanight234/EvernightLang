use evernight_vm::matra::{
    metrik, KLipat, MatraArray, MatraLapisan, MatraLoss, MatraTransformer, TalaBayes,
};
use evernight_vm::Value;
use std::collections::HashMap;

#[test]
fn acuan_metrik_independen() {
    // TP=2,FP=1,FN=0 dan TP=0,FP=0,FN=1. Makro F1 = (4/5 + 0)/2.
    let y = [0., 0., 1.];
    let pred = [0., 0., 0.];
    assert!((metrik::f1_skor(&y, &pred, None).unwrap() - 0.4).abs() < 1e-12);
    assert_eq!(metrik::r2_skor(&[3., 3.], &[4., 4.]).unwrap(), 0.);
    assert_eq!(metrik::r2_skor(&[3., 3.], &[3., 3.]).unwrap(), 1.);
    assert!(metrik::mse(&[f64::NAN], &[1.]).is_err());
    assert_eq!(metrik::mae(&[1., 2.], &[4., 0.]).unwrap(), 2.5);
    assert_eq!(metrik::mse(&[1., 2.], &[4., 0.]).unwrap(), 6.5);
}

#[test]
fn gradien_vs_beda_tengah() {
    let x = MatraArray::dari_vektor_2d(vec![0.3, 0.7, 0.2, 0.8], 2, 2);
    let y = MatraArray::dari_vektor_2d(vec![0., 1., 1., 0.], 2, 2);
    for loss in [
        MatraLoss::mse(),
        MatraLoss::bce(),
        MatraLoss::cross_entropy(),
    ] {
        let g = loss.gradien(&x, &y).unwrap();
        for i in 0..4 {
            let mut a = x.clone();
            let mut b = x.clone();
            a.data[i] += 1e-6;
            b.data[i] -= 1e-6;
            let d = (loss.hitung(&a, &y).unwrap() - loss.hitung(&b, &y).unwrap()) / 2e-6;
            assert!((d - g.data[i]).abs() < 1e-7);
        }
    }
}

#[test]
fn tolak_dimensi_dan_data_rusak() {
    let x = MatraArray::dari_vektor_2d(vec![1., 2.], 1, 2);
    let y = MatraArray::dari_vektor_2d(vec![1., 2.], 2, 1);
    let mut t = MatraTransformer::standarisasi();
    t.sesuaikan(&y).unwrap();
    assert!(t.invers_transformasi(&x).is_err());
    let mut l = MatraLapisan::linear(2, 2, Some(1));
    l.maju(&x, true).unwrap();
    assert!(l.mundur(&y).is_err());
    assert!(MatraLoss::mse().hitung(&x, &y).is_err());
    assert!(KLipat::new(10, false, None).unwrap().split(3).is_empty());
}

#[test]
fn saran_deterministik_lintas_urutan_kunci() {
    let mut ruang = HashMap::new();
    ruang.insert("a".into(), vec![Value::Angka(2.), Value::Angka(3.)]);
    ruang.insert("b".into(), vec![Value::Angka(4.), Value::Angka(5.)]);
    let mut a = TalaBayes::new(ruang.clone(), 3, Some(u64::MAX));
    let mut b = TalaBayes::new(ruang.into_iter().collect(), 3, Some(u64::MAX));
    for i in 0..3 {
        let x = a.saran_parameter();
        let y = b.saran_parameter();
        assert_eq!(x, y);
        a.perbarui(x, i as f64);
        b.perbarui(y, i as f64);
    }
}
