//! Engine template HTML Server-Side Rendering (SSR) zero-dependency untuk modul `web`.
//!
//! Mendukung:
//! - `{{ ekspresi }}` (auto-escape HTML anti-XSS)
//! - `{{{ ekspresi }}}` (teks mentah tanpa escape)
//! - `{# komentar #}`
//! - `{% jika cond %}...{% lainnya_jika cond %}...{% lainnya %}...{% akhir %}`
//! - `{% untuk item dalam daftar %}...{% akhir %}` (`indeks` tersedia otomatis)
//! - `{% sisip "jalur/partial.html" %}`

use super::http::escape_html;
use crate::value::Value;
use std::collections::HashMap;

const MAKS_KEDALAMAN_SISIP: usize = 16;

#[derive(Debug)]
enum TplTok {
    RawText(String),
    ExprEsc(String),
    ExprRaw(String),
    Tag(String),
}

#[derive(Debug)]
enum TplNode {
    Text(String),
    Expr {
        expr: String,
        escape: bool,
    },
    If {
        branches: Vec<(String, Vec<TplNode>)>,
        else_body: Option<Vec<TplNode>>,
    },
    For {
        var: String,
        iter_expr: String,
        body: Vec<TplNode>,
    },
    Include(String),
}

#[expect(
    clippy::type_complexity,
    reason = "Pertahankan bentuk API dan representasi data yang ada."
)]
pub fn render_template_str(
    template: &str,
    data: &Value,
    include_resolver: Option<&dyn Fn(&str) -> Result<String, String>>,
    depth: usize,
) -> Result<String, String> {
    if depth > MAKS_KEDALAMAN_SISIP {
        return Err("Kedalaman {% sisip %} template melebihi batas maksimal (16)".to_string());
    }
    let tokens = tokenisasi_template(template)?;
    let (nodes, next_idx, stop_tag) = parse_nodes(&tokens, 0, &[])?;
    if let Some(tag) = stop_tag {
        return Err(format!("Tag penutup template tidak terduga: '{}'", tag));
    }
    if next_idx != tokens.len() {
        return Err("Struktur tag template tidak seimbang".to_string());
    }
    let mut locals: Vec<HashMap<String, Value>> = Vec::new();
    let mut out = String::new();
    eval_nodes(&nodes, data, &mut locals, include_resolver, depth, &mut out)?;
    Ok(out)
}

fn tokenisasi_template(src: &str) -> Result<Vec<TplTok>, String> {
    let mut toks = Vec::new();
    let mut rest = src;

    while !rest.is_empty() {
        let next_pos = [
            rest.find("{#").map(|p| (p, 0u8)),
            rest.find("{{{").map(|p| (p, 1u8)),
            rest.find("{{").map(|p| (p, 2u8)),
            rest.find("{%").map(|p| (p, 3u8)),
        ]
        .into_iter()
        .flatten()
        .min_by_key(|&(pos, kind)| (pos, kind));

        let Some((pos, kind)) = next_pos else {
            toks.push(TplTok::RawText(rest.to_string()));
            break;
        };

        if pos > 0 {
            toks.push(TplTok::RawText(rest[..pos].to_string()));
        }

        match kind {
            0 => {
                let after = &rest[pos + 2..];
                let Some(end) = after.find("#}") else {
                    return Err("Tag komentar template '{#' tidak ditutup dengan '#}'".to_string());
                };
                rest = &after[end + 2..];
            }
            1 => {
                let after = &rest[pos + 3..];
                let Some(end) = after.find("}}}") else {
                    return Err(
                        "Tag ekspresi mentah template '{{{' tidak ditutup dengan '}}}'".to_string(),
                    );
                };
                toks.push(TplTok::ExprRaw(after[..end].trim().to_string()));
                rest = &after[end + 3..];
            }
            2 => {
                let after = &rest[pos + 2..];
                let Some(end) = after.find("}}") else {
                    return Err("Tag ekspresi template '{{' tidak ditutup dengan '}}'".to_string());
                };
                toks.push(TplTok::ExprEsc(after[..end].trim().to_string()));
                rest = &after[end + 2..];
            }
            3 => {
                let after = &rest[pos + 2..];
                let Some(end) = after.find("%}") else {
                    return Err("Tag logika template '{%' tidak ditutup dengan '%}'".to_string());
                };
                toks.push(TplTok::Tag(after[..end].trim().to_string()));
                rest = &after[end + 2..];
            }
            _ => unreachable!(),
        }
    }

    Ok(toks)
}

fn parse_nodes<'a>(
    tokens: &'a [TplTok],
    mut idx: usize,
    stop_keywords: &[&str],
) -> Result<(Vec<TplNode>, usize, Option<&'a str>), String> {
    let mut nodes = Vec::new();

    while idx < tokens.len() {
        match &tokens[idx] {
            TplTok::RawText(t) => {
                nodes.push(TplNode::Text(t.clone()));
                idx += 1;
            }
            TplTok::ExprEsc(e) => {
                nodes.push(TplNode::Expr {
                    expr: e.clone(),
                    escape: true,
                });
                idx += 1;
            }
            TplTok::ExprRaw(e) => {
                nodes.push(TplNode::Expr {
                    expr: e.clone(),
                    escape: false,
                });
                idx += 1;
            }
            TplTok::Tag(tag) => {
                let first = tag.split_whitespace().next().unwrap_or("");
                if stop_keywords.contains(&first) {
                    return Ok((nodes, idx, Some(tag.as_str())));
                }
                if first == "jika" {
                    let (node, next) = parse_if_node(tokens, idx)?;
                    nodes.push(node);
                    idx = next;
                } else if first == "untuk" {
                    let (node, next) = parse_for_node(tokens, idx)?;
                    nodes.push(node);
                    idx = next;
                } else if first == "sisip" {
                    let path_part = tag.strip_prefix("sisip").unwrap_or("").trim();
                    let unquoted = strip_quotes(path_part).ok_or_else(|| {
                        format!(
                            "Tag '{{% sisip ... %}}' harus diikuti path bertanda kutip, ditemukan: '{}'",
                            path_part
                        )
                    })?;
                    nodes.push(TplNode::Include(unquoted));
                    idx += 1;
                } else {
                    return Err(format!(
                        "Tag template tidak dikenal atau salah tempat: '{}'",
                        tag
                    ));
                }
            }
        }
    }

    Ok((nodes, idx, None))
}

fn parse_if_node(tokens: &[TplTok], idx: usize) -> Result<(TplNode, usize), String> {
    let TplTok::Tag(head) = &tokens[idx] else {
        unreachable!();
    };
    let cond = head.strip_prefix("jika").unwrap_or("").trim().to_string();
    if cond.is_empty() {
        return Err("Tag '{% jika ... %}' membutuhkan ekspresi kondisi".to_string());
    }

    let mut branches = Vec::new();
    let (body0, mut cur, mut stop) =
        parse_nodes(tokens, idx + 1, &["lainnya_jika", "lainnya", "akhir"])?;
    branches.push((cond, body0));

    while let Some(tag_str) = stop {
        let kw = tag_str.split_whitespace().next().unwrap_or("");
        if kw == "lainnya_jika" {
            let elif_cond = tag_str
                .strip_prefix("lainnya_jika")
                .unwrap_or("")
                .trim()
                .to_string();
            if elif_cond.is_empty() {
                return Err("Tag '{% lainnya_jika ... %}' membutuhkan kondisi".to_string());
            }
            let (b, nxt, st) = parse_nodes(tokens, cur + 1, &["lainnya_jika", "lainnya", "akhir"])?;
            branches.push((elif_cond, b));
            cur = nxt;
            stop = st;
        } else if kw == "lainnya" {
            let (else_b, nxt, st) = parse_nodes(tokens, cur + 1, &["akhir"])?;
            let Some(end_tag) = st else {
                return Err("Blok '{% jika %}' tidak ditutup dengan '{% akhir %}'".to_string());
            };
            if end_tag.split_whitespace().next().unwrap_or("") != "akhir" {
                return Err(
                    "Blok '{% lainnya %}' hanya boleh ditutup oleh '{% akhir %}'".to_string(),
                );
            }
            return Ok((
                TplNode::If {
                    branches,
                    else_body: Some(else_b),
                },
                nxt + 1,
            ));
        } else if kw == "akhir" {
            return Ok((
                TplNode::If {
                    branches,
                    else_body: None,
                },
                cur + 1,
            ));
        } else {
            return Err("Blok '{% jika %}' tidak ditutup dengan '{% akhir %}'".to_string());
        }
    }

    Err("Blok '{% jika %}' tidak ditutup dengan '{% akhir %}'".to_string())
}

fn parse_for_node(tokens: &[TplTok], idx: usize) -> Result<(TplNode, usize), String> {
    let TplTok::Tag(head) = &tokens[idx] else {
        unreachable!();
    };
    let rest = head.strip_prefix("untuk").unwrap_or("").trim();
    let Some((var_raw, iter_raw)) = rest.split_once(" dalam ") else {
        return Err(format!(
            "Sintaks tag '{{% untuk %}}' harus berbentuk '{{% untuk nama dalam daftar %}}', ditemukan: '{}'",
            head
        ));
    };
    let var = var_raw.trim().to_string();
    let iter_expr = iter_raw.trim().to_string();
    if var.is_empty() || iter_expr.is_empty() {
        return Err(
            "Nama variabel atau ekspresi pada '{% untuk %}' tidak boleh kosong".to_string(),
        );
    }

    let (body, cur, stop) = parse_nodes(tokens, idx + 1, &["akhir"])?;
    if stop.is_none() {
        return Err("Blok '{% untuk %}' tidak ditutup dengan '{% akhir %}'".to_string());
    }
    Ok((
        TplNode::For {
            var,
            iter_expr,
            body,
        },
        cur + 1,
    ))
}

#[expect(
    clippy::type_complexity,
    reason = "Pertahankan bentuk API dan representasi data yang ada."
)]
fn eval_nodes(
    nodes: &[TplNode],
    data: &Value,
    locals: &mut Vec<HashMap<String, Value>>,
    include_resolver: Option<&dyn Fn(&str) -> Result<String, String>>,
    depth: usize,
    out: &mut String,
) -> Result<(), String> {
    for node in nodes {
        match node {
            TplNode::Text(t) => out.push_str(t),
            TplNode::Expr { expr, escape } => {
                let val = eval_expr(expr, data, locals)?;
                let rendered = match val {
                    Value::Kosong => String::new(),
                    other => other.to_string(),
                };
                if *escape {
                    out.push_str(&escape_html(&rendered));
                } else {
                    out.push_str(&rendered);
                }
            }
            TplNode::If {
                branches,
                else_body,
            } => {
                let mut matched = false;
                for (cond, body) in branches {
                    let val = eval_expr(cond, data, locals)?;
                    if val.is_truthy() {
                        eval_nodes(body, data, locals, include_resolver, depth, out)?;
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    if let Some(body) = else_body {
                        eval_nodes(body, data, locals, include_resolver, depth, out)?;
                    }
                }
            }
            TplNode::For {
                var,
                iter_expr,
                body,
            } => {
                let col = eval_expr(iter_expr, data, locals)?;
                let items: Vec<Value> = match col {
                    Value::Daftar(d) => d.borrow().clone(),
                    Value::Kosong => Vec::new(),
                    other => {
                        return Err(format!(
                            "Ekspresi '{}' pada '{{% untuk %}}' harus berupa daftar, ditemukan '{}'",
                            iter_expr, other
                        ));
                    }
                };
                for (idx, item) in items.into_iter().enumerate() {
                    let mut scope = HashMap::new();
                    scope.insert(var.clone(), item);
                    scope.insert("indeks".to_string(), Value::Angka(idx as f64));
                    locals.push(scope);
                    let res = eval_nodes(body, data, locals, include_resolver, depth, out);
                    locals.pop();
                    res?;
                }
            }
            TplNode::Include(path) => {
                let resolver = include_resolver.ok_or_else(|| {
                    format!(
                        "Tag '{{% sisip \"{}\" %}}' membutuhkan konteks direktori berkas (render_berkas)",
                        path
                    )
                })?;
                let src = resolver(path)?;
                let rendered = render_template_str(&src, data, include_resolver, depth + 1)?;
                out.push_str(&rendered);
            }
        }
    }
    Ok(())
}

fn strip_quotes(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        Some(s[1..s.len() - 1].to_string())
    } else {
        None
    }
}

/// Evaluasi ekspresi template sederhana (`atau`, `dan`, `==`/`!=`/`<`/`<=`/`>`/`>=`, `bukan`, path + indeks).
fn eval_expr(raw: &str, data: &Value, locals: &[HashMap<String, Value>]) -> Result<Value, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("Ekspresi template tidak boleh kosong".to_string());
    }
    eval_atau(s, data, locals)
}

fn split_keyword_top<'a>(s: &'a str, kw: &str) -> Option<(&'a str, &'a str)> {
    let bytes = s.as_bytes();
    let kbytes = kw.as_bytes();
    let mut quote: Option<u8> = None;
    let mut depth = 0usize;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            _ if depth == 0 && bytes[i..].starts_with(kbytes) => {
                let left_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
                let after = i + kbytes.len();
                let right_ok = after == bytes.len() || bytes[after].is_ascii_whitespace();
                if left_ok && right_ok {
                    return Some((s[..i].trim(), s[after..].trim()));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn eval_atau(s: &str, data: &Value, locals: &[HashMap<String, Value>]) -> Result<Value, String> {
    if let Some((l, r)) = split_keyword_top(s, "atau") {
        let lv = eval_atau(l, data, locals)?;
        if lv.is_truthy() {
            return Ok(Value::Bolean(true));
        }
        let rv = eval_atau(r, data, locals)?;
        return Ok(Value::Bolean(rv.is_truthy()));
    }
    eval_dan(s, data, locals)
}

fn eval_dan(s: &str, data: &Value, locals: &[HashMap<String, Value>]) -> Result<Value, String> {
    if let Some((l, r)) = split_keyword_top(s, "dan") {
        let lv = eval_dan(l, data, locals)?;
        if !lv.is_truthy() {
            return Ok(Value::Bolean(false));
        }
        let rv = eval_dan(r, data, locals)?;
        return Ok(Value::Bolean(rv.is_truthy()));
    }
    eval_banding(s, data, locals)
}

fn split_op_top(s: &str) -> Option<(&str, &'static str, &str)> {
    let ops = ["==", "!=", "<=", ">=", "<", ">"];
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut depth = 0usize;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' | b'\'' => quote = Some(b),
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => {
                for &op in &ops {
                    if bytes[i..].starts_with(op.as_bytes()) {
                        return Some((s[..i].trim(), op, s[i + op.len()..].trim()));
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn eval_banding(s: &str, data: &Value, locals: &[HashMap<String, Value>]) -> Result<Value, String> {
    if let Some((l, op, r)) = split_op_top(s) {
        let lv = eval_unary(l, data, locals)?;
        let rv = eval_unary(r, data, locals)?;
        let res = match op {
            "==" => nilai_sama_tpl(&lv, &rv),
            "!=" => !nilai_sama_tpl(&lv, &rv),
            "<" | "<=" | ">" | ">=" => match (&lv, &rv) {
                (Value::Angka(a), Value::Angka(b)) => match op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    ">=" => a >= b,
                    _ => unreachable!(),
                },
                (Value::Teks(a), Value::Teks(b)) => match op {
                    "<" => a < b,
                    "<=" => a <= b,
                    ">" => a > b,
                    ">=" => a >= b,
                    _ => unreachable!(),
                },
                _ => {
                    return Err(format!(
                        "Operator '{}' tidak dapat membandingkan '{}' dan '{}'",
                        op, lv, rv
                    ));
                }
            },
            _ => unreachable!(),
        };
        return Ok(Value::Bolean(res));
    }
    eval_unary(s, data, locals)
}

fn eval_unary(s: &str, data: &Value, locals: &[HashMap<String, Value>]) -> Result<Value, String> {
    let trimmed = s.trim();
    if let Some(rest) = trimmed.strip_prefix("bukan") {
        if rest.starts_with(|c: char| c.is_whitespace() || c == '(') {
            let v = eval_unary(rest.trim(), data, locals)?;
            return Ok(Value::Bolean(!v.is_truthy()));
        }
    }
    eval_atom_dan_akses(trimmed, data, locals)
}

fn eval_atom_dan_akses(
    s: &str,
    data: &Value,
    locals: &[HashMap<String, Value>],
) -> Result<Value, String> {
    if s.starts_with('(') && s.ends_with(')') {
        return eval_expr(&s[1..s.len() - 1], data, locals);
    }
    if let Some(txt) = strip_quotes(s) {
        return Ok(Value::Teks(txt));
    }
    match s {
        "benar" => return Ok(Value::Bolean(true)),
        "salah" => return Ok(Value::Bolean(false)),
        "kosong" => return Ok(Value::Kosong),
        _ => {}
    }
    if let Ok(n) = s.parse::<f64>() {
        return Ok(Value::Angka(n));
    }

    // Parse path bertitik atau pengindeksan `[...]`: e.g. `pengguna.alamat.kota` atau `daftar[0].nama`
    let mut chars = s.chars().peekable();
    let mut head = String::new();
    while let Some(&ch) = chars.peek() {
        if ch == '.' || ch == '[' {
            break;
        }
        head.push(ch);
        chars.next();
    }
    let mut cur = lookup_root(head.trim(), data, locals);

    while let Some(&ch) = chars.peek() {
        if ch == '.' {
            chars.next();
            let mut key = String::new();
            while let Some(&kch) = chars.peek() {
                if kch == '.' || kch == '[' {
                    break;
                }
                key.push(kch);
                chars.next();
            }
            cur = get_member_or_len(&cur, key.trim());
        } else if ch == '[' {
            chars.next();
            let mut inside = String::new();
            let mut quote: Option<char> = None;
            let mut closed = false;
            for ich in chars.by_ref() {
                if let Some(q) = quote {
                    if ich == q {
                        quote = None;
                    }
                    inside.push(ich);
                } else if ich == '"' || ich == '\'' {
                    quote = Some(ich);
                    inside.push(ich);
                } else if ich == ']' {
                    closed = true;
                    break;
                } else {
                    inside.push(ich);
                }
            }
            if !closed {
                return Err(format!("Kurung indeks '[' tidak ditutup pada '{}'", s));
            }
            let idx_val = eval_expr(inside.trim(), data, locals)?;
            cur = get_index_tpl(&cur, &idx_val);
        }
    }

    Ok(cur)
}

fn lookup_root(name: &str, data: &Value, locals: &[HashMap<String, Value>]) -> Value {
    if name.is_empty() {
        return Value::Kosong;
    }
    for scope in locals.iter().rev() {
        if let Some(v) = scope.get(name) {
            return v.clone();
        }
    }
    if let Value::Kamus(k) = data {
        return k.borrow().get(name).cloned().unwrap_or(Value::Kosong);
    }
    Value::Kosong
}

fn get_member_or_len(target: &Value, key: &str) -> Value {
    match target {
        Value::Kamus(k) => {
            if let Some(v) = k.borrow().get(key) {
                return v.clone();
            }
            if key == "panjang" {
                Value::Angka(k.borrow().len() as f64)
            } else {
                Value::Kosong
            }
        }
        Value::Daftar(d) if key == "panjang" => Value::Angka(d.borrow().len() as f64),
        Value::Teks(t) if key == "panjang" => Value::Angka(t.chars().count() as f64),
        _ => Value::Kosong,
    }
}

fn get_index_tpl(target: &Value, idx: &Value) -> Value {
    match (target, idx) {
        (Value::Kamus(k), Value::Teks(key)) => {
            k.borrow().get(key).cloned().unwrap_or(Value::Kosong)
        }
        (Value::Daftar(d), Value::Angka(n)) => {
            let list = d.borrow();
            let i = *n as isize;
            let len = list.len() as isize;
            let actual = if i < 0 { len + i } else { i };
            if actual >= 0 && actual < len {
                list[actual as usize].clone()
            } else {
                Value::Kosong
            }
        }
        _ => Value::Kosong,
    }
}

fn nilai_sama_tpl(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Angka(x), Value::Angka(y)) => (x - y).abs() < f64::EPSILON,
        (Value::Teks(x), Value::Teks(y)) => x == y,
        (Value::Bolean(x), Value::Bolean(y)) => x == y,
        (Value::Kosong, Value::Kosong) => true,
        _ => false,
    }
}
