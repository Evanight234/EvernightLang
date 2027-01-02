//! Logika pemasangan installer (Fase 6F).
//!
//! Ini adalah pindahan dari `paket/evernight-0.1.0-windows-x64/install.ps1`
//! yang sudah terbukti bekerja (PATH, asosiasi `.eve`, deteksi editor,
//! uninstall). Ditulis ulang dalam Rust agar installer mandiri satu berkas.
//!
//! Operasi sistem memakai `reg.exe` dan PowerShell -- tanpa FFI, tanpa dependensi
//! tambahan, dan perilakunya sama dengan skrip yang sudah teruji.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const NAMA_PRODUK: &str = "EvernightLanguage";
pub const VERSI: &str = env!("CARGO_PKG_VERSION");
pub const PROGID: &str = "EvernightFile";
pub const LABEL_TIPE: &str = "Evernight files";
pub const KUNCI_UNINSTALL: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\EvernightLanguage";

/// Berkas yang dibawa installer (di-embed saat kompilasi).
pub struct Payload {
    pub evernight_exe: &'static [u8],
    pub vsix: &'static [u8],
    pub panduan: &'static [u8],
    pub icon_ico: &'static [u8],
    pub logo_png: &'static [u8],
    pub lisensi: &'static [u8],
    pub kill_cmd: &'static [u8],
    pub kill_ps1: &'static [u8],
    pub update_cmd: &'static [u8],
    pub update_ps1: &'static [u8],
}

/// Pilihan pengguna dari halaman wizard.
#[derive(Clone, Debug)]
pub struct Rencana {
    pub tujuan: PathBuf,
    pub per_mesin: bool,
    pub tambah_path: bool,
    pub asosiasi_eve: bool,
    pub pasang_ekstensi: bool,
    pub buat_pintasan: bool,
}

impl Default for Rencana {
    fn default() -> Self {
        Self {
            tujuan: PathBuf::new(),
            per_mesin: false,
            tambah_path: true,
            asosiasi_eve: true,
            pasang_ekstensi: true,
            buat_pintasan: true,
        }
    }
}

impl Rencana {
    /// Folder tujuan default untuk mode per-user.
    pub fn tujuan_default(per_mesin: bool) -> PathBuf {
        if per_mesin {
            PathBuf::from(r"C:\Program Files\Evernight")
        } else {
            let lokal = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
            Path::new(&lokal).join("Programs").join("Evernight")
        }
    }

    pub fn validasi_tujuan(&self) -> Result<(), String> {
        let p = &self.tujuan;
        if !p.is_absolute() || p.file_name().is_none() || p.components().any(|c| c == std::path::Component::ParentDir) {
            return Err("Pilih subfolder dengan jalur absolut tanpa '..'.".into());
        }
        if p.ancestors().any(|a| a.is_file()) {
            return Err("Tujuan melewati berkas, bukan folder.".into());
        }
        Ok(())
    }

    // Hanya data pilihan. Tidak meneruskan mode diam atau persetujuan lisensi.
    pub fn argumen_mesin(&self) -> Result<String, String> {
        self.validasi_tujuan()?;
        let path = self.tujuan.to_str().ok_or("Nama folder tidak valid")?;
        let flags = [self.tambah_path, self.asosiasi_eve, self.pasang_ekstensi, self.buat_pintasan];
        let mut data = String::from("--tinjau-mesin=");
        for flag in flags {
            data.push(if flag { '1' } else { '0' });
        }
        for byte in path.bytes() {
            use std::fmt::Write;
            write!(&mut data, "{byte:02x}").unwrap();
        }
        Ok(data)
    }

    pub fn tinjau_mesin(arg: &str) -> Option<Self> {
        let data = arg.strip_prefix("--tinjau-mesin=")?;
        let (flags, path) = data.split_at_checked(4)?;
        if !flags.bytes().all(|b| matches!(b, b'0' | b'1')) || !path.is_ascii() || path.len() % 2 != 0 {
            return None;
        }
        let bytes = (0..path.len()).step_by(2)
            .map(|i| u8::from_str_radix(&path[i..i+2], 16))
            .collect::<Result<Vec<_>, _>>().ok()?;
        let path = String::from_utf8(bytes).ok()?;
        if path.contains('\0') { return None; }
        let flags = flags.as_bytes();
        let plan = Self {
            per_mesin: true,
            tujuan: path.into(),
            tambah_path: flags[0] == b'1',
            asosiasi_eve: flags[1] == b'1',
            pasang_ekstensi: flags[2] == b'1',
            buat_pintasan: flags[3] == b'1',
        };
        plan.validasi_tujuan().ok()?;
        Some(plan)
    }

    /// Folder BIN hasil pemasangan.
    pub fn bin(&self) -> PathBuf {
        self.tujuan.join("bin")
    }

    pub fn exe(&self) -> PathBuf {
        self.bin().join("evernight.exe")
    }
}

/// Pesan kemajuan dari pekerja pemasangan ke UI.
#[derive(Debug, Clone)]
pub enum Pesan {
    Langkah { persen: f32, teks: String },
    Peringatan { teks: String },
    Selesai(Result<(), String>),
}

/// Editor keluarga VS Code yang terdeteksi.
#[derive(Clone, Debug)]
pub struct Editor {
    pub nama: String,
    pub cli: PathBuf,
}

/// Deteksi editor keluarga VS Code (logika sama dengan 6C).
///
/// Sengaja TIDAK memakai keberadaan folder data (`.cursor`, `.windsurf`) --
/// folder itu bisa ada tanpa aplikasi terpasang.
pub fn deteksi_editor() -> Vec<Editor> {
    const KANDIDAT: &[(&str, &str)] = &[
        (
            "Antigravity IDE",
            r"Programs\Antigravity IDE\bin\antigravity-ide.cmd",
        ),
        (
            "Visual Studio Code",
            r"Programs\Microsoft VS Code\bin\code.cmd",
        ),
        (
            "VS Code Insiders",
            r"Programs\Microsoft VS Code Insiders\bin\code-insiders.cmd",
        ),
        ("Cursor", r"Programs\cursor\resources\app\bin\cursor.cmd"),
        ("Windsurf", r"Programs\Windsurf\bin\windsurf.cmd"),
        ("VSCodium", r"Programs\VSCodium\bin\codium.cmd"),
    ];

    let lokal = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let mut hasil = Vec::new();
    for (nama, relatif) in KANDIDAT {
        let path = Path::new(&lokal).join(relatif);
        if path.exists() {
            hasil.push(Editor {
                nama: nama.to_string(),
                cli: path,
            });
        }
    }
    hasil
}

// ---------------------------------------------------------------------------
// Pemasangan
// ---------------------------------------------------------------------------

/// Jalankan seluruh rangkaian pemasangan. Melaporkan kemajuan lewat `lapor`.
pub fn jalankan(
    rencana: &Rencana,
    payload: &Payload,
    lapor: &mut dyn FnMut(Pesan),
) -> Result<(), String> {
    rencana.validasi_tujuan()?;
    let total = 8.0f32;
    let mut n = 0.0f32;
    // Helper: majukan langkah lalu lapor. Ditulis sebagai fungsi bebas agar
    // tidak menahan borrow `lapor` (yang juga dipakai untuk pesan peringatan).
    fn maju(n: &mut f32, total: f32, lapor: &mut dyn FnMut(Pesan), teks: &str) {
        *n += 1.0;
        lapor(Pesan::Langkah {
            persen: (*n / total).min(1.0),
            teks: teks.to_string(),
        });
    }

    maju(&mut n, total, lapor, "Menyiapkan folder tujuan...");
    maju(&mut n, total, lapor, "Menyalin evernight.exe...");
    let vsix_path = salin_payload(&rencana.tujuan, payload)?;
    maju(&mut n, total, lapor, "Menyalin aset & dokumentasi...");

    // Salin installer ini sendiri sebagai `uninstall.exe` di folder instalasi.
    // Pola standar installer: entri "Apps & Features" tetap berfungsi walau
    // Setup.exe asli sudah dipindahkan atau dihapus oleh pengguna.
    let diri = std::env::current_exe().map_err(|e| e.to_string())?;
    let copot = rencana.tujuan.join("uninstall.exe");
    if copot.symlink_metadata().is_ok() && !berkas_biasa(&copot) {
        return Err(format!("Uninstaller tidak valid: {}", copot.display()));
    }
    fs::copy(&diri, &copot).map_err(|e| format!("Gagal menyalin uninstaller: {e}"))?;

    // 3. PATH
    maju(&mut n, total, lapor, "Mengatur PATH...");
    if rencana.tambah_path {
        let bin = rencana.bin().to_string_lossy().to_string();
        if let Err(e) = tambah_path(&bin, rencana.per_mesin) {
            // PATH gagal tidak fatal -- beri tahu lewat teks langkah berikutnya.
            lapor(Pesan::Langkah {
                persen: (n / total).min(1.0),
                teks: format!("Peringatan PATH: {}", e),
            });
        }
    }

    // 4. Asosiasi berkas .eve
    maju(&mut n, total, lapor, "Mengasosiasikan berkas .eve...");
    if rencana.asosiasi_eve {
        if let Err(e) = asosiasi_eve(rencana) {
            lapor(Pesan::Langkah {
                persen: (n / total).min(1.0),
                teks: format!("Peringatan asosiasi: {}", e),
            });
        }
    }

    // 5. Ekstensi editor
    maju(&mut n, total, lapor, "Memasang ekstensi editor...");
    if rencana.pasang_ekstensi {
        for ed in deteksi_editor() {
            if pasang_ekstensi(&ed, &vsix_path).is_ok() {
                // Ikut mengaktifkan tema ikon agar `.eve` langsung tampil.
                let _ = aktifkan_icon_theme(&ed);
            } else {
                lapor(Pesan::Peringatan {
                    teks: format!("Gagal memasang ekstensi di {}", ed.nama),
                });
            }
        }
    }

    // 6. Pintasan
    maju(&mut n, total, lapor, "Membuat pintasan...");
    if rencana.buat_pintasan {
        let _ = buat_pintasan(rencana);
    }

    // 7. Daftarkan di Apps & Features
    maju(&mut n, total, lapor, "Mendaftarkan di Apps & Features...");
    daftar_uninstall(rencana).map_err(|e| format!("Gagal mendaftarkan uninstaller: {}", e))?;

    // 8. Daftarkan function `kill` di PowerShell profile
    maju(&mut n, total, lapor, "Mendaftarkan perintah kill di PowerShell...");
    let _ = daftarkan_kill_ps1();

    Ok(())
}

// ---------------------------------------------------------------------------
// PowerShell profile — function `kill` untuk override alias bawaan
// ---------------------------------------------------------------------------

/// Marker untuk menandai blok kill function di $PROFILE.
const KILL_PS1_MENERIMA: &str = "# >>> EvernightLanguage kill function";
const KILL_PS1_AKHIR: &str = "# <<< EvernightLanguage kill function";

/// Daftarkan function `kill` ke $PROFILE pengguna agar `kill evernight system`
/// bisa dijalankan dari PowerShell tanpa error alias `Stop-Process`.
fn daftarkan_kill_ps1() -> Result<(), String> {
    let profile = powershell_profile()?;
    if let Some(isi) = fs::read_to_string(&profile).ok() {
        if isi.contains(KILL_PS1_MENERIMA) {
            return Ok(()); // sudah terdaftar
        }
    }

    let fungsi = format!(
        "\n{menerima}\n\
         Remove-Item alias:kill -ErrorAction SilentlyContinue\n\
         function kill {{\n\
         \x20   param(\n\
         \x20       [Parameter(Position=0)] $Name,\n\
         \x20       [Parameter(Position=1, ValueFromRemainingArguments)] $Remaining\n\
         \x20   )\n\
         \x20   if ($Name -eq 'evernight') {{\n\
         \x20       $regPath = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\EvernightLanguage'\n\
         \x20       $lokasi = (Get-ItemProperty -Path $regPath -ErrorAction SilentlyContinue).InstallLocation\n\
         \x20       if (-not $lokasi) {{ $lokasi = Join-Path $env:LOCALAPPDATA 'Programs\\Evernight' }}\n\
         \x20       $uninstall = Join-Path $lokasi 'uninstall.exe'\n\
         \x20       if (Test-Path $uninstall) {{ & $uninstall --uninstall @Remaining }}\n\
         \x20       else {{ Write-Host '  EvernightLanguage tidak terpasang.' }}\n\
         \x20   }} else {{\n\
         \x20       Stop-Process -Name $Name @Remaining\n\
         \x20   }}\n\
         }}\n\
         {akhir}\n",
        menerima = KILL_PS1_MENERIMA,
        akhir = KILL_PS1_AKHIR,
    );

    if let Some(induk) = profile.parent() {
        let _ = fs::create_dir_all(induk);
    }
    fs::write(&profile, fungsi).map_err(|e| format!("Gagal menulis $PROFILE: {}", e))
}

/// Hapus function `kill` dari $PROFILE pengguna.
fn hapus_kill_ps1() {
    let Some(profile) = powershell_profile().ok() else {
        return;
    };
    let Ok(isi) = fs::read_to_string(&profile) else {
        return;
    };
    let awal = isi.find(KILL_PS1_MENERIMA);
    let akhir = isi.find(KILL_PS1_AKHIR);
    if let (Some(_a), Some(k)) = (awal, akhir) {
        // Ambil baris setelah marker akhir.
        let sisa = &isi[k + KILL_PS1_AKHIR.len()..];
        let sisa = sisa.trim_start_matches('\n');
        let baru = format!("{}\n", sisa.trim_end());
        let _ = fs::write(&profile, baru);
    }
}

/// Lokasi $PROFILE pengguna (CurrentUserAllHosts).
fn powershell_profile() -> Result<std::path::PathBuf, String> {
    let keluaran = powershell("$PROFILE.CurrentUserAllHosts")?;
    let path = keluaran.trim().to_string();
    if path.is_empty() {
        Err("Tidak bisa menentukan lokasi $PROFILE".to_string())
    } else {
        Ok(std::path::PathBuf::from(path))
    }
}

// ---------------------------------------------------------------------------
// PATH
// ---------------------------------------------------------------------------

/// Tambahkan folder `bin` ke PATH pengguna (atau mesin bila elevated).
///
/// Idempoten: bila sudah terdaftar, tidak menambah apa pun.
pub fn tambah_path(bin: &str, per_mesin: bool) -> Result<(), String> {
    let skop = if per_mesin { "Machine" } else { "User" };
    let skrip = format!(
        "$s='{skop}'; $b='{bin}'; \
         $p=[Environment]::GetEnvironmentVariable('Path',$s); \
         if ($null -eq $p) {{ $p='' }}; \
         $ada = ($p -split ';') | Where-Object {{ $_ -ne '' -and $_.TrimEnd('\\') -ieq $b.TrimEnd('\\') }}; \
         if ($ada) {{ Write-Output 'SUDAH' }} else {{ \
           $baru = if ($p -eq '') {{ $b }} else {{ $p.TrimEnd(';') + ';' + $b }}; \
           [Environment]::SetEnvironmentVariable('Path',$baru,$s); Write-Output 'DITAMBAH' }}",
        skop = skop,
        bin = bin.replace('\'', "''")
    );
    let keluaran = powershell(&skrip)?;
    if keluaran.contains("DITAMBAH") || keluaran.contains("SUDAH") {
        Ok(())
    } else {
        Err(format!("keluaran tak terduga: {}", keluaran.trim()))
    }
}

/// Cabut folder `bin` dari PATH pengguna/mesin.
pub fn hapus_path(bin: &str, per_mesin: bool) -> Result<(), String> {
    let skop = if per_mesin { "Machine" } else { "User" };
    let skrip = format!(
        "$s='{skop}'; $b='{bin}'; \
         $p=[Environment]::GetEnvironmentVariable('Path',$s); \
         if ($null -eq $p) {{ return }}; \
         $bagian = ($p -split ';') | Where-Object {{ $_ -ne '' -and $_.TrimEnd('\\') -ine $b.TrimEnd('\\') }}; \
         [Environment]::SetEnvironmentVariable('Path', ($bagian -join ';'), $s)",
        skop = skop,
        bin = bin.replace('\'', "''")
    );
    powershell(&skrip).map(|_| ())
}

// ---------------------------------------------------------------------------
// Asosiasi berkas .eve
// ---------------------------------------------------------------------------

/// Daftarkan asosiasi `.eve` â†’ "Evernight files" pada hive pengguna.
pub fn asosiasi_eve(rencana: &Rencana) -> Result<(), String> {
    let exe = rencana.exe().to_string_lossy().to_string();
    let ikon = rencana
        .tujuan
        .join("assets")
        .join("icon.ico")
        .to_string_lossy()
        .to_string();

    reg_add(r"HKCU\Software\Classes\.eve", None, PROGID)?;
    reg_add(r"HKCU\Software\Classes\EvernightFile", None, LABEL_TIPE)?;
    reg_add(
        r"HKCU\Software\Classes\EvernightFile\DefaultIcon",
        None,
        &ikon,
    )?;
    reg_add(
        r"HKCU\Software\Classes\EvernightFile\shell\open\command",
        None,
        &format!("\"{}\" run \"%1\"", exe),
    )?;

    // Beri tahu Explorer agar ikon/label langsung diperbarui.
    let _ = powershell(
        "Add-Type -Namespace W -Name S -MemberDefinition \
         '[DllImport(\"shell32.dll\")] public static extern void SHChangeNotify(int e,uint f,IntPtr a,IntPtr b);'; \
         [W.S]::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)",
    );

    Ok(())
}

/// Cabut asosiasi `.eve` yang kita buat.
pub fn hapus_asosiasi_eve() -> Result<(), String> {
    let _ = reg_delete(r"HKCU\Software\Classes\.eve");
    let _ = reg_delete(r"HKCU\Software\Classes\EvernightFile");
    let _ = reg_delete(r"HKCU\Software\Classes\Applications\evernight.exe");
    let _ = powershell(
        "Add-Type -Namespace W -Name S -MemberDefinition \
         '[DllImport(\"shell32.dll\")] public static extern void SHChangeNotify(int e,uint f,IntPtr a,IntPtr b);'; \
         [W.S]::SHChangeNotify(0x08000000,0,[IntPtr]::Zero,[IntPtr]::Zero)",
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Ekstensi editor
// ---------------------------------------------------------------------------

/// Pasang `.vsix` ke satu editor memakai CLI-nya.
///
/// Beberapa CLI menulis peringatan ke stderr walau berhasil, jadi keberhasilan
/// ditentukan dari keluaran + kode keluar, bukan dari ada/tidaknya stderr.
pub fn pasang_ekstensi(editor: &Editor, vsix: &Path) -> Result<(), String> {
    let mut cmd = Command::new(&editor.cli);
    cmd.arg("--install-extension").arg(vsix).arg("--force");
    let keluaran = tanpa_jendela(&mut cmd)
        .output()
        .map_err(|e| format!("Gagal menjalankan {}: {}", editor.nama, e))?;

    let gabung = format!(
        "{}{}",
        String::from_utf8_lossy(&keluaran.stdout),
        String::from_utf8_lossy(&keluaran.stderr)
    );
    if gabung.contains("successfully installed")
        || gabung.contains("already installed")
        || keluaran.status.success()
    {
        Ok(())
    } else {
        Err(format!("{} menolak pemasangan", editor.nama))
    }
}

/// Copot ekstensi dari satu editor.
pub fn copot_ekstensi(editor: &Editor) -> Result<(), String> {
    let mut cmd = Command::new(&editor.cli);
    cmd.arg("--uninstall-extension")
        .arg("satriyo.evernight-language");
    let keluaran = tanpa_jendela(&mut cmd)
        .output()
        .map_err(|e| format!("Gagal menjalankan {}: {}", editor.nama, e))?;
    let gabung = format!(
        "{}{}",
        String::from_utf8_lossy(&keluaran.stdout),
        String::from_utf8_lossy(&keluaran.stderr)
    );
    if gabung.contains("not installed") || gabung.contains("not found") {
        return Ok(());
    }
    if keluaran.status.success() {
        Ok(())
    } else {
        Err(format!("{} gagal mencopot", editor.nama))
    }
}

/// Tulis/atur `workbench.iconTheme` ke `evernight-icons` pada settings editor,
/// agar ikon berkas `.eve` langsung tampil tanpa langkah manual.
pub fn aktifkan_icon_theme(editor: &Editor) -> Result<(), String> {
    let Some(settings) = berkas_settings(editor) else {
        return Ok(());
    };
    if let Some(induk) = settings.parent() {
        let _ = fs::create_dir_all(induk);
    }
    let isi = fs::read_to_string(&settings).unwrap_or_default();
    let baru = ganti_icon_theme(&isi);
    fs::write(settings, baru).map_err(|e| format!("Gagal menulis settings: {}", e))
}

/// Ganti/sisipkan `"workbench.iconTheme": "evernight-icons"` dalam teks JSON.
/// Tanpa dependensi JSON, cukup manipulasi teks untuk satu kunci.
fn ganti_icon_theme(isi: &str) -> String {
    ganti_icon_theme_nilai(isi, "evernight-icons")
}

/// Saat uninstall, kembalikan tema ikon ke bawaan editor agar tidak "nol ikon".
fn nonaktifkan_icon_theme(editor: &Editor) {
    if let Some(settings) = berkas_settings(editor) {
        if let Ok(isi) = fs::read_to_string(&settings) {
            let _ = fs::write(settings, ganti_icon_theme_nilai(&isi, "default"));
        }
    }
}

fn ganti_icon_theme_nilai(isi: &str, nilai_baru: &str) -> String {
    let kunci = "\"workbench.iconTheme\"";
    let nilai = format!("\"{}\"", nilai_baru);
    if let Some(awal) = isi.find(kunci) {
        let setelah = &isi[awal + kunci.len()..];
        if let Some(i_kutip) = setelah.find('"') {
            let kutip = awal + kunci.len() + i_kutip;
            if let Some(i_tutup) = isi[kutip + 1..].find('"') {
                let tutup = kutip + 1 + i_tutup;
                return format!("{}{}{}", &isi[..kutip], nilai, &isi[tutup + 1..]);
            }
        }
        return isi.to_string();
    }
    if isi.trim().is_empty() || isi.trim() == "{}" || isi[isi.find('{').map_or(0, |p| p + 1)..].trim_start() == "}" {
        format!("{{\n  {}: {}\n}}\n", kunci, nilai)
    } else {
        let pos = isi.find('{').map_or(0, |p| p + 1);
        format!("{}\n  {}: {},{}", &isi[..pos], kunci, nilai, &isi[pos..])
    }
}

/// Lokasi `settings.json` user tiap editor keluarga VS Code (via APPDATA).
fn berkas_settings(editor: &Editor) -> Option<PathBuf> {
    const FOLDER_DATA: &[(&str, &str)] = &[
        ("Antigravity IDE", "Antigravity"),
        ("Visual Studio Code", "Code"),
        ("VS Code Insiders", "Code - Insiders"),
        ("Cursor", "Cursor"),
        ("Windsurf", "Windsurf"),
        ("VSCodium", "VSCodium"),
    ];
    let appdata = std::env::var("APPDATA").ok()?;
    let sub = FOLDER_DATA
        .iter()
        .find(|(nama, _)| *nama == editor.nama)?
        .1;
    Some(
        Path::new(&appdata)
            .join(sub)
            .join("User")
            .join("settings.json"),
    )
}

// ---------------------------------------------------------------------------
// Pintasan
// ---------------------------------------------------------------------------

/// Buat pintasan Start Menu ke folder instalasi.
fn buat_pintasan(rencana: &Rencana) -> Result<(), String> {
    let menu = std::env::var("APPDATA").unwrap_or_default();
    let dir = Path::new(&menu)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(NAMA_PRODUK);
    fs::create_dir_all(&dir).map_err(|e| format!("Gagal membuat folder Start Menu: {}", e))?;

    let lnk = dir.join(format!("{}.lnk", NAMA_PRODUK));
    let target = rencana.exe().to_string_lossy().to_string();
    let ikon = rencana
        .tujuan
        .join("assets")
        .join("icon.ico")
        .to_string_lossy()
        .to_string();

    let skrip = format!(
        "$w=New-Object -ComObject WScript.Shell; \
         $s=$w.CreateShortcut('{lnk}'); \
         $s.TargetPath='{target}'; \
         $s.WorkingDirectory='{kerja}'; \
         $s.IconLocation='{ikon}'; \
         $s.Description='{nama} - Bahasa pemrograman Indonesia'; \
         $s.Save()",
        lnk = lnk.to_string_lossy().replace('\'', "''"),
        target = target.replace('\'', "''"),
        kerja = rencana.tujuan.to_string_lossy().replace('\'', "''"),
        ikon = ikon.replace('\'', "''"),
        nama = NAMA_PRODUK
    );
    powershell(&skrip).map(|_| ())
}

fn hapus_pintasan() {
    let menu = std::env::var("APPDATA").unwrap_or_default();
    let dir = Path::new(&menu)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(NAMA_PRODUK);
    if !menu.is_empty() && direktori_biasa(&dir) {
        let _ = fs::remove_file(dir.join(format!("{NAMA_PRODUK}.lnk")));
        let _ = fs::remove_dir(dir);
    }
}

// ---------------------------------------------------------------------------
// Registrasi Apps & Features
// ---------------------------------------------------------------------------

/// Daftarkan produk di *Apps & Features* (hive pengguna).
///
/// Catatan: entri per-user (HKCU) tidak ditampilkan di semua versi Windows.
/// Untuk pemasangan per-machine, kunci HKLM dipakai sebagai gantinya.
fn daftar_uninstall(rencana: &Rencana) -> Result<(), String> {
    let kunci = kunci_uninstall(rencana.per_mesin);
    let ukuran = hitung_ukuran(&rencana.tujuan);
    // Pencopotan dijalankan oleh `uninstall.exe` (salinan installer ini sendiri),
    // BUKAN `evernight.exe` — compiler tidak mengenal flag `--uninstall`.
    let copot_exe = rencana.tujuan.join("uninstall.exe");
    let exe = if copot_exe.exists() {
        copot_exe.to_string_lossy().to_string()
    } else {
        // Cadangan: jalankan installer yang sedang berjalan.
        std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| rencana.exe().to_string_lossy().to_string())
    };
    let ikon = rencana
        .tujuan
        .join("assets")
        .join("icon.ico")
        .to_string_lossy()
        .to_string();

    reg_add(&kunci, Some("DisplayName"), NAMA_PRODUK)?;
    reg_add(&kunci, Some("DisplayVersion"), VERSI)?;
    reg_add(&kunci, Some("Publisher"), "Satriyo")?;
    reg_add(&kunci, Some("DisplayIcon"), &ikon)?;
    reg_add(
        &kunci,
        Some("UninstallString"),
        &format!("\"{}\" --uninstall", exe),
    )?;
    reg_add(
        &kunci,
        Some("QuietUninstallString"),
        &format!("\"{}\" --uninstall --diam", exe),
    )?;
    reg_add(
        &kunci,
        Some("InstallLocation"),
        &rencana.tujuan.to_string_lossy(),
    )?;
    reg_add(&kunci, Some("NoModify"), "1")?;
    reg_add(&kunci, Some("NoRepair"), "1")?;
    reg_add(&kunci, Some("EstimatedSize"), &ukuran.to_string())?;
    Ok(())
}

fn kunci_uninstall(per_mesin: bool) -> String {
    if per_mesin {
        r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\EvernightLanguage".to_string()
    } else {
        KUNCI_UNINSTALL.to_string()
    }
}

/// Ukuran folder dalam KB (dipakai `EstimatedSize`).
fn hitung_ukuran(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(isi) = fs::read_dir(dir) {
        for e in isi.flatten() {
            if let Ok(m) = e.metadata() {
                if m.is_dir() {
                    total += hitung_ukuran(&e.path());
                } else {
                    total += m.len();
                }
            }
        }
    }
    total / 1024
}

// ---------------------------------------------------------------------------
// Pencopotan
// ---------------------------------------------------------------------------

/// Jalankan pencopotan penuh.
///
/// Bila `hapus_ekstensi` true, copot juga ekstensi editor dari semua editor
/// yang terdeteksi. Bila false, pertahankan ekstensi.
pub fn copot(hapus_ekstensi: bool, lapor: &mut dyn FnMut(Pesan)) -> Result<(), String> {
    let (tujuan, per_mesin) = baca_install_location()
        .ok_or("Lokasi instalasi tidak ditemukan di registri")?;
    if tujuan.exists() && !direktori_biasa(&tujuan) {
        return Err("Lokasi instalasi tidak valid".into());
    }

    lapor(Pesan::Langkah {
        persen: 0.2,
        teks: "Mencabut asosiasi berkas...".to_string(),
    });
    hapus_asosiasi_eve()?;

    lapor(Pesan::Langkah {
        persen: 0.4,
        teks: "Mencabut PATH...".to_string(),
    });
    let bin = tujuan.join("bin").to_string_lossy().to_string();
    let _ = hapus_path(&bin, per_mesin);

    if hapus_ekstensi {
        lapor(Pesan::Langkah {
            persen: 0.6,
            teks: "Mencopot ekstensi editor...".to_string(),
        });
        for ed in deteksi_editor() {
            let _ = copot_ekstensi(&ed);
            nonaktifkan_icon_theme(&ed);
        }
    }
    hapus_pintasan();

    lapor(Pesan::Langkah {
        persen: 0.8,
        teks: "Menghapus registri...".to_string(),
    });
    // Keep the uninstall entry until payload removal succeeds.

    // Hapus function `kill` dari $PROFILE PowerShell.
    hapus_kill_ps1();

    lapor(Pesan::Langkah {
        persen: 0.9,
        teks: "Menghapus berkas program...".to_string(),
    });
    if tujuan.exists() {
        hapus_payload(&tujuan, &crate::muat_payload())?;
        let uninstaller = tujuan.join("uninstall.exe");
        if let Ok(diri) = std::env::current_exe() {
            if berkas_biasa(&uninstaller) && uninstaller.canonicalize().is_ok_and(|u| diri.canonicalize().is_ok_and(|d| d == u))
            {
                jadwalkan_hapus_diri(&uninstaller)?;
            } else if berkas_biasa(&uninstaller) && fs::read(&diri).is_ok_and(|data| sama(&uninstaller, &data)) {
                fs::remove_file(&uninstaller).map_err(|e| e.to_string())?;
            }
        }
        let _ = fs::remove_dir(&tujuan); // Only if empty.
    }
    reg_delete(&kunci_uninstall(per_mesin))
}

const SUBDIR: [&str; 4] = ["bin", "assets", "docs", "extensions"];

fn daftar_payload(payload: &Payload) -> Vec<(String, &'static [u8])> {
    vec![
        ("bin/evernight.exe".into(), payload.evernight_exe),
        ("bin/kill.cmd".into(), payload.kill_cmd),
        ("bin/kill.ps1".into(), payload.kill_ps1),
        ("bin/update.cmd".into(), payload.update_cmd),
        ("bin/update.ps1".into(), payload.update_ps1),
        ("assets/icon.ico".into(), payload.icon_ico),
        ("assets/logo.png".into(), payload.logo_png),
        ("docs/PANDUAN.txt".into(), payload.panduan),
        ("LICENSE".into(), payload.lisensi),
        (format!("extensions/evernight-language-{VERSI}.vsix"), payload.vsix),
    ]
}

fn biasa(path: &Path, dir: bool) -> bool {
    let Ok(meta) = path.symlink_metadata() else { return false };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 { return false; } // reparse point
    }
    if dir { meta.is_dir() } else { meta.is_file() }
}
fn direktori_biasa(path: &Path) -> bool { biasa(path, true) }
fn berkas_biasa(path: &Path) -> bool { biasa(path, false) }

fn sama(path: &Path, expected: &[u8]) -> bool {
    path.metadata().is_ok_and(|m| m.len() == expected.len() as u64)
        && fs::read(path).is_ok_and(|data| data == expected)
}

fn salin_payload(dir: &Path, payload: &Payload) -> Result<PathBuf, String> {
    for name in std::iter::once("").chain(SUBDIR) {
        let path = dir.join(name);
        fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if !direktori_biasa(&path) {
            return Err(format!("Folder tidak valid: {}",path.display()));
        }
    }
    for (name, data) in daftar_payload(payload) {
        let path = dir.join(&name);
        if path.symlink_metadata().is_ok() && !berkas_biasa(&path) {
            return Err(format!("Berkas tidak valid: {}",path.display()));
        }
        // Panduan yang sudah ada dapat memuat catatan pengguna.
        if name == "docs/PANDUAN.txt" {
            use std::io::Write;
            match fs::File::create_new(&path) {
                Ok(mut file) => file.write_all(data).map_err(|e| e.to_string())?,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && berkas_biasa(&path) => {}
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
            continue;
        }
        fs::write(&path, data).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(dir.join(format!("extensions/evernight-language-{VERSI}.vsix")))
}

fn hapus_payload(dir: &Path, payload: &Payload) -> Result<(), String> {
    if !direktori_biasa(dir) { return Err("Folder instalasi tidak valid".into()); }
    for (name, data) in daftar_payload(payload) {
        let path = dir.join(name);
        if path.parent().is_some_and(direktori_biasa) && berkas_biasa(&path) && sama(&path, data) {
            fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    for sub in SUBDIR {
        let path = dir.join(sub);
        if direktori_biasa(&path) { let _ = fs::remove_dir(path); }
    }
    Ok(())
}

// Remove only the running uninstaller, never a tree. Pass paths as data.
fn jadwalkan_hapus_diri(exe: &Path) -> Result<(), String> {
    // Windows may retain the image lock briefly after the parent exits.
    // Wait only for this installed copy, never remove other directory contents.
    let mut cmd = Command::new("powershell.exe");
    cmd.current_dir(std::env::temp_dir())
        .env("EVE_SETUP_FILE", exe)
        .stdin(std::process::Stdio::null())
        .args(["-NoProfile", "-NonInteractive", "-Command", r#"
            $ErrorActionPreference = 'Stop'
            $f = $env:EVE_SETUP_FILE
            if ([IO.Path]::GetFileName($f) -ne 'uninstall.exe') { exit 1 }
            # PowerShell 7 callers may not expose Windows PowerShell modules.
            function Digest([string]$path) {
                $sha = [System.Security.Cryptography.SHA256]::Create()
                try {
                    $stream = [IO.File]::OpenRead($path)
                    try { [Convert]::ToBase64String($sha.ComputeHash($stream)) }
                    finally { $stream.Dispose() }
                } finally { $sha.Dispose() }
            }
            $hash = Digest $f
            for ($i = 0; $i -lt 60; $i++) {
                if (-not [IO.File]::Exists($f)) { exit 0 }
                if ((Digest $f) -ne $hash) { exit 1 }
                try {
                    [IO.File]::Delete($f)
                    break
                } catch {
                    [Threading.Thread]::Sleep(250)
                }
            }
            if ([IO.File]::Exists($f)) { exit 1 }
            try { [IO.Directory]::Delete([IO.Path]::GetDirectoryName($f), $false) } catch [IO.IOException] { }
        "#]);
    tanpa_jendela(&mut cmd).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Baca lokasi pemasangan dari registri uninstall.
fn baca_install_location() -> Option<(PathBuf, bool)> {
    let diri = std::env::current_exe().ok()?.canonicalize().ok()?;
    let mut found = None;
    for machine in [false, true] {
        let Ok(output) = reg_query(&kunci_uninstall(machine), "InstallLocation") else { continue };
        let Some((_, raw)) = output.lines().find(|l| l.contains("InstallLocation"))
            .and_then(|line| line.split_once("REG_SZ")) else { continue };
        let dir = PathBuf::from(raw.trim());
        if !dir.is_absolute() || dir.parent().is_none() { continue; }
        if dir.join("uninstall.exe").canonicalize().is_ok_and(|u| u == diri) {
            return Some((dir, machine));
        }
        found.get_or_insert((dir, machine));
    }
    found
}

// ---------------------------------------------------------------------------
// Utilitas Windows
// ---------------------------------------------------------------------------

/// Bendera `CreateProcess` agar program yang dipanggil TIDAK memunculkan
/// jendela console (CMD) sama sekali.
///
/// Tanpa ini, installer GUI akan berkedip hitam setiap kali memanggil
/// `reg.exe`, `powershell.exe`, atau `net.exe`.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Siapkan `Command` agar tidak memunculkan jendela console.
///
/// Di non-Windows, ini tidak melakukan apa-apa.
fn tanpa_jendela(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Jalankan PowerShell tanpa jendela, kembalikan stdout+stderr.
fn powershell(skrip: &str) -> Result<String, String> {
    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        skrip,
    ]);
    let keluaran = tanpa_jendela(&mut cmd)
        .output()
        .map_err(|e| format!("PowerShell tidak dapat dijalankan: {}", e))?;
    let mut gabung = String::from_utf8_lossy(&keluaran.stdout).to_string();
    gabung.push_str(&String::from_utf8_lossy(&keluaran.stderr));
    Ok(gabung)
}

/// `reg add` -- tulis nilai registri.
fn reg_add(kunci: &str, nama: Option<&str>, nilai: &str) -> Result<(), String> {
    let mut cmd = Command::new("reg");
    cmd.args(["add", kunci]);
    match nama {
        Some(n) => {
            cmd.args(["/v", n]);
        }
        None => {
            cmd.args(["/ve"]);
        }
    }
    cmd.args(["/t", "REG_SZ", "/d", nilai, "/f"]);

    let keluaran = tanpa_jendela(&mut cmd)
        .output()
        .map_err(|e| format!("reg add gagal dijalankan: {}", e))?;
    if keluaran.status.success() {
        Ok(())
    } else {
        Err(format!(
            "reg add {} ditolak: {}",
            kunci,
            String::from_utf8_lossy(&keluaran.stderr).trim()
        ))
    }
}

/// `reg query` -- baca nilai registri.
fn reg_query(kunci: &str, nama: &str) -> Result<String, String> {
    let mut cmd = Command::new("reg");
    cmd.args(["query", kunci, "/v", nama]);
    let keluaran = tanpa_jendela(&mut cmd)
        .output()
        .map_err(|e| format!("reg query gagal dijalankan: {}", e))?;
    Ok(String::from_utf8_lossy(&keluaran.stdout).to_string())
}

/// `reg delete` -- hapus kunci/nilai.
fn reg_delete(kunci: &str) -> Result<(), String> {
    let mut cmd = Command::new("reg");
    cmd.args(["delete", kunci, "/f"]);
    let _ = tanpa_jendela(&mut cmd).output();
    Ok(())
}

/// Apakah proses berjalan dengan hak administrator.
pub fn adalah_admin() -> bool {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn IsUserAnAdmin() -> i32;
    }
    // SAFETY: API Windows tanpa argumen; memeriksa token aktif, bukan layanan Server.
    unsafe { IsUserAnAdmin() != 0 }
}

/// Jalankan ulang installer dengan elevasi UAC.
pub fn jalankan_ulang_elevasi(rencana: &Rencana) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("Tidak tahu lokasi sendiri: {e}"))?;
    let arg = rencana.argumen_mesin()?;
    let skrip = format!(
        "Start-Process -FilePath '{}' -ArgumentList '{arg}' -Verb RunAs -ErrorAction Stop; Write-Output 'EVE_STARTED'",
        exe.to_string_lossy().replace('\'', "''")
    );
    let output = powershell(&skrip)?;
    if !output.lines().any(|line| line.trim() == "EVE_STARTED") {
        return Err("Izin administrator dibatalkan atau gagal. Coba lagi atau pilih Hanya saya.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pemasangan_dan_copot_menjaga_data_pengguna() {
        let root = std::env::temp_dir().join(format!("evernight-setup-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let payload = crate::muat_payload();
        let vsix = salin_payload(&root, &payload).unwrap();
        assert!(sama(&vsix, payload.vsix));
        for (name, data) in daftar_payload(&payload) {
            assert!(sama(&root.join(name), data));
        }
        let note = root.join("bin/proyek.eve");
        let guide = root.join("docs/PANDUAN.txt");
        fs::write(&note, "cetak(42)").unwrap();
        fs::write(&guide, "catatan pribadi").unwrap();
        salin_payload(&root, &payload).unwrap();
        assert_eq!(fs::read_to_string(&guide).unwrap(), "catatan pribadi");
        hapus_payload(&root, &payload).unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), "cetak(42)");
        assert_eq!(fs::read_to_string(&guide).unwrap(), "catatan pribadi");
        assert!(!vsix.exists() && !root.join("bin/evernight.exe").exists());
        fs::remove_file(note).unwrap();
        fs::remove_file(guide).unwrap();
        fs::remove_dir(root.join("docs")).unwrap();
        fs::remove_dir(root.join("bin")).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn tujuan_default_per_user_berada_di_localappdata() {
        let t = Rencana::tujuan_default(false);
        let s = t.to_string_lossy().to_lowercase();
        assert!(s.contains("programs"), "{}", s);
        assert!(s.contains("evernight"), "{}", s);
    }

    #[test]
    fn tujuan_default_per_mesin_di_program_files() {
        let t = Rencana::tujuan_default(true);
        assert_eq!(t, PathBuf::from(r"C:\Program Files\Evernight"));
    }

    #[test]
    fn rencana_default_semua_tugas_aktif() {
        let r = Rencana::default();
        assert!(r.tambah_path);
        assert!(r.asosiasi_eve);
        assert!(r.pasang_ekstensi);
        assert!(r.buat_pintasan);
        assert!(!r.per_mesin);
    }

    #[test]
    fn bin_dan_exe_konsisten() {
        let mut r = Rencana::default();
        r.tujuan = PathBuf::from(r"C:\X\Evernight");
        assert_eq!(r.bin(), PathBuf::from(r"C:\X\Evernight\bin"));
        assert_eq!(r.exe(), PathBuf::from(r"C:\X\Evernight\bin\evernight.exe"));
    }

    #[test]
    fn kunci_uninstall_berbeda_per_mode() {
        assert!(kunci_uninstall(false).starts_with("HKCU"));
        assert!(kunci_uninstall(true).starts_with("HKLM"));
    }

    #[test]
    fn icon_theme_disetel_ke_evernight() {
        let hasil = ganti_icon_theme("");
        assert!(hasil.contains("\"workbench.iconTheme\": \"evernight-icons\""));
        // Membuat objek kosong menghasilkan JSON valid (tanpa koma menggantung).
        assert!(serde_trail(&ganti_icon_theme("{}")));
    }

    #[test]
    fn icon_theme_mengganti_nilai_yang_sudah_ada() {
        let isi = r#"{
  "workbench.iconTheme": "vscode-icons",
  "editor.fontSize": 14
}"#;
        let hasil = ganti_icon_theme(isi);
        assert!(hasil.contains("\"workbench.iconTheme\": \"evernight-icons\""));
        assert!(!hasil.contains("vscode-icons"));
        assert!(hasil.contains("editor.fontSize"));
    }

    #[test]
    fn icon_theme_disispkan_setelah_tanda_buka() {
        let isi = "{\"a\": 1}";
        let hasil = ganti_icon_theme(isi);
        assert!(hasil.contains("\"workbench.iconTheme\": \"evernight-icons\""));
        assert!(hasil.contains("\"a\": 1"));
    }

    /// Cek ringan tidak ada ",\n}" (koma sebelum tutup) atau dapat diurai serde.
    fn serde_trail(s: &str) -> bool {
        !s.contains(",\n}")
    }
}
