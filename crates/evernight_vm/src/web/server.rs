//! Actor VM single-owner + thread-pool TCP HTTP/1.1 untuk modul `web`.

use super::http::{
    baca_sesi, mime_dari_ekstensi, tulis_respons_http, validasi_header_aman, RawHttpRequest,
    RawHttpResponse, DEFAULT_MAX_BODY_BYTES,
};
use super::router::{cocokkan_rute, HasilRute, RuteWeb};
use super::template::render_template_str;
use super::{
    buat_kamus_req, bungkus_respons_value, ekstrak_raw_respons, panggil_dengan_aritmetika_handler,
    panggil_error_handler, panggil_middleware_step, WebApp, WebNextState, WebObj, WebRespons,
    WEB_METHOD_LANJUT,
};
use crate::value::Value;
use crate::vm::Vm;
use evernight_core::EvernightError;
use std::cell::RefCell;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

// A short burst of descriptor or socket-buffer pressure need not stop the VM.
// Bound retries so persistent failures still surface to the caller.
fn accept_backoff(err: &io::Error, failures: u32) -> Option<Duration> {
    let pressure = match err.raw_os_error() {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        Some(23 | 24 | 105) => true, // ENFILE, EMFILE, ENOBUFS
        #[cfg(windows)]
        Some(10024 | 10055) => true, // WSAEMFILE, WSAENOBUFS
        _ => err.kind() == ErrorKind::OutOfMemory,
    };
    (pressure && failures < 8).then(|| Duration::from_millis(5 << failures.min(4)))
}

const WORKER_COUNT: usize = 8;
const MAX_SESSION_REQUESTS: u16 = 256;
const SESSION_IDLE: Duration = Duration::from_millis(250);

const MAX_SOCKET_QUEUE: usize = 64;
const IO_LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone, Copy)]
pub(super) struct Deadlines {
    pub read: Duration,
    pub response: Duration,
}

impl Default for Deadlines {
    fn default() -> Self {
        Self {
            read: IO_LIMIT,
            response: Duration::from_secs(30),
        }
    }
}

// Total batas baca sejak accept; cek shutdown meski klien tidak mengirim data.
struct RequestReader<'a> {
    stream: &'a mut TcpStream,
    shutdown: &'a AtomicBool,
    until: Instant,
}
impl Read for RequestReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.shutdown.load(Ordering::Relaxed) {
                return Err(ErrorKind::ConnectionAborted.into());
            }
            let left = self.until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            self.stream
                .set_read_timeout(Some(left.min(Duration::from_millis(100))))?;
            match self.stream.read(buf) {
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) =>
                {
                    continue
                }
                r => return r,
            }
        }
    }
}

struct ResponseWriter<'a> {
    stream: &'a mut TcpStream,
    until: Instant,
}
impl Write for ResponseWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(ErrorKind::TimedOut.into());
        }
        self.stream.set_write_timeout(Some(left))?;
        self.stream.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}
fn send_response(stream: &mut TcpStream, resp: &RawHttpResponse, head: bool) {
    let mut out = ResponseWriter {
        stream,
        until: Instant::now() + IO_LIMIT,
    };
    let _ = tulis_respons_http(&mut out, resp, head);
}

pub struct WebServerConfig {
    pub host: String,
    pub port: u16,
    pub max_body: usize,
    pub max_requests: Option<usize>,
    pub senyap: bool,
    pub on_ready: Option<Value>,
}

struct StaticFile {
    handle: fs::File,
    length: u64,
}
// Only owned path data and a socket worker's request cross this boundary.
// VM values, routing and middleware never leave the actor.
struct Lookup {
    req: RawHttpRequest,
    root: std::path::PathBuf,
    mounts: Vec<super::StaticMount>,
}

struct Prepared {
    mounts: Vec<super::StaticMount>,
    response: Option<RawHttpResponse>,
    file: Option<StaticFile>,
}

enum Reply {
    Resolve(Box<Lookup>),
    Done(RawHttpResponse, Option<StaticFile>),
}

fn can_stream(app: &WebApp) -> bool {
    app.global_middlewares.iter().all(|mw| {
        matches!(
            mw,
            Value::MetodeAsli {
                id: super::WEB_METHOD_MW_CORS,
                ..
            }
        )
    })
}

fn send_file(
    stream: &mut TcpStream,
    resp: &RawHttpResponse,
    file: StaticFile,
    head: bool,
) -> io::Result<()> {
    let mut out = ResponseWriter {
        stream,
        until: Instant::now() + IO_LIMIT,
    };
    super::http::tulis_header(&mut out, resp, file.length, false)?;
    if !head {
        // Never send bytes appended after the Content-Length snapshot.
        let mut input = file.handle.take(file.length);
        let mut buf = vec![0; 64 * 1024];
        while input.limit() > 0 {
            let n = input.read(&mut buf)?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            out.write_all(&buf[..n])?;
        }
    }
    out.flush()
}

struct HttpJob {
    until: Instant,
    req: RawHttpRequest,
    resp_tx: mpsc::SyncSender<Reply>,
    prepared: Option<Box<Prepared>>,
}

#[derive(Clone)]
pub enum MatchedTarget {
    Route {
        handler: Value,
        route_middlewares: Vec<Value>,
    },
    Static(RawHttpResponse),
    MethodNotAllowed(Vec<String>),
    NotFound(Option<Value>),
}

pub fn jalankan_server_tcp(
    vm: &mut Vm,
    app_rc: Rc<RefCell<WebApp>>,
    cfg: WebServerConfig,
    line: usize,
) -> Result<(), EvernightError> {
    jalankan_dengan_batas(vm, app_rc, cfg, line, Deadlines::default())
}

pub(super) fn jalankan_dengan_batas(
    vm: &mut Vm,
    app_rc: Rc<RefCell<WebApp>>,
    cfg: WebServerConfig,
    line: usize,
    deadlines: Deadlines,
) -> Result<(), EvernightError> {
    let bind_addr = format!("{}:{}", cfg.host, cfg.port);
    let listener = TcpListener::bind(&bind_addr).map_err(|e| {
        EvernightError::bahaya(
            "WEB",
            line,
            0,
            format!("Gagal menjalankan server pada '{}': {}", bind_addr, e),
        )
    })?;

    let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(cfg.port);
    listener.set_nonblocking(true).map_err(|e| {
        EvernightError::bahaya(
            "WEB",
            line,
            0,
            format!("Gagal mengatur mode non-blocking TCP listener: {}", e),
        )
    })?;

    #[cfg(feature = "server-poll")]
    let (listener, mut poll, mut events) = {
        let mut socket = mio::net::TcpListener::from_std(listener);
        let poll =
            mio::Poll::new().map_err(|e| EvernightError::bahaya("WEB", line, 0, e.to_string()))?;
        poll.registry()
            .register(&mut socket, mio::Token(0), mio::Interest::READABLE)
            .map_err(|e| EvernightError::bahaya("WEB", line, 0, e.to_string()))?;
        (socket, poll, mio::Events::with_capacity(8))
    };
    let url = format!("http://{}:{}", cfg.host, actual_port);
    if !cfg.senyap {
        println!("[evernight web] Server berjalan di {}", url);
    }

    let shutdown = Arc::new(AtomicBool::new(false));
    app_rc.borrow_mut().shutdown = Some(Arc::clone(&shutdown));

    if let Some(on_ready) = cfg.on_ready {
        let mut info = std::collections::HashMap::new();
        info.insert("host".to_string(), Value::Teks(cfg.host.clone()));
        info.insert("port".to_string(), Value::Angka(actual_port as f64));
        info.insert("url".to_string(), Value::Teks(url));
        let info_val = Value::Kamus(Rc::new(RefCell::new(info)));
        if let Err(e) = vm.panggil_nilai_sinkron(on_ready, vec![info_val], line) {
            app_rc.borrow_mut().shutdown = None;
            return Err(e);
        }
    }

    if shutdown.load(Ordering::SeqCst) {
        app_rc.borrow_mut().shutdown = None;
        return Ok(());
    }

    let (accept_tx, accept_rx) = mpsc::sync_channel::<(TcpStream, Instant, u16)>(MAX_SOCKET_QUEUE);
    // Only the listener holds a strong sender so workers cannot keep the queue alive.
    let accept_tx = Arc::new(accept_tx);
    let recycle = Arc::downgrade(&accept_tx);
    let accept_rx = Arc::new(Mutex::new(accept_rx));
    let (job_tx, job_rx) = mpsc::sync_channel::<HttpJob>(64);

    let listener_shutdown = Arc::clone(&shutdown);
    let listener_handle = thread::spawn(move || {
        let mut accepted = 0_u64;
        let mut rejected = 0_u64;
        let mut pressure_failures = 0;
        while !listener_shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    #[cfg(feature = "server-poll")]
                    let stream = TcpStream::from(stream);
                    pressure_failures = 0;
                    accepted += 1;
                    // Jangan tahan soket tanpa batas atau menghambat shutdown.
                    match accept_tx.try_send((stream, Instant::now(), 0)) {
                        Ok(()) => {}
                        Err(mpsc::TrySendError::Full(stream)) => {
                            rejected += 1;
                            drop(stream)
                        }
                        Err(mpsc::TrySendError::Disconnected(_)) => break,
                    }
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
                    pressure_failures = 0;
                    #[cfg(feature = "server-poll")]
                    if let Err(e) = poll.poll(&mut events, Some(Duration::from_millis(50))) {
                        if e.kind() != ErrorKind::Interrupted {
                            return Err(e);
                        }
                    }
                    #[cfg(not(feature = "server-poll"))]
                    thread::sleep(Duration::from_millis(5));
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::Interrupted
                            | ErrorKind::ConnectionAborted
                            | ErrorKind::ConnectionReset
                    ) =>
                {
                    continue
                }
                Err(e) => {
                    let Some(delay) = accept_backoff(&e, pressure_failures) else {
                        return Err(e);
                    };
                    pressure_failures += 1;
                    thread::sleep(delay);
                }
            }
        }
        Ok((accepted, rejected))
    });

    let mut worker_handles = Vec::with_capacity(WORKER_COUNT);
    let max_body = if cfg.max_body == 0 {
        DEFAULT_MAX_BODY_BYTES
    } else {
        cfg.max_body
    };
    for _ in 0..WORKER_COUNT {
        let recycle = recycle.clone();
        let rx = Arc::clone(&accept_rx);
        let tx = job_tx.clone();
        let w_shutdown = Arc::clone(&shutdown);
        worker_handles.push(thread::spawn(move || loop {
            let (mut stream, accepted, served) = {
                let guard = match rx.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                match guard.recv() {
                    Ok(s) => s,
                    Err(_) => break,
                }
            };
            if w_shutdown.load(Ordering::Relaxed) {
                break;
            }
            if served > 0 {
                // Idle sockets cannot hold a worker for the full header deadline.
                let left = (accepted + SESSION_IDLE.min(deadlines.read))
                    .saturating_duration_since(Instant::now());
                if !next_request_ready(&stream, left) {
                    continue;
                }
            }
            if tangani_koneksi_worker(
                &mut stream,
                &tx,
                max_body,
                &w_shutdown,
                accepted,
                deadlines,
                served + 1 < MAX_SESSION_REQUESTS,
            ) {
                // Yield after one response so a hot client cannot monopolize a worker.
                if let Some(sender) = recycle.upgrade() {
                    let _ = sender.try_send((stream, Instant::now(), served + 1));
                }
            }
        }));
    }
    drop(job_tx);

    let mut served: usize = 0;
    while !shutdown.load(Ordering::Relaxed) {
        match job_rx.recv_timeout(Duration::from_millis(20)) {
            Ok(job) => {
                // Jangan jalankan mutasi jika pekerjaan sudah kedaluwarsa di antrean.
                if Instant::now() >= job.until {
                    let _ = job.resp_tx.try_send(Reply::Done(timeout_response(), None));
                    continue;
                }
                let app = app_rc.borrow();
                let matched = cocokkan_rute(&app.routes, &job.req.method, &job.req.raw_path);
                if job.prepared.is_none()
                    && !matches!(matched, HasilRute::Cocok { .. })
                    && matches!(job.req.method.as_str(), "GET" | "HEAD")
                    && !app.static_mounts.is_empty()
                    && can_stream(&app)
                {
                    let _ = job.resp_tx.send(Reply::Resolve(Box::new(Lookup {
                        req: job.req,
                        root: vm.entry_dir().to_owned(),
                        mounts: app.static_mounts.clone(),
                    })));
                    continue;
                }
                drop(app);
                let mut file = None;
                let resp = dispatch(
                    vm,
                    &app_rc,
                    job.req,
                    line,
                    matched,
                    job.prepared,
                    Some(&mut file),
                );
                if resp.status != 200 || !resp.body.is_empty() {
                    file = None;
                }
                let _ = job.resp_tx.send(Reply::Done(resp, file));
                served += 1;
                if let Some(maks) = cfg.max_requests {
                    if served >= maks {
                        shutdown.store(true, Ordering::SeqCst);
                        break;
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }

    shutdown.store(true, Ordering::SeqCst);
    drop(job_rx);
    let listener_result = listener_handle.join();
    for handle in worker_handles {
        let _ = handle.join();
    }
    app_rc.borrow_mut().shutdown = None;
    let (accepted, rejected) = listener_result
        .map_err(|_| EvernightError::bahaya("WEB", line, 0, "Listener berhenti"))?
        .map_err(|e| EvernightError::bahaya("WEB", line, 0, e.to_string()))?;
    if !cfg.senyap {
        eprintln!("[evernight web] accepted={accepted} queue_rejected={rejected} served={served}");
    }
    Ok(())
}

// A busy worker pool can outlive the idle budget even though the next
// request is already in the kernel buffer. Never discard those bytes just
// because this socket had to wait in the queue. The reader still enforces
// the original absolute deadline, including queue time.
fn next_request_ready(stream: &TcpStream, left: Duration) -> bool {
    let configured = if left.is_zero() {
        // tangani_koneksi_worker restores blocking mode before parsing.
        stream.set_nonblocking(true)
    } else {
        stream.set_read_timeout(Some(left))
    };
    configured.is_ok() && matches!(stream.peek(&mut [0]), Ok(1))
}

fn tangani_koneksi_worker(
    stream: &mut TcpStream,
    job_tx: &mpsc::SyncSender<HttpJob>,
    max_body: usize,
    shutdown: &AtomicBool,
    accepted: Instant,
    deadlines: Deadlines,
    allow_reuse: bool,
) -> bool {
    if stream.set_nonblocking(false).is_err() {
        return false;
    }
    let remote_ip = stream
        .peer_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "127.0.0.1".to_owned());
    let until = accepted + deadlines.read;
    let mut reader = RequestReader {
        stream,
        shutdown,
        until,
    };
    let parsed = baca_sesi(&mut reader, remote_ip, max_body);
    if shutdown.load(Ordering::Relaxed) {
        return false;
    }
    if Instant::now() >= until {
        send_response(
            stream,
            &RawHttpResponse::text(408, "Waktu baca permintaan habis"),
            false,
        );
        return false;
    }
    let (req, reuse) = match parsed {
        Ok(Some(r)) => r,
        Ok(None) => return false,
        Err(e) => {
            send_response(stream, &RawHttpResponse::text(e.status, e.message), false);
            return false;
        }
    };
    let is_head = req.method == "HEAD";
    let until = Instant::now() + deadlines.response;
    let mut req = req;
    let mut prepared = None;
    let resp = loop {
        if Instant::now() >= until {
            break timeout_response();
        }
        let (resp_tx, resp_rx) = mpsc::sync_channel(1);
        if job_tx
            .try_send(HttpJob {
                req,
                resp_tx,
                until,
                prepared,
            })
            .is_err()
        {
            break RawHttpResponse::text(503, "Server sibuk atau berhenti");
        }
        match resp_rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Reply::Resolve(plan)) => {
                let Lookup {
                    req: original,
                    root,
                    mounts,
                } = *plan;
                req = original;
                let mut file = None;
                let response =
                    coba_static_mounts(&root, &mounts, &req.method, &req.path, Some(&mut file));
                prepared = Some(Box::new(Prepared {
                    mounts,
                    response,
                    file,
                }));
            }
            Ok(Reply::Done(r, Some(file))) => {
                let _ = send_file(stream, &r, file, is_head);
                return false;
            }
            Ok(Reply::Done(r, None)) => break r,
            Err(mpsc::RecvTimeoutError::Timeout) => break timeout_response(),
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break RawHttpResponse::text(503, "Server berhenti")
            }
        }
    };
    if allow_reuse
        && reuse
        && resp.status == 200
        && resp.get_header("connection").is_none()
        && !shutdown.load(Ordering::Relaxed)
        && stream.set_nodelay(true).is_ok()
    {
        let mut out = ResponseWriter {
            stream,
            until: Instant::now() + IO_LIMIT,
        };
        return super::http::tulis_sesi(&mut out, &resp, false, true).is_ok();
    }
    send_response(stream, &resp, is_head);
    false
}

fn timeout_response() -> RawHttpResponse {
    RawHttpResponse::text(504, "Waktu tunggu respons habis")
}

pub fn simulasikan_permintaan(
    vm: &mut Vm,
    app_rc: &Rc<RefCell<WebApp>>,
    raw_req: RawHttpRequest,
    line: usize,
) -> RawHttpResponse {
    let is_head = raw_req.method == "HEAD";
    let mut resp = proses_permintaan(vm, app_rc, raw_req, line);
    if is_head {
        if resp.get_header("content-length").is_none() {
            resp.set_header("Content-Length", &resp.body.len().to_string());
        }
        resp.body.clear();
    }
    resp
}

pub fn proses_permintaan(
    vm: &mut Vm,
    app_rc: &Rc<RefCell<WebApp>>,
    raw_req: RawHttpRequest,
    line: usize,
) -> RawHttpResponse {
    let matched = cocokkan_rute(&app_rc.borrow().routes, &raw_req.method, &raw_req.raw_path);
    dispatch(vm, app_rc, raw_req, line, matched, None, None)
}

fn dispatch(
    vm: &mut Vm,
    app_rc: &Rc<RefCell<WebApp>>,
    raw_req: RawHttpRequest,
    line: usize,
    matched: HasilRute,
    prepared: Option<Box<Prepared>>,
    mut file: Option<&mut Option<StaticFile>>,
) -> RawHttpResponse {
    let app = app_rc.borrow();
    let global_mw = app.global_middlewares.clone();
    let err_handler = app.error_handler.clone();
    let (params, target) = match matched {
        HasilRute::Cocok {
            indeks_rute,
            params,
        } => {
            let r: &RuteWeb = &app.routes[indeks_rute];
            (
                params,
                MatchedTarget::Route {
                    handler: r.handler.clone(),
                    route_middlewares: r.middlewares.clone(),
                },
            )
        }
        miss => {
            // Recheck the current routes and mounts after worker I/O. Middleware
            // that can inspect or replace a body retains the buffered path.
            let mut stream_slot = file.as_deref_mut().filter(|_| can_stream(&app));
            let response = match prepared {
                Some(result) if result.mounts == app.static_mounts && stream_slot.is_some() => {
                    if let Some(slot) = stream_slot.take() {
                        *slot = result.file;
                    }
                    result.response
                }
                _ => coba_static_mounts(
                    vm.entry_dir(),
                    &app.static_mounts,
                    &raw_req.method,
                    &raw_req.path,
                    stream_slot,
                ),
            };
            let target = match (response, miss) {
                (Some(resp), _) => MatchedTarget::Static(resp),
                (_, HasilRute::MetodeTidakDiizinkan { diizinkan }) => {
                    MatchedTarget::MethodNotAllowed(diizinkan)
                }
                _ => MatchedTarget::NotFound(app.not_found_handler.clone()),
            };
            (std::collections::HashMap::new(), target)
        }
    };
    drop(app);

    let req_val = buat_kamus_req(&raw_req, params);
    let default_status = match &target {
        MatchedTarget::MethodNotAllowed(_) => 405,
        MatchedTarget::NotFound(_) => 404,
        _ => 200,
    };
    let res_obj = Rc::new(RefCell::new(WebObj::Respons(WebRespons {
        raw: RawHttpResponse::empty(default_status),
        sent: false,
    })));
    let res_val = Value::Web(res_obj.clone());

    let mut middlewares = global_mw;
    if let MatchedTarget::Route {
        route_middlewares, ..
    } = &target
    {
        middlewares.extend(route_middlewares.iter().cloned());
    }

    let hasil = eksekusi_rantai(
        vm,
        &middlewares,
        0,
        target,
        req_val.clone(),
        res_val.clone(),
        line,
    );

    match hasil {
        Ok(val) => ekstrak_raw_respons(vm, val, &res_val),
        Err(err) => {
            if let Some(slot) = file {
                *slot = None;
            }
            if let Some(cb) = err_handler {
                let err_res_val = Value::Web(Rc::new(RefCell::new(WebObj::Respons(WebRespons {
                    raw: RawHttpResponse::empty(500),
                    sent: false,
                }))));
                if let Ok(custom_val) =
                    panggil_error_handler(vm, cb, &err, req_val, err_res_val.clone(), line)
                {
                    let coerced = koersi_ke_respons_value(vm, custom_val, &err_res_val);
                    return ekstrak_raw_respons(vm, coerced, &err_res_val);
                }
            }
            RawHttpResponse::json_str(
                500,
                evernight_core::json::Json::Objek(vec![
                    (
                        "kode".to_string(),
                        evernight_core::json::Json::Teks(err.code),
                    ),
                    (
                        "pesan".to_string(),
                        evernight_core::json::Json::Teks(err.message),
                    ),
                    (
                        "baris".to_string(),
                        evernight_core::json::Json::Angka(err.line as f64),
                    ),
                ])
                .tulis_kompak(),
            )
        }
    }
}

pub fn eksekusi_rantai(
    vm: &mut Vm,
    middlewares: &[Value],
    idx: usize,
    target: MatchedTarget,
    req_val: Value,
    res_val: Value,
    line: usize,
) -> Result<Value, EvernightError> {
    if idx < middlewares.len() {
        let mw = middlewares[idx].clone();
        let next_state = WebNextState {
            middlewares: middlewares.to_vec(),
            idx: idx + 1,
            target,
            req: req_val.clone(),
            res: res_val.clone(),
        };
        let lanjut_fn = Value::MetodeAsli {
            name: "lanjut".to_string(),
            id: WEB_METHOD_LANJUT,
            target: Box::new(Value::Web(Rc::new(RefCell::new(WebObj::Lanjut(
                next_state,
            ))))),
        };
        let out = panggil_middleware_step(vm, mw, req_val, res_val.clone(), lanjut_fn, line)?;
        return Ok(koersi_ke_respons_value(vm, out, &res_val));
    }

    match target {
        MatchedTarget::Route { handler, .. } => {
            let out =
                panggil_dengan_aritmetika_handler(vm, handler, req_val, res_val.clone(), line)?;
            Ok(koersi_ke_respons_value(vm, out, &res_val))
        }
        MatchedTarget::Static(resp) => Ok(bungkus_respons_value(resp)),
        MatchedTarget::MethodNotAllowed(diizinkan) => {
            let allow_hdr = diizinkan.join(", ");
            let mut resp = RawHttpResponse::text(
                405,
                format!("Metode tidak diizinkan. Gunakan: {}", allow_hdr),
            );
            resp.set_header("Allow", &allow_hdr);
            Ok(bungkus_respons_value(resp))
        }
        MatchedTarget::NotFound(Some(nf)) => {
            let out = panggil_dengan_aritmetika_handler(vm, nf, req_val, res_val.clone(), line)?;
            Ok(koersi_ke_respons_value(vm, out, &res_val))
        }
        MatchedTarget::NotFound(None) => Ok(bungkus_respons_value(RawHttpResponse::text(
            404,
            "Halaman atau rute tidak ditemukan (404)",
        ))),
    }
}

fn koersi_ke_respons_value(vm: &mut Vm, val: Value, default_res: &Value) -> Value {
    match val {
        Value::Web(ref rc) if matches!(&*rc.borrow(), WebObj::Respons(_)) => {
            if let Value::Web(def_rc) = default_res {
                if !Rc::ptr_eq(rc, def_rc) {
                    if let (WebObj::Respons(dst), WebObj::Respons(def)) =
                        (&mut *rc.borrow_mut(), &*def_rc.borrow())
                    {
                        for (k, v) in &def.raw.headers {
                            if dst.raw.get_header(k).is_none() {
                                dst.raw.set_header(k, v);
                            }
                        }
                        for c in &def.raw.cookies {
                            if !dst.raw.cookies.contains(c) {
                                dst.raw.cookies.push(c.clone());
                            }
                        }
                    }
                }
            }
            val
        }
        Value::Kosong => default_res.clone(),
        Value::Teks(s) => {
            if let Value::Web(rc) = default_res {
                if let WebObj::Respons(wr) = &*rc.borrow() {
                    if wr.sent {
                        return default_res.clone();
                    }
                }
            }
            let mut resp = RawHttpResponse::text(200, s);
            salin_header_dari_default(default_res, &mut resp);
            bungkus_respons_value(resp)
        }
        Value::Kamus(_) | Value::Daftar(_) => {
            if let Value::Web(rc) = default_res {
                if let WebObj::Respons(wr) = &*rc.borrow() {
                    if wr.sent {
                        return default_res.clone();
                    }
                }
            }
            match crate::json_mod::tulis_teks_json(&val, false) {
                Ok(txt) => {
                    let mut resp = RawHttpResponse::json_str(200, txt);
                    salin_header_dari_default(default_res, &mut resp);
                    bungkus_respons_value(resp)
                }
                Err(e) => {
                    let _ = vm;
                    bungkus_respons_value(RawHttpResponse::text(500, e))
                }
            }
        }
        other => {
            let mut resp = RawHttpResponse::text(200, other.to_string());
            salin_header_dari_default(default_res, &mut resp);
            bungkus_respons_value(resp)
        }
    }
}

fn salin_header_dari_default(default_res: &Value, dst: &mut RawHttpResponse) {
    if let Value::Web(rc) = default_res {
        if let WebObj::Respons(wr) = &*rc.borrow() {
            if wr.raw.status != 200 {
                dst.status = wr.raw.status;
            }
            for (k, v) in &wr.raw.headers {
                if !k.eq_ignore_ascii_case("content-type") {
                    dst.set_header(k, v);
                }
            }
            dst.cookies.extend(wr.raw.cookies.iter().cloned());
        }
    }
}

fn coba_static_mounts(
    root: &Path,
    mounts: &[super::StaticMount],
    metode: &str,
    req_path: &str,
    mut file: Option<&mut Option<StaticFile>>,
) -> Option<RawHttpResponse> {
    if !matches!(metode, "GET" | "HEAD") || mounts.is_empty() {
        return None;
    }

    // Urutkan mount terpanjang lebih dulu agar prefix spesifik menang.
    let mut sorted: Vec<&super::StaticMount> = mounts.iter().collect();
    sorted.sort_by_key(|m| std::cmp::Reverse(m.prefix.len()));

    for mount in sorted {
        let rel_opt = if mount.prefix == "/" {
            Some(req_path.trim_start_matches('/'))
        } else if req_path == mount.prefix {
            Some("")
        } else {
            req_path.strip_prefix(&format!("{}/", mount.prefix))
        };

        let Some(rel) = rel_opt else {
            continue;
        };

        if let Some(resp) = layani_berkas_statis(root, &mount.dir, rel, file.as_deref_mut()) {
            return Some(resp);
        }
    }

    None
}

fn layani_berkas_statis(
    root: &Path,
    dir_rel: &str,
    rel_path: &str,
    file: Option<&mut Option<StaticFile>>,
) -> Option<RawHttpResponse> {
    // Tolak segmen traversal `..` dan null byte.
    if rel_path.contains('\0') {
        return Some(RawHttpResponse::text(403, "Akses berkas ditolak"));
    }
    let clean_segments: Vec<&str> = rel_path
        .split(['/', '\\'])
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if clean_segments.contains(&"..") {
        return Some(RawHttpResponse::text(
            403,
            "Akses berkas ditolak (traversal path)",
        ));
    }

    // Unlike writable paths, a static mount must already exist. Resolve
    // both boundaries on every lookup, including after a symlink change.
    let canon_base = root.join(dir_rel).canonicalize().ok()?;
    if !canon_base.starts_with(root.canonicalize().ok()?) {
        return None;
    }

    let mut target = canon_base.clone();
    for seg in clean_segments {
        target.push(seg);
    }
    if target.is_dir() {
        target.push("index.html");
    }
    if !target.is_file() {
        return None;
    }

    let Ok(canon_target) = target.canonicalize() else {
        return Some(RawHttpResponse::text(403, "Akses berkas ditolak"));
    };
    if !canon_target.starts_with(&canon_base) {
        return Some(RawHttpResponse::text(403, "Akses berkas ditolak (sandbox)"));
    }

    if let Some(slot) = file {
        let handle = fs::File::open(&canon_target).ok()?;
        let meta = handle.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        *slot = Some(StaticFile {
            handle,
            length: meta.len(),
        });
        let mut resp = RawHttpResponse::empty(200);
        resp.set_header("Content-Type", mime_dari_ekstensi(&canon_target));
        return Some(resp);
    }
    muat_raw_berkas(&canon_target).ok()
}

pub fn muat_raw_berkas(path: &Path) -> Result<RawHttpResponse, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("Gagal membaca berkas '{}': {}", path.display(), e))?;
    let mut resp = RawHttpResponse::empty(200);
    resp.set_header("Content-Type", mime_dari_ekstensi(path));
    resp.body = bytes;
    Ok(resp)
}

pub fn render_berkas_dengan_sisip(
    vm: &Vm,
    raw_path: &str,
    data: &Value,
) -> Result<String, EvernightError> {
    let resolved = vm.resolve_sandbox(raw_path)?;
    let tpl_src = fs::read_to_string(&resolved).map_err(|e| {
        EvernightError::bahaya(
            "FILE",
            0,
            0,
            format!("Gagal membaca berkas template '{}': {}", raw_path, e),
        )
    })?;
    let tpl_dir = resolved
        .parent()
        .unwrap_or_else(|| vm.entry_dir())
        .to_path_buf();
    let entry_canon = vm.entry_dir().canonicalize().map_err(|e| {
        EvernightError::bahaya(
            "FILE",
            0,
            0,
            format!("Gagal resolve direktori sandbox: {}", e),
        )
    })?;

    let resolver = |inc_path: &str| -> Result<String, String> {
        let candidate = if Path::new(inc_path).is_relative() {
            let p1 = tpl_dir.join(inc_path);
            if p1.exists() {
                p1
            } else {
                vm.entry_dir().join(inc_path)
            }
        } else {
            Path::new(inc_path).to_path_buf()
        };
        let canon = candidate
            .canonicalize()
            .map_err(|e| format!("Template sisipan '{}' tidak ditemukan: {}", inc_path, e))?;
        if !canon.starts_with(&entry_canon) {
            return Err(format!(
                "Akses ditolak: template sisipan '{}' di luar direktori program",
                inc_path
            ));
        }
        fs::read_to_string(&canon)
            .map_err(|e| format!("Gagal membaca template sisipan '{}': {}", inc_path, e))
    };

    render_template_str(&tpl_src, data, Some(&resolver), 0)
        .map_err(|e| EvernightError::bahaya("WEB", 0, 0, e))
}

pub fn nilai_validasi_header(nama: &str, nilai: &str) -> Result<(), String> {
    validasi_header_aman(nama)?;
    validasi_header_aman(nilai)?;
    Ok(())
}

#[cfg(test)]
mod accept_tests {
    use super::*;

    #[test]
    fn queued_keepalive_preserves_ready_bytes_at_idle_expiry() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        assert!(!next_request_ready(&server, Duration::ZERO));
        server.set_nonblocking(false).unwrap();
        client.write_all(b"GET").unwrap();
        assert!(next_request_ready(&server, Duration::from_secs(2)));
        assert!(next_request_ready(&server, Duration::ZERO));
        server.set_nonblocking(false).unwrap();
        let mut data = [0; 3];
        server.read_exact(&mut data).unwrap();
        assert_eq!(data, *b"GET");
    }

    #[test]
    fn pressure_retries_are_bounded_and_do_not_hide_permanent_errors() {
        let err = io::Error::from(ErrorKind::OutOfMemory);
        let delays: Vec<_> = (0..10).filter_map(|n| accept_backoff(&err, n)).collect();
        assert_eq!(delays.len(), 8);
        assert_eq!(
            delays.into_iter().sum::<Duration>(),
            Duration::from_millis(395)
        );
        assert_eq!(
            accept_backoff(&io::Error::from(ErrorKind::PermissionDenied), 0),
            None
        );
        #[cfg(windows)]
        let code = 10055;
        #[cfg(any(target_os = "linux", target_os = "android"))]
        let code = 24;
        #[cfg(any(windows, target_os = "linux", target_os = "android"))]
        assert!(accept_backoff(&io::Error::from_raw_os_error(code), 0).is_some());
    }
}
