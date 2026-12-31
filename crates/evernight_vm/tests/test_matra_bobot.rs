use evernight_vm::matra::{MatraArray, MatraJaringan, MatraLapisan};
use std::{fs, process::Command};
const LEGACY:&str="EVERNIGHT_MATRA_MODEL_V1\r\nJUMLAH_PARAM:2\r\nPARAM:bobot:2,1:2\r\n1.0000000000000000,2.0000000000000000\r\nPARAM:bias:1,1:1\r\n3.0000000000000000\r\n";

fn model() -> MatraJaringan {
    MatraJaringan::new(vec![MatraLapisan::linear(2, 1, Some(17))])
}

#[test]
fn muat_transaksional_dan_kompatibel() {
    let path = std::env::temp_dir().join(format!("matra-validasi-{}.matra", std::process::id()));
    let mut m = model();
    fs::write(&path, LEGACY).unwrap();
    m.muat(&path).unwrap();
    let x = MatraArray::dari_vektor_2d(vec![1., 2.], 1, 2);
    assert_eq!(m.prediksi(&x).unwrap().data, [8.]);
    for invalid in [
        LEGACY.replace("JUMLAH_PARAM:2", "JUMLAH_PARAM:1"),
        LEGACY.replace("bobot:2,1:2", "bobot:1,2:2"),
        LEGACY.replace("bobot:2,1:2", "bobot:2,1:9"),
        LEGACY.replace("bobot:", "lain:"),
        LEGACY.split("PARAM:bias").next().unwrap().to_string(),
        LEGACY.replace("3.0000000000000000", "NaN"),
        LEGACY.replace("3.0000000000000000", "inf"),
        LEGACY.replace("3.0000000000000000", "x"),
        LEGACY.replace("3.0000000000000000", &"9".repeat(10000)),
        format!("{LEGACY}PARAM:bias:1,1:1\n0\n"),
    ] {
        fs::write(&path, invalid.replacen("1.0000000000000000", "99", 1)).unwrap();
        assert!(m.muat(&path).is_err());
        assert_eq!(m.prediksi(&x).unwrap().data, [8.]);
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn simpan_dan_baca_di_proses_baru() {
    let mut m = model();
    if let Some(path) = std::env::var_os("EVERNIGHT_BOBOT_UJI_CHILD") {
        m.muat(path).unwrap();
        assert_eq!(m.parameter_mut()[0].data, [1e-25, 2.]);
        let x = MatraArray::dari_vektor_2d(vec![0., 2.], 1, 2);
        assert_eq!(m.prediksi(&x).unwrap().data, [7.]);
        return;
    }
    let path = std::env::temp_dir().join(format!("matra-proses-{}.matra", std::process::id()));
    fs::write(&path, LEGACY).unwrap();
    m.muat(&path).unwrap();
    m.parameter_mut()[0].data[0] = 1e-25;
    m.simpan(&path).unwrap();
    let before = fs::read(&path).unwrap();
    m.parameter_mut()[1].data[0] = f64::NAN;
    assert!(m.simpan(&path).is_err());
    assert_eq!(before, fs::read(&path).unwrap());
    let status = Command::new(std::env::current_exe().unwrap())
        .env("EVERNIGHT_BOBOT_UJI_CHILD", &path)
        .args(["--exact", "simpan_dan_baca_di_proses_baru"])
        .status()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(status.success());
}
