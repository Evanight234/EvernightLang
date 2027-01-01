//! Modul standar `web` (`impor "web"`) untuk Backend Web Server & Klien HTTP/1.1 murni Rust.

pub mod client;
pub mod http;
pub mod router;
pub mod server;
pub mod template;

use self::client::kirim_permintaan_http;
use self::http::{
    decode_url, encode_url, escape_html, format_set_cookie, urai_kueri, RawHttpRequest,
    RawHttpResponse, DEFAULT_MAX_BODY_BYTES,
};
use self::router::{gabung_jalur, parse_pola, RuteWeb};
use self::server::{
    eksekusi_rantai, jalankan_dengan_batas, muat_raw_berkas, nilai_validasi_header,
    render_berkas_dengan_sisip, simulasikan_permintaan, MatchedTarget, WebServerConfig,
};
use self::template::render_template_str;
use crate::bytecode::Chunk;
use crate::json_mod;
use crate::value::Value;
use crate::vm::Vm;
use evernight_core::EvernightError;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

macro_rules! try_web {
    ($vm:expr, $rchunk:expr, $code:expr, $line:expr, $res:expr) => {
        match $res {
            Ok(v) => v,
            Err(e) => return $vm.raise_pub($rchunk, $code, &e, $line),
        }
    };
}

fn lempar_err(
    vm: &mut Vm,
    rchunk: &Rc<Chunk>,
    err: EvernightError,
    fallback_line: usize,
) -> Result<(), EvernightError> {
    let err_line = if err.line == 0 {
        fallback_line
    } else {
        err.line
    };
    vm.raise_pub(rchunk, &err.code, &err.message, err_line)
}

// ID Fungsi Modul (`600..625`)
pub const WEB_FN_APLIKASI: u16 = 600;
pub const WEB_FN_TEKS: u16 = 601;
pub const WEB_FN_HTML: u16 = 602;
pub const WEB_FN_JSON: u16 = 603;
pub const WEB_FN_ALIHKAN: u16 = 604;
pub const WEB_FN_KOSONG: u16 = 605;
pub const WEB_FN_BERKAS: u16 = 606;
pub const WEB_FN_RENDER: u16 = 607;
pub const WEB_FN_RENDER_BERKAS: u16 = 608;
pub const WEB_FN_CORS: u16 = 609;
pub const WEB_FN_PENCATAT: u16 = 610;
pub const WEB_FN_AMBIL_URL: u16 = 611;
pub const WEB_FN_KIRIM_URL: u16 = 612;
pub const WEB_FN_URAI_KUERI: u16 = 613;
pub const WEB_FN_ENCODE_URL: u16 = 614;
pub const WEB_FN_DECODE_URL: u16 = 615;
pub const WEB_FN_ESCAPE_HTML: u16 = 616;

// ID Metode (`650..705`)
pub const WEB_METHOD_APP_DAPATKAN: u16 = 650;
pub const WEB_METHOD_APP_KIRIM: u16 = 651;
pub const WEB_METHOD_APP_UBAH: u16 = 652;
pub const WEB_METHOD_APP_SUNTING: u16 = 653;
pub const WEB_METHOD_APP_HAPUS: u16 = 654;
pub const WEB_METHOD_APP_OPSI: u16 = 655;
pub const WEB_METHOD_APP_KEPALA: u16 = 656;
pub const WEB_METHOD_APP_SEMUA: u16 = 657;
pub const WEB_METHOD_APP_RUTE: u16 = 658;
pub const WEB_METHOD_APP_GRUP: u16 = 659;
pub const WEB_METHOD_APP_GUNAKAN: u16 = 660;
pub const WEB_METHOD_APP_STATIS: u16 = 661;
pub const WEB_METHOD_APP_SAAT_TIDAK_DITEMUKAN: u16 = 662;
pub const WEB_METHOD_APP_SAAT_GALAT: u16 = 663;
pub const WEB_METHOD_APP_JALANKAN: u16 = 664;
pub const WEB_METHOD_APP_BERHENTI: u16 = 665;
pub const WEB_METHOD_APP_SIMULASIKAN: u16 = 666;
pub const WEB_METHOD_APP_DAFTAR_RUTE: u16 = 667;

pub const WEB_METHOD_RES_STATUS: u16 = 670;
pub const WEB_METHOD_RES_KEPALA: u16 = 671;
pub const WEB_METHOD_RES_COOKIE: u16 = 672;
pub const WEB_METHOD_RES_HAPUS_COOKIE: u16 = 673;
pub const WEB_METHOD_RES_TEKS: u16 = 674;
pub const WEB_METHOD_RES_HTML: u16 = 675;
pub const WEB_METHOD_RES_JSON: u16 = 676;
pub const WEB_METHOD_RES_ALIHKAN: u16 = 677;
pub const WEB_METHOD_RES_KOSONG: u16 = 678;
pub const WEB_METHOD_RES_BERKAS: u16 = 679;
pub const WEB_METHOD_RES_RENDER: u16 = 680;
pub const WEB_METHOD_RES_RENDER_BERKAS: u16 = 681;
pub const WEB_METHOD_RES_KIRIM: u16 = 682;

pub const WEB_METHOD_LANJUT: u16 = 690;
pub const WEB_METHOD_MW_CORS: u16 = 691;
pub const WEB_METHOD_MW_PENCATAT: u16 = 692;
pub const WEB_METHOD_REQ_JSON: u16 = 693;
pub const WEB_METHOD_REQ_FORM: u16 = 694;
pub const WEB_METHOD_REQ_AMBIL_KEPALA: u16 = 695;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticMount {
    pub prefix: String,
    pub dir: String,
}

#[derive(Debug, Clone)]
pub struct WebApp {
    pub routes: Vec<RuteWeb>,
    pub global_middlewares: Vec<Value>,
    pub static_mounts: Vec<StaticMount>,
    pub not_found_handler: Option<Value>,
    pub error_handler: Option<Value>,
    pub default_host: String,
    pub default_port: u16,
    pub shutdown: Option<Arc<AtomicBool>>,
}

#[derive(Debug, Clone)]
pub struct WebGrup {
    pub root: Rc<RefCell<WebApp>>,
    pub prefix: String,
    pub middlewares: Vec<Value>,
}

#[derive(Debug, Clone)]
pub struct WebRespons {
    pub raw: RawHttpResponse,
    pub sent: bool,
}

#[derive(Clone)]
pub struct WebNextState {
    pub middlewares: Vec<Value>,
    pub idx: usize,
    pub target: MatchedTarget,
    pub req: Value,
    pub res: Value,
}

pub enum WebObj {
    Aplikasi(Rc<RefCell<WebApp>>),
    Grup(WebGrup),
    Respons(WebRespons),
    Lanjut(WebNextState),
}

impl std::fmt::Debug for WebObj {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WebObj::Aplikasi(a) => write!(f, "Aplikasi({} rute)", a.borrow().routes.len()),
            WebObj::Grup(g) => write!(f, "Grup({})", g.prefix),
            WebObj::Respons(r) => write!(f, "Respons({})", r.raw.status),
            WebObj::Lanjut(_) => write!(f, "Lanjut"),
        }
    }
}

pub fn is_web_fn(id: u16) -> bool {
    (600..=625).contains(&id)
}

pub fn is_web_method(id: u16) -> bool {
    (650..=705).contains(&id)
}

pub fn deskripsi_web_obj(obj: &Rc<RefCell<WebObj>>) -> &'static str {
    match &*obj.borrow() {
        WebObj::Aplikasi(_) => "<aplikasi web>",
        WebObj::Grup(_) => "<grup web>",
        WebObj::Respons(_) => "<respons web>",
        WebObj::Lanjut(_) => "<lanjut middleware>",
    }
}

pub fn buat_modul_web() -> Value {
    let mut exports = HashMap::new();
    for (nama, id) in [
        ("aplikasi", WEB_FN_APLIKASI),
        ("teks", WEB_FN_TEKS),
        ("html", WEB_FN_HTML),
        ("json", WEB_FN_JSON),
        ("alihkan", WEB_FN_ALIHKAN),
        ("kosong", WEB_FN_KOSONG),
        ("berkas", WEB_FN_BERKAS),
        ("render", WEB_FN_RENDER),
        ("render_berkas", WEB_FN_RENDER_BERKAS),
        ("cors", WEB_FN_CORS),
        ("pencatat", WEB_FN_PENCATAT),
        ("ambil_url", WEB_FN_AMBIL_URL),
        ("kirim_url", WEB_FN_KIRIM_URL),
        ("urai_kueri", WEB_FN_URAI_KUERI),
        ("encode_url", WEB_FN_ENCODE_URL),
        ("decode_url", WEB_FN_DECODE_URL),
        ("escape_html", WEB_FN_ESCAPE_HTML),
    ] {
        exports.insert(
            nama.to_string(),
            Value::FungsiAsli {
                name: nama.to_string(),
                id,
            },
        );
    }
    Value::Kamus(Rc::new(RefCell::new(exports)))
}

pub fn bungkus_respons_value(raw: RawHttpResponse) -> Value {
    Value::Web(Rc::new(RefCell::new(WebObj::Respons(WebRespons {
        raw,
        sent: true,
    }))))
}

pub fn buat_kamus_req(raw: &RawHttpRequest, params: HashMap<String, String>) -> Value {
    let mut map = HashMap::new();
    map.insert("metode".to_string(), Value::Teks(raw.method.clone()));
    map.insert("jalur".to_string(), Value::Teks(raw.path.clone()));
    map.insert(
        "jalur_asli".to_string(),
        Value::Teks(raw.raw_target.clone()),
    );

    let param_val = HashMap_str_ke_kamus(&params);
    let kueri_val = HashMap_str_ke_kamus(&raw.query);
    let kepala_val = HashMap_str_ke_kamus(&raw.headers);
    let cookie_val = HashMap_str_ke_kamus(&raw.cookies);

    let body_str = String::from_utf8_lossy(&raw.body).into_owned();
    map.insert("param".to_string(), param_val);
    map.insert("kueri".to_string(), kueri_val);
    map.insert("kepala".to_string(), kepala_val.clone());
    map.insert("cookie".to_string(), cookie_val);
    map.insert("isi".to_string(), Value::Teks(body_str.clone()));
    map.insert("ip".to_string(), Value::Teks(raw.remote_ip.clone()));
    map.insert(
        "konteks".to_string(),
        Value::Kamus(Rc::new(RefCell::new(HashMap::new()))),
    );
    map.insert(
        "json".to_string(),
        Value::MetodeAsli {
            name: "json".to_string(),
            id: WEB_METHOD_REQ_JSON,
            target: Box::new(Value::Teks(body_str.clone())),
        },
    );
    map.insert(
        "form".to_string(),
        Value::MetodeAsli {
            name: "form".to_string(),
            id: WEB_METHOD_REQ_FORM,
            target: Box::new(Value::Teks(body_str)),
        },
    );
    map.insert(
        "ambil_kepala".to_string(),
        Value::MetodeAsli {
            name: "ambil_kepala".to_string(),
            id: WEB_METHOD_REQ_AMBIL_KEPALA,
            target: Box::new(kepala_val),
        },
    );
    Value::Kamus(Rc::new(RefCell::new(map)))
}

#[allow(non_snake_case)]
fn HashMap_str_ke_kamus(m: &HashMap<String, String>) -> Value {
    let mut out = HashMap::with_capacity(m.len());
    for (k, v) in m {
        out.insert(k.clone(), Value::Teks(v.clone()));
    }
    Value::Kamus(Rc::new(RefCell::new(out)))
}

pub fn raw_resp_ke_kamus(
    raw: &RawHttpResponse,
    client_cookies: Option<HashMap<String, String>>,
) -> Value {
    let mut kepala_map = HashMap::new();
    for (k, v) in &raw.headers {
        let lower = k.to_ascii_lowercase();
        kepala_map
            .entry(lower)
            .and_modify(|prev: &mut String| {
                prev.push_str(", ");
                prev.push_str(v);
            })
            .or_insert_with(|| v.clone());
    }
    let kepala_val = HashMap_str_ke_kamus(&kepala_map);

    let mut cookies = client_cookies.unwrap_or_default();
    for sc in &raw.cookies {
        let pair = sc.split(';').next().unwrap_or("");
        for (ck, cv) in http::urai_cookie(pair) {
            cookies.insert(ck, cv);
        }
    }
    let cookie_val = HashMap_str_ke_kamus(&cookies);

    let isi_teks = String::from_utf8_lossy(&raw.body).into_owned();

    let mut out = HashMap::new();
    out.insert("status".to_string(), Value::Angka(raw.status as f64));
    out.insert(
        "ok".to_string(),
        Value::Bolean((200..=299).contains(&raw.status)),
    );
    out.insert(
        "teks_status".to_string(),
        Value::Teks(http::alasan_status(raw.status).to_string()),
    );
    out.insert("isi".to_string(), Value::Teks(isi_teks.clone()));
    out.insert("kepala".to_string(), kepala_val.clone());
    out.insert("cookie".to_string(), cookie_val);
    out.insert(
        "json".to_string(),
        Value::MetodeAsli {
            name: "json".to_string(),
            id: WEB_METHOD_REQ_JSON,
            target: Box::new(Value::Teks(isi_teks)),
        },
    );
    out.insert(
        "ambil_kepala".to_string(),
        Value::MetodeAsli {
            name: "ambil_kepala".to_string(),
            id: WEB_METHOD_REQ_AMBIL_KEPALA,
            target: Box::new(kepala_val),
        },
    );
    Value::Kamus(Rc::new(RefCell::new(out)))
}

pub fn ekstrak_raw_respons(_vm: &mut Vm, returned: Value, default_res: &Value) -> RawHttpResponse {
    if let Value::Web(rc) = returned {
        if let WebObj::Respons(wr) = &*rc.borrow() {
            return wr.raw.clone();
        }
    }
    if let Value::Web(rc) = default_res {
        if let WebObj::Respons(wr) = &*rc.borrow() {
            return wr.raw.clone();
        }
    }
    RawHttpResponse::empty(200)
}

pub fn lookup_web_member(obj: &Rc<RefCell<WebObj>>, key: &str) -> Result<Value, String> {
    let guard = obj.borrow();
    match &*guard {
        WebObj::Aplikasi(_) => {
            let id = match key {
                "get" | "dapatkan" => WEB_METHOD_APP_DAPATKAN,
                "post" | "kirim" => WEB_METHOD_APP_KIRIM,
                "put" | "ubah" => WEB_METHOD_APP_UBAH,
                "patch" | "sunting" => WEB_METHOD_APP_SUNTING,
                "delete" | "hapus" => WEB_METHOD_APP_HAPUS,
                "options" | "opsi" => WEB_METHOD_APP_OPSI,
                "head" | "kepala" => WEB_METHOD_APP_KEPALA,
                "semua" => WEB_METHOD_APP_SEMUA,
                "rute" => WEB_METHOD_APP_RUTE,
                "grup" => WEB_METHOD_APP_GRUP,
                "gunakan" | "pakai" => WEB_METHOD_APP_GUNAKAN,
                "statis" => WEB_METHOD_APP_STATIS,
                "saat_tidak_ditemukan" => WEB_METHOD_APP_SAAT_TIDAK_DITEMUKAN,
                "saat_galat" => WEB_METHOD_APP_SAAT_GALAT,
                "jalankan" => WEB_METHOD_APP_JALANKAN,
                "berhenti" => WEB_METHOD_APP_BERHENTI,
                "simulasikan" => WEB_METHOD_APP_SIMULASIKAN,
                "daftar_rute" => WEB_METHOD_APP_DAFTAR_RUTE,
                _ => return Err(format!("Aplikasi web tidak memiliki anggota '{}'", key)),
            };
            Ok(Value::MetodeAsli {
                name: key.to_string(),
                id,
                target: Box::new(Value::Web(obj.clone())),
            })
        }
        WebObj::Grup(_) => {
            let id = match key {
                "get" | "dapatkan" => WEB_METHOD_APP_DAPATKAN,
                "post" | "kirim" => WEB_METHOD_APP_KIRIM,
                "put" | "ubah" => WEB_METHOD_APP_UBAH,
                "patch" | "sunting" => WEB_METHOD_APP_SUNTING,
                "delete" | "hapus" => WEB_METHOD_APP_HAPUS,
                "options" | "opsi" => WEB_METHOD_APP_OPSI,
                "head" | "kepala" => WEB_METHOD_APP_KEPALA,
                "semua" => WEB_METHOD_APP_SEMUA,
                "rute" => WEB_METHOD_APP_RUTE,
                "grup" => WEB_METHOD_APP_GRUP,
                "gunakan" | "pakai" => WEB_METHOD_APP_GUNAKAN,
                _ => return Err(format!("Grup rute web tidak memiliki anggota '{}'", key)),
            };
            Ok(Value::MetodeAsli {
                name: key.to_string(),
                id,
                target: Box::new(Value::Web(obj.clone())),
            })
        }
        WebObj::Respons(r) => match key {
            "status_angka" => Ok(Value::Angka(r.raw.status as f64)),
            "isi_teks" => Ok(Value::Teks(
                String::from_utf8_lossy(&r.raw.body).into_owned(),
            )),
            "terkirim" => Ok(Value::Bolean(r.sent)),
            "status" => Ok(metode_res(obj, key, WEB_METHOD_RES_STATUS)),
            "kepala" => Ok(metode_res(obj, key, WEB_METHOD_RES_KEPALA)),
            "cookie" => Ok(metode_res(obj, key, WEB_METHOD_RES_COOKIE)),
            "hapus_cookie" => Ok(metode_res(obj, key, WEB_METHOD_RES_HAPUS_COOKIE)),
            "kirim" => Ok(metode_res(obj, key, WEB_METHOD_RES_KIRIM)),
            "teks" => Ok(metode_res(obj, key, WEB_METHOD_RES_TEKS)),
            "html" => Ok(metode_res(obj, key, WEB_METHOD_RES_HTML)),
            "json" => Ok(metode_res(obj, key, WEB_METHOD_RES_JSON)),
            "alihkan" => Ok(metode_res(obj, key, WEB_METHOD_RES_ALIHKAN)),
            "kosong" => Ok(metode_res(obj, key, WEB_METHOD_RES_KOSONG)),
            "berkas" => Ok(metode_res(obj, key, WEB_METHOD_RES_BERKAS)),
            "render" => Ok(metode_res(obj, key, WEB_METHOD_RES_RENDER)),
            "render_berkas" => Ok(metode_res(obj, key, WEB_METHOD_RES_RENDER_BERKAS)),
            _ => Err(format!("Respons web tidak memiliki anggota '{}'", key)),
        },
        WebObj::Lanjut(_) => Err(format!(
            "Fungsi 'lanjut' tidak memiliki anggota properti '{}'",
            key
        )),
    }
}

fn metode_res(obj: &Rc<RefCell<WebObj>>, key: &str, id: u16) -> Value {
    Value::MetodeAsli {
        name: key.to_string(),
        id,
        target: Box::new(Value::Web(obj.clone())),
    }
}

pub fn panggil_fungsi_web(
    vm: &mut Vm,
    rchunk: &Rc<Chunk>,
    id: u16,
    args: Vec<Value>,
    line: usize,
) -> Result<(), EvernightError> {
    match id {
        WEB_FN_APLIKASI => {
            let mut host = "127.0.0.1".to_string();
            let mut port = std::env::var("EVERNIGHT_WEB_PORT")
                .ok()
                .and_then(|s| s.parse::<u16>().ok())
                .unwrap_or(8080);
            if let Some(Value::Kamus(opts)) = args.first() {
                let m = opts.borrow();
                if let Some(Value::Teks(h)) = m.get("host") {
                    host = h.clone();
                }
                if let Some(Value::Angka(p)) = m.get("port") {
                    port = try_web!(vm, rchunk, "WEB", line, validate_port(*p));
                }
            }
            let app = Rc::new(RefCell::new(WebApp {
                routes: Vec::new(),
                global_middlewares: Vec::new(),
                static_mounts: Vec::new(),
                not_found_handler: None,
                error_handler: None,
                default_host: host,
                default_port: port,
                shutdown: None,
            }));
            vm.push_val(Value::Web(Rc::new(RefCell::new(WebObj::Aplikasi(app)))));
            Ok(())
        }
        WEB_FN_TEKS => {
            let s = args.first().map(|v| v.to_string()).unwrap_or_default();
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(1), 200));
            vm.push_val(bungkus_respons_value(RawHttpResponse::text(status, s)));
            Ok(())
        }
        WEB_FN_HTML => {
            let s = args.first().map(|v| v.to_string()).unwrap_or_default();
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(1), 200));
            vm.push_val(bungkus_respons_value(RawHttpResponse::html(status, s)));
            Ok(())
        }
        WEB_FN_JSON => {
            let val = args.first().cloned().unwrap_or(Value::Kosong);
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(1), 200));
            let json_txt = try_web!(
                vm,
                rchunk,
                "JSON",
                line,
                json_mod::tulis_teks_json(&val, false)
            );
            vm.push_val(bungkus_respons_value(RawHttpResponse::json_str(
                status, json_txt,
            )));
            Ok(())
        }
        WEB_FN_ALIHKAN => {
            let url = match args.first() {
                Some(Value::Teks(u)) => u.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.alihkan membutuhkan argumen teks URL",
                        line,
                    )
                }
            };
            if let Err(e) = nilai_validasi_header("Location", &url) {
                return vm.raise_pub(rchunk, "WEB", &e, line);
            }
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(1), 302));
            let mut resp = RawHttpResponse::empty(status);
            resp.set_header("Location", &url);
            vm.push_val(bungkus_respons_value(resp));
            Ok(())
        }
        WEB_FN_KOSONG => {
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.first(), 204));
            vm.push_val(bungkus_respons_value(RawHttpResponse::empty(status)));
            Ok(())
        }
        WEB_FN_BERKAS => {
            let path_str = match args.first() {
                Some(Value::Teks(p)) => p.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.berkas membutuhkan argumen teks path berkas",
                        line,
                    )
                }
            };
            let resolved = match vm.resolve_sandbox(&path_str) {
                Ok(p) => p,
                Err(e) => return lempar_err(vm, rchunk, e, line),
            };
            let resp = try_web!(vm, rchunk, "FILE", line, muat_raw_berkas(&resolved));
            vm.push_val(bungkus_respons_value(resp));
            Ok(())
        }
        WEB_FN_RENDER => {
            let tpl = match args.first() {
                Some(Value::Teks(s)) => s.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.render membutuhkan teks template sebagai argumen 1",
                        line,
                    )
                }
            };
            let data = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| Value::Kamus(Rc::new(RefCell::new(HashMap::new()))));
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(2), 200));
            let html = try_web!(
                vm,
                rchunk,
                "WEB",
                line,
                render_template_str(&tpl, &data, None, 0)
            );
            vm.push_val(bungkus_respons_value(RawHttpResponse::html(status, html)));
            Ok(())
        }
        WEB_FN_RENDER_BERKAS => {
            let path = match args.first() {
                Some(Value::Teks(s)) => s.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.render_berkas membutuhkan teks path berkas sebagai argumen 1",
                        line,
                    )
                }
            };
            let data = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| Value::Kamus(Rc::new(RefCell::new(HashMap::new()))));
            let status = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(2), 200));
            let html = match render_berkas_dengan_sisip(vm, &path, &data) {
                Ok(h) => h,
                Err(e) => return lempar_err(vm, rchunk, e, line),
            };
            vm.push_val(bungkus_respons_value(RawHttpResponse::html(status, html)));
            Ok(())
        }
        WEB_FN_CORS => {
            let cfg_val = match args.first() {
                Some(v @ Value::Kamus(_)) => v.clone(),
                Some(Value::Kosong) | None => Value::Kamus(Rc::new(RefCell::new(HashMap::new()))),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.cors hanya menerima kamus konfigurasi opsional",
                        line,
                    )
                }
            };
            vm.push_val(Value::MetodeAsli {
                name: "cors".to_string(),
                id: WEB_METHOD_MW_CORS,
                target: Box::new(cfg_val),
            });
            Ok(())
        }
        WEB_FN_PENCATAT => {
            let cfg_val = match args.first() {
                Some(v @ Value::Kamus(_)) => v.clone(),
                _ => Value::Kamus(Rc::new(RefCell::new(HashMap::new()))),
            };
            vm.push_val(Value::MetodeAsli {
                name: "pencatat".to_string(),
                id: WEB_METHOD_MW_PENCATAT,
                target: Box::new(cfg_val),
            });
            Ok(())
        }
        WEB_FN_AMBIL_URL => {
            let url = match args.first() {
                Some(Value::Teks(u)) => u.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.ambil_url membutuhkan argumen teks URL",
                        line,
                    )
                }
            };
            let (kepala, _, timeout_ms, ikuti_alihan) =
                try_web!(vm, rchunk, "WEB", line, parse_client_opts(args.get(1)));
            let (resp, cookies) = try_web!(
                vm,
                rchunk,
                "WEB",
                line,
                kirim_permintaan_http("GET", &url, kepala, Vec::new(), timeout_ms, ikuti_alihan)
            );
            vm.push_val(raw_resp_ke_kamus(&resp, Some(cookies)));
            Ok(())
        }
        WEB_FN_KIRIM_URL => {
            if args.len() < 2 {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "web.kirim_url membutuhkan minimal 2 argumen (metode, url)",
                    line,
                );
            }
            let metode = match &args[0] {
                Value::Teks(m) => m.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 1 web.kirim_url (metode) harus berupa teks",
                        line,
                    )
                }
            };
            let url = match &args[1] {
                Value::Teks(u) => u.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 2 web.kirim_url (url) harus berupa teks",
                        line,
                    )
                }
            };
            let (kepala, isi, timeout_ms, ikuti_alihan) =
                try_web!(vm, rchunk, "WEB", line, parse_client_opts(args.get(2)));
            let (resp, cookies) = try_web!(
                vm,
                rchunk,
                "WEB",
                line,
                kirim_permintaan_http(&metode, &url, kepala, isi, timeout_ms, ikuti_alihan)
            );
            vm.push_val(raw_resp_ke_kamus(&resp, Some(cookies)));
            Ok(())
        }
        WEB_FN_URAI_KUERI => {
            let s = match args.first() {
                Some(Value::Teks(t)) => t.as_str(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.urai_kueri membutuhkan argumen teks",
                        line,
                    )
                }
            };
            vm.push_val(HashMap_str_ke_kamus(&urai_kueri(s)));
            Ok(())
        }
        WEB_FN_ENCODE_URL => {
            let s = match args.first() {
                Some(Value::Teks(t)) => t.as_str(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.encode_url membutuhkan argumen teks",
                        line,
                    )
                }
            };
            vm.push_val(Value::Teks(encode_url(s)));
            Ok(())
        }
        WEB_FN_DECODE_URL => {
            let s = match args.first() {
                Some(Value::Teks(t)) => t.as_str(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.decode_url membutuhkan argumen teks",
                        line,
                    )
                }
            };
            vm.push_val(Value::Teks(decode_url(s)));
            Ok(())
        }
        WEB_FN_ESCAPE_HTML => {
            let s = match args.first() {
                Some(Value::Teks(t)) => t.as_str(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "web.escape_html membutuhkan argumen teks",
                        line,
                    )
                }
            };
            vm.push_val(Value::Teks(escape_html(s)));
            Ok(())
        }
        _ => vm.raise_pub(
            rchunk,
            "RUNTIME",
            &format!("Fungsi web tak dikenal (id {})", id),
            line,
        ),
    }
}

pub fn panggil_metode_web(
    vm: &mut Vm,
    rchunk: &Rc<Chunk>,
    id: u16,
    name: &str,
    target: Value,
    args: Vec<Value>,
    line: usize,
) -> Result<(), EvernightError> {
    match id {
        WEB_METHOD_REQ_JSON => {
            let Value::Teks(body) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target req.json bukan teks", line);
            };
            let parsed = try_web!(vm, rchunk, "JSON", line, json_mod::urai_teks_json(&body));
            vm.push_val(parsed);
            Ok(())
        }
        WEB_METHOD_REQ_FORM => {
            let Value::Teks(body) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target req.form bukan teks", line);
            };
            vm.push_val(HashMap_str_ke_kamus(&urai_kueri(&body)));
            Ok(())
        }
        WEB_METHOD_REQ_AMBIL_KEPALA => {
            let Value::Kamus(hdrs) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target ambil_kepala bukan kamus", line);
            };
            let key = match args.first() {
                Some(Value::Teks(k)) => k.to_ascii_lowercase(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "ambil_kepala membutuhkan nama header bertipe teks",
                        line,
                    )
                }
            };
            let val = hdrs
                .borrow()
                .get(&key)
                .cloned()
                .unwrap_or_else(|| args.get(1).cloned().unwrap_or(Value::Kosong));
            vm.push_val(val);
            Ok(())
        }
        WEB_METHOD_MW_CORS => {
            let req = args.first().cloned().unwrap_or(Value::Kosong);
            let res = args.get(1).cloned().unwrap_or(Value::Kosong);
            let lanjut = args.get(2).cloned().unwrap_or(Value::Kosong);
            let (asal, metode_allow, kepala_allow, kredensial) = parse_cors_cfg(&target);
            if let Err(e) = nilai_validasi_header("CORS", &asal)
                .and_then(|_| nilai_validasi_header("CORS", &metode_allow))
                .and_then(|_| nilai_validasi_header("CORS", &kepala_allow))
            {
                return vm.raise_pub(rchunk, "WEB", &e, line);
            }

            let req_method = match &req {
                Value::Kamus(m) => m
                    .borrow()
                    .get("metode")
                    .map(|v| v.to_string())
                    .unwrap_or_default(),
                _ => String::new(),
            };

            let resp_val = if req_method == "OPTIONS" {
                let mut raw = RawHttpResponse::empty(204);
                raw.set_header("Content-Length", "0");
                bungkus_respons_value(raw)
            } else {
                match vm.panggil_nilai_sinkron(lanjut, Vec::new(), line) {
                    Ok(v) => v,
                    Err(e) => return vm.raise_pub(rchunk, &e.code, &e.message, e.line),
                }
            };

            let final_res = if matches!(&resp_val, Value::Web(rc) if matches!(&*rc.borrow(), WebObj::Respons(_)))
            {
                resp_val
            } else {
                res
            };

            if let Value::Web(rc) = &final_res {
                if let WebObj::Respons(wr) = &mut *rc.borrow_mut() {
                    wr.raw.set_header("Access-Control-Allow-Origin", &asal);
                    wr.raw
                        .set_header("Access-Control-Allow-Methods", &metode_allow);
                    wr.raw
                        .set_header("Access-Control-Allow-Headers", &kepala_allow);
                    if kredensial {
                        wr.raw
                            .set_header("Access-Control-Allow-Credentials", "true");
                    }
                    wr.sent = true;
                }
            }
            vm.push_val(final_res);
            Ok(())
        }
        WEB_METHOD_MW_PENCATAT => {
            let req = args.first().cloned().unwrap_or(Value::Kosong);
            let res = args.get(1).cloned().unwrap_or(Value::Kosong);
            let lanjut = args.get(2).cloned().unwrap_or(Value::Kosong);
            let senyap = match &target {
                Value::Kamus(m) => m.borrow().get("senyap").is_some_and(|v| v.is_truthy()),
                _ => false,
            };

            let (metode, jalur) = match &req {
                Value::Kamus(m) => {
                    let b = m.borrow();
                    (
                        b.get("metode").map(|v| v.to_string()).unwrap_or_default(),
                        b.get("jalur").map(|v| v.to_string()).unwrap_or_default(),
                    )
                }
                _ => (String::new(), String::new()),
            };

            let mulai = Instant::now();
            let resp_val = match vm.panggil_nilai_sinkron(lanjut, Vec::new(), line) {
                Ok(v) => v,
                Err(e) => return vm.raise_pub(rchunk, &e.code, &e.message, e.line),
            };
            let dur_ms = mulai.elapsed().as_secs_f64() * 1000.0;

            let final_res = if matches!(&resp_val, Value::Web(rc) if matches!(&*rc.borrow(), WebObj::Respons(_)))
            {
                resp_val
            } else {
                res
            };
            let status = if let Value::Web(rc) = &final_res {
                match &*rc.borrow() {
                    WebObj::Respons(wr) => wr.raw.status,
                    _ => 200,
                }
            } else {
                200
            };

            if !senyap {
                vm.tulis_output(format!(
                    "[web] {} {} -> {} ({:.2} ms)",
                    metode, jalur, status, dur_ms
                ));
            }
            vm.push_val(final_res);
            Ok(())
        }
        WEB_METHOD_LANJUT => {
            let Value::Web(rc) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target lanjut tidak valid", line);
            };
            let state = match &*rc.borrow() {
                WebObj::Lanjut(s) => s.clone(),
                _ => return vm.raise_pub(rchunk, "TYPE", "Target bukan fungsi lanjut", line),
            };
            let out = eksekusi_rantai(
                vm,
                &state.middlewares,
                state.idx,
                state.target,
                state.req,
                state.res,
                line,
            );
            match out {
                Ok(v) => {
                    vm.push_val(v);
                    Ok(())
                }
                Err(e) => vm.raise_pub(rchunk, &e.code, &e.message, e.line),
            }
        }
        WEB_METHOD_APP_DAPATKAN
        | WEB_METHOD_APP_KIRIM
        | WEB_METHOD_APP_UBAH
        | WEB_METHOD_APP_SUNTING
        | WEB_METHOD_APP_HAPUS
        | WEB_METHOD_APP_OPSI
        | WEB_METHOD_APP_KEPALA
        | WEB_METHOD_APP_SEMUA => {
            let metode = match id {
                WEB_METHOD_APP_DAPATKAN => Some("GET"),
                WEB_METHOD_APP_KIRIM => Some("POST"),
                WEB_METHOD_APP_UBAH => Some("PUT"),
                WEB_METHOD_APP_SUNTING => Some("PATCH"),
                WEB_METHOD_APP_HAPUS => Some("DELETE"),
                WEB_METHOD_APP_OPSI => Some("OPTIONS"),
                WEB_METHOD_APP_KEPALA => Some("HEAD"),
                WEB_METHOD_APP_SEMUA => None,
                _ => unreachable!(),
            };
            daftarkan_rute_target(vm, rchunk, target, metode, args, line)
        }
        WEB_METHOD_APP_RUTE => {
            if args.len() < 3 {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "app.rute membutuhkan minimal 3 argumen (metode, jalur, handler)",
                    line,
                );
            }
            let metode_str = match &args[0] {
                Value::Teks(m) => m.trim().to_ascii_uppercase(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 1 app.rute (metode) harus berupa teks",
                        line,
                    )
                }
            };
            let metode_opt = if metode_str == "SEMUA" || metode_str == "*" {
                None
            } else {
                Some(metode_str)
            };
            daftarkan_rute_target(
                vm,
                rchunk,
                target,
                metode_opt.as_deref(),
                args[1..].to_vec(),
                line,
            )
        }
        WEB_METHOD_APP_GRUP => {
            let prefix_raw = match args.first() {
                Some(Value::Teks(p)) => p.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "app.grup membutuhkan teks awalan jalur (prefix)",
                        line,
                    )
                }
            };
            let mws = &args[1..];
            for mw in mws {
                if !adalah_callable(mw) {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Middleware grup harus berupa fungsi yang dapat dipanggil",
                        line,
                    );
                }
            }
            let Value::Web(rc) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target grup tidak valid", line);
            };
            let (root, combined_prefix, mut combined_mw) = match &*rc.borrow() {
                WebObj::Aplikasi(app_rc) => {
                    (app_rc.clone(), gabung_jalur("", &prefix_raw), Vec::new())
                }
                WebObj::Grup(g) => (
                    g.root.clone(),
                    gabung_jalur(&g.prefix, &prefix_raw),
                    g.middlewares.clone(),
                ),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Metode .grup hanya tersedia pada aplikasi atau grup web",
                        line,
                    )
                }
            };
            combined_mw.extend(mws.iter().cloned());
            vm.push_val(Value::Web(Rc::new(RefCell::new(WebObj::Grup(WebGrup {
                root,
                prefix: combined_prefix,
                middlewares: combined_mw,
            })))));
            Ok(())
        }
        WEB_METHOD_APP_GUNAKAN => {
            if args.is_empty() {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "gunakan/pakai membutuhkan minimal 1 middleware",
                    line,
                );
            }
            for mw in &args {
                if !adalah_callable(mw) {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Middleware harus berupa fungsi yang dapat dipanggil",
                        line,
                    );
                }
            }
            let Value::Web(rc) = &target else {
                return vm.raise_pub(rchunk, "TYPE", "Target middleware tidak valid", line);
            };
            match &mut *rc.borrow_mut() {
                WebObj::Aplikasi(app_rc) => app_rc.borrow_mut().global_middlewares.extend(args),
                WebObj::Grup(g) => g.middlewares.extend(args),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "gunakan/pakai hanya tersedia pada aplikasi atau grup web",
                        line,
                    )
                }
            }
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_APP_STATIS => {
            if args.len() < 2 {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "app.statis membutuhkan 2 argumen (awalan_url, folder_lokal)",
                    line,
                );
            }
            let prefix_raw = match &args[0] {
                Value::Teks(p) => gabung_jalur("", p),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 1 app.statis (awalan_url) harus berupa teks",
                        line,
                    )
                }
            };
            let dir_str = match &args[1] {
                Value::Teks(d) => d.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 2 app.statis (folder_lokal) harus berupa teks",
                        line,
                    )
                }
            };
            if let Err(e) = vm.resolve_sandbox(&dir_str) {
                return lempar_err(vm, rchunk, e, line);
            }
            let Value::Web(rc) = &target else {
                return vm.raise_pub(rchunk, "TYPE", "Target statis tidak valid", line);
            };
            if let WebObj::Aplikasi(app_rc) = &*rc.borrow() {
                app_rc.borrow_mut().static_mounts.push(StaticMount {
                    prefix: prefix_raw,
                    dir: dir_str,
                });
            } else {
                return vm.raise_pub(
                    rchunk,
                    "TYPE",
                    "statis hanya dapat dipasang pada aplikasi web utama",
                    line,
                );
            }
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_APP_SAAT_TIDAK_DITEMUKAN | WEB_METHOD_APP_SAAT_GALAT => {
            let Some(cb) = args.into_iter().next() else {
                return vm.raise_pub(rchunk, "ARGS", "Dibutuhkan 1 fungsi handler", line);
            };
            if !adalah_callable(&cb) {
                return vm.raise_pub(rchunk, "TYPE", "Handler harus berupa fungsi", line);
            }
            let Value::Web(rc) = &target else {
                return vm.raise_pub(rchunk, "TYPE", "Target tidak valid", line);
            };
            if let WebObj::Aplikasi(app_rc) = &*rc.borrow() {
                let mut a = app_rc.borrow_mut();
                if id == WEB_METHOD_APP_SAAT_TIDAK_DITEMUKAN {
                    a.not_found_handler = Some(cb);
                } else {
                    a.error_handler = Some(cb);
                }
            } else {
                return vm.raise_pub(
                    rchunk,
                    "TYPE",
                    "Handler hanya tersedia pada aplikasi web utama",
                    line,
                );
            }
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_APP_BERHENTI => {
            let Value::Web(rc) = &target else {
                return vm.raise_pub(rchunk, "TYPE", "Target berhenti tidak valid", line);
            };
            if let WebObj::Aplikasi(app_rc) = &*rc.borrow() {
                if let Some(flag) = &app_rc.borrow().shutdown {
                    flag.store(true, Ordering::SeqCst);
                }
            }
            vm.push_val(Value::Kosong);
            Ok(())
        }
        WEB_METHOD_APP_JALANKAN => {
            let Value::Web(rc) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target jalankan tidak valid", line);
            };
            let Some(app_rc) = ekstrak_app_rc(&rc, rchunk, vm, line)? else {
                return Ok(());
            };
            let (mut host, mut port) = {
                let a = app_rc.borrow();
                (a.default_host.clone(), a.default_port)
            };
            let mut max_body = DEFAULT_MAX_BODY_BYTES;
            let mut max_requests = None;
            let mut deadlines = server::Deadlines::default();
            let mut senyap = false;
            let mut on_ready = None;
            let mut opsi_val: Option<&Value> = None;

            if let Some(a0) = args.first() {
                match a0 {
                    Value::Angka(p) => {
                        port = try_web!(vm, rchunk, "WEB", line, validate_port(*p));
                    }
                    Value::Kamus(_) => opsi_val = Some(a0),
                    Value::Kosong => {}
                    _ => {
                        return vm.raise_pub(
                            rchunk,
                            "TYPE",
                            "Argumen 1 app.jalankan harus berupa angka port atau kamus opsi",
                            line,
                        )
                    }
                }
            }
            if let Some(a1) = args.get(1) {
                match a1 {
                    Value::Teks(h) => host = h.clone(),
                    Value::Kamus(_) if opsi_val.is_none() => opsi_val = Some(a1),
                    Value::Kosong => {}
                    _ => {
                        return vm.raise_pub(
                            rchunk,
                            "TYPE",
                            "Argumen 2 app.jalankan harus berupa teks host atau kamus opsi",
                            line,
                        )
                    }
                }
            }
            if let Some(a2) = args.get(2) {
                if matches!(a2, Value::Kamus(_)) {
                    opsi_val = Some(a2);
                } else if !matches!(a2, Value::Kosong) {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 3 app.jalankan harus berupa kamus opsi",
                        line,
                    );
                }
            }

            if let Some(Value::Kamus(opts)) = opsi_val {
                let m = opts.borrow();
                if let Some(Value::Teks(h)) = m.get("host") {
                    host = h.clone();
                }
                if let Some(Value::Angka(p)) = m.get("port") {
                    port = try_web!(vm, rchunk, "WEB", line, validate_port(*p));
                }
                for (key, slot) in [
                    ("batas_baca_ms", &mut deadlines.read),
                    ("batas_respons_ms", &mut deadlines.response),
                ] {
                    if let Some(v) = m.get(key) {
                        match v {
                            Value::Angka(n)
                                if (1.0..=86400000.0).contains(n) && n.fract() == 0.0 =>
                            {
                                *slot = std::time::Duration::from_millis(*n as u64)
                            }
                            _ => {
                                return vm.raise_pub(
                                    rchunk,
                                    "WEB",
                                    &format!("Opsi {key} harus bilangan bulat 1..86400000"),
                                    line,
                                )
                            }
                        }
                    }
                }
                if let Some(Value::Angka(mb)) = m.get("maks_isi") {
                    if *mb >= 1.0 && mb.is_finite() {
                        max_body = *mb as usize;
                    }
                }
                if let Some(Value::Angka(mr)) = m.get("maks_permintaan") {
                    if *mr >= 1.0 && mr.is_finite() {
                        max_requests = Some(*mr as usize);
                    }
                }
                if let Some(Value::Bolean(s)) = m.get("senyap") {
                    senyap = *s;
                }
                if let Some(cb) = m.get("saat_siap") {
                    if !matches!(cb, Value::Kosong) {
                        if !adalah_callable(cb) {
                            return vm.raise_pub(
                                rchunk,
                                "TYPE",
                                "Opsi 'saat_siap' harus berupa fungsi",
                                line,
                            );
                        }
                        on_ready = Some(cb.clone());
                    }
                }
            }

            let res_code = match &*rc.borrow() {
                WebObj::Aplikasi(app_rc) => jalankan_dengan_batas(
                    vm,
                    app_rc.clone(),
                    WebServerConfig {
                        host,
                        port,
                        max_body,
                        max_requests,
                        senyap,
                        on_ready,
                    },
                    line,
                    deadlines,
                ),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "jalankan hanya tersedia pada aplikasi",
                        line,
                    )
                }
            };
            if let Err(e) = res_code {
                return lempar_err(vm, rchunk, e, line);
            }
            vm.push_val(Value::Kosong);
            Ok(())
        }
        WEB_METHOD_APP_SIMULASIKAN => {
            if args.len() < 2 {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "app.simulasikan membutuhkan minimal 2 argumen (metode, jalur)",
                    line,
                );
            }
            let metode = match &args[0] {
                Value::Teks(m) => m.trim().to_ascii_uppercase(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 1 app.simulasikan (metode) harus berupa teks",
                        line,
                    )
                }
            };
            let raw_target = match &args[1] {
                Value::Teks(p) => p.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "Argumen 2 app.simulasikan (jalur) harus berupa teks",
                        line,
                    )
                }
            };
            let raw_target = if raw_target.starts_with('/') {
                raw_target
            } else {
                format!("/{}", raw_target)
            };
            let (raw_path, query_string) = match raw_target.split_once('?') {
                Some((p, q)) => (p.to_string(), q.to_string()),
                None => (raw_target.clone(), String::new()),
            };
            let path = decode_url(&raw_path);
            let mut headers = HashMap::new();
            let mut body = Vec::new();
            let mut cookies = HashMap::new();

            if let Some(Value::Kamus(opts)) = args.get(2) {
                let m = opts.borrow();
                if let Some(Value::Kamus(hdrs)) = m.get("kepala") {
                    for (k, v) in hdrs.borrow().iter() {
                        headers.insert(k.to_ascii_lowercase(), v.to_string());
                    }
                }
                if let Some(v) = m.get("json") {
                    let s = try_web!(
                        vm,
                        rchunk,
                        "JSON",
                        line,
                        json_mod::tulis_teks_json(v, false)
                    );
                    body = s.into_bytes();
                    headers
                        .entry("content-type".to_string())
                        .or_insert_with(|| "application/json".to_string());
                } else if let Some(Value::Teks(s)) = m.get("isi") {
                    body = s.as_bytes().to_vec();
                }
                if let Some(Value::Kamus(ck)) = m.get("cookie") {
                    for (k, v) in ck.borrow().iter() {
                        cookies.insert(k.clone(), v.to_string());
                    }
                }
            }
            if let Some(c_hdr) = headers.get("cookie") {
                for (k, v) in http::urai_cookie(c_hdr) {
                    cookies.entry(k).or_insert(v);
                }
            }

            let raw_req = RawHttpRequest {
                method: metode,
                raw_target,
                raw_path,
                path,
                query_string: query_string.clone(),
                query: urai_kueri(&query_string),
                headers,
                cookies,
                body,
                remote_ip: "127.0.0.1".to_string(),
            };

            let Value::Web(rc) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target simulasikan tidak valid", line);
            };
            let Some(app_rc) = ekstrak_app_rc(&rc, rchunk, vm, line)? else {
                return Ok(());
            };
            let raw_resp = simulasikan_permintaan(vm, &app_rc, raw_req, line);
            vm.push_val(raw_resp_ke_kamus(&raw_resp, None));
            Ok(())
        }
        WEB_METHOD_APP_DAFTAR_RUTE => {
            let Value::Web(rc) = target else {
                return vm.raise_pub(rchunk, "TYPE", "Target daftar_rute tidak valid", line);
            };
            let app_rc = match &*rc.borrow() {
                WebObj::Aplikasi(app_rc) => app_rc.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "daftar_rute hanya tersedia pada aplikasi web",
                        line,
                    )
                }
            };
            let list: Vec<Value> = app_rc
                .borrow()
                .routes
                .iter()
                .map(|r| {
                    let mut m = HashMap::new();
                    m.insert(
                        "metode".to_string(),
                        Value::Teks(r.metode.clone().unwrap_or_else(|| "SEMUA".to_string())),
                    );
                    m.insert("jalur".to_string(), Value::Teks(r.pola_asli.clone()));
                    Value::Kamus(Rc::new(RefCell::new(m)))
                })
                .collect();
            vm.push_val(Value::Daftar(Rc::new(RefCell::new(list))));
            Ok(())
        }
        WEB_METHOD_RES_STATUS => {
            let code = match args.first() {
                Some(Value::Angka(n)) => {
                    try_web!(vm, rchunk, "WEB", line, validate_http_status(*n))
                }
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "res.status membutuhkan angka kode status HTTP",
                        line,
                    )
                }
            };
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw.status = code;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_KEPALA => {
            if args.len() < 2 {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "res.kepala membutuhkan 2 argumen (nama, nilai)",
                    line,
                );
            }
            let hdr_name = args[0].to_string();
            let hdr_val = args[1].to_string();
            if let Err(e) = nilai_validasi_header(&hdr_name, &hdr_val) {
                return vm.raise_pub(rchunk, "WEB", &e, line);
            }
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw.set_header(&hdr_name, &hdr_val);
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_COOKIE => {
            if args.len() < 2 {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "res.cookie membutuhkan minimal 2 argumen (nama, nilai)",
                    line,
                );
            }
            let c_name = args[0].to_string();
            let c_val = args[1].to_string();
            let mut max_age = None;
            let mut jalur: Option<String> = None;
            let mut http_only = false;
            let mut same_site: Option<String> = None;
            let mut secure = false;

            if let Some(Value::Kamus(opts)) = args.get(2) {
                let m = opts.borrow();
                if let Some(Value::Angka(a)) = m.get("maks_usia").or_else(|| m.get("max_age")) {
                    max_age = Some(*a as i64);
                }
                if let Some(Value::Teks(p)) = m.get("jalur").or_else(|| m.get("path")) {
                    jalur = Some(p.clone());
                }
                if let Some(Value::Bolean(h)) = m.get("http_only") {
                    http_only = *h;
                }
                if let Some(Value::Teks(ss)) = m.get("situs_sama").or_else(|| m.get("samesite")) {
                    same_site = Some(ss.clone());
                }
                if let Some(Value::Bolean(sec)) = m.get("aman").or_else(|| m.get("secure")) {
                    secure = *sec;
                }
            }

            let cookie_str = try_web!(
                vm,
                rchunk,
                "WEB",
                line,
                format_set_cookie(
                    &c_name,
                    &c_val,
                    max_age,
                    jalur.as_deref(),
                    http_only,
                    same_site.as_deref(),
                    secure,
                )
            );

            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw.cookies.push(cookie_str);
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_HAPUS_COOKIE => {
            let Some(c_name) = args.first().map(|v| v.to_string()) else {
                return vm.raise_pub(
                    rchunk,
                    "ARGS",
                    "res.hapus_cookie membutuhkan nama cookie",
                    line,
                );
            };
            let jalur = args.get(1).and_then(|v| match v {
                Value::Teks(s) => Some(s.as_str()),
                _ => None,
            });
            let cookie_str = try_web!(
                vm,
                rchunk,
                "WEB",
                line,
                format_set_cookie(&c_name, "", Some(0), jalur, false, None, false)
            );
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw.cookies.push(cookie_str);
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_KIRIM => {
            let s = args.first().map(|v| v.to_string()).unwrap_or_default();
            mut_res(vm, rchunk, &target, line, |wr| {
                if wr.raw.get_header("content-type").is_none() {
                    wr.raw
                        .set_header("Content-Type", "text/plain; charset=utf-8");
                }
                wr.raw.body = s.into_bytes();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_TEKS => {
            let s = args.first().map(|v| v.to_string()).unwrap_or_default();
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw
                    .set_header("Content-Type", "text/plain; charset=utf-8");
                wr.raw.body = s.into_bytes();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_HTML => {
            let s = args.first().map(|v| v.to_string()).unwrap_or_default();
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw
                    .set_header("Content-Type", "text/html; charset=utf-8");
                wr.raw.body = s.into_bytes();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_JSON => {
            let val = args.first().cloned().unwrap_or(Value::Kosong);
            let txt = try_web!(
                vm,
                rchunk,
                "JSON",
                line,
                json_mod::tulis_teks_json(&val, false)
            );
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw
                    .set_header("Content-Type", "application/json; charset=utf-8");
                wr.raw.body = txt.into_bytes();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_ALIHKAN => {
            let url = match args.first() {
                Some(Value::Teks(u)) => u.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "res.alihkan membutuhkan argumen teks URL",
                        line,
                    )
                }
            };
            if let Err(e) = nilai_validasi_header("Location", &url) {
                return vm.raise_pub(rchunk, "WEB", &e, line);
            }
            let code = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.get(1), 302));
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw.status = code;
                wr.raw.set_header("Location", &url);
                wr.raw.body.clear();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_KOSONG => {
            let code = try_web!(vm, rchunk, "WEB", line, parse_status_opt(args.first(), 204));
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw.status = code;
                wr.raw.body.clear();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_BERKAS => {
            let path = match args.first() {
                Some(Value::Teks(p)) => p.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "res.berkas membutuhkan teks path berkas",
                        line,
                    )
                }
            };
            let resolved = match vm.resolve_sandbox(&path) {
                Ok(p) => p,
                Err(e) => return lempar_err(vm, rchunk, e, line),
            };
            let loaded = try_web!(vm, rchunk, "FILE", line, muat_raw_berkas(&resolved));
            mut_res(vm, rchunk, &target, line, |wr| {
                if let Some(ct) = loaded.get_header("content-type") {
                    wr.raw.set_header("Content-Type", ct);
                }
                wr.raw.body = loaded.body;
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_RENDER => {
            let tpl = match args.first() {
                Some(Value::Teks(s)) => s.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "res.render membutuhkan teks template sebagai argumen 1",
                        line,
                    )
                }
            };
            let data = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| Value::Kamus(Rc::new(RefCell::new(HashMap::new()))));
            let html = try_web!(
                vm,
                rchunk,
                "WEB",
                line,
                render_template_str(&tpl, &data, None, 0)
            );
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw
                    .set_header("Content-Type", "text/html; charset=utf-8");
                wr.raw.body = html.into_bytes();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        WEB_METHOD_RES_RENDER_BERKAS => {
            let path = match args.first() {
                Some(Value::Teks(s)) => s.clone(),
                _ => {
                    return vm.raise_pub(
                        rchunk,
                        "TYPE",
                        "res.render_berkas membutuhkan teks path berkas",
                        line,
                    )
                }
            };
            let data = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| Value::Kamus(Rc::new(RefCell::new(HashMap::new()))));
            let html = match render_berkas_dengan_sisip(vm, &path, &data) {
                Ok(h) => h,
                Err(e) => return lempar_err(vm, rchunk, e, line),
            };
            mut_res(vm, rchunk, &target, line, |wr| {
                wr.raw
                    .set_header("Content-Type", "text/html; charset=utf-8");
                wr.raw.body = html.into_bytes();
                wr.sent = true;
                Ok(())
            })?;
            vm.push_val(target);
            Ok(())
        }
        _ => vm.raise_pub(
            rchunk,
            "RUNTIME",
            &format!("Metode web '{}' (id {}) tak dikenal", name, id),
            line,
        ),
    }
}

fn daftarkan_rute_target(
    vm: &mut Vm,
    rchunk: &Rc<Chunk>,
    target: Value,
    metode: Option<&str>,
    args: Vec<Value>,
    line: usize,
) -> Result<(), EvernightError> {
    if args.len() < 2 {
        return vm.raise_pub(
            rchunk,
            "ARGS",
            "Pendaftaran rute membutuhkan minimal pola jalur dan handler fungsi",
            line,
        );
    }
    let pola_arg = match &args[0] {
        Value::Teks(p) => p.clone(),
        _ => return vm.raise_pub(rchunk, "TYPE", "Pola jalur rute harus berupa teks", line),
    };
    let handler = args.last().unwrap().clone();
    if !adalah_callable(&handler) {
        return vm.raise_pub(
            rchunk,
            "TYPE",
            "Handler rute harus berupa fungsi yang dapat dipanggil",
            line,
        );
    }
    let route_mws = &args[1..args.len() - 1];
    for mw in route_mws {
        if !adalah_callable(mw) {
            return vm.raise_pub(
                rchunk,
                "TYPE",
                "Middleware rute harus berupa fungsi yang dapat dipanggil",
                line,
            );
        }
    }

    let Value::Web(rc) = &target else {
        return vm.raise_pub(rchunk, "TYPE", "Target rute tidak valid", line);
    };

    let (root_rc, full_pola, mut combined_mw) = match &*rc.borrow() {
        WebObj::Aplikasi(app_rc) => (app_rc.clone(), gabung_jalur("", &pola_arg), Vec::new()),
        WebObj::Grup(g) => (
            g.root.clone(),
            gabung_jalur(&g.prefix, &pola_arg),
            g.middlewares.clone(),
        ),
        _ => {
            return vm.raise_pub(
                rchunk,
                "TYPE",
                "Metode pendaftaran rute hanya tersedia pada aplikasi atau grup",
                line,
            )
        }
    };
    combined_mw.extend(route_mws.iter().cloned());

    let (norm, segmen) = try_web!(vm, rchunk, "WEB", line, parse_pola(&full_pola));

    root_rc.borrow_mut().routes.push(RuteWeb {
        metode: metode.map(|m| m.to_string()),
        pola_asli: norm,
        segmen,
        middlewares: combined_mw,
        handler,
    });
    vm.push_val(target);
    Ok(())
}

fn mut_res(
    vm: &mut Vm,
    rchunk: &Rc<Chunk>,
    target: &Value,
    line: usize,
    f: impl FnOnce(&mut WebRespons) -> Result<(), String>,
) -> Result<(), EvernightError> {
    let Value::Web(rc) = target else {
        return vm.raise_pub(rchunk, "TYPE", "Target bukan respons web", line);
    };
    let mut guard = rc.borrow_mut();
    let WebObj::Respons(wr) = &mut *guard else {
        return vm.raise_pub(rchunk, "TYPE", "Target bukan respons web", line);
    };
    if let Err(e) = f(wr) {
        return vm.raise_pub(rchunk, "WEB", &e, line);
    }
    Ok(())
}

fn ekstrak_app_rc(
    rc: &Rc<RefCell<WebObj>>,
    rchunk: &Rc<Chunk>,
    vm: &mut Vm,
    line: usize,
) -> Result<Option<Rc<RefCell<WebApp>>>, EvernightError> {
    match &*rc.borrow() {
        WebObj::Aplikasi(app_rc) => Ok(Some(app_rc.clone())),
        _ => {
            vm.raise_pub(rchunk, "TYPE", "Objek bukan aplikasi web", line)?;
            Ok(None)
        }
    }
}

pub fn panggil_dengan_aritmetika_handler(
    vm: &mut Vm,
    handler: Value,
    req_val: Value,
    res_val: Value,
    line: usize,
) -> Result<Value, EvernightError> {
    let args = match &handler {
        Value::Fungsi(c) if !c.proto.is_variadic => match c.proto.arity {
            0 => Vec::new(),
            1 => vec![req_val],
            _ => vec![req_val, res_val],
        },
        _ => vec![req_val, res_val],
    };
    vm.panggil_nilai_sinkron(handler, args, line)
}

pub fn panggil_middleware_step(
    vm: &mut Vm,
    mw: Value,
    req_val: Value,
    res_val: Value,
    lanjut_fn: Value,
    line: usize,
) -> Result<Value, EvernightError> {
    let args = match &mw {
        Value::Fungsi(c) if !c.proto.is_variadic => match c.proto.arity {
            0 => Vec::new(),
            1 => vec![lanjut_fn],
            2 => vec![req_val, lanjut_fn],
            _ => vec![req_val, res_val, lanjut_fn],
        },
        _ => vec![req_val, res_val, lanjut_fn],
    };
    vm.panggil_nilai_sinkron(mw, args, line)
}

pub fn panggil_error_handler(
    vm: &mut Vm,
    cb: Value,
    err: &EvernightError,
    req_val: Value,
    res_val: Value,
    line: usize,
) -> Result<Value, EvernightError> {
    let mut err_map = HashMap::new();
    err_map.insert("kode".to_string(), Value::Teks(err.code.clone()));
    err_map.insert("pesan".to_string(), Value::Teks(err.message.clone()));
    err_map.insert("baris".to_string(), Value::Angka(err.line as f64));
    let err_val = Value::Kamus(Rc::new(RefCell::new(err_map)));

    let args = match &cb {
        Value::Fungsi(c) if !c.proto.is_variadic => match c.proto.arity {
            0 => Vec::new(),
            1 => vec![err_val],
            2 => vec![err_val, req_val],
            _ => vec![err_val, req_val, res_val],
        },
        _ => vec![err_val, req_val, res_val],
    };
    vm.panggil_nilai_sinkron(cb, args, line)
}

fn adalah_callable(val: &Value) -> bool {
    matches!(
        val,
        Value::Fungsi(_) | Value::FungsiAsli { .. } | Value::MetodeAsli { .. }
    )
}

fn validate_port(p: f64) -> Result<u16, String> {
    if !p.is_finite() || p.fract() != 0.0 || p < 0.0 || p > 65535.0 {
        return Err(format!("Port '{}' tidak valid (harus bulat 0..65535)", p));
    }
    Ok(p as u16)
}

fn validate_http_status(code: f64) -> Result<u16, String> {
    if !code.is_finite() || code.fract() != 0.0 || code < 100.0 || code > 599.0 {
        return Err(format!(
            "Kode status HTTP '{}' tidak valid (100..599)",
            code
        ));
    }
    Ok(code as u16)
}

fn parse_status_opt(arg: Option<&Value>, default: u16) -> Result<u16, String> {
    match arg {
        None | Some(Value::Kosong) => Ok(default),
        Some(Value::Angka(n)) => validate_http_status(*n),
        Some(other) => Err(format!(
            "Kode status HTTP harus berupa angka, ditemukan '{}'",
            other
        )),
    }
}

fn parse_cors_cfg(val: &Value) -> (String, String, String, bool) {
    let mut asal = "*".to_string();
    let mut metode = "GET, POST, PUT, PATCH, DELETE, OPTIONS".to_string();
    let mut kepala = "Content-Type, Authorization".to_string();
    let mut kredensial = false;

    if let Value::Kamus(m) = val {
        let map = m.borrow();
        if let Some(Value::Teks(s)) = map.get("asal") {
            asal = s.clone();
        }
        if let Some(Value::Teks(s)) = map.get("metode") {
            metode = s.clone();
        }
        if let Some(Value::Teks(s)) = map.get("kepala") {
            kepala = s.clone();
        }
        if let Some(Value::Bolean(b)) = map.get("kredensial") {
            kredensial = *b;
        }
    }
    (asal, metode, kepala, kredensial)
}

#[expect(
    clippy::type_complexity,
    reason = "Pertahankan bentuk API dan representasi data yang ada."
)]
fn parse_client_opts(
    opt: Option<&Value>,
) -> Result<(Vec<(String, String)>, Vec<u8>, u64, bool), String> {
    let mut kepala: Vec<(String, String)> = Vec::new();
    let mut isi: Vec<u8> = Vec::new();
    let mut timeout_ms: u64 = 10_000;
    let mut ikuti_alihan = true;

    let Some(val) = opt else {
        return Ok((kepala, isi, timeout_ms, ikuti_alihan));
    };
    let Value::Kamus(opts) = val else {
        if matches!(val, Value::Kosong) {
            return Ok((kepala, isi, timeout_ms, ikuti_alihan));
        }
        return Err("Opsi klien HTTP harus berupa kamus".to_string());
    };

    let map = opts.borrow();
    if let Some(Value::Kamus(hdrs)) = map.get("kepala") {
        for (k, v) in hdrs.borrow().iter() {
            kepala.push((k.clone(), v.to_string()));
        }
    }
    if let Some(json_val) = map.get("json") {
        let s = json_mod::tulis_teks_json(json_val, false)?;
        isi = s.into_bytes();
        if !kepala
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("content-type"))
        {
            kepala.push(("Content-Type".to_string(), "application/json".to_string()));
        }
    } else if let Some(Value::Teks(s)) = map.get("isi") {
        isi = s.as_bytes().to_vec();
    }
    if let Some(Value::Angka(ms)) = map.get("batas_waktu_ms").or_else(|| map.get("timeout_ms")) {
        if *ms >= 1.0 && ms.is_finite() {
            timeout_ms = *ms as u64;
        }
    }
    if let Some(Value::Bolean(b)) = map.get("ikuti_alihan") {
        ikuti_alihan = *b;
    }

    Ok((kepala, isi, timeout_ms, ikuti_alihan))
}
