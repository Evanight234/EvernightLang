use evernight_core::{Lexer, Parser};
use serde_json::{json, Value};

pub fn diagnose(text: &str) -> Vec<Value> {
    let mut diagnostics = Vec::new();

    let tokens = match Lexer::new(text).scan_tokens() {
        Ok(t) => t,
        Err(e) => {
            diagnostics.push(make_diagnostic(&e, text));
            return diagnostics;
        }
    };

    match Parser::new(tokens).parse() {
        Ok(_) => {}
        Err(e) => {
            diagnostics.push(make_diagnostic(&e, text));
        }
    }

    diagnostics
}

fn make_diagnostic(err: &evernight_core::errors::EvernightError, text: &str) -> Value {
    let severity = match err.level {
        evernight_core::errors::ErrorLevel::Bahaya => 1,
        evernight_core::errors::ErrorLevel::Peringatan => 2,
    };

    let start_line = (err.line.max(1) - 1) as u32;
    let line = text.lines().nth(start_line as usize).unwrap_or("");
    let index = err.column.saturating_sub(1);
    let start_col: usize = line.chars().take(index).map(char::len_utf16).sum();
    let width = line.chars().nth(index).map_or(0, char::len_utf16);

    json!({
        "range": {
            "start": { "line": start_line, "character": start_col },
            "end": { "line": start_line, "character": start_col + width }
        },
        "severity": severity,
        "code": err.code,
        "source": "evernight",
        "message": err.message
    })
}
