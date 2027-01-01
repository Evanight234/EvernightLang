//! Klien HTTP/1.1 sinkron (stdlib; HTTPS opsional via native-tls) untuk modul `web`.
//!
//! Mendukung permintaan `GET`/`POST`/`PUT`/`PATCH`/`DELETE`/`HEAD`, pembacaan
//! `Content-Length`, `Transfer-Encoding: chunked`, timeout koneksi/baca-tulis,
//! serta mengikuti alihan (redirect `301`/`302`/`303`/`307`/`308`) hingga 5 hop.

use super::http::{
    baca_bagian_kepala, baca_tubuh_http, urai_baris_header, urai_cookie, validasi_header_aman,
    RawHttpResponse, DEFAULT_MAX_BODY_BYTES,
};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

const MAKS_ALIHAN: usize = 5;

struct ParsedUrl {
    https: bool,
    host: String,
    port: u16,
    target: String,
}

impl ParsedUrl {
    fn authority(&self) -> String {
        let mut authority = if self.host.contains(':') {
            format!("[{}]", self.host)
        } else {
            self.host.clone()
        };
        if self.port != if self.https { 443 } else { 80 } {
            authority.push_str(&format!(":{}", self.port));
        }
        authority
    }
}

fn parse_http_url(url: &str) -> Result<ParsedUrl, String> {
    let trimmed = url.trim();
    validasi_header_aman(trimmed)?;
    let https = trimmed.starts_with("https://");
    if https && !cfg!(feature = "https") {
        return Err("Protokol 'https://' memerlukan fitur Cargo 'https'".to_string());
    }
    let default_port = if https { 443 } else { 80 };
    let scheme = if https { "https://" } else { "http://" };
    let rest = trimmed
        .strip_prefix(scheme)
        .ok_or_else(|| "URL harus diawali skema 'http://' atau 'https://'".to_string())?;
    if rest.is_empty() {
        return Err(format!("URL {scheme} tidak memiliki nama host"));
    }

    let (authority, target) = match rest.find(['/', '?']) {
        Some(idx) => {
            let auth = &rest[..idx];
            let tail = &rest[idx..];
            let norm_target = if tail.starts_with('?') {
                format!("/{}", tail)
            } else {
                tail.to_string()
            };
            (auth, norm_target)
        }
        None => (rest, "/".to_string()),
    };

    if authority.is_empty()
        || authority.contains(['@', '#', '\\'])
        || authority.chars().any(|c| c.is_whitespace())
    {
        return Err(format!("Otoritas URL tidak valid: '{}'", authority));
    }

    let (host, port) = if authority.starts_with('[') {
        let end_bracket = authority
            .find(']')
            .ok_or_else(|| format!("Host IPv6 tidak valid pada URL '{}'", url))?;
        let h = authority[1..end_bracket].to_string();
        let after = &authority[end_bracket + 1..];
        let p = if after.is_empty() {
            default_port
        } else if let Some(ps) = after.strip_prefix(':') {
            ps.parse::<u16>()
                .map_err(|_| format!("Port tidak valid pada URL '{}'", url))?
        } else {
            return Err(format!("Format otoritas URL tidak valid: '{}'", authority));
        };
        (h, p)
    } else if let Some((h, ps)) = authority.rsplit_once(':') {
        let p = ps
            .parse::<u16>()
            .map_err(|_| format!("Port tidak valid pada URL '{}'", url))?;
        (h.to_string(), p)
    } else {
        (authority.to_string(), default_port)
    };

    if host.is_empty() {
        return Err(format!("Host kosong pada URL '{}'", url));
    }

    Ok(ParsedUrl {
        https,
        host,
        port,
        target,
    })
}

fn selesaikan_url_alihan(current_url: &ParsedUrl, location: &str) -> Result<String, String> {
    let loc = location.trim();
    validasi_header_aman(loc)?;
    if loc.starts_with("http://") || loc.starts_with("https://") {
        return Ok(loc.to_string());
    }
    let scheme = if current_url.https { "https" } else { "http" };
    if loc.starts_with("//") {
        return Ok(format!("{scheme}:{loc}"));
    }
    let origin = format!("{scheme}://{}", current_url.authority());
    if loc.starts_with('/') {
        Ok(format!("{origin}{loc}"))
    } else {
        let base_dir = match current_url
            .target
            .split('?')
            .next()
            .unwrap_or("/")
            .rfind('/')
        {
            Some(pos) => &current_url.target[..=pos],
            None => "/",
        };
        Ok(format!("{origin}{base_dir}{loc}"))
    }
}

pub fn kirim_permintaan_http(
    metode: &str,
    url: &str,
    kepala: Vec<(String, String)>,
    isi: Vec<u8>,
    timeout_ms: u64,
    ikuti_alihan: bool,
) -> Result<(RawHttpResponse, HashMap<String, String>), String> {
    let mut cur_metode = metode.trim().to_ascii_uppercase();
    if cur_metode.is_empty() {
        return Err("Metode HTTP tidak boleh kosong".to_string());
    }
    validasi_header_aman(&cur_metode)?;
    for (k, v) in &kepala {
        validasi_header_aman(k)?;
        validasi_header_aman(v)?;
    }

    let mut parsed = parse_http_url(url)?;
    let mut kepala = kepala;
    let mut cur_isi = isi;
    let mut hop = 0usize;

    loop {
        let (resp, cookies) = kirim_satu_hop(&cur_metode, &parsed, &kepala, &cur_isi, timeout_ms)?;

        if ikuti_alihan && matches!(resp.status, 301 | 302 | 303 | 307 | 308) {
            if let Some(loc) = resp.get_header("location") {
                if hop >= MAKS_ALIHAN {
                    return Err(format!(
                        "Terlalu banyak pengalihan HTTP (> {} kali) ke '{}'",
                        MAKS_ALIHAN, loc
                    ));
                }
                hop += 1;
                let next_url = selesaikan_url_alihan(&parsed, loc)?;
                if matches!(resp.status, 301..=303)
                    && !matches!(cur_metode.as_str(), "GET" | "HEAD")
                {
                    cur_metode = "GET".to_string();
                    cur_isi.clear();
                }
                let next = parse_http_url(&next_url)?;
                if parsed.https && !next.https {
                    return Err("Pengalihan HTTPS ke HTTP ditolak".to_string());
                }
                if parsed.https != next.https
                    || parsed.port != next.port
                    || !parsed.host.eq_ignore_ascii_case(&next.host)
                {
                    // Never replay a caller's credentials or request body on another origin.
                    if !cur_isi.is_empty() {
                        return Err("Pengalihan isi ke origin lain ditolak".to_string());
                    }
                    kepala.clear();
                }
                parsed = next;
                continue;
            }
        }

        return Ok((resp, cookies));
    }
}

fn kirim_satu_hop(
    metode: &str,
    parsed: &ParsedUrl,
    kepala: &[(String, String)],
    isi: &[u8],
    timeout_ms: u64,
) -> Result<(RawHttpResponse, HashMap<String, String>), String> {
    let addr_str = if parsed.host.contains(':') {
        format!("[{}]:{}", parsed.host, parsed.port)
    } else {
        format!("{}:{}", parsed.host, parsed.port)
    };
    let dur = Duration::from_millis(timeout_ms.max(100));

    let addr = addr_str
        .to_socket_addrs()
        .map_err(|e| format!("Gagal resolve host '{}': {}", addr_str, e))?
        .next()
        .ok_or_else(|| format!("Alamat host '{}' tidak ditemukan", addr_str))?;

    let stream = TcpStream::connect_timeout(&addr, dur)
        .map_err(|e| format!("Gagal terhubung ke '{}': {}", addr_str, e))?;
    stream
        .set_read_timeout(Some(dur))
        .and_then(|()| stream.set_write_timeout(Some(dur)))
        .map_err(|e| format!("Gagal mengatur timeout: {e}"))?;

    #[cfg(feature = "https")]
    if parsed.https {
        let connector = native_tls::TlsConnector::builder()
            .min_protocol_version(Some(native_tls::Protocol::Tlsv12))
            .build()
            .map_err(|e| format!("Gagal menyiapkan TLS: {e}"))?;
        let secured = connector
            .connect(&parsed.host, stream)
            .map_err(|e| format!("Sambungan https:// gagal: {e}"))?;
        return pertukaran(secured, metode, parsed, kepala, isi);
    }
    pertukaran(stream, metode, parsed, kepala, isi)
}

fn pertukaran(
    mut stream: impl Read + Write,
    metode: &str,
    parsed: &ParsedUrl,
    kepala: &[(String, String)],
    isi: &[u8],
) -> Result<(RawHttpResponse, HashMap<String, String>), String> {
    let host_header = parsed.authority();

    let mut req_buf = String::with_capacity(256);
    req_buf.push_str(&format!("{} {} HTTP/1.1\r\n", metode, parsed.target));

    let has_host = kepala.iter().any(|(k, _)| k.eq_ignore_ascii_case("host"));
    let has_ua = kepala
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("user-agent"));
    if !has_host {
        req_buf.push_str(&format!("Host: {}\r\n", host_header));
    }
    if !has_ua {
        req_buf.push_str("User-Agent: EvernightLanguage/0.3\r\n");
    }

    for (k, v) in kepala {
        if k.eq_ignore_ascii_case("content-length") || k.eq_ignore_ascii_case("connection") {
            continue;
        }
        req_buf.push_str(k);
        req_buf.push_str(": ");
        req_buf.push_str(v);
        req_buf.push_str("\r\n");
    }

    if !isi.is_empty() || matches!(metode, "POST" | "PUT" | "PATCH") {
        req_buf.push_str(&format!("Content-Length: {}\r\n", isi.len()));
    }
    req_buf.push_str("Connection: close\r\n\r\n");

    stream
        .write_all(req_buf.as_bytes())
        .map_err(|e| format!("Gagal mengirim header HTTP: {}", e))?;
    if !isi.is_empty() {
        stream
            .write_all(isi)
            .map_err(|e| format!("Gagal mengirim isi HTTP: {}", e))?;
    }
    stream
        .flush()
        .map_err(|e| format!("Gagal flush permintaan HTTP: {}", e))?;

    let (head_str, initial_body) = baca_bagian_kepala(&mut stream, false)
        .map_err(|e| e.message)?
        .ok_or_else(|| "Server menutup koneksi tanpa mengirim respons".to_string())?;

    let mut lines = head_str.split('\n').map(|l| l.trim_end_matches('\r'));
    let status_line = lines.next().unwrap_or("").trim();
    let mut parts = status_line.split_whitespace();
    let proto = parts.next().unwrap_or("");
    let status_str = parts.next().unwrap_or("");
    if !proto.starts_with("HTTP/") {
        return Err(format!("Baris status HTTP tidak valid: '{}'", status_line));
    }
    let status: u16 = status_str
        .parse()
        .map_err(|_| format!("Kode status HTTP tidak valid: '{}'", status_str))?;

    let header_lines: Vec<&str> = lines.collect();
    let mut header_vec: Vec<(String, String)> = Vec::new();
    let mut set_cookies = Vec::new();
    let mut cookie_map = HashMap::new();
    for line in &header_lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_string();
            let val = v.trim().to_string();
            if key.eq_ignore_ascii_case("set-cookie") {
                set_cookies.push(val.clone());
                let cookie_pair = val.split(';').next().unwrap_or("");
                for (ck, cv) in urai_cookie(cookie_pair) {
                    cookie_map.insert(ck, cv);
                }
            } else {
                header_vec.push((key, val));
            }
        }
    }
    let headers_map = urai_baris_header(&header_lines).map_err(|e| e.message)?;

    let body = if metode == "HEAD" || matches!(status, 204 | 304) {
        Vec::new()
    } else {
        baca_tubuh_http(
            &mut stream,
            initial_body,
            &headers_map,
            DEFAULT_MAX_BODY_BYTES,
            true,
        )
        .map_err(|e| e.message)?
    };

    Ok((
        RawHttpResponse {
            status,
            headers: header_vec,
            cookies: set_cookies,
            body,
        },
        cookie_map,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "https"))]
    #[test]
    fn default_https_ditolak_sebelum_dns() {
        assert!(parse_http_url("https://contoh.invalid").is_err());
    }

    #[cfg(feature = "https")]
    #[test]
    fn alihan_tls_mempertahankan_origin() {
        let url = parse_http_url("https://example.org/a/b").unwrap();
        assert_eq!(url.port, 443);
        assert_eq!(url.authority(), "example.org");
        assert_eq!(
            selesaikan_url_alihan(&url, "c").unwrap(),
            "https://example.org/a/c"
        );
        assert_eq!(
            selesaikan_url_alihan(&url, "//test.example/s").unwrap(),
            "https://test.example/s"
        );
        let local = parse_http_url("https://[::1]:8443/api").unwrap();
        assert_eq!(
            selesaikan_url_alihan(&local, "/").unwrap(),
            "https://[::1]:8443/"
        );
        assert!(parse_http_url("https://user@example.org/").is_err());
    }
}
