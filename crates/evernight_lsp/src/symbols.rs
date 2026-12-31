use evernight_core::ast::{Pattern, Statement};
use evernight_core::{Lexer, Parser};
use serde_json::{json, Value};

fn kumpul_nama_pattern(pat: &Pattern, keluar: &mut Vec<String>) {
    match pat {
        Pattern::Ident(n) => keluar.push(n.clone()),
        Pattern::Wildcard => {}
        Pattern::Daftar { items, rest, .. } => {
            for item in items {
                kumpul_nama_pattern(&item.pattern, keluar);
            }
            if let Some(n) = rest {
                keluar.push(n.clone());
            }
        }
        Pattern::Kamus { entries, rest, .. } => {
            for entry in entries {
                kumpul_nama_pattern(&entry.binding, keluar);
            }
            if let Some(n) = rest {
                keluar.push(n.clone());
            }
        }
    }
}

pub fn goto_definition(text: &str, line: usize, col: usize, file_uri: &str) -> Option<Value> {
    let current_line = text.lines().nth(line)?;
    let safe_col = crate::byte_col(current_line, col);

    let before = &current_line[..safe_col];
    let after = &current_line[safe_col..];
    let word_start = before
        .char_indices()
        .rfind(|(_, c)| !c.is_alphanumeric() && *c != '_')
        .map_or(0, |(i, c)| i + c.len_utf8());
    let word_end = after
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .unwrap_or(after.len());
    let word = &current_line[word_start..safe_col + word_end];

    if word.is_empty() {
        return None;
    }

    let tokens = Lexer::new(text).scan_tokens().ok()?;
    let ast = Parser::new(tokens).parse().ok()?;

    for stmt in &ast {
        match stmt {
            Statement::FuncDecl {
                name,
                line: def_line,
                ..
            } if name == word => {
                let pos_line = (*def_line).max(1) as u32 - 1;
                return Some(json!({
                    "uri": file_uri,
                    "range": {
                        "start": { "line": pos_line, "character": 0 },
                        "end": { "line": pos_line, "character": 0 }
                    }
                }));
            }
            Statement::VarDecl {
                name,
                line: def_line,
                ..
            } if name == word => {
                let pos_line = (*def_line).max(1) as u32 - 1;
                return Some(json!({
                    "uri": file_uri,
                    "range": {
                        "start": { "line": pos_line, "character": 0 },
                        "end": { "line": pos_line, "character": 0 }
                    }
                }));
            }
            Statement::DestructureDecl {
                pattern,
                line: def_line,
                ..
            } => {
                let mut nama = Vec::new();
                kumpul_nama_pattern(pattern, &mut nama);
                if nama.iter().any(|n| n == word) {
                    let pos_line = (*def_line).max(1) as u32 - 1;
                    return Some(json!({
                        "uri": file_uri,
                        "range": {
                            "start": { "line": pos_line, "character": 0 },
                            "end": { "line": pos_line, "character": 0 }
                        }
                    }));
                }
            }
            _ => {}
        }
    }

    None
}

pub fn document_symbols(text: &str) -> Vec<Value> {
    let tokens = match Lexer::new(text).scan_tokens() {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };
    let ast = match Parser::new(tokens).parse() {
        Ok(a) => a,
        Err(_) => return Vec::new(),
    };

    let mut symbols = Vec::new();
    for stmt in &ast {
        match stmt {
            Statement::FuncDecl {
                name, line, params, ..
            } => {
                let start = (*line).max(1) as u32 - 1;
                let param_names: Vec<String> = params
                    .iter()
                    .map(|p| {
                        if p.is_variadic {
                            format!("...{}", p.name)
                        } else if p.default.is_some() {
                            format!("{} = ...", p.name)
                        } else {
                            p.name.clone()
                        }
                    })
                    .collect();
                let detail = format!("fungsi({})", param_names.join(", "));
                symbols.push(json!({
                    "name": name,
                    "detail": detail,
                    "kind": 12,
                    "range": {
                        "start": { "line": start, "character": 0 },
                        "end": { "line": start, "character": 50 }
                    },
                    "selectionRange": {
                        "start": { "line": start, "character": 0 },
                        "end": { "line": start, "character": name.len() }
                    }
                }));
            }
            Statement::VarDecl {
                name,
                line,
                is_const,
                ..
            } => {
                let start = (*line).max(1) as u32 - 1;
                let (detail, kind) = if *is_const {
                    ("konstanta", 14)
                } else {
                    ("variabel", 13)
                };
                symbols.push(json!({
                    "name": name,
                    "detail": detail,
                    "kind": kind,
                    "range": {
                        "start": { "line": start, "character": 0 },
                        "end": { "line": start, "character": 50 }
                    },
                    "selectionRange": {
                        "start": { "line": start, "character": 0 },
                        "end": { "line": start, "character": name.len() }
                    }
                }));
            }
            Statement::DestructureDecl {
                pattern,
                line,
                is_const,
                ..
            } => {
                let start = (*line).max(1) as u32 - 1;
                let (detail, kind) = if *is_const {
                    ("konstanta", 14)
                } else {
                    ("variabel", 13)
                };
                let mut nama = Vec::new();
                kumpul_nama_pattern(pattern, &mut nama);
                for n in nama {
                    symbols.push(json!({
                        "name": n,
                        "detail": detail,
                        "kind": kind,
                        "range": {
                            "start": { "line": start, "character": 0 },
                            "end": { "line": start, "character": 50 }
                        },
                        "selectionRange": {
                            "start": { "line": start, "character": 0 },
                            "end": { "line": start, "character": n.len() }
                        }
                    }));
                }
            }
            _ => {}
        }
    }

    symbols
}
