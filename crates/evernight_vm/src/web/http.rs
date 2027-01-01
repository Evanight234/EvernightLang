//! Engine protokol HTTP/1.1 murni stdlib (zero-dependency) untuk modul `web`.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;

pub const DEFAULT_MAX_BODY_BYTES: usize = 4 * 1024 * 1024; // 4 MiB
pub const MAX_HEADER_BYTES: usize = 64 * 1024; // 64 KiB

#[derive(Debug, Clone)]
pub struct RawHttpRequest {
    pub method: String,
    pub raw_target: String,
    pub raw_path: String,
    pub path: String,
    pub query_string: String,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub cookies: HashMap<String, String>,
    pub body: Vec<u8>,
    pub remote_ip: String,
}

#[derive(Debug, Clone)]
pub struct RawHttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub cookies: Vec<String>,
    pub body: Vec<u8>,
}

impl RawHttpResponse {
    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            cookies: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn text(status: u16, teks: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "text/plain; charset=utf-8".to_string(),
            )],
            cookies: Vec::new(),
            body: teks.into().into_bytes(),
        }
    }

    pub fn html(status: u16, html: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "text/html; charset=utf-8".to_string(),
            )],
            cookies: Vec::new(),
            body: html.into().into_bytes(),
        }
    }

    pub fn json_str(status: u16, json_text: impl Into<String>) -> Self {
        Self {
            status,
            headers: vec![(
                "Content-Type".to_string(),
                "application/json; charset=utf-8".to_string(),
            )],
            cookies: Vec::new(),
            body: json_text.into().into_bytes(),
        }
    }

    pub fn set_header(&mut self, nama: &str, nilai: &str) {
        let lower = nama.to_ascii_lowercase();
        if let Some(pos) = self
            .headers
            .iter()
            .position(|(k, _)| k.to_ascii_lowercase() == lower)
        {
            self.headers[pos] = (nama.to_string(), nilai.to_string());
        } else {
            self.headers.push((nama.to_string(), nilai.to_string()));
        }
    }

    pub fn get_header(&self, nama: &str) -> Option<&str> {
        let lower = nama.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| k.to_ascii_lowercase() == lower)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct HttpReadError {
    pub status: u16,
    pub message: String,
}

impl HttpReadError {
    pub fn new(status: u16, msg: impl Into<String>) -> Self {
        Self {
            status,
            message: msg.into(),
        }
    }
}

/// Baca batas header HTTP (`\r\n\r\n` atau `\n\n`) dari stream `Read`.
/// Mengembalikan `None` bila stream ditutup bersih sebelum byte pertama dibaca.
pub fn baca_bagian_kepala(
    stream: &mut dyn Read,
    eof_bersih_ok: bool,
) -> Result<Option<(String, Vec<u8>)>, HttpReadError> {
    let mut buf = Vec::with_capacity(1024);
    let mut tmp = [0u8; 4096];

    loop {
        if let Some((head_end, sep_len)) = cari_akhir_header(&buf) {
            let head_str = String::from_utf8_lossy(&buf[..head_end]).into_owned();
            let sisa = buf[head_end + sep_len..].to_vec();
            return Ok(Some((head_str, sisa)));
        }

        if buf.len() >= MAX_HEADER_BYTES {
            return Err(HttpReadError::new(
                431,
                "Ukuran header HTTP melebihi batas maksimal 64 KiB",
            ));
        }

        match stream.read(&mut tmp) {
            Ok(0) => {
                if buf.is_empty() && eof_bersih_ok {
                    return Ok(None);
                }
                return Err(HttpReadError::new(
                    400,
                    "Koneksi ditutup sebelum header HTTP selesai",
                ));
            }
            Ok(n) => {
                if buf.len() + n > MAX_HEADER_BYTES {
                    buf.extend_from_slice(&tmp[..MAX_HEADER_BYTES - buf.len()]);
                    if let Some((head_end, sep_len)) = cari_akhir_header(&buf) {
                        let head_str = String::from_utf8_lossy(&buf[..head_end]).into_owned();
                        let sisa = buf[head_end + sep_len..].to_vec();
                        return Ok(Some((head_str, sisa)));
                    }
                    return Err(HttpReadError::new(
                        431,
                        "Ukuran header HTTP melebihi batas maksimal 64 KiB",
                    ));
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            Err(e) => {
                return Err(HttpReadError::new(
                    400,
                    format!("Gagal membaca aliran HTTP: {}", e),
                ));
            }
        }
    }
}

fn cari_akhir_header(buf: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < buf.len() {
        if i + 3 < buf.len()
            && buf[i] == b'\r'
            && buf[i + 1] == b'\n'
            && buf[i + 2] == b'\r'
            && buf[i + 3] == b'\n'
        {
            return Some((i, 4));
        }
        if i + 1 < buf.len() && buf[i] == b'\n' && buf[i + 1] == b'\n' {
            return Some((i, 2));
        }
        i += 1;
    }
    None
}

pub fn urai_baris_header(lines: &[&str]) -> Result<HashMap<String, String>, HttpReadError> {
    let mut headers: HashMap<String, String> = HashMap::new();
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((name_raw, val_raw)) = line.split_once(':') else {
            return Err(HttpReadError::new(
                400,
                format!("Baris header HTTP tidak valid: '{}'", line),
            ));
        };
        let name = name_raw.trim().to_ascii_lowercase();
        if name.is_empty() || name.chars().any(|c| c.is_whitespace()) {
            return Err(HttpReadError::new(
                400,
                format!("Nama header HTTP tidak valid: '{}'", name_raw),
            ));
        }
        let val = val_raw.trim().to_string();
        if name == "cookie" {
            headers
                .entry(name)
                .and_modify(|prev| {
                    prev.push_str("; ");
                    prev.push_str(&val);
                })
                .or_insert(val);
        } else {
            headers
                .entry(name)
                .and_modify(|prev| {
                    prev.push_str(", ");
                    prev.push_str(&val);
                })
                .or_insert(val);
        }
    }
    Ok(headers)
}

/// Baca body HTTP berdasarkan `Transfer-Encoding: chunked`, `Content-Length`, atau EOF (khusus client).
pub fn baca_tubuh_http(
    stream: &mut dyn Read,
    initial: Vec<u8>,
    headers: &HashMap<String, String>,
    max_body: usize,
    eof_terminated_ok: bool,
) -> Result<Vec<u8>, HttpReadError> {
    if let Some(te) = headers.get("transfer-encoding") {
        if te.to_ascii_lowercase().contains("chunked") {
            return baca_body_chunked(stream, initial, max_body);
        }
    }

    if let Some(cl_raw) = headers.get("content-length") {
        let content_len: usize = cl_raw
            .split(',')
            .next()
            .unwrap_or("")
            .trim()
            .parse()
            .map_err(|_| HttpReadError::new(400, "Header Content-Length tidak valid"))?;
        if content_len > max_body {
            return Err(HttpReadError::new(
                413,
                format!(
                    "Ukuran isi permintaan ({} byte) melebihi batas ({} byte)",
                    content_len, max_body
                ),
            ));
        }
        let mut body = initial;
        if body.len() > content_len {
            body.truncate(content_len);
            return Ok(body);
        }
        body.reserve(content_len.saturating_sub(body.len()));
        let mut tmp = [0u8; 8192];
        while body.len() < content_len {
            let need = (content_len - body.len()).min(tmp.len());
            match stream.read(&mut tmp[..need]) {
                Ok(0) => {
                    return Err(HttpReadError::new(
                        400,
                        "Isi HTTP terpotong sebelum mencapai Content-Length",
                    ));
                }
                Ok(n) => body.extend_from_slice(&tmp[..n]),
                Err(e) => {
                    return Err(HttpReadError::new(
                        400,
                        format!("Gagal membaca isi HTTP: {}", e),
                    ));
                }
            }
        }
        return Ok(body);
    }

    if !eof_terminated_ok {
        return Ok(Vec::new());
    }

    let mut body = initial;
    if body.len() > max_body {
        return Err(HttpReadError::new(
            413,
            "Ukuran respons HTTP melebihi batas memori",
        ));
    }
    let mut tmp = [0u8; 8192];
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                if body.len() + n > max_body {
                    return Err(HttpReadError::new(
                        413,
                        "Ukuran respons HTTP melebihi batas memori",
                    ));
                }
                body.extend_from_slice(&tmp[..n]);
            }
            Err(e) => {
                return Err(HttpReadError::new(
                    400,
                    format!("Gagal membaca isi respons HTTP: {}", e),
                ));
            }
        }
    }
    Ok(body)
}

fn baca_body_chunked(
    stream: &mut dyn Read,
    mut buf: Vec<u8>,
    max_body: usize,
) -> Result<Vec<u8>, HttpReadError> {
    let mut out = Vec::new();
    let mut pos = 0usize;

    loop {
        // Baca baris ukuran chunk hingga `\n`.
        let line_end = loop {
            if let Some(rel) = buf[pos..].iter().position(|&b| b == b'\n') {
                break pos + rel;
            }
            if !isi_buffer_stream(stream, &mut buf)? {
                return Err(HttpReadError::new(
                    400,
                    "Chunk HTTP terpotong sebelum selesai",
                ));
            }
        };

        let mut size_slice = &buf[pos..line_end];
        if size_slice.ends_with(b"\r") {
            size_slice = &size_slice[..size_slice.len() - 1];
        }
        let size_str = String::from_utf8_lossy(size_slice);
        let hex_part = size_str.split(';').next().unwrap_or("").trim();
        let chunk_len = usize::from_str_radix(hex_part, 16).map_err(|_| {
            HttpReadError::new(
                400,
                format!("Ukuran chunk HTTP tidak valid: '{}'", hex_part),
            )
        })?;
        pos = line_end + 1;

        if chunk_len == 0 {
            // Habiskan trailer opsional sampai baris kosong penutup.
            loop {
                let tr_end = loop {
                    if let Some(rel) = buf[pos..].iter().position(|&b| b == b'\n') {
                        break pos + rel;
                    }
                    if !isi_buffer_stream(stream, &mut buf)? {
                        return Ok(out);
                    }
                };
                let line = &buf[pos..tr_end];
                pos = tr_end + 1;
                if line.is_empty() || line == b"\r" {
                    break;
                }
            }
            return Ok(out);
        }

        if out.len().saturating_add(chunk_len) > max_body {
            return Err(HttpReadError::new(
                413,
                "Ukuran body chunked melebihi batas maksimal",
            ));
        }

        while buf.len() - pos < chunk_len + 2 {
            // Bisa berakhir `\n` atau `\r\n`, cek paling tidak `chunk_len + 1`.
            if buf.len() - pos > chunk_len && buf[pos + chunk_len] == b'\n' {
                break;
            }
            if !isi_buffer_stream(stream, &mut buf)? {
                return Err(HttpReadError::new(400, "Data chunk HTTP tidak lengkap"));
            }
        }

        out.extend_from_slice(&buf[pos..pos + chunk_len]);
        pos += chunk_len;
        if pos < buf.len() && buf[pos] == b'\r' {
            pos += 1;
        }
        if pos < buf.len() && buf[pos] == b'\n' {
            pos += 1;
        }
        if pos > 4096 {
            buf.drain(..pos);
            pos = 0;
        }
    }
}

fn isi_buffer_stream(stream: &mut dyn Read, buf: &mut Vec<u8>) -> Result<bool, HttpReadError> {
    let mut tmp = [0u8; 4096];
    match stream.read(&mut tmp) {
        Ok(0) => Ok(false),
        Ok(n) => {
            buf.extend_from_slice(&tmp[..n]);
            Ok(true)
        }
        Err(e) => Err(HttpReadError::new(
            400,
            format!("Gagal membaca aliran chunked: {}", e),
        )),
    }
}

/// Baca satu permintaan HTTP/1.1 lengkap dari koneksi TCP/stream.
pub fn baca_permintaan_http(
    stream: &mut dyn Read,
    remote_ip: String,
    max_body: usize,
) -> Result<Option<RawHttpRequest>, HttpReadError> {
    baca_sesi(stream, remote_ip, max_body).map(|req| req.map(|(r, _)| r))
}

pub(super) fn baca_sesi(
    stream: &mut dyn Read,
    remote_ip: String,
    max_body: usize,
) -> Result<Option<(RawHttpRequest, bool)>, HttpReadError> {
    let Some((head_str, initial_body)) = baca_bagian_kepala(stream, true)? else {
        return Ok(None);
    };

    let mut lines = head_str.split('\n').map(|l| l.trim_end_matches('\r'));
    let req_line = lines.next().unwrap_or("").trim();
    if req_line.is_empty() {
        return Err(HttpReadError::new(400, "Baris permintaan HTTP kosong"));
    }

    let mut parts = req_line.split_whitespace();
    let method_raw = parts.next().unwrap_or("");
    let target_raw = parts.next().unwrap_or("");
    let version = parts.next().unwrap_or("");
    if method_raw.is_empty() || target_raw.is_empty() || !version.starts_with("HTTP/") {
        return Err(HttpReadError::new(
            400,
            format!("Baris permintaan HTTP tidak valid: '{}'", req_line),
        ));
    }

    let method = method_raw.to_ascii_uppercase();
    let target_clean = strip_scheme_host(target_raw);
    let no_frag = target_clean.split('#').next().unwrap_or("/");
    let (raw_path, query_string) = match no_frag.split_once('?') {
        Some((p, q)) => (normalisasi_path_awal(p), q.to_string()),
        None => (normalisasi_path_awal(no_frag), String::new()),
    };
    let path = decode_url(&raw_path);

    let header_lines: Vec<&str> = lines.collect();
    let headers = urai_baris_header(&header_lines)?;
    let cookies = headers
        .get("cookie")
        .map(|c| urai_cookie(c))
        .unwrap_or_default();
    let query = urai_kueri(&query_string);
    // Only explicit sequential, bodyless HTTP/1.1 GETs may reuse the socket.
    // Never interpret surplus buffered bytes as another request.
    let reuse = version == "HTTP/1.1"
        && parts.next().is_none()
        && method_raw == "GET"
        && initial_body.is_empty()
        && headers
            .get("connection")
            .is_some_and(|v| v.eq_ignore_ascii_case("keep-alive"))
        && ![
            "content-length",
            "transfer-encoding",
            "upgrade",
            "expect",
            "proxy-connection",
        ]
        .iter()
        .any(|h| headers.contains_key(*h));
    let body = baca_tubuh_http(stream, initial_body, &headers, max_body, false)?;

    Ok(Some((
        RawHttpRequest {
            method,
            raw_target: target_clean.to_string(),
            raw_path,
            path,
            query_string,
            query,
            headers,
            cookies,
            body,
            remote_ip,
        },
        reuse,
    )))
}

fn strip_scheme_host(target: &str) -> &str {
    if let Some(rest) = target
        .strip_prefix("http://")
        .or_else(|| target.strip_prefix("https://"))
    {
        match rest.find('/') {
            Some(idx) => &rest[idx..],
            None => "/",
        }
    } else {
        target
    }
}

fn normalisasi_path_awal(p: &str) -> String {
    if p.is_empty() {
        "/".to_string()
    } else if p.starts_with('/') {
        p.to_string()
    } else {
        format!("/{}", p)
    }
}

/// Tulis satu respons HTTP/1.1 lengkap ke stream `Write`.
pub fn tulis_respons_http(
    stream: &mut dyn Write,
    resp: &RawHttpResponse,
    is_head: bool,
) -> std::io::Result<()> {
    tulis_sesi(stream, resp, is_head, false)
}

pub(super) fn tulis_sesi(
    stream: &mut dyn Write,
    resp: &RawHttpResponse,
    is_head: bool,
    reuse: bool,
) -> std::io::Result<()> {
    tulis_header(stream, resp, resp.body.len() as u64, reuse)?;
    if !is_head && !resp.body.is_empty() {
        stream.write_all(&resp.body)?;
    }
    stream.flush()
}

pub(super) fn tulis_header(
    stream: &mut dyn Write,
    resp: &RawHttpResponse,
    length: u64,
    reuse: bool,
) -> std::io::Result<()> {
    let mut out = String::with_capacity(256);
    out.push_str(&format!(
        "HTTP/1.1 {} {}\r\n",
        resp.status,
        alasan_status(resp.status)
    ));

    let mut has_content_type = false;
    for (k, v) in &resp.headers {
        let lower = k.to_ascii_lowercase();
        if lower == "content-length" || lower == "connection" || lower == "transfer-encoding" {
            continue;
        }
        if lower == "content-type" {
            has_content_type = true;
        }
        out.push_str(k);
        out.push_str(": ");
        out.push_str(v);
        out.push_str("\r\n");
    }

    if !has_content_type && length != 0 {
        out.push_str("Content-Type: text/plain; charset=utf-8\r\n");
    }

    for cookie in &resp.cookies {
        out.push_str("Set-Cookie: ");
        out.push_str(cookie);
        out.push_str("\r\n");
    }

    out.push_str(&format!("Content-Length: {}\r\n", length));
    out.push_str(if reuse {
        "Connection: keep-alive\r\n\r\n"
    } else {
        "Connection: close\r\n\r\n"
    });

    stream.write_all(out.as_bytes())
}

pub fn validasi_header_aman(teks: &str) -> Result<(), String> {
    if teks.contains('\r') || teks.contains('\n') || teks.contains('\0') {
        return Err(
            "Nilai atau nama header/cookie mengandung karakter terlarang (CR/LF/NUL)".to_string(),
        );
    }
    Ok(())
}

pub fn decode_url(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn encode_url(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn urai_kueri(qs: &str) -> HashMap<String, String> {
    let trimmed = qs.trim_start_matches('?');
    let mut map = HashMap::new();
    if trimmed.is_empty() {
        return map;
    }
    for pair in trimmed.split('&') {
        if pair.is_empty() {
            continue;
        }
        match pair.split_once('=') {
            Some((k, v)) => {
                map.insert(decode_url(k), decode_url(v));
            }
            None => {
                map.insert(decode_url(pair), String::new());
            }
        }
    }
    map
}

pub fn urai_cookie(header: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in header.split(';') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            let key = k.trim().to_string();
            let val = v.trim().trim_matches('"').to_string();
            if !key.is_empty() {
                map.insert(key, val);
            }
        }
    }
    map
}

pub fn format_set_cookie(
    nama: &str,
    nilai: &str,
    max_age: Option<i64>,
    jalur: Option<&str>,
    http_only: bool,
    same_site: Option<&str>,
    secure: bool,
) -> Result<String, String> {
    validasi_header_aman(nama)?;
    validasi_header_aman(nilai)?;
    if nama.is_empty() || nama.contains('=') || nama.contains(';') {
        return Err(format!("Nama cookie '{}' tidak valid", nama));
    }
    if nilai.contains(';') {
        return Err("Nilai cookie tidak boleh mengandung ';'".to_string());
    }
    let mut s = format!("{}={}", nama, nilai);
    let path = jalur.unwrap_or("/");
    validasi_header_aman(path)?;
    if !path.is_empty() {
        s.push_str(&format!("; Path={}", path));
    }
    if let Some(age) = max_age {
        s.push_str(&format!("; Max-Age={}", age));
    }
    if http_only {
        s.push_str("; HttpOnly");
    }
    if secure {
        s.push_str("; Secure");
    }
    if let Some(ss) = same_site {
        validasi_header_aman(ss)?;
        if !ss.is_empty() {
            s.push_str(&format!("; SameSite={}", ss));
        }
    }
    Ok(s)
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            other => out.push(other),
        }
    }
    out
}

pub fn mime_dari_ekstensi(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    match ext.as_deref() {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("txt") | Some("eve") | Some("md") => "text/plain; charset=utf-8",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

pub fn alasan_status(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        202 => "Accepted",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Payload Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Entity",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        504 => "Gateway Timeout",
        503 => "Service Unavailable",
        _ => "OK",
    }
}
