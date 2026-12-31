mod builtins;
mod methods;
mod native;
use crate::bytecode::{Chunk, OpCode};

use crate::compiler::Compiler;

use crate::matra::{
    JenisTransformer, MatraArray, MatraCallback, MatraJaringan, MatraLapisan, MatraLoss,
    MatraModel, MatraOptimizer, MatraPelatih, MatraPlot, MatraTabel, MatraTransformer,
    PencarianKisi, PipaKerja, Smote, TalaBayes,
};

use crate::value::{ClosureObj, GlobalEnv, GlobalEnvRef, UpvalueObj, UpvalueRef, Value};

use evernight_core::errors::EvernightError;

use evernight_core::{Lexer, Parser};

use std::cell::RefCell;

use std::collections::{HashMap, HashSet};

use std::fs;

use std::path::{Path, PathBuf};

use std::rc::Rc;

struct CallFrame {
    chunk: Rc<Chunk>,

    ip: usize,

    stack_base: usize,

    closure: Option<Rc<ClosureObj>>,

    globals: GlobalEnvRef,

    module_path: Option<String>,
}

#[derive(Clone)]
struct Handler {
    frame_depth: usize,

    catch_ip: usize,

    stack_len: usize,

    pending_len: usize,
}

enum PendingMode {
    Peta,

    Saring,

    Lipat,

    Setiap,
}

struct PendingCback {
    mode: PendingMode,

    func: Rc<ClosureObj>,

    sisa: std::vec::IntoIter<Value>,

    hasil: Vec<Value>,

    akum: Value,

    terakhir: Value,

    base_depth: usize,
}

impl PendingCback {
    fn akum_ada(&self) -> bool {
        matches!(self.mode, PendingMode::Lipat)
    }
}

pub struct Vm {
    cycles: crate::cycles::Cycles,
    stack: Vec<Value>,

    globals: GlobalEnvRef,

    frames: Vec<CallFrame>,

    open_upvalues: Vec<UpvalueRef>,

    handlers: Vec<Handler>,

    unwind_barrier: usize,

    input_queue: Vec<String>,

    pending: Vec<PendingCback>,

    entry_dir: PathBuf,

    import_cache: HashMap<String, Value>,

    importing: HashSet<String>,

    program_args: Vec<String>,

    captured_output: Option<Vec<String>>,

    /// Mode 6D-1: cetak setiap instruksi bytecode ke stderr saat dieksekusi.
    pub debug_trace: bool,

    /// Mode 6D-2: hitung frekuensi opcode + waktu eksekusi.
    pub profile_mode: bool,

    opcode_counts: [usize; 256],

    elapsed_ms: Option<f64>,
}

// Unwinding lintas fungsi memakai frame_depth pada Handler & unwind_barrier.

macro_rules! raise {
    ($self:ident, $chunk:ident, $code:expr, $msg:expr, $line:expr) => {
        match $self.raise(&$chunk, $code, $msg, $line) {
            Ok(()) => continue,

            Err(e) => return Err(e),
        }
    };
}

impl Drop for Vm {
    fn drop(&mut self) {
        self.release_session();
    }
}
impl Vm {
    fn release_session(&mut self) {
        self.stack.clear();
        self.frames.clear();
        self.open_upvalues.clear();
        self.pending.clear();
        self.import_cache.clear();

        // Jika semua pemilik lain adalah fungsi privat milik lingkungan ini,
        // rantai dapat diputus langsung. Alias, ekspor, dan pinjaman aktif
        // harus tetap melalui penelusuran akar di kolektor.
        let private = self.globals.try_borrow_mut().is_ok_and(|mut env| {
            let owners = Rc::strong_count(&self.globals);
            if owners > 1 {
                let internal = env
                    .values
                    .values()
                    .filter(|v| {
                        let Value::Fungsi(f) = v else { return false };
                        Rc::strong_count(f) == 1
                            && f.globals
                                .as_ref()
                                .is_some_and(|g| Rc::ptr_eq(g, &self.globals))
                    })
                    .count();
                if owners != 1 + internal {
                    return false;
                }
            }
            *env = GlobalEnv::default();
            true
        });
        if !private {
            self.cycles.watch(&self.globals);
        }
        if !private || Rc::weak_count(&self.globals) > 0 {
            self.globals = Default::default();
        }
        self.cycles.collect();
    }

    pub fn new() -> Self {
        Self {
            cycles: Default::default(),
            stack: Vec::new(),

            globals: Rc::new(RefCell::new(GlobalEnv::default())),

            frames: Vec::new(),

            open_upvalues: Vec::new(),

            handlers: Vec::new(),

            unwind_barrier: 0,

            input_queue: Vec::new(),

            pending: Vec::new(),

            entry_dir: PathBuf::from("."),

            import_cache: HashMap::new(),

            importing: HashSet::new(),

            program_args: Vec::new(),

            captured_output: None,

            debug_trace: false,

            profile_mode: false,

            opcode_counts: [0; 256],

            elapsed_ms: None,
        }
    }

    pub fn with_dir(dir: impl Into<PathBuf>) -> Self {
        let mut vm = Self::new();

        vm.entry_dir = dir.into();

        vm
    }

    pub fn set_args(&mut self, args: Vec<String>) {
        self.program_args = args;
    }

    pub(crate) fn push_val(&mut self, val: Value) {
        self.stack.push(val);
    }

    pub(crate) fn tulis_output(&mut self, line: String) {
        if let Some(ref mut out) = self.captured_output {
            out.push(line);
        } else {
            println!("{}", line);
        }
    }

    pub(crate) fn entry_dir(&self) -> &std::path::Path {
        &self.entry_dir
    }

    /// Pastikan path berada di dalam direktori program (sandbox).
    /// Untuk tulis: cari parent yang ada, canonicalize, lalu cek.
    pub(crate) fn resolve_sandbox(&self, path: &str) -> Result<PathBuf, EvernightError> {
        let raw_target = Path::new(path);

        let target = if raw_target.is_relative() {
            self.entry_dir.join(raw_target)
        } else {
            raw_target.to_path_buf()
        };

        if target.is_symlink() && !target.exists() {
            return Err(EvernightError::bahaya(
                "SECURITY",
                0,
                0,
                "Tautan tidak valid",
            ));
        }
        let base = if target.exists() {
            target.canonicalize().map_err(|e| {
                EvernightError::bahaya(
                    "FILE",
                    0,
                    0,
                    format!("Gagal resolve path '{}': {}", path, e),
                )
            })?
        } else {
            let p = target.parent().unwrap_or(Path::new("."));

            let parent = if p.as_os_str().is_empty() {
                Path::new(".")
            } else {
                p
            };

            let canon_parent = if parent.exists() {
                parent.canonicalize().map_err(|e| {
                    EvernightError::bahaya(
                        "FILE",
                        0,
                        0,
                        format!("Gagal resolve path '{}': {}", path, e),
                    )
                })?
            } else {
                return Err(EvernightError::bahaya(
                    "FILE",
                    0,
                    0,
                    format!("Direktori '{}' tidak ditemukan", parent.display()),
                ));
            };

            let name = target.file_name().unwrap_or_default();

            canon_parent.join(name)
        };

        let entry = self.entry_dir.canonicalize().map_err(|e| {
            EvernightError::bahaya(
                "FILE",
                0,
                0,
                format!("Gagal resolve direktori program: {}", e),
            )
        })?;

        if !base.starts_with(&entry) {
            return Err(EvernightError::bahaya(
                "SECURITY",
                0,
                0,
                format!("Akses ditolak: '{}' berada di luar direktori program", path),
            ));
        }

        Ok(base)
    }

    pub fn set_capture_output(&mut self, enable: bool) {
        if enable {
            self.captured_output = Some(Vec::new());
        } else {
            self.captured_output = None;
        }
    }

    pub fn take_captured_output(&mut self) -> Vec<String> {
        self.captured_output.take().unwrap_or_default()
    }

    pub fn get_captured_output(&self) -> Option<&[String]> {
        self.captured_output.as_deref()
    }

    /// Mendorong input untuk unit test (baca/baca_angka memakai ini
    /// sebelum membaca stdin proses). Input diambil berurutan FIFO.
    pub fn push_input(&mut self, line: impl Into<String>) {
        self.input_queue.push(line.into());
    }

    pub fn run(&mut self, chunk: Chunk) -> Result<Value, EvernightError> {
        self.release_session();
        self.handlers.clear();
        self.unwind_barrier = 0;
        self.importing.clear();

        self.opcode_counts = [0; 256];

        let mulai = self.profile_mode.then(std::time::Instant::now);

        let hasil = self.execute(chunk);

        self.elapsed_ms = mulai.map(|t| t.elapsed().as_secs_f64() * 1000.0);
        self.cycles.collect();
        hasil
    }

    pub fn run_incremental(&mut self, chunk: Chunk) -> Result<Value, EvernightError> {
        self.stack.clear();

        self.frames.clear();

        self.open_upvalues.clear();

        self.handlers.clear();

        self.unwind_barrier = 0;

        self.pending.clear();

        self.importing.clear();

        self.opcode_counts = [0; 256];

        let mulai = self.profile_mode.then(std::time::Instant::now);

        let hasil = self.execute(chunk);

        self.elapsed_ms = mulai.map(|t| t.elapsed().as_secs_f64() * 1000.0);
        self.cycles.collect();
        hasil
    }

    /// Laporan profil (6D-2): opcode terurut dari yang paling sering dieksekusi.
    /// Mengembalikan `(waktu_ms, total_instruksi, daftar (nama_opcode, jumlah))`.
    pub fn profile_summary(&self) -> (f64, usize, Vec<(&'static str, usize)>) {
        let total: usize = self.opcode_counts.iter().sum();

        let mut daftar: Vec<(&'static str, usize)> = self
            .opcode_counts
            .iter()
            .enumerate()
            .filter(|(_, &n)| n > 0)
            .filter_map(|(b, &n)| OpCode::from_u8(b as u8).map(|o| (o.name(), n)))
            .collect();

        daftar.sort_by_key(|(_, n)| std::cmp::Reverse(*n));

        (self.elapsed_ms.unwrap_or(0.0), total, daftar)
    }

    fn execute(&mut self, chunk: Chunk) -> Result<Value, EvernightError> {
        self.frames.push(CallFrame {
            chunk: Rc::new(chunk),

            ip: 0,

            stack_base: 0,

            closure: None,

            globals: self.globals.clone(),

            module_path: None,
        });

        self.run_until_frame_depth(0, 0)
    }

    fn run_until_frame_depth(
        &mut self,
        target_depth: usize,
        target_pending_len: usize,
    ) -> Result<Value, EvernightError> {
        while self.frames.len() > target_depth || self.pending.len() > target_pending_len {
            if self.pending_last_selesai() {
                self.lanjutkan_pending();

                continue;
            }

            let rchunk = self.frames.last().unwrap().chunk.clone();

            let chunk = &rchunk;

            let ip = self.frames.last().unwrap().ip;

            if ip >= chunk.code.len() {
                raise!(
                    self,
                    rchunk,
                    "RUNTIME",
                    "Program melewati batas bytecode",
                    0
                );
            }

            let opcode = chunk.code[ip];

            let line = chunk.lines[ip];

            self.frames.last_mut().unwrap().ip += 1;

            if self.debug_trace {
                let nama = OpCode::from_u8(opcode)
                    .map(|o| o.name())
                    .unwrap_or("TAKDIKENAL");

                eprintln!("[{:04}] baris {:4} | {}", ip, line, nama);
            }

            if self.profile_mode {
                self.opcode_counts[opcode as usize] += 1;
            }

            match OpCode::from_u8(opcode) {
                Some(OpCode::Konstanta) => {
                    let idx = self.read_u16(chunk);

                    let val = chunk.constants[idx as usize].clone();

                    self.stack.push(val);
                }

                Some(OpCode::Pop) => {
                    self.stack.pop();
                }

                Some(OpCode::Dup) => {
                    let val = self.stack.last().cloned().unwrap();

                    self.stack.push(val);
                }

                Some(OpCode::KeTeks) => {
                    let val = self.stack.pop().unwrap_or(Value::Kosong);
                    self.stack.push(Value::Teks(val.to_string()));
                }

                Some(OpCode::GabungTeks) => {
                    let count = self.read_u16(chunk) as usize;
                    let start = self.stack.len().saturating_sub(count);
                    let parts: Vec<Value> = self.stack.drain(start..).collect();
                    let mut out = String::new();
                    for p in parts {
                        out.push_str(&p.to_string());
                    }
                    self.stack.push(Value::Teks(out));
                }

                Some(OpCode::AmbilLokal) => {
                    let slot = self.read_u16(chunk) as usize;

                    let base = self.stack_base();

                    let idx = base + slot;

                    let val = if idx < self.stack.len() {
                        self.stack[idx].clone()
                    } else {
                        Value::Kosong
                    };

                    self.stack.push(val);
                }

                Some(OpCode::SimpanLokal) => {
                    let slot = self.read_u16(chunk) as usize;

                    let base = self.stack_base();

                    let val = self.stack.pop().unwrap();

                    let idx = base + slot;

                    while self.stack.len() <= idx {
                        self.stack.push(Value::Kosong);
                    }

                    self.stack[idx] = val;
                }

                Some(OpCode::AmbilGlobalNama) => {
                    let idx = self.read_u16(chunk);

                    let name = match &chunk.constants[idx as usize] {
                        Value::Teks(s) => s,

                        _ => {
                            raise!(self, rchunk, "TYPE", "Bukan nama variabel", line);
                        }
                    };

                    let val_opt = self
                        .frames
                        .last()
                        .unwrap()
                        .globals
                        .borrow()
                        .values
                        .get(name)
                        .cloned();
                    if let Some(val) = val_opt {
                        self.stack.push(val);
                    } else {
                        raise!(
                            self,
                            rchunk,
                            "VARIABLE",
                            &format!("Variabel '{}' tidak didefinisikan", name),
                            line
                        );
                    }
                }

                Some(OpCode::SimpanGlobalNama) => {
                    let idx = self.read_u16(chunk);

                    let name = match &chunk.constants[idx as usize] {
                        Value::Teks(s) => s.clone(),

                        _ => {
                            raise!(self, rchunk, "TYPE", "Bukan nama variabel", line);
                        }
                    };

                    let val = self.stack.pop().unwrap();

                    let genv = self.frames.last().unwrap().globals.clone();
                    let is_const = genv.borrow().consts.contains(&name);
                    if is_const {
                        raise!(
                            self,
                            rchunk,
                            "VARIABLE",
                            &format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            line
                        );
                    }

                    genv.borrow_mut().values.insert(name, val);
                }

                Some(OpCode::DeklarasiKonstantaGlobal) => {
                    let idx = self.read_u16(chunk);

                    let name = match &chunk.constants[idx as usize] {
                        Value::Teks(s) => s.clone(),

                        _ => {
                            raise!(self, rchunk, "TYPE", "Bukan nama variabel", line);
                        }
                    };

                    let val = self.stack.pop().unwrap();

                    let genv = self.frames.last().unwrap().globals.clone();
                    let is_const = genv.borrow().consts.contains(&name);
                    if is_const {
                        raise!(
                            self,
                            rchunk,
                            "VARIABLE",
                            &format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            line
                        );
                    }

                    let mut g = genv.borrow_mut();
                    g.values.insert(name.clone(), val);
                    g.consts.insert(name);
                }

                Some(OpCode::AmbilGlobal) => {
                    let idx = self.read_u16(chunk);

                    let name = match &chunk.constants[idx as usize] {
                        Value::Teks(s) => s.clone(),

                        _ => {
                            raise!(self, rchunk, "TYPE", "Bukan nama variabel", line);
                        }
                    };

                    let val_opt = self
                        .frames
                        .last()
                        .unwrap()
                        .globals
                        .borrow()
                        .values
                        .get(&name)
                        .cloned();
                    if let Some(val) = val_opt {
                        self.stack.push(val);
                    } else {
                        raise!(
                            self,
                            rchunk,
                            "VARIABLE",
                            &format!("Variabel '{}' tidak didefinisikan", name),
                            line
                        );
                    }
                }

                Some(OpCode::SimpanGlobal) => {
                    let idx = self.read_u16(chunk);

                    let name = match &chunk.constants[idx as usize] {
                        Value::Teks(s) => s.clone(),

                        _ => {
                            raise!(self, rchunk, "TYPE", "Bukan nama variabel", line);
                        }
                    };

                    let val = self.stack.pop().unwrap();

                    let genv = self.frames.last().unwrap().globals.clone();
                    let is_const = genv.borrow().consts.contains(&name);
                    if is_const {
                        raise!(
                            self,
                            rchunk,
                            "VARIABLE",
                            &format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            line
                        );
                    }

                    genv.borrow_mut().values.insert(name, val);
                }

                Some(OpCode::AmbilUpvalue) => {
                    let idx = self.read_u16(chunk) as usize;
                    let uv = self
                        .frames
                        .last()
                        .unwrap()
                        .closure
                        .as_ref()
                        .unwrap()
                        .upvalues[idx]
                        .clone();
                    let val = match &*uv.borrow() {
                        UpvalueObj::Terbuka(slot) => self.stack[*slot].clone(),
                        UpvalueObj::Tertutup(v) => v.clone(),
                    };
                    self.stack.push(val);
                }

                Some(OpCode::SimpanUpvalue) => {
                    let idx = self.read_u16(chunk) as usize;
                    let val = self.stack.pop().unwrap();
                    let uv = self
                        .frames
                        .last()
                        .unwrap()
                        .closure
                        .as_ref()
                        .unwrap()
                        .upvalues[idx]
                        .clone();
                    let mut uv_ref = uv.borrow_mut();
                    match &mut *uv_ref {
                        UpvalueObj::Terbuka(slot) => {
                            self.stack[*slot] = val;
                        }
                        UpvalueObj::Tertutup(v) => {
                            *v = val;
                        }
                    }
                }

                Some(OpCode::TutupUpvalue) => {
                    if !self.stack.is_empty() {
                        self.close_upvalues(self.stack.len() - 1);
                        self.stack.pop();
                    }
                }

                Some(OpCode::Tambah) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Angka(a + b));
                        }

                        (Value::Larik(a), Value::Larik(b)) => {
                            match a.borrow().tambah(&b.borrow()) {
                                Ok(res) => {
                                    self.stack.push(Value::Larik(Rc::new(RefCell::new(res))))
                                }

                                Err(e) => raise!(self, rchunk, "TYPE", &e, line),
                            }
                        }

                        (Value::Larik(a), Value::Angka(b)) => {
                            let res = a.borrow().tambah_skalar(*b);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        (Value::Angka(a), Value::Larik(b)) => {
                            let res = b.borrow().tambah_skalar(*a);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        (Value::Teks(a), b) => {
                            self.stack.push(Value::Teks(format!("{}{}", a, b)));
                        }

                        (a, Value::Teks(b)) => {
                            self.stack.push(Value::Teks(format!("{}{}", a, b)));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '+' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Kurang) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Angka(a - b));
                        }

                        (Value::Larik(a), Value::Larik(b)) => {
                            match a.borrow().kurang(&b.borrow()) {
                                Ok(res) => {
                                    self.stack.push(Value::Larik(Rc::new(RefCell::new(res))))
                                }

                                Err(e) => raise!(self, rchunk, "TYPE", &e, line),
                            }
                        }

                        (Value::Larik(a), Value::Angka(b)) => {
                            let res = a.borrow().kurang_skalar(*b);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        (Value::Angka(a), Value::Larik(b)) => {
                            let res = b.borrow().negatif().tambah_skalar(*a);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '-' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Kali) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Angka(a * b));
                        }

                        (Value::Larik(a), Value::Larik(b)) => match a.borrow().kali(&b.borrow()) {
                            Ok(res) => self.stack.push(Value::Larik(Rc::new(RefCell::new(res)))),

                            Err(e) => raise!(self, rchunk, "TYPE", &e, line),
                        },

                        (Value::Larik(a), Value::Angka(b)) => {
                            let res = a.borrow().kali_skalar(*b);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        (Value::Angka(a), Value::Larik(b)) => {
                            let res = b.borrow().kali_skalar(*a);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        (Value::Daftar(d), Value::Angka(n))
                        | (Value::Angka(n), Value::Daftar(d)) => {
                            if !n.is_finite() || n.fract() != 0.0 {
                                raise!(
                                    self,
                                    rchunk,
                                    "TYPE",
                                    "Pengali pengulangan daftar harus berupa bilangan bulat",
                                    line
                                );
                            }
                            let count = *n as i64;
                            if count <= 0 {
                                self.stack
                                    .push(Value::Daftar(Rc::new(RefCell::new(Vec::new()))));
                            } else {
                                let src = d.borrow();
                                let ulang = count as usize;
                                let total = src.len().saturating_mul(ulang);
                                if total > 10_000_000 {
                                    raise!(
                                        self,
                                        rchunk,
                                        "MEMORY",
                                        "Ukuran pengulangan daftar melebihi batas memori",
                                        line
                                    );
                                }
                                let mut res = Vec::with_capacity(total);
                                for _ in 0..ulang {
                                    res.extend(src.iter().cloned());
                                }
                                self.stack.push(Value::Daftar(Rc::new(RefCell::new(res))));
                            }
                        }

                        (Value::Teks(s), Value::Angka(n)) | (Value::Angka(n), Value::Teks(s)) => {
                            if !n.is_finite() || n.fract() != 0.0 {
                                raise!(
                                    self,
                                    rchunk,
                                    "TYPE",
                                    "Pengali pengulangan teks harus berupa bilangan bulat",
                                    line
                                );
                            }
                            let count = *n as i64;
                            if count <= 0 {
                                self.stack.push(Value::Teks(String::new()));
                            } else {
                                let ulang = count as usize;
                                if s.len().saturating_mul(ulang) > 10_000_000 {
                                    raise!(
                                        self,
                                        rchunk,
                                        "MEMORY",
                                        "Panjang pengulangan teks melebihi batas memori",
                                        line
                                    );
                                }
                                self.stack.push(Value::Teks(s.repeat(ulang)));
                            }
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '*' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Bagi) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            if *b == 0.0 {
                                raise!(self, rchunk, "DIVISION", "Pembagian dengan nol", line);
                            }

                            self.stack.push(Value::Angka(a / b));
                        }

                        (Value::Larik(a), Value::Larik(b)) => match a.borrow().bagi(&b.borrow()) {
                            Ok(res) => self.stack.push(Value::Larik(Rc::new(RefCell::new(res)))),

                            Err(e) => raise!(self, rchunk, "DIVISION", &e, line),
                        },

                        (Value::Larik(a), Value::Angka(b)) => {
                            if *b == 0.0 {
                                raise!(self, rchunk, "DIVISION", "Pembagian dengan nol", line);
                            }

                            match a.borrow().bagi_skalar(*b) {
                                Ok(res) => {
                                    self.stack.push(Value::Larik(Rc::new(RefCell::new(res))))
                                }

                                Err(e) => raise!(self, rchunk, "DIVISION", &e, line),
                            }
                        }

                        (Value::Angka(a), Value::Larik(b)) => {
                            let b_arr = b.borrow();

                            let mut data = Vec::with_capacity(b_arr.data.len());

                            for item in &b_arr.data {
                                if *item == 0.0 {
                                    raise!(
                                        self,
                                        rchunk,
                                        "DIVISION",
                                        "Pembagian dengan nol pada elemen larik",
                                        line
                                    );
                                }

                                data.push(*a / *item);
                            }

                            let res = MatraArray {
                                bentuk: b_arr.bentuk.clone(),

                                data,
                            };

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '/' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Modulo) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            if *b == 0.0 {
                                raise!(self, rchunk, "DIVISION", "Pembagian dengan nol", line);
                            }

                            self.stack.push(Value::Angka(a % b));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '%' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Pangkat) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Angka(a.powf(*b)));
                        }

                        (Value::Larik(a), Value::Angka(b)) => {
                            let res = a.borrow().pangkat_skalar(*b);

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '**' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Negatif) => {
                    let val = self.stack.pop().unwrap();

                    match val {
                        Value::Angka(n) => {
                            self.stack.push(Value::Angka(-n));
                        }

                        Value::Larik(l) => {
                            let res = l.borrow().negatif();

                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '-' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::SamaDengan) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    self.stack.push(Value::Bolean(left == right));
                }

                Some(OpCode::TidakSama) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    self.stack.push(Value::Bolean(left != right));
                }

                Some(OpCode::KurangDari) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Bolean(a < b));
                        }

                        (Value::Teks(a), Value::Teks(b)) => {
                            self.stack.push(Value::Bolean(a < b));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '<' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::KurangSama) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Bolean(a <= b));
                        }

                        (Value::Teks(a), Value::Teks(b)) => {
                            self.stack.push(Value::Bolean(a <= b));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '<=' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::LebihDari) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Bolean(a > b));
                        }

                        (Value::Teks(a), Value::Teks(b)) => {
                            self.stack.push(Value::Bolean(a > b));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '>' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::LebihSama) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Angka(a), Value::Angka(b)) => {
                            self.stack.push(Value::Bolean(a >= b));
                        }

                        (Value::Teks(a), Value::Teks(b)) => {
                            self.stack.push(Value::Bolean(a >= b));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator '>=' tidak valid untuk tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Dalam) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    match (&left, &right) {
                        (Value::Teks(a), Value::Teks(b)) => {
                            self.stack.push(Value::Bolean(b.contains(a.as_str())));
                        }

                        (val, Value::Daftar(list)) => {
                            let found = list.borrow().iter().any(|item| nilai_sama(item, val));
                            self.stack.push(Value::Bolean(found));
                        }

                        (Value::Teks(k), Value::Kamus(map)) => {
                            let found = map.borrow().contains_key(k.as_str());
                            self.stack.push(Value::Bolean(found));
                        }

                        (_, Value::Teks(_)) => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Pencarian dalam teks membutuhkan substring bertipe teks",
                                line
                            );
                        }

                        (_, Value::Kamus(_)) => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Pencarian dalam kamus membutuhkan kunci bertipe teks",
                                line
                            );
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Operator 'dalam' membutuhkan teks, daftar, atau kamus di sisi kanan",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Dan) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    self.stack
                        .push(Value::Bolean(left.is_truthy() && right.is_truthy()));
                }

                Some(OpCode::Atau) => {
                    let right = self.stack.pop().unwrap();

                    let left = self.stack.pop().unwrap();

                    self.stack
                        .push(Value::Bolean(left.is_truthy() || right.is_truthy()));
                }

                Some(OpCode::Bukan) => {
                    let val = self.stack.pop().unwrap();

                    self.stack.push(Value::Bolean(!val.is_truthy()));
                }

                Some(OpCode::Lompat) => {
                    let offset = self.read_i16(chunk);

                    let ip = self.current_ip();

                    self.frames.last_mut().unwrap().ip = (ip as isize + offset as isize) as usize;
                }

                Some(OpCode::LompatJikaSalah) => {
                    let offset = self.read_i16(chunk);

                    let val = self.stack.pop().unwrap();

                    if !val.is_truthy() {
                        let ip = self.current_ip();

                        self.frames.last_mut().unwrap().ip =
                            (ip as isize + offset as isize) as usize;
                    }
                }

                Some(OpCode::LompatJikaBenar) => {
                    let offset = self.read_i16(chunk);

                    let val = self.stack.pop().unwrap();

                    if val.is_truthy() {
                        let ip = self.current_ip();

                        self.frames.last_mut().unwrap().ip =
                            (ip as isize + offset as isize) as usize;
                    }
                }

                Some(OpCode::Loop) => {
                    let offset = self.read_i16(chunk);

                    let ip = self.current_ip();

                    self.frames.last_mut().unwrap().ip = (ip as isize - offset as isize) as usize;
                }

                Some(OpCode::LompatJikaBukanKosong) => {
                    let offset = self.read_i16(chunk);
                    let is_not_null = !matches!(self.stack.last(), Some(Value::Kosong) | None);
                    if is_not_null {
                        let ip = self.current_ip();
                        self.frames.last_mut().unwrap().ip =
                            (ip as isize + offset as isize) as usize;
                    }
                }

                Some(OpCode::LompatJikaKosong) => {
                    let offset = self.read_i16(chunk);
                    let is_null = matches!(self.stack.last(), Some(Value::Kosong) | None);
                    if is_null {
                        let ip = self.current_ip();
                        self.frames.last_mut().unwrap().ip =
                            (ip as isize + offset as isize) as usize;
                    }
                }

                Some(OpCode::Panggil) => {
                    let arg_count = self.read_u8(chunk) as usize;

                    if self.stack.len() < arg_count + 1 {
                        raise!(
                            self,
                            rchunk,
                            "RUNTIME",
                            "Stack kosong saat memanggil fungsi",
                            line
                        );
                    }

                    let base = self.stack.len() - arg_count - 1;
                    // Argumen fungsi biasa sudah berurutan di stack.
                    // Hapus hanya callee; jalur native masih menerima Vec.
                    match self.stack.remove(base) {
                        Value::Fungsi(f)
                            if !f.proto.is_variadic
                                && arg_count >= f.proto.min_arity
                                && arg_count <= f.proto.arity =>
                        {
                            self.push_closure_frame(f, base, arg_count);
                        }
                        other => {
                            let args = self.stack.split_off(base);
                            self.panggil_nilai_dengan_args(&rchunk, other, args, line)?;
                        }
                    }
                }

                Some(OpCode::PanggilSebar) => {
                    let args_val = self.stack.pop().unwrap_or(Value::Kosong);
                    let func_val = self.stack.pop().unwrap_or(Value::Kosong);
                    let args = match args_val {
                        Value::Daftar(d) => d.borrow().clone(),
                        _ => raise!(
                            self,
                            rchunk,
                            "TYPE",
                            "Argumen sebar harus berupa daftar",
                            line
                        ),
                    };
                    self.panggil_nilai_dengan_args(&rchunk, func_val, args, line)?;
                }

                Some(OpCode::Kembali) => {
                    let result = self.stack.pop().unwrap_or(Value::Kosong);

                    if let Some(frame) = self.frames.pop() {
                        let depth = self.frames.len();
                        if !self.handlers.is_empty() {
                            self.handlers.retain(|h| h.frame_depth <= depth);
                        }

                        self.close_upvalues(frame.stack_base);

                        self.stack.truncate(frame.stack_base);
                    }

                    if self.frames.len() == target_depth && self.pending.len() == target_pending_len
                    {
                        return Ok(result);
                    }

                    self.stack.push(result);
                }

                Some(OpCode::BuatClosure) => {
                    let idx = self.read_u16(chunk) as usize;
                    let proto = match &chunk.constants[idx] {
                        Value::Proto(p) => p.clone(),
                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "RUNTIME",
                                "Konstanta bukan prototipe fungsi",
                                line
                            );
                        }
                    };
                    let (stack_base, parent_upvalues, frame_globals) = {
                        let frame = self.frames.last().unwrap();
                        (
                            frame.stack_base,
                            frame.closure.clone(),
                            frame.globals.clone(),
                        )
                    };
                    let mut upvalues = Vec::with_capacity(proto.upvalue_descs.len());
                    for desc in &proto.upvalue_descs {
                        if desc.is_local {
                            upvalues.push(self.capture_upvalue(stack_base + desc.index as usize));
                        } else {
                            upvalues.push(
                                parent_upvalues.as_ref().unwrap().upvalues[desc.index as usize]
                                    .clone(),
                            );
                        }
                    }
                    let closure = Rc::new(ClosureObj {
                        proto,
                        upvalues,
                        globals: Some(frame_globals),
                    });
                    self.cycles.watch(&closure);
                    self.stack.push(Value::Fungsi(closure));
                }

                Some(OpCode::BuatDaftar) => {
                    let count = self.read_u16(chunk) as usize;

                    let mut elements = Vec::with_capacity(count);

                    for _ in 0..count {
                        elements.push(self.stack.pop().unwrap());
                    }

                    elements.reverse();

                    let arr = Rc::new(RefCell::new(elements));
                    self.cycles.watch(&arr);
                    self.stack.push(Value::Daftar(arr));
                }

                Some(OpCode::AmbilIndeks) => {
                    let index = self.stack.pop().unwrap();

                    let target = self.stack.pop().unwrap();

                    match (&target, &index) {
                        (Value::Larik(arr), Value::Angka(idx)) => {
                            let arr = arr.borrow();

                            let idx = idx.round() as i64;

                            let len = if arr.bentuk.len() == 1 {
                                arr.data.len() as i64
                            } else if arr.bentuk.len() == 2 {
                                arr.bentuk[0] as i64
                            } else {
                                arr.data.len() as i64
                            };

                            let actual_idx = if idx < 0 { len + idx } else { idx };

                            if actual_idx < 0 || actual_idx >= len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!("Indeks {} di luar batas larik [0..{}]", idx, len - 1),
                                    line
                                );
                            }

                            if arr.bentuk.len() == 1 {
                                self.stack.push(Value::Angka(arr.data[actual_idx as usize]));
                            } else if arr.bentuk.len() == 2 {
                                match arr.baris(actual_idx as usize) {
                                    Ok(b) => {
                                        self.stack.push(Value::Larik(Rc::new(RefCell::new(b))))
                                    }

                                    Err(e) => raise!(self, rchunk, "INDEX", &e, line),
                                }
                            } else {
                                self.stack.push(Value::Angka(arr.data[actual_idx as usize]));
                            }
                        }

                        (Value::Tabel(t), Value::Teks(col_name)) => {
                            match t.borrow().ambil_kolom(col_name) {
                                Ok(val) => self.stack.push(val),

                                Err(e) => raise!(self, rchunk, "KEY", &e, line),
                            }
                        }

                        (Value::Tabel(t), Value::Angka(idx)) => {
                            let idx = idx.round() as i64;

                            let n_baris = t.borrow().jumlah_baris() as i64;

                            let actual_idx = if idx < 0 { n_baris + idx } else { idx };

                            if actual_idx < 0 || actual_idx >= n_baris {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!(
                                        "Indeks baris {} di luar batas [0..{}]",
                                        idx,
                                        n_baris.saturating_sub(1)
                                    ),
                                    line
                                );
                            }

                            match t.borrow().ambil_baris(actual_idx as usize) {
                                Ok(row_map) => self
                                    .stack
                                    .push(Value::Kamus(Rc::new(RefCell::new(row_map)))),

                                Err(e) => raise!(self, rchunk, "INDEX", &e, line),
                            }
                        }

                        (Value::Daftar(list), Value::Angka(idx)) => {
                            let idx = idx.round() as i64;

                            let list = list.borrow();

                            let len = list.len() as i64;

                            let actual_idx = if idx < 0 { len + idx } else { idx };

                            if actual_idx < 0 || actual_idx >= len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!(
                                        "Indeks {} di luar batas daftar [0..{}]",
                                        idx,
                                        len - 1
                                    ),
                                    line
                                );
                            }

                            self.stack.push(list[actual_idx as usize].clone());
                        }

                        (Value::Teks(s), Value::Angka(idx)) => {
                            let idx = idx.round() as i64;

                            let chars: Vec<char> = s.chars().collect();

                            let len = chars.len() as i64;

                            let actual_idx = if idx < 0 { len + idx } else { idx };

                            if actual_idx < 0 || actual_idx >= len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!("Indeks {} di luar batas teks [0..{}]", idx, len - 1),
                                    line
                                );
                            }

                            self.stack
                                .push(Value::Teks(chars[actual_idx as usize].to_string()));
                        }

                        (Value::ModelSyaraf(_m), Value::Teks(k)) => {
                            match metode_syaraf(k.as_str(), &target) {
                                Some(method) => self.stack.push(method),
                                None => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "KEY",
                                        &format!(
                                            "Metode/properti '{}' tidak dikenal untuk ModelSyaraf",
                                            k
                                        ),
                                        line
                                    );
                                }
                            }
                        }

                        (Value::Pengoptimal(_o), Value::Teks(k)) => match k.as_str() {
                            "langkah" | "step" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "langkah".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_LANGKAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "nol_gradien" | "zero_grad" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "nol_gradien".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Pengoptimal", other),
                                    line
                                );
                            }
                        },

                        (Value::Pelatih(p), Value::Teks(k)) => match k.as_str() {
                            "pasang_callback" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pasang_callback".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_PASANG_CB,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "evaluasi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "evaluasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_EVALUASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "riwayat" => {
                                let mut m = HashMap::new();

                                for (key, vec) in &p.borrow().riwayat {
                                    let items: Vec<Value> =
                                        vec.iter().map(|&v| Value::Angka(v)).collect();

                                    m.insert(
                                        key.clone(),
                                        Value::Daftar(Rc::new(RefCell::new(items))),
                                    );
                                }

                                self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Pelatih",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Web(w), Value::Teks(k)) => {
                            match crate::web::lookup_web_member(w, k) {
                                Ok(v) => self.stack.push(v),
                                Err(msg) => raise!(self, rchunk, "KEY", &msg, line),
                            }
                        }

                        (Value::Kamus(map), Value::Teks(k)) => {
                            let map = map.borrow();

                            if let Some(val) = map.get(k) {
                                self.stack.push(val.clone());
                            } else {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Kunci '{}' tidak ditemukan", k),
                                    line
                                );
                            }
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat mengindeks tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::SimpanIndeks) => {
                    let value = self.stack.pop().unwrap();

                    let index = self.stack.pop().unwrap();

                    let mut target = self.stack.pop().unwrap();

                    match (&mut target, &index) {
                        (Value::Larik(arr), Value::Angka(idx)) => {
                            let mut arr = arr.borrow_mut();

                            let idx = idx.round() as i64;

                            let len = arr.data.len() as i64;

                            let actual_idx = if idx < 0 { len + idx } else { idx };

                            if actual_idx < 0 || actual_idx >= len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!("Indeks {} di luar batas larik [0..{}]", idx, len - 1),
                                    line
                                );
                            }

                            let num = match &value {
                                Value::Angka(n) => *n,

                                Value::Bolean(b) => {
                                    if *b {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                }

                                _ => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "TYPE",
                                        "Elemen larik harus berupa angka",
                                        line
                                    );
                                }
                            };

                            arr.data[actual_idx as usize] = num;
                        }

                        (Value::Daftar(list), Value::Angka(idx)) => {
                            let idx = idx.round() as i64;

                            // Hasil peta, saring, atau iris juga dapat menjadi siklik lewat penugasan.
                            self.cycles.watch(list);
                            let mut list = list.borrow_mut();

                            let len = list.len() as i64;

                            let actual_idx = if idx < 0 { len + idx } else { idx };

                            if actual_idx < 0 || actual_idx >= len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!(
                                        "Indeks {} di luar batas daftar [0..{}]",
                                        idx,
                                        len - 1
                                    ),
                                    line
                                );
                            }

                            list[actual_idx as usize] = value.clone();
                        }

                        (Value::ModelSyaraf(_m), Value::Teks(k)) => {
                            match metode_syaraf(k.as_str(), &target) {
                                Some(method) => self.stack.push(method),
                                None => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "KEY",
                                        &format!(
                                            "Metode/properti '{}' tidak dikenal untuk ModelSyaraf",
                                            k
                                        ),
                                        line
                                    );
                                }
                            }
                        }

                        (Value::Pengoptimal(_o), Value::Teks(k)) => match k.as_str() {
                            "langkah" | "step" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "langkah".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_LANGKAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "nol_gradien" | "zero_grad" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "nol_gradien".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Pengoptimal", other),
                                    line
                                );
                            }
                        },

                        (Value::Pelatih(p), Value::Teks(k)) => match k.as_str() {
                            "pasang_callback" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pasang_callback".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_PASANG_CB,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "evaluasi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "evaluasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_EVALUASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "riwayat" => {
                                let mut m = HashMap::new();

                                for (key, vec) in &p.borrow().riwayat {
                                    let items: Vec<Value> =
                                        vec.iter().map(|&v| Value::Angka(v)).collect();

                                    m.insert(
                                        key.clone(),
                                        Value::Daftar(Rc::new(RefCell::new(items))),
                                    );
                                }

                                self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Pelatih",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Kamus(map), Value::Teks(k)) => {
                            self.cycles.watch(map);
                            map.borrow_mut().insert(k.clone(), value.clone());
                        }

                        (Value::Tabel(t), Value::Teks(col_name)) => {
                            let col_vals: Vec<Value> = match &value {
                                Value::Daftar(d) => d.borrow().clone(),

                                Value::Larik(l) => {
                                    l.borrow().data.iter().map(|&n| Value::Angka(n)).collect()
                                }

                                _ => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "TYPE",
                                        "Data kolom baru harus berupa daftar atau larik",
                                        line
                                    );
                                }
                            };

                            match t
                                .borrow_mut()
                                .tambah_atau_ganti_kolom(col_name.clone(), col_vals)
                            {
                                Ok(()) => {}

                                Err(e) => raise!(self, rchunk, "TYPE", &e, line),
                            }
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat menyimpan ke indeks tipe ini",
                                line
                            );
                        }
                    }

                    self.stack.push(value);
                }

                Some(OpCode::PanjangDaftar) => {
                    let target = self.stack.pop().unwrap();

                    match target {
                        Value::Larik(list) => {
                            let len = list.borrow().panjang();

                            self.stack.push(Value::Angka(len as f64));
                        }

                        Value::Tabel(t) => {
                            let len = t.borrow().jumlah_baris();

                            self.stack.push(Value::Angka(len as f64));
                        }

                        Value::Daftar(list) => {
                            let len = list.borrow().len();

                            self.stack.push(Value::Angka(len as f64));
                        }

                        Value::Teks(s) => {
                            let len = s.chars().count();

                            self.stack.push(Value::Angka(len as f64));
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat menghitung panjang tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::TambahDaftar) => {
                    let value = self.stack.pop().unwrap();

                    let target = self.stack.pop().unwrap();

                    match target {
                        Value::Daftar(list) => {
                            self.cycles.watch(&list);
                            list.borrow_mut().push(value);

                            self.stack.push(Value::Kosong);
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat menambah ke tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::AmbilIndeksAtauKosong) => {
                    let index = self.stack.pop().unwrap();
                    let target = self.stack.pop().unwrap();
                    match (&target, &index) {
                        (Value::Daftar(list), Value::Angka(idx)) => {
                            let idx = idx.round() as i64;
                            let list = list.borrow();
                            let len = list.len() as i64;
                            let actual_idx = if idx < 0 { len + idx } else { idx };
                            if actual_idx < 0 || actual_idx >= len {
                                self.stack.push(Value::Kosong);
                            } else {
                                self.stack.push(list[actual_idx as usize].clone());
                            }
                        }
                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Target destructuring indeks harus berupa daftar dan angka",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::CekDaftarMinimal) => {
                    let min_len = self.read_u16(chunk) as usize;
                    match self.stack.last() {
                        Some(Value::Daftar(list)) => {
                            let len = list.borrow().len();
                            if len < min_len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!(
                                        "Destructuring daftar membutuhkan minimal {} elemen, hanya ada {}",
                                        min_len, len
                                    ),
                                    line
                                );
                            }
                        }
                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Target destructuring daftar harus berupa daftar",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::SebarDaftar) => {
                    let src = self.stack.pop().unwrap_or(Value::Kosong);
                    let Some(dst) = self.stack.last().cloned() else {
                        raise!(
                            self,
                            rchunk,
                            "RUNTIME",
                            "Stack kosong saat menyebar daftar",
                            line
                        );
                    };
                    let Value::Daftar(dst_list) = dst else {
                        raise!(self, rchunk, "TYPE", "Target sebar bukan daftar", line);
                    };
                    match src {
                        Value::Daftar(s) => {
                            self.cycles.watch(&dst_list);
                            dst_list.borrow_mut().extend(s.borrow().iter().cloned());
                        }
                        Value::Teks(t) => {
                            dst_list
                                .borrow_mut()
                                .extend(t.chars().map(|c| Value::Teks(c.to_string())));
                        }
                        Value::Larik(a) => {
                            dst_list
                                .borrow_mut()
                                .extend(a.borrow().data.iter().map(|&n| Value::Angka(n)));
                        }
                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Ekspresi '...sebar' pada daftar harus berupa daftar, teks, atau larik",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::BuatKamus) => {
                    let count = self.read_u16(chunk) as usize;

                    let mut map = HashMap::new();

                    for _ in 0..count {
                        let value = self.stack.pop().unwrap();

                        let key = self.stack.pop().unwrap();

                        if let Value::Teks(k) = key {
                            map.insert(k, value);
                        }
                    }

                    let dict = Rc::new(RefCell::new(map));
                    self.cycles.watch(&dict);
                    self.stack.push(Value::Kamus(dict));
                }

                Some(OpCode::KamusSisa) => {
                    let count = self.read_u16(chunk) as usize;
                    let mut excluded = HashSet::with_capacity(count);
                    for _ in 0..count {
                        if let Some(Value::Teks(k)) = self.stack.pop() {
                            excluded.insert(k);
                        }
                    }
                    let target = self.stack.pop().unwrap_or(Value::Kosong);
                    match target {
                        Value::Kamus(map) => {
                            let mut sisa = HashMap::new();
                            for (k, v) in map.borrow().iter() {
                                if !excluded.contains(k) {
                                    sisa.insert(k.clone(), v.clone());
                                }
                            }
                            self.stack.push(Value::Kamus(Rc::new(RefCell::new(sisa))));
                        }
                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Target destructuring kamus harus berupa kamus",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::SebarKamus) => {
                    let src = self.stack.pop().unwrap_or(Value::Kosong);
                    let Some(dst) = self.stack.last().cloned() else {
                        raise!(
                            self,
                            rchunk,
                            "RUNTIME",
                            "Stack kosong saat menyebar kamus",
                            line
                        );
                    };
                    match (dst, src) {
                        (Value::Kamus(d), Value::Kamus(s)) => {
                            let mut db = d.borrow_mut();
                            for (k, v) in s.borrow().iter() {
                                db.insert(k.clone(), v.clone());
                            }
                        }
                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Ekspresi '...sebar' pada kamus harus berupa kamus",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::AmbilKunci) => {
                    let key = self.stack.pop().unwrap();

                    let target = self.stack.pop().unwrap();

                    match (&target, &key) {
                        (Value::Larik(arr), Value::Teks(k)) => match k.as_str() {
                            "bentuk" => {
                                let b: Vec<Value> = arr
                                    .borrow()
                                    .bentuk
                                    .iter()
                                    .map(|&x| Value::Angka(x as f64))
                                    .collect();

                                self.stack.push(Value::Daftar(Rc::new(RefCell::new(b))));
                            }

                            "panjang" | "ukuran" => {
                                self.stack.push(Value::Angka(arr.borrow().panjang() as f64));
                            }

                            "dimensi" => {
                                self.stack.push(Value::Angka(arr.borrow().dimensi() as f64));
                            }

                            "T" => match arr.borrow().transposisi() {
                                Ok(t) => {
                                    self.stack.push(Value::Larik(Rc::new(RefCell::new(t))));
                                }

                                Err(e) => raise!(self, rchunk, "TYPE", &e, line),
                            },

                            "ke_daftar" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ke_daftar".to_string(),

                                    id: crate::matra::MATRA_METHOD_KE_DAFTAR,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "transposisi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "transposisi".to_string(),

                                    id: crate::matra::MATRA_METHOD_TRANSPOSISI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "jumlah" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "jumlah".to_string(),

                                    id: crate::matra::MATRA_METHOD_JUMLAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "rata_rata" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "rata_rata".to_string(),

                                    id: crate::matra::MATRA_METHOD_RATA_RATA,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "min" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "min".to_string(),

                                    id: crate::matra::MATRA_METHOD_MIN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "max" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "max".to_string(),

                                    id: crate::matra::MATRA_METHOD_MAX,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "titik" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "titik".to_string(),

                                    id: crate::matra::MATRA_METHOD_TITIK,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ubah_bentuk" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ubah_bentuk".to_string(),

                                    id: crate::matra::MATRA_METHOD_UBAH_BENTUK,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ratakan" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ratakan".to_string(),

                                    id: crate::matra::MATRA_METHOD_RATAKAN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            _ => {
                                raise!(
                                    self,
                                    rchunk,
                                    "TYPE",
                                    &format!("Metode/properti '{}' tidak dikenal untuk larik", k),
                                    line
                                );
                            }
                        },

                        (Value::Tabel(t), Value::Teks(k)) => match k.as_str() {
                            "bentuk" => {
                                let b = t.borrow().bentuk();

                                let list: Vec<Value> =
                                    b.iter().map(|&x| Value::Angka(x as f64)).collect();

                                self.stack.push(Value::Daftar(Rc::new(RefCell::new(list))));
                            }

                            "kolom" => {
                                let list: Vec<Value> = t
                                    .borrow()
                                    .nama_kolom
                                    .iter()
                                    .map(|n| Value::Teks(n.clone()))
                                    .collect();

                                self.stack.push(Value::Daftar(Rc::new(RefCell::new(list))));
                            }

                            "panjang" | "jumlah_baris" | "ukuran" => {
                                self.stack
                                    .push(Value::Angka(t.borrow().jumlah_baris() as f64));
                            }

                            "jumlah_kolom" => {
                                self.stack
                                    .push(Value::Angka(t.borrow().jumlah_kolom() as f64));
                            }

                            "kepala" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "kepala".to_string(),

                                    id: crate::matra::MATRA_METHOD_KEPALA,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ekor" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ekor".to_string(),

                                    id: crate::matra::MATRA_METHOD_EKOR,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "baris" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "baris".to_string(),

                                    id: crate::matra::MATRA_METHOD_BARIS,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "pilih_kolom" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pilih_kolom".to_string(),

                                    id: crate::matra::MATRA_METHOD_PILIH_KOLOM,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "hapus_kolom" | "kecuali" | "buang_kolom" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "hapus_kolom".to_string(),

                                    id: crate::matra::MATRA_METHOD_HAPUS_KOLOM,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ganti_nama_kolom" | "ganti_nama" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ganti_nama_kolom".to_string(),

                                    id: crate::matra::MATRA_METHOD_GANTI_NAMA,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "urutkan" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "urutkan".to_string(),

                                    id: crate::matra::MATRA_METHOD_URUTKAN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "saring" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "saring".to_string(),

                                    id: crate::matra::MATRA_METHOD_SARING,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ada_kosong" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ada_kosong".to_string(),

                                    id: crate::matra::MATRA_METHOD_ADA_KOSONG,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "buang_kosong" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "buang_kosong".to_string(),

                                    id: crate::matra::MATRA_METHOD_BUANG_KOSONG,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "isi_kosong" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "isi_kosong".to_string(),

                                    id: crate::matra::MATRA_METHOD_ISI_KOSONG,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ke_larik" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ke_larik".to_string(),

                                    id: crate::matra::MATRA_METHOD_KE_LARIK,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ke_daftar" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ke_daftar".to_string(),

                                    id: crate::matra::MATRA_METHOD_KE_DAFTAR,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "deskripsi" | "info" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "deskripsi".to_string(),

                                    id: crate::matra::MATRA_METHOD_DESKRIPSI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "kelompokkan" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "kelompokkan".to_string(),

                                    id: crate::matra::MATRA_METHOD_KELOMPOKKAN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "tulis_csv" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "tulis_csv".to_string(),

                                    id: crate::matra::MATRA_METHOD_TULIS_CSV,

                                    target: Box::new(target.clone()),
                                });
                            }

                            col_name => {
                                if t.borrow().indeks_kolom(col_name).is_some() {
                                    match t.borrow().ambil_kolom(col_name) {
                                        Ok(val) => self.stack.push(val),

                                        Err(e) => raise!(self, rchunk, "KEY", &e, line),
                                    }
                                } else {
                                    raise!(

                                            self,

                                            rchunk,

                                            "TYPE",

                                            &format!("Metode/properti/kolom '{}' tidak dikenal untuk TabelData", col_name),

                                            line

                                        );
                                }
                            }
                        },

                        (Value::Grafik(_g), Value::Teks(k)) => match k.as_str() {
                            "judul" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "judul".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_JUDUL,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "label_x" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "label_x".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_LABEL_X,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "label_y" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "label_y".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_LABEL_Y,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "warna" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "warna".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_WARNA,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "warna_latar" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "warna_latar".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_WARNA_LATAR,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "grid" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "grid".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_GRID,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ukuran" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ukuran".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_UKURAN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "simpan_svg" | "simpan" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "simpan_svg".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_SIMPAN_SVG,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "ke_svg" | "svg" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "ke_svg".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_KE_SVG,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "tampil" | "tampil_terminal" | "render" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "tampil".to_string(),

                                    id: crate::matra::MATRA_METHOD_PLOT_TAMPIL,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Grafik",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Transformer(_t), Value::Teks(k)) => match k.as_str() {
                            "sesuaikan" | "fit" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "sesuaikan".to_string(),

                                    id: crate::matra::MATRA_METHOD_TRANSFORMER_SESUAIKAN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "transformasi" | "transform" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "transformasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_TRANSFORMER_TRANSFORMASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "sesuaikan_transformasi" | "fit_transform" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "sesuaikan_transformasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_TRANSFORMER_SESUAIKAN,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "invers_transformasi" | "inverse_transform" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "invers_transformasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_TRANSFORMER_INVERS,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Transformer", other),
                                    line
                                );
                            }
                        },

                        (Value::Pipa(_p), Value::Teks(k)) => match k.as_str() {
                            "tambah" | "add" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "tambah".to_string(),

                                    id: crate::matra::MATRA_METHOD_PIPA_TAMBAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" | "sesuaikan" | "pasang" | "fit" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PIPA_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "transformasi" | "transform" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "transformasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PIPA_TRANSFORMASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "prediksi" | "predict" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "prediksi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PIPA_PREDIKSI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk PipaKerja", other),
                                    line
                                );
                            }
                        },

                        (Value::Model(m), Value::Teks(k)) => match k.as_str() {
                            "latih" | "fit" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_MODEL_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "prediksi" | "predict" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "prediksi".to_string(),

                                    id: crate::matra::MATRA_METHOD_MODEL_PREDIKSI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "prediksi_probabilitas" | "predict_proba" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "prediksi_probabilitas".to_string(),

                                    id: crate::matra::MATRA_METHOD_MODEL_PREDIKSI_PROBA,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "skor" | "score" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "skor".to_string(),

                                    id: crate::matra::MATRA_METHOD_MODEL_SKOR,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "koefisien" => {
                                let model = m.borrow();

                                match &model.jenis {
                                    crate::matra::JenisModel::RegresiLinear { bobot, .. } => {
                                        let items: Vec<Value> =
                                            bobot.iter().map(|&w| Value::Angka(w)).collect();

                                        self.stack
                                            .push(Value::Daftar(Rc::new(RefCell::new(items))));
                                    }

                                    _ => self.stack.push(Value::Kosong),
                                }
                            }

                            "intersep" => {
                                let model = m.borrow();

                                match &model.jenis {
                                    crate::matra::JenisModel::RegresiLinear {
                                        intersep, ..
                                    } => {
                                        self.stack.push(Value::Angka(*intersep));
                                    }

                                    _ => self.stack.push(Value::Kosong),
                                }
                            }

                            "pusat_klaster" => {
                                let model = m.borrow();

                                match &model.jenis {
                                    crate::matra::JenisModel::KMeans { pusat_klaster, .. } => {
                                        let rows = pusat_klaster.len();

                                        let cols =
                                            if rows > 0 { pusat_klaster[0].len() } else { 0 };

                                        let mut flat = Vec::new();

                                        for p in pusat_klaster {
                                            flat.extend_from_slice(p);
                                        }

                                        self.stack.push(Value::Larik(Rc::new(RefCell::new(
                                            MatraArray::dari_vektor_2d(flat, rows, cols),
                                        ))));
                                    }

                                    _ => self.stack.push(Value::Kosong),
                                }
                            }

                            "inersia" => {
                                let model = m.borrow();

                                match &model.jenis {
                                    crate::matra::JenisModel::KMeans { inersia, .. } => {
                                        self.stack.push(Value::Angka(*inersia));
                                    }

                                    _ => self.stack.push(Value::Kosong),
                                }
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Model",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::ModelSyaraf(_m), Value::Teks(k)) => {
                            match metode_syaraf(k.as_str(), &target) {
                                Some(method) => self.stack.push(method),
                                None => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "KEY",
                                        &format!(
                                            "Metode/properti '{}' tidak dikenal untuk ModelSyaraf",
                                            k
                                        ),
                                        line
                                    );
                                }
                            }
                        }

                        (Value::Pengoptimal(_o), Value::Teks(k)) => match k.as_str() {
                            "langkah" | "step" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "langkah".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_LANGKAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "nol_gradien" | "zero_grad" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "nol_gradien".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Pengoptimal", other),
                                    line
                                );
                            }
                        },

                        (Value::Pelatih(p), Value::Teks(k)) => match k.as_str() {
                            "pasang_callback" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pasang_callback".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_PASANG_CB,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "evaluasi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "evaluasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_EVALUASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "riwayat" => {
                                let mut m = HashMap::new();

                                for (key, vec) in &p.borrow().riwayat {
                                    let items: Vec<Value> =
                                        vec.iter().map(|&v| Value::Angka(v)).collect();

                                    m.insert(
                                        key.clone(),
                                        Value::Daftar(Rc::new(RefCell::new(items))),
                                    );
                                }

                                self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Pelatih",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Web(w), Value::Teks(k)) => {
                            match crate::web::lookup_web_member(w, k) {
                                Ok(v) => self.stack.push(v),
                                Err(msg) => raise!(self, rchunk, "KEY", &msg, line),
                            }
                        }

                        (Value::Kamus(map), Value::Teks(k)) => {
                            let map = map.borrow();

                            if let Some(val) = map.get(k) {
                                self.stack.push(val.clone());
                            } else if k == "panjang" {
                                self.stack.push(Value::Angka(map.len() as f64));
                            } else if let Some(mid) = crate::coll_methods::kamus_method_id(k) {
                                self.stack
                                    .push(crate::coll_methods::make_method(k, mid, &target));
                            } else {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Kunci '{}' tidak ditemukan", k),
                                    line
                                );
                            }
                        }

                        (Value::Daftar(list), Value::Teks(method)) => {
                            if method == "panjang" {
                                let len = list.borrow().len();

                                self.stack.push(Value::Angka(len as f64));
                            } else if let Some(mid) = crate::coll_methods::daftar_method_id(method)
                            {
                                self.stack
                                    .push(crate::coll_methods::make_method(method, mid, &target));
                            } else {
                                raise!(
                                    self,
                                    rchunk,
                                    "TYPE",
                                    &format!("Metode '{}' tidak dikenal untuk daftar", method),
                                    line
                                );
                            }
                        }

                        (Value::Teks(s), Value::Teks(method)) => {
                            if method == "panjang" {
                                let len = s.chars().count();

                                self.stack.push(Value::Angka(len as f64));
                            } else if let Some(mid) = crate::coll_methods::teks_method_id(method) {
                                self.stack
                                    .push(crate::coll_methods::make_method(method, mid, &target));
                            } else {
                                raise!(
                                    self,
                                    rchunk,
                                    "TYPE",
                                    &format!("Metode '{}' tidak dikenal untuk teks", method),
                                    line
                                );
                            }
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat mengakses properti tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::SimpanKunci) => {
                    let value = self.stack.pop().unwrap();

                    let key = self.stack.pop().unwrap();

                    let mut target = self.stack.pop().unwrap();

                    match (&mut target, &key) {
                        (Value::ModelSyaraf(_m), Value::Teks(k)) => {
                            match metode_syaraf(k.as_str(), &target) {
                                Some(method) => self.stack.push(method),
                                None => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "KEY",
                                        &format!(
                                            "Metode/properti '{}' tidak dikenal untuk ModelSyaraf",
                                            k
                                        ),
                                        line
                                    );
                                }
                            }
                        }

                        (Value::Pengoptimal(_o), Value::Teks(k)) => match k.as_str() {
                            "langkah" | "step" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "langkah".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_LANGKAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "nol_gradien" | "zero_grad" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "nol_gradien".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Pengoptimal", other),
                                    line
                                );
                            }
                        },

                        (Value::Pelatih(p), Value::Teks(k)) => match k.as_str() {
                            "pasang_callback" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pasang_callback".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_PASANG_CB,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "evaluasi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "evaluasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_EVALUASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "riwayat" => {
                                let mut m = HashMap::new();

                                for (key, vec) in &p.borrow().riwayat {
                                    let items: Vec<Value> =
                                        vec.iter().map(|&v| Value::Angka(v)).collect();

                                    m.insert(
                                        key.clone(),
                                        Value::Daftar(Rc::new(RefCell::new(items))),
                                    );
                                }

                                self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Pelatih",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Kamus(map), Value::Teks(k)) => {
                            self.cycles.watch(map);
                            map.borrow_mut().insert(k.clone(), value.clone());
                        }

                        (Value::Tabel(t), Value::Teks(col_name)) => {
                            let col_vals: Vec<Value> = match &value {
                                Value::Daftar(d) => d.borrow().clone(),

                                Value::Larik(l) => {
                                    l.borrow().data.iter().map(|&n| Value::Angka(n)).collect()
                                }

                                _ => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "TYPE",
                                        "Data kolom baru harus berupa daftar atau larik",
                                        line
                                    );
                                }
                            };

                            match t
                                .borrow_mut()
                                .tambah_atau_ganti_kolom(col_name.clone(), col_vals)
                            {
                                Ok(()) => {}

                                Err(e) => raise!(self, rchunk, "TYPE", &e, line),
                            }
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat menyimpan ke tipe ini",
                                line
                            );
                        }
                    }

                    self.stack.push(value);
                }

                Some(OpCode::HapusIndeks) => {
                    let index = self.stack.pop().unwrap();

                    let target = self.stack.pop().unwrap();

                    match (&target, &index) {
                        (Value::Daftar(list), Value::Angka(idx)) => {
                            let mut list = list.borrow_mut();

                            let len = list.len() as i64;

                            let actual_idx = if *idx < 0.0 {
                                len + *idx as i64
                            } else {
                                *idx as i64
                            };

                            if actual_idx < 0 || actual_idx >= len {
                                raise!(
                                    self,
                                    rchunk,
                                    "INDEX",
                                    &format!(
                                        "Indeks {} di luar batas daftar [0..{}]",
                                        idx,
                                        len - 1
                                    ),
                                    line
                                );
                            }

                            list.remove(actual_idx as usize);

                            self.stack.push(Value::Kosong);
                        }

                        (Value::ModelSyaraf(_m), Value::Teks(k)) => {
                            match metode_syaraf(k.as_str(), &target) {
                                Some(method) => self.stack.push(method),
                                None => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "KEY",
                                        &format!(
                                            "Metode/properti '{}' tidak dikenal untuk ModelSyaraf",
                                            k
                                        ),
                                        line
                                    );
                                }
                            }
                        }

                        (Value::Pengoptimal(_o), Value::Teks(k)) => match k.as_str() {
                            "langkah" | "step" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "langkah".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_LANGKAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "nol_gradien" | "zero_grad" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "nol_gradien".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Pengoptimal", other),
                                    line
                                );
                            }
                        },

                        (Value::Pelatih(p), Value::Teks(k)) => match k.as_str() {
                            "pasang_callback" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pasang_callback".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_PASANG_CB,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "evaluasi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "evaluasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_EVALUASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "riwayat" => {
                                let mut m = HashMap::new();

                                for (key, vec) in &p.borrow().riwayat {
                                    let items: Vec<Value> =
                                        vec.iter().map(|&v| Value::Angka(v)).collect();

                                    m.insert(
                                        key.clone(),
                                        Value::Daftar(Rc::new(RefCell::new(items))),
                                    );
                                }

                                self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Pelatih",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Kamus(map), Value::Teks(k)) => {
                            map.borrow_mut().remove(k);

                            self.stack.push(Value::Kosong);
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "hapus hanya untuk indeks daftar (angka) atau kunci kamus (teks)",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::AmbilIris) => {
                    let step = self.stack.pop().unwrap();
                    let end = self.stack.pop().unwrap();
                    let start = self.stack.pop().unwrap();
                    let target = self.stack.pop().unwrap();

                    match &target {
                        Value::Daftar(list) => {
                            let list = list.borrow();
                            match hitung_indeks_iris(list.len(), &start, &end, &step) {
                                Ok(idxs) => {
                                    let res: Vec<Value> =
                                        idxs.into_iter().map(|i| list[i].clone()).collect();
                                    self.stack.push(Value::Daftar(Rc::new(RefCell::new(res))));
                                }
                                Err((code, msg)) => raise!(self, rchunk, code, &msg, line),
                            }
                        }

                        Value::Teks(s) => {
                            let chars: Vec<char> = s.chars().collect();
                            match hitung_indeks_iris(chars.len(), &start, &end, &step) {
                                Ok(idxs) => {
                                    let res: String = idxs.into_iter().map(|i| chars[i]).collect();
                                    self.stack.push(Value::Teks(res));
                                }
                                Err((code, msg)) => raise!(self, rchunk, code, &msg, line),
                            }
                        }

                        Value::Larik(arr) => {
                            let arr = arr.borrow();
                            if arr.bentuk.len() == 2 {
                                let rows = arr.bentuk[0];
                                let cols = arr.bentuk[1];
                                match hitung_indeks_iris(rows, &start, &end, &step) {
                                    Ok(idxs) => {
                                        let mut data = Vec::with_capacity(idxs.len() * cols);
                                        for &r in &idxs {
                                            data.extend_from_slice(
                                                &arr.data[r * cols..(r + 1) * cols],
                                            );
                                        }
                                        let res =
                                            MatraArray::dari_vektor_2d(data, idxs.len(), cols);
                                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                                    }
                                    Err((code, msg)) => raise!(self, rchunk, code, &msg, line),
                                }
                            } else {
                                match hitung_indeks_iris(arr.data.len(), &start, &end, &step) {
                                    Ok(idxs) => {
                                        let data: Vec<f64> =
                                            idxs.iter().map(|&i| arr.data[i]).collect();
                                        let res = MatraArray::dari_vektor(data, vec![idxs.len()]);
                                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                                    }
                                    Err((code, msg)) => raise!(self, rchunk, code, &msg, line),
                                }
                            }
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "Tidak dapat melakukan slicing pada tipe ini",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::HapusKunci) => {
                    let key = self.stack.pop().unwrap();

                    let target = self.stack.pop().unwrap();

                    match (&target, &key) {
                        (Value::ModelSyaraf(_m), Value::Teks(k)) => {
                            match metode_syaraf(k.as_str(), &target) {
                                Some(method) => self.stack.push(method),
                                None => {
                                    raise!(
                                        self,
                                        rchunk,
                                        "KEY",
                                        &format!(
                                            "Metode/properti '{}' tidak dikenal untuk ModelSyaraf",
                                            k
                                        ),
                                        line
                                    );
                                }
                            }
                        }

                        (Value::Pengoptimal(_o), Value::Teks(k)) => match k.as_str() {
                            "langkah" | "step" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "langkah".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_LANGKAH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "nol_gradien" | "zero_grad" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "nol_gradien".to_string(),

                                    id: crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD,

                                    target: Box::new(target.clone()),
                                });
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!("Metode '{}' tidak dikenal untuk Pengoptimal", other),
                                    line
                                );
                            }
                        },

                        (Value::Pelatih(p), Value::Teks(k)) => match k.as_str() {
                            "pasang_callback" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "pasang_callback".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_PASANG_CB,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "latih" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "latih".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_LATIH,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "evaluasi" => {
                                self.stack.push(Value::MetodeAsli {
                                    name: "evaluasi".to_string(),

                                    id: crate::matra::MATRA_METHOD_PELATIH_EVALUASI,

                                    target: Box::new(target.clone()),
                                });
                            }

                            "riwayat" => {
                                let mut m = HashMap::new();

                                for (key, vec) in &p.borrow().riwayat {
                                    let items: Vec<Value> =
                                        vec.iter().map(|&v| Value::Angka(v)).collect();

                                    m.insert(
                                        key.clone(),
                                        Value::Daftar(Rc::new(RefCell::new(items))),
                                    );
                                }

                                self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));
                            }

                            other => {
                                raise!(
                                    self,
                                    rchunk,
                                    "KEY",
                                    &format!(
                                        "Metode/properti '{}' tidak dikenal untuk Pelatih",
                                        other
                                    ),
                                    line
                                );
                            }
                        },

                        (Value::Kamus(map), Value::Teks(k)) => {
                            map.borrow_mut().remove(k);

                            self.stack.push(Value::Kosong);
                        }

                        _ => {
                            raise!(
                                self,
                                rchunk,
                                "TYPE",
                                "hapus hanya untuk kunci kamus (teks)",
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Cetak) => {
                    let arg_count = self.read_u8(chunk) as usize;

                    let Some(start) = self.stack.len().checked_sub(arg_count) else {
                        raise!(self, rchunk, "STACK", "Argumen cetak tidak lengkap", line);
                    };
                    let mut line_buf = String::new();
                    for arg in self.stack.drain(start..) {
                        use std::fmt::Write;
                        write!(line_buf, "{arg}").expect("menulis ke String");
                    }

                    if let Some(ref mut out) = self.captured_output {
                        out.push(line_buf);
                    } else {
                        println!("{}", line_buf);
                    }

                    self.stack.push(Value::Kosong);
                }

                Some(OpCode::Baca) => {
                    let arg_count = self.read_u8(chunk) as usize;

                    let prompt = self.pop_prompt(arg_count, line)?;

                    if !prompt.is_empty() {
                        print!("{}", prompt);

                        use std::io::Write;

                        std::io::stdout().flush().ok();
                    }

                    let input = self.read_input_line(line)?;

                    self.stack.push(Value::Teks(input.trim().to_string()));
                }

                Some(OpCode::BacaAngka) => {
                    let arg_count = self.read_u8(chunk) as usize;

                    let prompt = self.pop_prompt(arg_count, line)?;

                    if !prompt.is_empty() {
                        print!("{}", prompt);

                        use std::io::Write;

                        std::io::stdout().flush().ok();
                    }

                    let input = self.read_input_line(line)?;

                    match input.trim().parse::<f64>() {
                        Ok(n) => self.stack.push(Value::Angka(n)),

                        Err(_) => {
                            raise!(
                                self,
                                rchunk,
                                "NaN",
                                &format!(
                                    "'{}' bukan angka yang valid untuk baca_angka",
                                    input.trim()
                                ),
                                line
                            );
                        }
                    }
                }

                Some(OpCode::Bersihkan) => {
                    if let Some(ref mut out) = self.captured_output {
                        out.push("[BERSIHKAN]".to_string());
                    } else {
                        print!("\x1b[2J\x1b[H");

                        use std::io::Write;

                        std::io::stdout().flush().ok();
                    }

                    self.stack.push(Value::Kosong);
                }

                Some(OpCode::PanggilBuiltin) => {
                    let id = self.read_u8(chunk);

                    let arg_count = self.read_u8(chunk) as usize;

                    let args = self.pop_args(arg_count);

                    self.run_builtin(&rchunk, id, args, line)?;
                }

                Some(OpCode::ImporModul) => {
                    let module = match self.stack.pop() {
                        Some(Value::Teks(s)) => s,

                        _ => raise!(self, rchunk, "TYPE", "Modul impor harus berupa teks", line),
                    };

                    self.impor_modul(&rchunk, &module, line)?;
                }

                Some(OpCode::Llempar) => {
                    let idx = self.read_u16(chunk);

                    let msg = match &chunk.constants[idx as usize] {
                        Value::Teks(s) => s.clone(),

                        _ => "Error tak dikenal".to_string(),
                    };

                    raise!(self, rchunk, "RUNTIME", &msg, line);
                }

                Some(OpCode::Lempar) => {
                    let msg = self.stack.pop().unwrap_or(Value::Kosong);

                    raise!(self, rchunk, "RUNTIME", &msg.to_string(), line);
                }

                Some(OpCode::Pastikan) => {
                    let flag = self.read_u16(chunk);

                    let cond = self.stack.pop().unwrap();

                    if !cond.is_truthy() {
                        let msg = if flag == 1 {
                            self.stack.pop().unwrap_or(Value::Kosong).to_string()
                        } else {
                            "Pernyataan tidak benar!".to_string()
                        };

                        raise!(self, rchunk, "ASSERT", &msg, line);
                    }
                }

                Some(OpCode::BuatHandler) => {
                    let offset = self.read_i16(chunk);

                    let ip = self.current_ip();

                    let catch_ip = (ip as isize + offset as isize) as usize;

                    self.handlers.push(Handler {
                        frame_depth: self.frames.len(),

                        catch_ip,

                        stack_len: self.stack.len(),

                        pending_len: self.pending.len(),
                    });
                }

                Some(OpCode::PopHandler) => {
                    self.handlers.pop();
                }

                Some(OpCode::Henti) => {
                    let frame = self.frames.pop().unwrap();
                    let depth = self.frames.len();
                    self.handlers.retain(|h| h.frame_depth <= depth);

                    self.close_upvalues(frame.stack_base);

                    let had_module = frame.module_path.is_some();
                    if let Some(path) = &frame.module_path {
                        let exports = frame.globals.borrow().values.clone();

                        self.importing.remove(path);

                        let kamus = Value::Kamus(Rc::new(RefCell::new(exports)));

                        self.import_cache.insert(path.clone(), kamus.clone());

                        self.stack.truncate(frame.stack_base);

                        self.stack.push(kamus);
                    } else {
                        self.stack.truncate(frame.stack_base);
                    }

                    if self.frames.len() == target_depth && self.pending.len() == target_pending_len
                    {
                        let hasil = if had_module {
                            self.stack.pop().unwrap_or(Value::Kosong)
                        } else {
                            Value::Kosong
                        };
                        return Ok(hasil);
                    }
                }

                None => {
                    raise!(
                        self,
                        rchunk,
                        "RUNTIME",
                        &format!("Opcode tak dikenal: 0x{:02X}", opcode),
                        line
                    );
                }
            }
        }

        Ok(self.stack.pop().unwrap_or(Value::Kosong))
    }

    fn capture_upvalue(&mut self, stack_idx: usize) -> UpvalueRef {
        for uv in &self.open_upvalues {
            if let UpvalueObj::Terbuka(idx) = *uv.borrow() {
                if idx == stack_idx {
                    return uv.clone();
                }
            }
        }
        let uv = Rc::new(RefCell::new(UpvalueObj::Terbuka(stack_idx)));
        self.open_upvalues.push(uv.clone());
        uv
    }

    fn close_upvalues(&mut self, from_slot: usize) {
        if self.open_upvalues.is_empty() {
            return;
        }
        self.open_upvalues.retain(|uv| {
            let slot_opt = match *uv.borrow() {
                UpvalueObj::Terbuka(slot) if slot >= from_slot => Some(slot),
                _ => None,
            };
            if let Some(slot) = slot_opt {
                let val = self.stack[slot].clone();
                *uv.borrow_mut() = UpvalueObj::Tertutup(val);
                false
            } else {
                matches!(*uv.borrow(), UpvalueObj::Terbuka(_))
            }
        });
    }

    pub(crate) fn raise_pub(
        &mut self,
        chunk: &Rc<Chunk>,
        code: &str,
        message: &str,
        line: usize,
    ) -> Result<(), EvernightError> {
        self.raise(chunk, code, message, line)
    }

    pub fn panggil_nilai_sinkron(
        &mut self,
        func_val: Value,
        args: Vec<Value>,
        line: usize,
    ) -> Result<Value, EvernightError> {
        let target_depth = self.frames.len();
        let saved_stack_len = self.stack.len();
        let saved_handlers_len = self.handlers.len();
        let saved_pending_len = self.pending.len();
        let prev_barrier = self.unwind_barrier;
        self.unwind_barrier = target_depth;

        let rchunk = self
            .frames
            .last()
            .map(|f| f.chunk.clone())
            .unwrap_or_else(|| Rc::new(Chunk::new()));

        let cleanup_on_err = |vm: &mut Self| {
            while vm.frames.len() > target_depth {
                if let Some(frame) = vm.frames.pop() {
                    if let Some(path) = &frame.module_path {
                        vm.importing.remove(path);
                    }
                    vm.close_upvalues(frame.stack_base);
                }
            }
            vm.handlers.truncate(saved_handlers_len);
            vm.pending.truncate(saved_pending_len);
            vm.close_upvalues(saved_stack_len);
            vm.stack.truncate(saved_stack_len);
            vm.unwind_barrier = prev_barrier;
        };

        if let Err(e) = self.panggil_nilai_dengan_args(&rchunk, func_val, args, line) {
            cleanup_on_err(self);
            return Err(e);
        }

        let res = if self.frames.len() == target_depth && self.pending.len() == saved_pending_len {
            let val = if self.stack.len() > saved_stack_len {
                self.stack.pop().unwrap_or(Value::Kosong)
            } else {
                Value::Kosong
            };
            self.stack.truncate(saved_stack_len);
            Ok(val)
        } else {
            self.run_until_frame_depth(target_depth, saved_pending_len)
        };

        match res {
            Ok(val) => {
                self.stack.truncate(saved_stack_len);
                self.unwind_barrier = prev_barrier;
                Ok(val)
            }
            Err(e) => {
                cleanup_on_err(self);
                Err(e)
            }
        }
    }

    fn raise(
        &mut self,
        _chunk: &Rc<Chunk>,
        code: &str,
        message: &str,
        line: usize,
    ) -> Result<(), EvernightError> {
        let handler_opt = self
            .handlers
            .last()
            .filter(|h| h.frame_depth > self.unwind_barrier)
            .cloned();

        if let Some(handler) = handler_opt {
            self.handlers.pop();

            while self.frames.len() > handler.frame_depth {
                if let Some(frame) = self.frames.pop() {
                    if let Some(path) = &frame.module_path {
                        self.importing.remove(path);
                    }
                    self.close_upvalues(frame.stack_base);
                }
            }

            self.pending.truncate(handler.pending_len);
            self.close_upvalues(handler.stack_len);
            self.stack.truncate(handler.stack_len);
            self.stack.push(Value::Teks(message.to_string()));

            if let Some(frame) = self.frames.last_mut() {
                frame.ip = handler.catch_ip;
            }

            Ok(())
        } else {
            Err(EvernightError::bahaya(code, line, 0, message))
        }
    }

    fn current_ip(&self) -> usize {
        self.frames.last().map(|f| f.ip).unwrap_or(0)
    }

    fn pop_args(&mut self, count: usize) -> Vec<Value> {
        let mut args = Vec::with_capacity(count);

        for _ in 0..count {
            args.push(self.stack.pop().unwrap_or(Value::Kosong));
        }

        args.reverse();

        args
    }

    fn next_acak(&mut self, min: i64, max: i64) -> f64 {
        use std::cell::Cell;

        use std::time::{SystemTime, UNIX_EPOCH};

        thread_local! {

            static RNG: Cell<u64> = Cell::new({

                let nanos = SystemTime::now()

                    .duration_since(UNIX_EPOCH)

                    .map(|d| d.as_nanos() as u64)

                    .unwrap_or(123456789);

                nanos ^ 0x5DEECE66D

            });

        }

        let (min, max) = if min <= max { (min, max) } else { (max, min) };

        let span = (max - min + 1).max(1) as u64;

        RNG.with(|c| {
            let mut s = c.get();

            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);

            c.set(s);

            let rand_val = (s >> 32) % span;

            (min + rand_val as i64) as f64
        })
    }

    fn hitung_faktorial(&mut self, n: f64) -> Result<f64, &'static str> {
        if n < 0.0 || n.fract() != 0.0 {
            return Err("Faktorial hanya untuk bilangan bulat tak-negatif");
        }

        if n > 170.0 {
            return Err("Faktorial melebihi batas angka (maksimal 170)");
        }

        let mut hasil = 1.0;

        for i in 2..=(n as u64) {
            hasil *= i as f64;
        }

        Ok(hasil)
    }

    fn pop_prompt(&mut self, arg_count: usize, line: usize) -> Result<String, EvernightError> {
        if arg_count > 1 {
            return Err(EvernightError::bahaya(
                "TYPE",
                line,
                0,
                "baca/baca_angka menerima maksimal 1 argumen (prompt)",
            ));
        }

        if arg_count == 0 {
            return Ok(String::new());
        }

        match self.stack.pop().unwrap_or(Value::Kosong) {
            Value::Teks(s) => Ok(s),

            _ => Err(EvernightError::bahaya(
                "TYPE",
                line,
                0,
                "Prompt baca harus bertipe teks",
            )),
        }
    }

    fn read_input_line(&mut self, line: usize) -> Result<String, EvernightError> {
        if let Some(input) = self.input_queue.first().cloned() {
            self.input_queue.remove(0);

            return Ok(input);
        }

        let mut buffer = String::new();

        std::io::stdin()
            .read_line(&mut buffer)
            .map_err(|e| EvernightError::bahaya("FILE", line, 0, e.to_string()))?;

        Ok(buffer)
    }

    fn stack_base(&self) -> usize {
        self.frames.last().map(|f| f.stack_base).unwrap_or(0)
    }

    fn read_u16(&mut self, chunk: &Chunk) -> u16 {
        let i = self.frames.last().unwrap().ip;

        let high = chunk.code[i] as u16;

        let low = chunk.code[i + 1] as u16;

        self.frames.last_mut().unwrap().ip = i + 2;

        (high << 8) | low
    }

    fn read_i16(&mut self, chunk: &Chunk) -> i16 {
        let i = self.frames.last().unwrap().ip;

        let high = chunk.code[i] as i16;

        let low = chunk.code[i + 1] as i16;

        self.frames.last_mut().unwrap().ip = i + 2;

        (high << 8) | low
    }

    fn read_u8(&mut self, chunk: &Chunk) -> u8 {
        let i = self.frames.last().unwrap().ip;

        self.frames.last_mut().unwrap().ip = i + 1;

        chunk.code[i]
    }

    fn impor_modul(
        &mut self,

        rchunk: &Rc<Chunk>,

        module: &str,

        line: usize,
    ) -> Result<(), EvernightError> {
        #[cfg(feature = "sqlite")]
        if module == "sqlite" {
            self.stack.push(crate::sqlite::module());
            return Ok(());
        }
        if module == "json" {
            let exports = crate::json_mod::buat_modul_json();
            self.stack.push(exports);
            return Ok(());
        }

        if module == "web" {
            let exports = crate::web::buat_modul_web();
            self.stack.push(exports);
            return Ok(());
        }

        if module == "matra" {
            let exports = crate::matra::buat_modul_matra();

            self.stack.push(exports);

            return Ok(());
        }

        if let Some(sub) = module
            .strip_prefix("matra.")
            .or_else(|| module.strip_prefix("matra/"))
        {
            let root = crate::matra::buat_modul_matra();
            if let Value::Kamus(ref map_rc) = root {
                let map = map_rc.borrow();
                let mod_key = format!("modul_{}", sub);
                if let Some(sub_val @ Value::Kamus(_)) = map.get(&mod_key) {
                    self.stack.push(sub_val.clone());
                    return Ok(());
                }
                if let Some(sub_val @ Value::Kamus(_)) = map.get(sub) {
                    self.stack.push(sub_val.clone());
                    return Ok(());
                }
            }
            self.stack.push(root);
            return Ok(());
        }

        let mut path = PathBuf::from(module);

        if path.extension().is_none() {
            path.set_extension("eve");
        }

        if path.is_relative() {
            path = self.entry_dir.join(path);
        }

        // Sandbox: pastikan path impor masih dalam direktori program

        let path_str = match path.canonicalize() {
            Ok(c) => c.to_string_lossy().to_string(),

            Err(_) => path.to_string_lossy().to_string(),
        };

        let entry = self.entry_dir.canonicalize().map_err(|e| {
            EvernightError::bahaya(
                "FILE",
                line,
                0,
                format!("Gagal resolve direktori program: {}", e),
            )
        })?;

        if !Path::new(&path_str).starts_with(&entry) {
            return self.raise(
                rchunk,
                "FILE",
                &format!(
                    "Akses ditolak: impor '{}' di luar direktori program",
                    module
                ),
                line,
            );
        }

        if let Some(exports) = self.import_cache.get(&path_str) {
            self.stack.push(exports.clone());

            return Ok(());
        }

        if self.importing.contains(&path_str) {
            return self.raise(
                rchunk,
                "FILE",
                &format!("Siklus impor terdeteksi saat memuat '{}'", module),
                line,
            );
        }

        let source = match fs::read_to_string(&path) {
            Ok(src) => src,

            Err(_) => {
                return self.raise(
                    rchunk,
                    "FILE",
                    &format!(
                        "Berkas '{}' tidak ditemukan atau tidak dapat dibaca",
                        path_str
                    ),
                    line,
                );
            }
        };

        let tokens = match Lexer::new(&source).scan_tokens() {
            Ok(t) => t,

            Err(e) => return self.raise(rchunk, "FILE", &e.to_string(), line),
        };

        let ast = match Parser::new(tokens).parse() {
            Ok(a) => a,

            Err(e) => return self.raise(rchunk, "FILE", &e.to_string(), line),
        };

        let mut compiler = Compiler::new();

        if let Err(e) = compiler.compile_checked(&ast) {
            return self.raise(rchunk, &e.code, &e.message, line);
        }

        let mod_globals = Rc::new(RefCell::new(GlobalEnv::default()));

        self.cycles.watch(&mod_globals);
        self.importing.insert(path_str.clone());

        self.frames.push(CallFrame {
            chunk: Rc::new(compiler.chunk),

            ip: 0,

            stack_base: self.stack.len(),

            closure: None,

            globals: mod_globals,

            module_path: Some(path_str),
        });

        Ok(())
    }

    fn run_higher_order(
        &mut self,

        id: u8,

        args: Vec<Value>,

        rchunk: &Rc<Chunk>,

        line: usize,
    ) -> Result<(), EvernightError> {
        if id == 42 {
            if args.len() < 3 {
                return self.raise(
                    rchunk,
                    "TYPE",
                    "lipat butuh 3 argumen (daftar, awal, fungsi)",
                    line,
                );
            }
        } else if args.len() < 2 {
            return self.raise(rchunk, "TYPE", "butuh 2 argumen (daftar, fungsi)", line);
        }

        let mode = match id {
            40 => PendingMode::Peta,

            41 => PendingMode::Saring,

            42 => PendingMode::Lipat,

            43 => PendingMode::Setiap,

            _ => unreachable!(),
        };

        let mut iter = args.into_iter();
        let Some(Value::Daftar(source)) = iter.next() else {
            let msg = if id == 42 {
                "argumen 1 lipat harus berupa daftar"
            } else {
                "argumen 1 harus berupa daftar"
            };
            return self.raise(rchunk, "TYPE", msg, line);
        };
        let awal = if id == 42 {
            iter.next().unwrap()
        } else {
            Value::Kosong
        };
        let Some(Value::Fungsi(func)) = iter.next() else {
            let msg = if id == 42 {
                "argumen 3 lipat harus berupa fungsi"
            } else {
                "argumen 2 harus berupa fungsi"
            };
            return self.raise(rchunk, "TYPE", msg, line);
        };
        let (min_arity, arity, is_variadic) = (
            func.proto.min_arity,
            func.proto.arity,
            func.proto.is_variadic,
        );
        let butuh_arity = if id == 42 { 2 } else { 1 };
        let valid_arity = if is_variadic {
            butuh_arity >= min_arity
        } else {
            butuh_arity >= min_arity && butuh_arity <= arity
        };

        if !valid_arity {
            return self.raise(
                rchunk,
                "FUNGSI",
                &format!("Fungsi callback harus menerima {butuh_arity} argumen"),
                line,
            );
        }

        // Pertahankan snapshot bila callback bisa memutasi daftar asal.
        let daftar = match Rc::try_unwrap(source) {
            Ok(cell) => cell.into_inner(),
            Err(shared) => shared.borrow().clone(),
        };
        if daftar.is_empty() {
            let hasil = if id == 42 {
                awal
            } else {
                Value::Daftar(Rc::new(RefCell::new(Vec::new())))
            };

            self.stack.push(hasil);

            return Ok(());
        }

        let hasil = if id == 40 {
            Vec::with_capacity(daftar.len())
        } else {
            Vec::new()
        };
        self.pending.push(PendingCback {
            mode,
            func,
            sisa: daftar.into_iter(),
            hasil,
            akum: awal,
            terakhir: Value::Kosong,
            base_depth: self.frames.len(),
        });
        self.dorong_callback_frame();
        Ok(())
    }

    #[inline]
    fn push_closure_frame(&mut self, f: Rc<ClosureObj>, stack_base: usize, count: usize) {
        let proto = &f.proto;
        let ip = proto.entry_ip(count);
        if proto.is_variadic {
            let fixed = proto.arity.saturating_sub(1);
            if count > fixed {
                let rest = self.stack.split_off(stack_base + fixed);
                self.stack.push(Value::Daftar(Rc::new(RefCell::new(rest))));
            }
        }
        self.frames.push(CallFrame {
            chunk: proto.chunk.clone(),
            ip,
            stack_base,
            globals: f.globals.as_ref().unwrap_or(&self.globals).clone(),
            closure: Some(f),
            module_path: None,
        });
    }

    fn dorong_callback_frame(&mut self) {
        // Arity sudah diperiksa saat membuat pending. Ambil elemen dalam O(1).
        let p = self.pending.last_mut().unwrap();
        let value = p.sisa.next().expect("callback dengan elemen tersisa");
        let base = self.stack.len();
        if p.akum_ada() {
            self.stack
                .push(std::mem::replace(&mut p.akum, Value::Kosong));
        }
        if matches!(p.mode, PendingMode::Saring) {
            p.terakhir = value.clone();
        }
        self.stack.push(value);
        let f = p.func.clone();
        self.push_closure_frame(f, base, self.stack.len() - base);
    }

    fn pending_last_selesai(&self) -> bool {
        match self.pending.last() {
            Some(p) => self.frames.len() == p.base_depth,

            None => false,
        }
    }

    fn lanjutkan_pending(&mut self) {
        let result = self.stack.pop().unwrap_or(Value::Kosong);
        let p = self.pending.last_mut().unwrap();
        match p.mode {
            PendingMode::Peta => p.hasil.push(result),
            PendingMode::Saring if result.is_truthy() => p
                .hasil
                .push(std::mem::replace(&mut p.terakhir, Value::Kosong)),
            PendingMode::Saring | PendingMode::Setiap => {}
            PendingMode::Lipat => p.akum = result,
        }
        if p.sisa.len() != 0 {
            self.dorong_callback_frame();
            return;
        }
        let p = self.pending.pop().unwrap();
        self.stack.push(match p.mode {
            PendingMode::Peta | PendingMode::Saring => {
                Value::Daftar(Rc::new(RefCell::new(p.hasil)))
            }
            PendingMode::Setiap => Value::Kosong,
            PendingMode::Lipat => p.akum,
        });
    }

    fn panggil_nilai_dengan_args(
        &mut self,
        rchunk: &Rc<Chunk>,
        func_val: Value,
        args: Vec<Value>,
        line: usize,
    ) -> Result<(), EvernightError> {
        let arg_count = args.len();
        match func_val {
            Value::Fungsi(closure) => {
                let proto = &closure.proto;
                if arg_count < proto.min_arity || (!proto.is_variadic && arg_count > proto.arity) {
                    let msg = if proto.is_variadic {
                        format!(
                            "Fungsi '{}' butuh minimal {} argumen, diberikan {}",
                            proto.name, proto.min_arity, arg_count
                        )
                    } else if proto.min_arity == proto.arity {
                        format!(
                            "Fungsi '{}' butuh {} argumen, diberikan {}",
                            proto.name, proto.arity, arg_count
                        )
                    } else {
                        format!(
                            "Fungsi '{}' butuh {} sampai {} argumen, diberikan {}",
                            proto.name, proto.min_arity, proto.arity, arg_count
                        )
                    };
                    return self.raise(rchunk, "FUNGSI", &msg, line);
                }

                let stack_base = self.stack.len();
                self.stack.extend(args);
                self.push_closure_frame(closure, stack_base, arg_count);
                Ok(())
            }
            Value::FungsiAsli { name, id } => match id {
                crate::compiler::expressions::BUILTIN_FN_CETAK => {
                    let mut line_buf = String::new();
                    for arg in &args {
                        line_buf.push_str(&arg.to_string());
                    }
                    if let Some(ref mut out) = self.captured_output {
                        out.push(line_buf);
                    } else {
                        println!("{}", line_buf);
                    }
                    self.stack.push(Value::Kosong);
                    Ok(())
                }
                crate::compiler::expressions::BUILTIN_FN_BACA
                | crate::compiler::expressions::BUILTIN_FN_BACA_ANGKA => {
                    let is_angka = id == crate::compiler::expressions::BUILTIN_FN_BACA_ANGKA;
                    let prompt = if args.is_empty() {
                        String::new()
                    } else if args.len() == 1 {
                        match &args[0] {
                            Value::Teks(s) => s.clone(),
                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Prompt baca harus bertipe teks",
                                    line,
                                )
                            }
                        }
                    } else {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "baca/baca_angka menerima maksimal 1 argumen (prompt)",
                            line,
                        );
                    };
                    if !prompt.is_empty() {
                        print!("{}", prompt);
                        use std::io::Write;
                        std::io::stdout().flush().ok();
                    }
                    let input = self.read_input_line(line)?;
                    if is_angka {
                        match input.trim().parse::<f64>() {
                            Ok(n) => {
                                self.stack.push(Value::Angka(n));
                                Ok(())
                            }
                            Err(_) => self.raise(
                                rchunk,
                                "NaN",
                                &format!(
                                    "'{}' bukan angka yang valid untuk baca_angka",
                                    input.trim()
                                ),
                                line,
                            ),
                        }
                    } else {
                        self.stack.push(Value::Teks(input.trim().to_string()));
                        Ok(())
                    }
                }
                crate::compiler::expressions::BUILTIN_FN_BERSIHKAN => {
                    if let Some(ref mut out) = self.captured_output {
                        out.push("[BERSIHKAN]".to_string());
                    } else {
                        print!("\x1b[2J\x1b[H");
                        use std::io::Write;
                        std::io::stdout().flush().ok();
                    }
                    self.stack.push(Value::Kosong);
                    Ok(())
                }
                b if (crate::compiler::expressions::BUILTIN_FN_BASE
                    ..crate::compiler::expressions::BUILTIN_FN_BASE + 100)
                    .contains(&b) =>
                {
                    let bid = (b - crate::compiler::expressions::BUILTIN_FN_BASE) as u8;
                    self.run_builtin(rchunk, bid, args, line)
                }
                _ => self.panggil_fungsi_asli(rchunk, id, &name, args, line),
            },
            Value::MetodeAsli { name, id, target } => {
                self.panggil_metode_asli(rchunk, id, &name, *target, args, line)
            }
            _ => self.raise(
                rchunk,
                "FUNGSI",
                &format!("'{}' bukan fungsi", func_val),
                line,
            ),
        }
    }
}

fn parse_bentuk_args(args: &[Value], start_idx: usize) -> Result<Vec<usize>, String> {
    if args.len() <= start_idx {
        return Err("Bentuk (shape) tidak diberikan".to_string());
    }

    if args.len() == start_idx + 1 {
        match &args[start_idx] {
            Value::Daftar(list) => {
                let mut dims = Vec::new();

                for item in list.borrow().iter() {
                    match item {
                        Value::Angka(n) => {
                            if *n < 0.0 || n.fract() != 0.0 {
                                return Err(
                                    "Dimensi bentuk harus berupa bilangan bulat non-negatif"
                                        .to_string(),
                                );
                            }

                            dims.push(*n as usize);
                        }

                        _ => return Err("Elemen bentuk harus berupa angka".to_string()),
                    }
                }

                return Ok(dims);
            }

            Value::Angka(n) => {
                if *n < 0.0 || n.fract() != 0.0 {
                    return Err(
                        "Dimensi bentuk harus berupa bilangan bulat non-negatif".to_string()
                    );
                }

                return Ok(vec![*n as usize]);
            }

            _ => return Err("Bentuk harus berupa daftar angka atau angka tunggal".to_string()),
        }
    }

    let mut dims = Vec::new();

    for arg in &args[start_idx..] {
        match arg {
            Value::Angka(n) => {
                if *n < 0.0 || n.fract() != 0.0 {
                    return Err(
                        "Dimensi bentuk harus berupa bilangan bulat non-negatif".to_string()
                    );
                }

                dims.push(*n as usize);
            }

            _ => return Err("Argumen dimensi harus berupa angka".to_string()),
        }
    }

    Ok(dims)
}

fn parse_sumbu_opt(args: &[Value], idx: usize) -> Result<Option<usize>, String> {
    if let Some(val) = args.get(idx) {
        match val {
            Value::Kosong => Ok(None),

            Value::Angka(n) => {
                if *n < 0.0 || n.fract() != 0.0 {
                    return Err("Sumbu harus berupa angka bulat (0 atau 1)".to_string());
                }

                Ok(Some(*n as usize))
            }

            _ => Err("Sumbu harus berupa angka (0 atau 1)".to_string()),
        }
    } else {
        Ok(None)
    }
}

fn parse_arg_kolom_list(args: &[Value]) -> Result<Vec<String>, String> {
    if args.is_empty() {
        return Err("Daftar kolom tidak boleh kosong".to_string());
    }

    if args.len() == 1 {
        match &args[0] {
            Value::Daftar(list) => {
                let mut out = Vec::new();

                for item in list.borrow().iter() {
                    match item {
                        Value::Teks(s) => out.push(s.clone()),

                        _ => return Err("Nama kolom dalam daftar harus berupa teks".to_string()),
                    }
                }

                return Ok(out);
            }

            Value::Teks(s) => return Ok(vec![s.clone()]),

            _ => return Err("Argumen kolom harus berupa teks atau daftar teks".to_string()),
        }
    }

    let mut out = Vec::new();

    for a in args {
        match a {
            Value::Teks(s) => out.push(s.clone()),

            _ => return Err("Argumen kolom harus berupa teks".to_string()),
        }
    }

    Ok(out)
}

fn ekstrak_vektor_f64(v: &Value) -> Result<Vec<f64>, String> {
    match v {
        Value::Larik(l) => Ok(l.borrow().data.clone()),

        Value::Daftar(d) => {
            let list = d.borrow();

            let mut out = Vec::with_capacity(list.len());

            for item in list.iter() {
                match item {
                    Value::Angka(n) => out.push(*n),

                    _ => return Err("Elemen daftar harus berupa angka numerik".to_string()),
                }
            }

            Ok(out)
        }

        _ => Err("Data harus berupa Larik atau Daftar angka".to_string()),
    }
}

fn ekstrak_vektor_string(v: &Value) -> Result<Vec<String>, String> {
    match v {
        Value::Daftar(d) => {
            let list = d.borrow();

            let mut out = Vec::with_capacity(list.len());

            for item in list.iter() {
                out.push(item.to_string());
            }

            Ok(out)
        }

        Value::Teks(s) => Ok(vec![s.clone()]),

        _ => Err("Data label atau kategori harus berupa daftar teks".to_string()),
    }
}

fn ekstrak_matriks_f64(v: &Value) -> Result<Vec<Vec<f64>>, String> {
    match v {
        Value::Larik(l) => {
            let arr = l.borrow();

            if arr.bentuk.len() != 2 {
                return Err(format!(
                    "Matriks harus 2 dimensi, memiliki bentuk {:?}",
                    arr.bentuk
                ));
            }

            let rows = arr.bentuk[0];

            let cols = arr.bentuk[1];

            let mut out = Vec::with_capacity(rows);

            for r in 0..rows {
                let start = r * cols;

                out.push(arr.data[start..start + cols].to_vec());
            }

            Ok(out)
        }

        Value::Daftar(d) => {
            let list = d.borrow();

            if list.is_empty() {
                return Ok(Vec::new());
            }

            let mut out = Vec::with_capacity(list.len());

            for row_val in list.iter() {
                let row_f64 = ekstrak_vektor_f64(row_val)?;

                out.push(row_f64);
            }

            Ok(out)
        }

        _ => Err("Data matriks harus berupa Larik 2D atau Daftar dari Daftar angka".to_string()),
    }
}

fn nilai_sama(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Angka(x), Value::Angka(y)) => x == y,

        (Value::Teks(x), Value::Teks(y)) => x == y,

        (Value::Bolean(x), Value::Bolean(y)) => x == y,

        (Value::Kosong, Value::Kosong) => true,

        (Value::Daftar(x), Value::Daftar(y)) => {
            let x = x.borrow();

            let y = y.borrow();

            x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| nilai_sama(a, b))
        }

        (Value::Larik(x), Value::Larik(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::Tabel(x), Value::Tabel(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::Grafik(x), Value::Grafik(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::Transformer(x), Value::Transformer(y)) => {
            Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow()
        }

        (Value::Pipa(x), Value::Pipa(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::Model(x), Value::Model(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::ModelSyaraf(x), Value::ModelSyaraf(y)) => {
            Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow()
        }

        (Value::Pengoptimal(x), Value::Pengoptimal(y)) => {
            Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow()
        }

        (Value::Pelatih(x), Value::Pelatih(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::Lapisan(x), Value::Lapisan(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::FungsiKerugian(x), Value::FungsiKerugian(y)) => {
            Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow()
        }

        (Value::Callback(x), Value::Callback(y)) => Rc::ptr_eq(x, y) || *x.borrow() == *y.borrow(),

        (Value::Kamus(x), Value::Kamus(y)) => Rc::ptr_eq(x, y),

        (Value::Fungsi(x), Value::Fungsi(y)) => Rc::ptr_eq(x, y),

        (Value::Web(x), Value::Web(y)) => Rc::ptr_eq(x, y),

        _ => false,
    }
}

fn urut_banding(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Angka(x), Value::Angka(y)) => x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal),

        (Value::Teks(x), Value::Teks(y)) => x.cmp(y),

        _ => std::cmp::Ordering::Equal,
    }
}

fn kunci_teks(v: &Value) -> String {
    match v {
        Value::Teks(s) => s.clone(),

        other => other.to_string(),
    }
}

fn salin_nilai(v: &Value, visited: &mut HashMap<usize, Value>) -> Value {
    match v {
        Value::Larik(l) => {
            let id = Rc::as_ptr(l) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Larik(Rc::new(RefCell::new(l.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Tabel(t) => {
            let id = Rc::as_ptr(t) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Tabel(Rc::new(RefCell::new(t.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Grafik(g) => {
            let id = Rc::as_ptr(g) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Grafik(Rc::new(RefCell::new(g.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Transformer(t) => {
            let id = Rc::as_ptr(t) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Transformer(Rc::new(RefCell::new(t.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Pipa(p) => {
            let id = Rc::as_ptr(p) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Pipa(Rc::new(RefCell::new(p.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Model(m) => {
            let id = Rc::as_ptr(m) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Model(Rc::new(RefCell::new(m.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::ModelSyaraf(m) => {
            let id = Rc::as_ptr(m) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::ModelSyaraf(Rc::new(RefCell::new(m.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Pengoptimal(o) => {
            let id = Rc::as_ptr(o) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Pengoptimal(Rc::new(RefCell::new(o.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Pelatih(p) => {
            let id = Rc::as_ptr(p) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Pelatih(Rc::new(RefCell::new(p.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Lapisan(l) => {
            let id = Rc::as_ptr(l) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Lapisan(Rc::new(RefCell::new(l.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::FungsiKerugian(k) => {
            let id = Rc::as_ptr(k) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::FungsiKerugian(Rc::new(RefCell::new(k.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Callback(c) => {
            let id = Rc::as_ptr(c) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Callback(Rc::new(RefCell::new(c.borrow().clone())));

            visited.insert(id, baru.clone());

            baru
        }

        Value::Daftar(d) => {
            let id = Rc::as_ptr(d) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Daftar(Rc::new(RefCell::new(Vec::new())));

            visited.insert(id, baru.clone());

            let isi: Vec<Value> = d.borrow().iter().map(|e| salin_nilai(e, visited)).collect();

            if let Value::Daftar(b) = &baru {
                *b.borrow_mut() = isi;
            }

            baru
        }

        Value::Kamus(m) => {
            let id = Rc::as_ptr(m) as usize;

            if let Some(v) = visited.get(&id) {
                return v.clone();
            }

            let baru = Value::Kamus(Rc::new(RefCell::new(HashMap::new())));

            visited.insert(id, baru.clone());

            let mut isi = HashMap::new();

            for (k, val) in m.borrow().iter() {
                isi.insert(k.clone(), salin_nilai(val, visited));
            }

            if let Value::Kamus(b) = &baru {
                *b.borrow_mut() = isi;
            }

            baru
        }

        other => other.clone(),
    }
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;

    let era = if z >= 0 { z } else { z - 146096 } / 146097;

    let doe = z - era * 146097;

    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;

    let y = yoe + era * 400;

    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);

    let mp = (5 * doy + 2) / 153;

    let d = doy - (153 * mp + 2) / 5 + 1;

    let m = if mp < 10 { mp + 3 } else { mp - 9 };

    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn iso_8601(milis: i64) -> String {
    let detik = milis.div_euclid(1000);

    let sisa = milis.rem_euclid(1000);

    let days = detik.div_euclid(86400);

    let (tahun, bulan, tgl) = civil_from_days(days);

    let jam = detik.rem_euclid(86400) / 3600;

    let menit = detik.rem_euclid(3600) / 60;

    let dtk = detik.rem_euclid(60);

    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        tahun, bulan, tgl, jam, menit, dtk, sisa
    )
}

fn parse_slice_int(val: &Value) -> Result<Option<i64>, (&'static str, String)> {
    match val {
        Value::Kosong => Ok(None),
        Value::Angka(n) => {
            if !n.is_finite() || n.fract() != 0.0 {
                return Err((
                    "TYPE",
                    "Indeks dan langkah slice harus berupa bilangan bulat".to_string(),
                ));
            }
            Ok(Some(*n as i64))
        }
        _ => Err((
            "TYPE",
            "Indeks dan langkah slice harus berupa bilangan bulat".to_string(),
        )),
    }
}

fn hitung_indeks_iris(
    len: usize,
    start: &Value,
    end: &Value,
    step: &Value,
) -> Result<Vec<usize>, (&'static str, String)> {
    let start_opt = parse_slice_int(start)?;
    let end_opt = parse_slice_int(end)?;
    let step_val = parse_slice_int(step)?.unwrap_or(1);

    if step_val == 0 {
        return Err(("INDEX", "Langkah slice tidak boleh nol!".to_string()));
    }

    let len_i = len as i64;
    let mut hasil = Vec::new();

    if step_val > 0 {
        let mut s = start_opt.unwrap_or(0);
        if s < 0 {
            s = s.saturating_add(len_i);
        }
        s = s.clamp(0, len_i);

        let mut e = end_opt.unwrap_or(len_i);
        if e < 0 {
            e = e.saturating_add(len_i);
        }
        e = e.clamp(0, len_i);

        let mut i = s;
        while i < e {
            hasil.push(i as usize);
            i = i.saturating_add(step_val);
        }
    } else {
        if len == 0 {
            return Ok(hasil);
        }
        let s = match start_opt {
            Some(mut x) => {
                if x < 0 {
                    x = x.saturating_add(len_i);
                }
                x.clamp(-1, len_i - 1)
            }
            None => len_i - 1,
        };
        let e = match end_opt {
            Some(mut x) => {
                if x < 0 {
                    x = x.saturating_add(len_i);
                }
                x.clamp(-1, len_i - 1)
            }
            None => -1,
        };
        let mut i = s;
        while i > e {
            hasil.push(i as usize);
            i = i.saturating_add(step_val);
        }
    }

    Ok(hasil)
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

fn metode_syaraf(k: &str, target: &Value) -> Option<Value> {
    let (name, id) = match k {
        "maju" | "forward" => ("maju", crate::matra::MATRA_METHOD_SYARAF_MAJU),
        "mundur" | "backward" => ("mundur", crate::matra::MATRA_METHOD_SYARAF_MUNDUR),
        "prediksi" | "predict" => ("prediksi", crate::matra::MATRA_METHOD_SYARAF_PREDIKSI),
        "mode_latih" => ("mode_latih", crate::matra::MATRA_METHOD_SYARAF_MODE_LATIH),
        "mode_evaluasi" => ("mode_evaluasi", crate::matra::MATRA_METHOD_SYARAF_MODE_EVAL),
        "simpan" => ("simpan", crate::matra::MATRA_METHOD_SYARAF_SIMPAN),
        "muat" => ("muat", crate::matra::MATRA_METHOD_SYARAF_MUAT),
        _ => return None,
    };
    Some(Value::MetodeAsli {
        name: name.into(),
        id,
        target: Box::new(target.clone()),
    })
}

#[cfg(test)]
mod memory_tests {
    use super::*;
    fn code(src: &str) -> Chunk {
        let mut c = Compiler::new();
        c.compile_checked(
            &Parser::new(Lexer::new(src).scan_tokens().unwrap())
                .parse()
                .unwrap(),
        )
        .unwrap();
        c.chunk
    }
    #[test]
    fn session_release() {
        let mut vm = Vm::new();
        vm.run_incremental(code(
            "impor daftar\nvariabel data = [1]\ntambah(data,data)\nfungsi f(){ kembali 1 }",
        ))
        .unwrap();
        let env = Rc::downgrade(&vm.globals);
        let list = match &vm.globals.borrow().values["data"] {
            Value::Daftar(d) => Rc::downgrade(d),
            _ => panic!(),
        };
        assert_eq!(vm.globals.borrow().values["data"].to_string(), "[1, ...]");
        vm.run(code("variabel x = 7")).unwrap();
        assert!(env.upgrade().is_none() && list.upgrade().is_none());
    }
    #[test]
    fn host_keeps_closure() {
        let mut vm = Vm::new();
        vm.run(code("variabel x = 42\nfungsi f(){ kembali x }"))
            .unwrap();
        let f = vm.globals.borrow().values["f"].clone();
        let env = Rc::downgrade(&vm.globals);
        vm.run(code("variabel y = 1")).unwrap();
        assert_eq!(
            env.upgrade().unwrap().borrow().values["x"],
            Value::Angka(42.)
        );
        drop(f);
        drop(vm);
        assert!(env.upgrade().is_none());
    }
    #[test]
    fn missing_directory_returns_false() {
        let mut vm = Vm::new();
        vm.set_capture_output(true);
        vm.run(code(
            "impor sistem\ncetak(\"cek: \",ada_file(\"__missing_dir__/missing.eve\"))",
        ))
        .unwrap();
        assert_eq!(vm.take_captured_output(), vec!["cek: salah"]);
    }
    #[test]
    fn bounded_repeat() {
        let mut vm = Vm::new();
        let err = vm
            .run(code(
                "impor string\nvariabel s = ulang_teks(\"abc\", 10000000)",
            ))
            .unwrap_err();
        assert_eq!(err.code, "MEMORY");
    }
    #[test]
    fn cycle_in_callback_result() {
        let mut vm = Vm::new();
        vm.run(code(
            "fungsi salin(x) { kembali x }\nvariabel data = peta([1], salin)\ndata[0] = data",
        ))
        .unwrap();
        let weak = match &vm.globals.borrow().values["data"] {
            Value::Daftar(d) => Rc::downgrade(d),
            _ => panic!(),
        };
        drop(vm);
        assert!(weak.upgrade().is_none(), "daftar hasil callback tertahan");
    }
    #[test]
    fn local_cycle() {
        let mut vm = Vm::new();
        vm.run(code(
            "impor daftar\nfungsi f(){ variabel a = []\ntambah(a,a) }\nf()",
        ))
        .unwrap();
        vm.run(code("variabel ok = 1")).unwrap();
        assert_eq!(vm.cycles.count(), 0);
    }

    #[test]
    fn pulih_setelah_callback_dan_galat_memori() {
        let mut vm = Vm::new();
        vm.run_incremental(code("variabel tetap_hidup = 41"))
            .unwrap();
        for src in [
            "impor daftar\npeta([1],fungsi(x){ lempar \"uji\" })",
            "impor string\nulang_teks(\"abc\",10000000)",
        ] {
            assert!(vm.run_incremental(code(src)).is_err());
            assert_eq!(
                vm.run_incremental(code("kembali tetap_hidup + 1")).unwrap(),
                Value::Angka(42.)
            );
        }
    }
}
