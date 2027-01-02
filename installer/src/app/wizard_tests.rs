use super::*;
use eframe::App;
use std::time::Duration;
struct Wizard {
    app: Apl,
    ctx: egui::Context,
    size: egui::Vec2,
}
impl Wizard {
    fn new(mode: Mode) -> Self {
        let ctx = egui::Context::default();
        tema::pasang_font(&ctx);
        tema::pasang_gaya(&ctx);
        Self {
            app: Apl::baru(mode),
            ctx,
            size: egui::vec2(tema::LEBAR_MIN_WINDOW, tema::TINGGI_MIN_WINDOW),
        }
    }
    fn draw(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let mut frame = eframe::Frame::_new_kittest();
        self.app.logic(&self.ctx, &mut frame);
        let mut out = self.ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
                events,
                ..Default::default()
            },
            |ui| self.app.ui(ui, &mut frame),
        );
        out.textures_delta.clear();
        out
    }
    fn find(&mut self, label: &str) -> egui::Pos2 {
        self.draw(vec![]);
        std::thread::sleep(Duration::from_millis(400));
        self.draw(vec![]);
        let out = self.draw(vec![]);
        for s in out.shapes.iter().rev() {
            if let egui::Shape::Text(t) = &s.shape {
                if t.galley.text() == label
                    || (label == "Saya menyetujui" && t.galley.text().starts_with(label))
                {
                    let pos = t.pos + t.galley.size() * 0.5;
                    assert!(s.clip_rect.contains(pos), "terpotong: {label}");
                    return pos;
                }
            }
        }
        panic!("Tidak ditemukan: {label} {:?}", self.app.halaman)
    }
    fn click(&mut self, label: &str) {
        let pos = self.find(label);
        self.draw(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.draw(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }]);
        }
    }
    fn prepare(&mut self, machine: bool) {
        self.click("Lanjut");
        self.click("Lanjut");
        assert_eq!(self.app.halaman, Halaman::Lisensi);
        self.click("Saya menyetujui");
        assert!(self.app.setuju_lisensi);
        self.click("Lanjut");
        assert_eq!(self.app.halaman, Halaman::Tujuan);
        self.click("Kembali");
        assert_eq!(self.app.halaman, Halaman::Lisensi);
        self.click("Lanjut");
        assert_eq!(self.app.halaman, Halaman::Tujuan);
        if machine {
            self.click("Semua pengguna (per-machine, perlu izin admin)");
            assert!(self.app.rencana.per_mesin);
            assert_eq!(self.app.rencana.tujuan, Rencana::tujuan_default(true));
        }
        let good = self.app.rencana.tujuan.clone();
        self.app.rencana.tujuan = "relative".into();
        self.click("Lanjut");
        assert_eq!(self.app.halaman, Halaman::Tujuan);
        self.app.rencana.tujuan = good;
        self.click("Lanjut");
        assert_eq!(self.app.halaman, Halaman::SiapPasang);
        self.find("Pasang");
    }
    fn wait(&mut self) {
        let start = Instant::now();
        while self.app.halaman == Halaman::Memasang {
            assert!(start.elapsed().as_secs() < 120);
            self.draw(vec![]);
            std::thread::sleep(Duration::from_millis(40));
        }
        assert_eq!(self.app.halaman, Halaman::Selesai);
        assert!(self.app.selesai_ok, "{:?}", self.app.log);
    }
}
#[test]
fn wizard_navigation() {
    let mut w = Wizard::new(Mode::Pasang);
    w.prepare(false);
    let (tx, rx) = channel();
    drop(tx);
    w.app.pekerja = Some(rx);
    w.find("Pemasangan Gagal");
    assert!(!w.app.selesai_ok);
}
#[test]
#[ignore = "runner Windows sekali pakai"]
fn wizard_hosted() {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(
        std::env::var("EVE_RUNNER_TYPE").as_deref(),
        Ok("github-hosted")
    );
    run_install(false);
    assert!(pasang::adalah_admin(), "Runner harus sudah elevated");
    run_install(true);
}

fn run_install(machine: bool) {
    let mut w = Wizard::new(Mode::Pasang);
    w.size = egui::vec2(tema::LEBAR_WINDOW, tema::TINGGI_WINDOW);
    let root = Rencana::tujuan_default(machine);
    assert!(!root.exists());
    w.prepare(machine);
    assert_eq!(w.app.rencana.tujuan, root);
    let hive = if machine { "HKLM" } else { "HKCU" };
    let registered = || {
        std::process::Command::new("reg.exe")
            .args([
                "query",
                &format!(
                    r"{hive}\Software\Microsoft\Windows\CurrentVersion\Uninstall\EvernightLanguage"
                ),
                "/v",
                "InstallLocation",
            ])
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(!registered());
    let exe = w.app.rencana.exe();
    w.click("Pasang");
    w.wait();
    w.find("Pemasangan Selesai");
    assert!(registered());
    let project = w.app.rencana.tujuan.join("hello.eve");
    std::fs::write(&project, "cetak(6*7)").unwrap();
    let output = std::process::Command::new(&exe)
        .arg("run")
        .arg(&project)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "42");
    let mut u = Wizard::new(Mode::Copot);
    u.click("Copot");
    u.wait();
    u.find("Pencopotan Selesai");
    assert!(!registered());
    assert!(!root.join("uninstall.exe").exists());
    assert!(!exe.exists());
    assert_eq!(std::fs::read_to_string(project).unwrap(), "cetak(6*7)");
}

#[test]
fn tinjau_mesin_tidak_meneruskan_perintah() {
    let r = Rencana {
        per_mesin: true,
        tujuan: "C:\\Program Files\\O'Brien & Tes --silent \u{e9}".into(),
        tambah_path: false,
        asosiasi_eve: true,
        pasang_ekstensi: false,
        buat_pintasan: true,
    };
    let arg = r.argumen_mesin().unwrap();
    assert!(!arg.contains("--silent") && !arg.contains(' '));
    let restored = Rencana::tinjau_mesin(&arg).unwrap();
    assert_eq!(restored.tujuan, r.tujuan);
    assert!(restored.per_mesin && restored.asosiasi_eve && restored.buat_pintasan);
    assert!(!restored.tambah_path && !restored.pasang_ekstensi);
    for bad in [
        "--silent",
        "--tinjau-mesin=1",
        "--tinjau-mesin=1111ff",
        "--tinjau-mesin=11112e",
    ] {
        assert!(Rencana::tinjau_mesin(bad).is_none());
    }
}

#[test]
fn wizard_machine_navigation() {
    let mut w = Wizard::new(Mode::Pasang);
    w.size = egui::vec2(tema::LEBAR_WINDOW, tema::TINGGI_WINDOW);
    w.prepare(true);
}
