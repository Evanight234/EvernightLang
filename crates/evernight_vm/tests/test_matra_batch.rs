use evernight_vm::matra::{
    larik::MatraArray,
    pelatih::MatraPelatih,
    syaraf::{MatraJaringan, MatraLoss, MatraOptimizer},
};
use std::{cell::RefCell, rc::Rc};

fn identitas() -> MatraPelatih {
    let model = Rc::new(RefCell::new(MatraJaringan::new(vec![])));
    let sgd = MatraOptimizer::sgd(model.clone(), 0.01, None);
    MatraPelatih::new(model, Rc::new(RefCell::new(sgd)), MatraLoss::mse(), None)
}

#[test]
fn pasangan_multikolom_tetap_selaras() {
    let x = MatraArray::dari_vektor_2d((0..10).map(f64::from).collect(), 5, 2);
    for ukuran in [0, 1, 2, 5, 9] {
        let hasil = identitas()
            .latih(&x, &x, 3, ukuran, Some(&x), Some(&x))
            .unwrap();
        assert_eq!(hasil["rugi"], [0.; 3]);
        assert_eq!(hasil["rugi_val"], [0.; 3]);
    }
}

#[test]
fn tolak_target_pendek_dan_batch_kosong() {
    let x = MatraArray::dari_vektor_2d(vec![1., 2.], 2, 1);
    let y = MatraArray::dari_vektor_2d(vec![1.], 1, 1);
    let kosong = MatraArray::dari_vektor_2d(vec![], 0, 1);
    assert!(identitas().latih(&x, &y, 1, 1, None, None).is_err());
    assert!(identitas()
        .latih(&kosong, &kosong, 1, 0, None, None)
        .is_err());
}
