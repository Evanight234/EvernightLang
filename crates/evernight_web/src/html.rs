use crate::bundler::{bundle_file, bundle_source_with_opts};
use crate::runtime::{rakit_runtime, RuntimeOptions};
use evernight_core::errors::EvernightError;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct HtmlProcessOptions {
    pub sisipkan_live_reload: bool,
    pub komentar_baris: bool,
    pub sertakan_runtime_penuh: bool,
}

#[derive(Debug, Clone)]
pub struct HtmlProcessOutput {
    pub html: String,
    pub jumlah_skrip_eve: usize,
    pub modul_terpakai: BTreeSet<String>,
    pub berkas_terkait: Vec<PathBuf>,
}

/// Memproses dokumen HTML yang mengandung `<script type="text/evernight">` atau `<style type="text/evernight">`.
pub fn proses_html(
    html_src: &str,
    base_dir: Option<&Path>,
    opts: &HtmlProcessOptions,
) -> Result<HtmlProcessOutput, EvernightError> {
    let mut out = String::with_capacity(html_src.len() + 4096);
    let mut modul_terpakai = BTreeSet::new();
    let mut berkas_terkait = Vec::new();
    let mut jumlah_skrip_eve = 0usize;
    let mut first_script_byte_offset: Option<usize> = None;

    let mut pos = 0usize;
    while pos < html_src.len() {
        let Some(rel_lt) = html_src[pos..].find('<') else {
            out.push_str(&html_src[pos..]);
            break;
        };
        let lt = pos + rel_lt;
        out.push_str(&html_src[pos..lt]);

        if html_src[lt..].starts_with("<!--") {
            if let Some(end_c) = html_src[lt + 4..].find("-->") {
                let end = lt + 4 + end_c + 3;
                out.push_str(&html_src[lt..end]);
                pos = end;
                continue;
            }
        }

        if starts_with_tag_ci(&html_src[lt..], "script") {
            if let Some((tag_end, attrs_raw)) = parse_open_tag_end(html_src, lt) {
                let attrs = parse_attrs(attrs_raw);
                if is_evernight_type(attrs.get("type").map(String::as_str)) {
                    let close_start =
                        find_close_tag_ci(html_src, tag_end, "script").ok_or_else(|| {
                            EvernightError::bahaya(
                            "SYNTAX",
                            line_at(html_src, lt),
                            0,
                            "Tag <script type=\"text/evernight\"> tidak ditutup dengan </script>",
                        )
                        })?;
                    let close_end = html_src[close_start..]
                        .find('>')
                        .map(|i| close_start + i + 1)
                        .unwrap_or(html_src.len());
                    let inner = &html_src[tag_end..close_start];

                    let bundled = if let Some(src_attr) = attrs.get("src") {
                        let base = base_dir.ok_or_else(|| {
                            EvernightError::bahaya(
                                "FILE",
                                line_at(html_src, lt),
                                0,
                                format!(
                                    "Atribut src='{}' memerlukan direktori dasar HTML",
                                    src_attr
                                ),
                            )
                        })?;
                        let resolved = resolve_html_asset(base, src_attr, line_at(html_src, lt))?;
                        let mut b = bundle_file(&resolved, false)?;
                        if !berkas_terkait.contains(&resolved) {
                            berkas_terkait.push(resolved);
                        }
                        for p in b.berkas_terbundel.drain(..) {
                            if !berkas_terkait.contains(&p) {
                                berkas_terkait.push(p);
                            }
                        }
                        b
                    } else {
                        let mut b = bundle_source_with_opts(
                            inner,
                            base_dir,
                            false,
                            opts.sertakan_runtime_penuh,
                        )?;
                        for p in b.berkas_terbundel.drain(..) {
                            if !berkas_terkait.contains(&p) {
                                berkas_terkait.push(p);
                            }
                        }
                        b
                    };

                    modul_terpakai.extend(bundled.modul_terpakai);
                    jumlah_skrip_eve += 1;
                    if first_script_byte_offset.is_none() {
                        first_script_byte_offset = Some(out.len());
                    }

                    let escaped_js = escape_closing_script(&bundled.js);
                    out.push_str("<script data-evernight=\"true\">\n");
                    out.push_str(&escaped_js);
                    if !escaped_js.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str("</script>");
                    pos = close_end;
                    continue;
                }
            }
        } else if starts_with_tag_ci(&html_src[lt..], "style") {
            if let Some((tag_end, attrs_raw)) = parse_open_tag_end(html_src, lt) {
                let attrs = parse_attrs(attrs_raw);
                if is_evernight_type(attrs.get("type").map(String::as_str)) {
                    let close_start =
                        find_close_tag_ci(html_src, tag_end, "style").ok_or_else(|| {
                            EvernightError::bahaya(
                                "SYNTAX",
                                line_at(html_src, lt),
                                0,
                                "Tag <style type=\"text/evernight\"> tidak ditutup dengan </style>",
                            )
                        })?;
                    let close_end = html_src[close_start..]
                        .find('>')
                        .map(|i| close_start + i + 1)
                        .unwrap_or(html_src.len());
                    let inner = &html_src[tag_end..close_start];
                    let style_src =
                        if inner.contains("impor \"gaya\"") || inner.contains("impor 'gaya'") {
                            inner.to_string()
                        } else {
                            format!("impor \"gaya\"\n{}", inner)
                        };
                    let mut b = bundle_source_with_opts(
                        &style_src,
                        base_dir,
                        false,
                        opts.sertakan_runtime_penuh,
                    )?;
                    modul_terpakai.extend(b.modul_terpakai);
                    for p in b.berkas_terbundel.drain(..) {
                        if !berkas_terkait.contains(&p) {
                            berkas_terkait.push(p);
                        }
                    }
                    jumlah_skrip_eve += 1;
                    if first_script_byte_offset.is_none() {
                        first_script_byte_offset = Some(out.len());
                    }
                    let escaped_js = escape_closing_script(&b.js);
                    out.push_str("<script data-evernight-gaya-script=\"true\">\n");
                    out.push_str(&escaped_js);
                    if !escaped_js.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str("</script>");
                    pos = close_end;
                    continue;
                }
            }
        }

        out.push('<');
        pos = lt + 1;
    }

    if jumlah_skrip_eve > 0 || opts.sertakan_runtime_penuh {
        let rt_opts = if opts.sertakan_runtime_penuh {
            RuntimeOptions::semua()
        } else {
            RuntimeOptions::from_used_modules(&modul_terpakai)
        };
        let rt_js = escape_closing_script(&rakit_runtime(&rt_opts));
        let rt_tag = format!(
            "<script data-evernight-runtime=\"true\">\n{}\n</script>\n",
            rt_js
        );

        if let Some(idx) = first_script_byte_offset {
            out.insert_str(idx, &rt_tag);
        } else if let Some(head_close) = find_tag_ci(&out, "</head>") {
            out.insert_str(head_close, &rt_tag);
        } else {
            out.insert_str(0, &rt_tag);
        }
    }

    if opts.sisipkan_live_reload {
        let lr = concat!(
            "<script data-evernight-livereload=\"true\">",
            "(function(){try{var s=new EventSource('/__evernight_reload');",
            "s.onmessage=function(e){if(e.data==='reload')location.reload();};",
            "}catch(_){}})();</script>\n"
        );
        if let Some(body_close) = find_tag_ci(&out, "</body>") {
            out.insert_str(body_close, lr);
        } else {
            out.push_str(lr);
        }
    }

    Ok(HtmlProcessOutput {
        html: out,
        jumlah_skrip_eve,
        modul_terpakai,
        berkas_terkait,
    })
}

/// Membaca berkas HTML dari disk lalu memproses seluruh tag Evernight di dalamnya.
pub fn proses_berkas_html(
    html_path: &Path,
    opts: &HtmlProcessOptions,
) -> Result<HtmlProcessOutput, EvernightError> {
    let src = fs::read_to_string(html_path).map_err(|e| {
        EvernightError::bahaya(
            "FILE",
            0,
            0,
            format!("Gagal membaca HTML '{}': {}", html_path.display(), e),
        )
    })?;
    let base_dir = html_path.parent().unwrap_or_else(|| Path::new("."));
    proses_html(&src, Some(base_dir), opts)
}

fn resolve_html_asset(base_dir: &Path, rel: &str, line: usize) -> Result<PathBuf, EvernightError> {
    let canon_base = base_dir.canonicalize().map_err(|e| {
        EvernightError::bahaya(
            "FILE",
            line,
            0,
            format!("Direktori HTML tidak valid: {}", e),
        )
    })?;
    let clean = rel.trim_start_matches('/');
    crate::bundler::resolve_sandboxed_file(&canon_base, &canon_base, clean, rel, "skrip HTML", line)
}

fn starts_with_tag_ci(slice: &str, tag: &str) -> bool {
    let prefix = format!("<{}", tag);
    if slice.len() < prefix.len() {
        return false;
    }
    if !slice.is_char_boundary(prefix.len()) {
        return false;
    }
    if !slice[..prefix.len()].eq_ignore_ascii_case(&prefix) {
        return false;
    }
    matches!(
        slice.as_bytes().get(prefix.len()),
        Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n') | Some(b'/')
    )
}

fn parse_open_tag_end(src: &str, lt: usize) -> Option<(usize, &str)> {
    let bytes = src.as_bytes();
    let mut i = lt + 1;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            let after_name = src[lt..i]
                .find(char::is_whitespace)
                .map(|w| lt + w)
                .unwrap_or(i);
            return Some((i + 1, &src[after_name..i]));
        }
        i += 1;
    }
    None
}

fn find_close_tag_ci(src: &str, start: usize, tag: &str) -> Option<usize> {
    let needle = format!("</{}", tag);
    let mut pos = start;
    while let Some(rel) = src[pos..].to_ascii_lowercase().find(&needle) {
        let idx = pos + rel;
        let next_b = src.as_bytes().get(idx + needle.len()).copied();
        if matches!(
            next_b,
            Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\r') | Some(b'\n')
        ) {
            return Some(idx);
        }
        pos = idx + needle.len();
    }
    None
}

fn find_tag_ci(src: &str, tag_needle_lower: &str) -> Option<usize> {
    src.to_ascii_lowercase().find(tag_needle_lower)
}

fn parse_attrs(raw: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let k_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' {
            i += 1;
        }
        let key = raw[k_start..i].to_ascii_lowercase();
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let v_start = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let s = raw[v_start..i].to_string();
                if i < bytes.len() {
                    i += 1;
                }
                s
            } else {
                let v_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                raw[v_start..i].to_string()
            }
        } else {
            String::new()
        };
        if !key.is_empty() {
            map.insert(key, val);
        }
    }
    map
}

fn is_evernight_type(ty: Option<&str>) -> bool {
    let Some(t) = ty else {
        return false;
    };
    let clean = t.trim().to_ascii_lowercase();
    clean == "text/evernight" || clean == "evernight" || clean == "application/evernight"
}

fn escape_closing_script(js: &str) -> String {
    let mut out = String::with_capacity(js.len());
    let mut pos = 0;
    let lower = js.to_ascii_lowercase();
    while let Some(rel) = lower[pos..].find("</script") {
        let idx = pos + rel;
        out.push_str(&js[pos..idx]);
        out.push_str("<\\/script");
        pos = idx + 8;
    }
    out.push_str(&js[pos..]);
    out
}

fn line_at(src: &str, byte_idx: usize) -> usize {
    src[..byte_idx].bytes().filter(|&b| b == b'\n').count() + 1
}
