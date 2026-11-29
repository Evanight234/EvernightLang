use crate::runtime::{rakit_runtime, RuntimeOptions};
use evernight_core::ast::*;
use evernight_core::errors::EvernightError;
use evernight_core::{Lexer, Parser};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

/// Daftar modul pustaka standar yang tersedia di lingkungan browser/frontend JS.
pub fn is_builtin_frontend_module(name: &str) -> bool {
    matches!(
        name,
        "dom"
            | "gaya"
            | "kanvas"
            | "animasi"
            | "json"
            | "matematika"
            | "string"
            | "daftar"
            | "kamus"
            | "utilitas"
            | "konsol"
            | "sistem"
    )
}

pub fn is_global_builtin(name: &str) -> bool {
    matches!(
        name,
        "cetak"
            | "baca"
            | "baca_angka"
            | "bersihkan"
            | "argumen"
            | "panjang"
            | "pi"
            | "e"
            | "besar"
            | "kecil"
            | "bersih"
            | "potong"
            | "pecah"
            | "gabung"
            | "ganti"
            | "mengandung"
            | "mulai_dengan"
            | "akhir_dengan"
            | "ulang_teks"
            | "format"
            | "akar"
            | "pangkat"
            | "bulat_bawah"
            | "bulat_atas"
            | "pembulatan"
            | "bundar"
            | "mutlak"
            | "abs"
            | "acak_antara"
            | "log"
            | "faktorial"
            | "min"
            | "max"
            | "sin"
            | "cos"
            | "tan"
            | "tambah"
            | "sisip"
            | "hapus"
            | "urutkan"
            | "balik"
            | "unik"
            | "jumlah"
            | "rata_rata"
            | "gabung_larik"
            | "iris"
            | "cari"
            | "ada"
            | "peta"
            | "saring"
            | "lipat"
            | "setiap"
            | "kunci"
            | "nilai"
            | "pasangan"
            | "ada_kunci"
            | "hapus_kunci"
            | "dapatkan"
            | "setel"
            | "gabung_objek"
            | "waktu_sekarang"
            | "tanggal_sekarang"
            | "format_tanggal"
            | "tunda"
            | "selisih_waktu"
            | "adalah_angka"
            | "adalah_teks"
            | "adalah_daftar"
            | "adalah_kamus"
            | "ke_boolean"
            | "e_boolean"
            | "bolean"
            | "ke_larik"
            | "salin"
            | "angka"
            | "teks"
            | "daftar"
            | "kamus"
    )
}

#[derive(Debug, Clone)]
pub struct TranspileOptions {
    pub sertakan_runtime: bool,
    pub bungkus_iife: bool,
    pub komentar_baris: bool,
    pub mode_modul: bool,
    pub sertakan_runtime_penuh: bool,
    /// Pemetaan opsional path impor mentah → ID kanonik untuk bundler lintas berkas.
    pub peta_impor: HashMap<String, String>,
}

impl Default for TranspileOptions {
    fn default() -> Self {
        Self {
            sertakan_runtime: true,
            bungkus_iife: true,
            komentar_baris: false,
            mode_modul: false,
            sertakan_runtime_penuh: false,
            peta_impor: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TranspileOutput {
    pub js: String,
    pub modul_terpakai: BTreeSet<String>,
    pub impor_relatif: Vec<String>,
}

/// Transpilasi sumber `.eve` menjadi JavaScript ES2022 siap eksekusi.
pub fn transpile_source(
    sumber: &str,
    opts: &TranspileOptions,
) -> Result<TranspileOutput, EvernightError> {
    let mut lexer = Lexer::new(sumber);
    let tokens = lexer.scan_tokens()?;
    let mut parser = Parser::new(tokens);
    let ast = parser.parse()?;
    transpile_ast(&ast, opts)
}

/// Transpilasi AST Evernight menjadi JavaScript ES2022.
pub fn transpile_ast(
    stmts: &[Statement],
    opts: &TranspileOptions,
) -> Result<TranspileOutput, EvernightError> {
    let mut gen = JsGen::new(opts);
    gen.emit_program(stmts)?;

    let body = gen.out;
    let mut final_js = String::new();
    if opts.sertakan_runtime {
        let rt_opts = if opts.sertakan_runtime_penuh {
            RuntimeOptions::semua()
        } else {
            RuntimeOptions::from_used_modules(&gen.used_modules)
        };
        final_js.push_str(&rakit_runtime(&rt_opts));
        final_js.push('\n');
    }

    if opts.bungkus_iife && !opts.mode_modul {
        final_js.push_str("(function () {\n\"use strict\";\n");
        final_js.push_str(&body);
        final_js.push_str("})();\n");
    } else {
        final_js.push_str(&body);
    }

    Ok(TranspileOutput {
        js: final_js,
        modul_terpakai: gen.used_modules,
        impor_relatif: gen.impor_relatif,
    })
}

fn is_js_reserved(s: &str) -> bool {
    matches!(
        s,
        "abstract"
            | "arguments"
            | "async"
            | "await"
            | "boolean"
            | "break"
            | "byte"
            | "case"
            | "catch"
            | "char"
            | "class"
            | "const"
            | "continue"
            | "debugger"
            | "default"
            | "delete"
            | "do"
            | "double"
            | "else"
            | "enum"
            | "eval"
            | "export"
            | "extends"
            | "false"
            | "final"
            | "finally"
            | "float"
            | "for"
            | "function"
            | "globalThis"
            | "goto"
            | "if"
            | "implements"
            | "import"
            | "in"
            | "Infinity"
            | "instanceof"
            | "int"
            | "interface"
            | "let"
            | "long"
            | "NaN"
            | "native"
            | "new"
            | "null"
            | "of"
            | "package"
            | "private"
            | "protected"
            | "public"
            | "return"
            | "short"
            | "static"
            | "super"
            | "switch"
            | "synchronized"
            | "this"
            | "throw"
            | "throws"
            | "transient"
            | "true"
            | "try"
            | "typeof"
            | "undefined"
            | "var"
            | "void"
            | "volatile"
            | "while"
            | "with"
            | "yield"
            | "document"
            | "window"
    )
}

pub fn safe_ident(name: &str) -> String {
    if name.starts_with("__ev") || is_js_reserved(name) {
        format!("__ev_id_{}", name)
    } else {
        name.to_string()
    }
}

pub fn js_string_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            '<' => out.push_str("\\x3c"), // cegah `</script` menutup tag HTML secara prematur
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Debug, Clone, Copy)]
struct VarInfo {
    is_const: bool,
}

struct JsGen<'a> {
    opts: &'a TranspileOptions,
    out: String,
    indent: usize,
    tmp_seq: usize,
    scopes: Vec<HashMap<String, VarInfo>>,
    root_forward_vars: HashMap<String, bool>,
    used_modules: BTreeSet<String>,
    impor_relatif: Vec<String>,
    root_exports: Vec<String>,
}

impl<'a> JsGen<'a> {
    fn new(opts: &'a TranspileOptions) -> Self {
        Self {
            opts,
            out: String::new(),
            indent: 0,
            tmp_seq: 0,
            scopes: vec![HashMap::new()],
            root_forward_vars: HashMap::new(),
            used_modules: BTreeSet::new(),
            impor_relatif: Vec::new(),
            root_exports: Vec::new(),
        }
    }

    fn next_tmp(&mut self, prefix: &str) -> String {
        self.tmp_seq += 1;
        format!("__ev_{}_{}", prefix, self.tmp_seq)
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn push_indent(&mut self) {
        for _ in 0..self.indent {
            self.out.push_str("  ");
        }
    }

    fn writeln_indented(&mut self, s: &str) {
        self.push_indent();
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn find_var(&self, name: &str) -> Option<VarInfo> {
        for scope in self.scopes.iter().rev() {
            if let Some(info) = scope.get(name) {
                return Some(*info);
            }
        }
        None
    }

    fn record_root_export(&mut self, name: &str) {
        if self.scopes.len() == 1 && !self.root_exports.iter().any(|x| x == name) {
            self.root_exports.push(name.to_string());
        }
    }

    fn declare_var(
        &mut self,
        name: &str,
        is_const: bool,
        line: usize,
    ) -> Result<bool, EvernightError> {
        // Mengembalikan `true` jika perlu deklarasi JS baru (`let`/`const`),
        // `false` jika variabel non-tetap sudah pernah dideklarasikan di blok ini.
        if let Some(prev) = self.scopes.last().and_then(|s| s.get(name)).copied() {
            if prev.is_const {
                return Err(EvernightError::bahaya(
                    "VARIABLE",
                    line,
                    0,
                    format!(
                        "Tidak dapat mendeklarasikan ulang konstanta 'tetap' '{}'!",
                        name
                    ),
                ));
            }
            if is_const {
                // Tandai logis sebagai `tetap` mulai titik ini walaupun binding JS sudah `let`.
                if let Some(top) = self.scopes.last_mut() {
                    if let Some(v) = top.get_mut(name) {
                        v.is_const = true;
                    }
                }
            }
            return Ok(false);
        }

        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_string(), VarInfo { is_const });
        self.record_root_export(name);
        Ok(true)
    }

    fn find_var_effective(&self, name: &str) -> Option<VarInfo> {
        if let Some(v) = self.find_var(name) {
            return Some(v);
        }
        if self.scopes.len() > 1 {
            if let Some(&is_c) = self.root_forward_vars.get(name) {
                return Some(VarInfo { is_const: is_c });
            }
        }
        None
    }

    fn collect_root_forward_vars(&mut self, stmts: &[Statement]) {
        for s in stmts {
            match s {
                Statement::VarDecl { name, is_const, .. } => {
                    self.root_forward_vars
                        .entry(name.clone())
                        .or_insert(*is_const);
                }
                Statement::DestructureDecl {
                    pattern, is_const, ..
                } => {
                    collect_pattern_names(pattern, *is_const, &mut self.root_forward_vars);
                }
                Statement::ImportStatement {
                    module,
                    alias,
                    items,
                    ..
                } => {
                    if let Some(list) = items {
                        for it in list {
                            let b = it.alias.clone().unwrap_or_else(|| it.name.clone());
                            self.root_forward_vars.entry(b).or_insert(false);
                        }
                    } else {
                        let stem = module
                            .rsplit(['/', '\\'])
                            .next()
                            .unwrap_or(module)
                            .trim_end_matches(".eve");
                        let b = alias.clone().unwrap_or_else(|| stem.to_string());
                        self.root_forward_vars.entry(b).or_insert(false);
                    }
                }
                _ => {}
            }
        }
    }

    fn predeclare_functions(&mut self, stmts: &[Statement]) {
        for s in stmts {
            if let Statement::FuncDecl { name, .. } = s {
                if let Some(top) = self.scopes.last_mut() {
                    top.entry(name.clone())
                        .or_insert(VarInfo { is_const: false });
                }
                self.record_root_export(name);
            }
        }
    }

    fn emit_program(&mut self, stmts: &[Statement]) -> Result<(), EvernightError> {
        self.collect_root_forward_vars(stmts);
        self.predeclare_functions(stmts);
        for s in stmts {
            self.emit_stmt(s)?;
        }
        if self.opts.mode_modul {
            let entries: Vec<String> = self
                .root_exports
                .iter()
                .map(|n| format!("{}: {}", js_string_literal(n), safe_ident(n)))
                .collect();
            self.writeln_indented(&format!("return {{ {} }};", entries.join(", ")));
        }
        Ok(())
    }

    fn emit_block_contents(
        &mut self,
        stmts: &[Statement],
        new_scope: bool,
    ) -> Result<(), EvernightError> {
        if new_scope {
            self.push_scope();
        }
        self.predeclare_functions(stmts);
        for s in stmts {
            self.emit_stmt(s)?;
        }
        if new_scope {
            self.pop_scope();
        }
        Ok(())
    }

    fn emit_stmt(&mut self, stmt: &Statement) -> Result<(), EvernightError> {
        match stmt {
            Statement::VarDecl {
                name,
                init,
                is_const,
                line,
            } => {
                if self.opts.komentar_baris {
                    self.writeln_indented(&format!("/* baris {} */", line));
                }
                let val_js = match init {
                    Some(e) => self.emit_expr(e)?,
                    None => "null".to_string(),
                };
                let need_decl = self.declare_var(name, *is_const, *line)?;
                let ident = safe_ident(name);
                if need_decl {
                    let kw = if *is_const { "const" } else { "let" };
                    self.writeln_indented(&format!("{} {} = {};", kw, ident, val_js));
                } else {
                    self.writeln_indented(&format!("{} = {};", ident, val_js));
                }
            }
            Statement::DestructureDecl {
                pattern,
                init,
                is_const,
                line,
            } => {
                let rhs = self.emit_expr(init)?;
                self.emit_pattern_bind(pattern, &rhs, *is_const, true, *line)?;
            }
            Statement::FuncDecl {
                name,
                params,
                body,
                line,
            } => {
                let ident = safe_ident(name);
                self.push_scope();
                let param_js = self.format_params(params)?;
                if self.opts.komentar_baris {
                    self.writeln_indented(&format!("/* fungsi baris {} */", line));
                }
                self.writeln_indented(&format!("function {}({}) {{", ident, param_js));
                self.indent += 1;
                self.emit_block_contents(&body.statements, false)?;
                self.pop_scope();
                self.writeln_indented("return null;");
                self.indent -= 1;
                self.writeln_indented("}");
                self.writeln_indented(&format!(
                    "{}.__evName = {};",
                    ident,
                    js_string_literal(name)
                ));
            }
            Statement::IfStatement {
                condition,
                then_branch,
                elif_branches,
                else_branch,
                ..
            } => {
                let cond_js = self.emit_expr(condition)?;
                self.writeln_indented(&format!("if (__ev.truthy({})) {{", cond_js));
                self.indent += 1;
                self.emit_block_contents(&then_branch.statements, true)?;
                self.indent -= 1;
                for (ec, eb) in elif_branches {
                    let ec_js = self.emit_expr(ec)?;
                    self.writeln_indented(&format!("}} else if (__ev.truthy({})) {{", ec_js));
                    self.indent += 1;
                    self.emit_block_contents(&eb.statements, true)?;
                    self.indent -= 1;
                }
                if let Some(else_b) = else_branch {
                    self.writeln_indented("} else {");
                    self.indent += 1;
                    self.emit_block_contents(&else_b.statements, true)?;
                    self.indent -= 1;
                }
                self.writeln_indented("}");
            }
            Statement::MatchStatement {
                expr,
                cases,
                wildcard,
                default,
                ..
            } => {
                let subj_js = self.emit_expr(expr)?;
                let subj_tmp = self.next_tmp("cocok");
                self.writeln_indented(&format!("const {} = {};", subj_tmp, subj_js));
                if cases.is_empty() {
                    if let Some(fb) = wildcard.as_ref().or(default.as_ref()) {
                        self.writeln_indented("{");
                        self.indent += 1;
                        self.emit_block_contents(&fb.statements, true)?;
                        self.indent -= 1;
                        self.writeln_indented("}");
                    }
                } else {
                    for (idx, (case_expr, case_blk)) in cases.iter().enumerate() {
                        let c_js = self.emit_expr(case_expr)?;
                        let kw = if idx == 0 { "if" } else { "} else if" };
                        self.writeln_indented(&format!(
                            "{} (__ev.eq({}, {})) {{",
                            kw, subj_tmp, c_js
                        ));
                        self.indent += 1;
                        self.emit_block_contents(&case_blk.statements, true)?;
                        self.indent -= 1;
                    }
                    if let Some(fb) = wildcard.as_ref().or(default.as_ref()) {
                        self.writeln_indented("} else {");
                        self.indent += 1;
                        self.emit_block_contents(&fb.statements, true)?;
                        self.indent -= 1;
                    }
                    self.writeln_indented("}");
                }
            }
            Statement::WhileStatement {
                condition, body, ..
            } => {
                let cond_js = self.emit_expr(condition)?;
                self.writeln_indented(&format!("while (__ev.truthy({})) {{", cond_js));
                self.indent += 1;
                self.emit_block_contents(&body.statements, true)?;
                self.indent -= 1;
                self.writeln_indented("}");
            }
            Statement::ForStatement {
                binding,
                iter,
                body,
                line,
            } => {
                let iter_var = self.next_tmp("item");
                let iter_expr = match iter {
                    ForIter::Range { start, end } => {
                        let s_js = self.emit_expr(start)?;
                        let e_js = self.emit_expr(end)?;
                        format!("__ev.iterRange({}, {}, {})", s_js, e_js, line)
                    }
                    ForIter::Collection(coll) => {
                        let c_js = self.emit_expr(coll)?;
                        format!("__ev.iterColl({}, {})", c_js, line)
                    }
                };
                self.writeln_indented(&format!("for (const {} of {}) {{", iter_var, iter_expr));
                self.indent += 1;
                self.push_scope();
                self.emit_pattern_bind(binding, &iter_var, false, true, *line)?;
                self.emit_block_contents(&body.statements, false)?;
                self.pop_scope();
                self.indent -= 1;
                self.writeln_indented("}");
            }
            Statement::ReturnStatement { value, .. } => {
                let v_js = match value {
                    Some(e) => self.emit_expr(e)?,
                    None => "null".to_string(),
                };
                self.writeln_indented(&format!("return {};", v_js));
            }
            Statement::BreakStatement { .. } => {
                self.writeln_indented("break;");
            }
            Statement::ContinueStatement { .. } => {
                self.writeln_indented("continue;");
            }
            Statement::HapusStatement { target, line } => match target {
                Expr::Index {
                    target: t,
                    index: i,
                    ..
                } => {
                    let t_js = self.emit_expr(t)?;
                    let i_js = self.emit_expr(i)?;
                    self.writeln_indented(&format!("__ev.delIdx({}, {}, {});", t_js, i_js, line));
                }
                Expr::Property {
                    target: t, name, ..
                } => {
                    let t_js = self.emit_expr(t)?;
                    self.writeln_indented(&format!(
                        "__ev.delKey({}, {}, {});",
                        t_js,
                        js_string_literal(name),
                        line
                    ));
                }
                _ => {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        *line,
                        0,
                        "Statement 'hapus' hanya untuk elemen daftar atau kunci kamus",
                    ));
                }
            },
            Statement::TryCatchStatement {
                try_block,
                catch_var,
                catch_block,
                finally_block,
                line,
            } => {
                let err_tmp = self.next_tmp("err");
                self.writeln_indented("try {");
                self.indent += 1;
                self.emit_block_contents(&try_block.statements, true)?;
                self.indent -= 1;
                self.writeln_indented(&format!("}} catch ({}) {{", err_tmp));
                self.indent += 1;
                self.push_scope();
                let need_decl = self.declare_var(catch_var, false, *line)?;
                let c_ident = safe_ident(catch_var);
                if need_decl {
                    self.writeln_indented(&format!(
                        "let {} = __ev.catchMsg({});",
                        c_ident, err_tmp
                    ));
                } else {
                    self.writeln_indented(&format!("{} = __ev.catchMsg({});", c_ident, err_tmp));
                }
                self.emit_block_contents(&catch_block.statements, false)?;
                self.pop_scope();
                self.indent -= 1;
                if let Some(fin) = finally_block {
                    self.writeln_indented("} finally {");
                    self.indent += 1;
                    self.emit_block_contents(&fin.statements, true)?;
                    self.indent -= 1;
                }
                self.writeln_indented("}");
            }
            Statement::ThrowStatement { expr, line } => {
                let v_js = self.emit_expr(expr)?;
                self.writeln_indented(&format!(
                    "throw __ev.err(\"RUNTIME\", __ev.toStr({}), {});",
                    v_js, line
                ));
            }
            Statement::AssertStatement {
                condition,
                message,
                line,
            } => {
                let c_js = self.emit_expr(condition)?;
                let m_js = match message {
                    Some(m) => self.emit_expr(m)?,
                    None => "null".to_string(),
                };
                self.writeln_indented(&format!("__ev.assert({}, {}, {});", c_js, m_js, line));
            }
            Statement::ImportStatement {
                module,
                alias,
                items,
                line,
            } => {
                self.emit_import(module, alias.as_deref(), items.as_deref(), *line)?;
            }
            Statement::ExprStatement { expr, .. } => {
                let e_js = self.emit_expr(expr)?;
                self.writeln_indented(&format!("{};", e_js));
            }
            Statement::Block(b) => {
                self.writeln_indented("{");
                self.indent += 1;
                self.emit_block_contents(&b.statements, true)?;
                self.indent -= 1;
                self.writeln_indented("}");
            }
        }
        Ok(())
    }

    fn emit_import(
        &mut self,
        module: &str,
        alias: Option<&str>,
        items: Option<&[ImportItem]>,
        line: usize,
    ) -> Result<(), EvernightError> {
        if module == "web" {
            return Err(EvernightError::bahaya(
                "FILE",
                line,
                0,
                "Modul server 'web' hanya berjalan di backend Rust; gunakan 'dom', 'gaya', 'kanvas', atau 'animasi' di frontend browser",
            ));
        }
        let mod_expr = if is_builtin_frontend_module(module) {
            self.used_modules.insert(module.to_string());
            format!("__ev.mod({}, {})", js_string_literal(module), line)
        } else {
            self.impor_relatif.push(module.to_string());
            let resolved_id = self
                .opts
                .peta_impor
                .get(module)
                .map(|s| s.as_str())
                .unwrap_or(module);
            format!("__ev_req({})", js_string_literal(resolved_id))
        };

        if let Some(select_items) = items {
            let mod_tmp = self.next_tmp("imp");
            self.writeln_indented(&format!("const {} = {};", mod_tmp, mod_expr));
            for item in select_items {
                let bind = item.alias.as_deref().unwrap_or(&item.name);
                let need_decl = self.declare_var(bind, false, line)?;
                let ident = safe_ident(bind);
                let rhs = format!(
                    "__ev.pick({}, {}, {}, {})",
                    mod_tmp,
                    js_string_literal(&item.name),
                    js_string_literal(module),
                    line
                );
                if need_decl {
                    self.writeln_indented(&format!("let {} = {};", ident, rhs));
                } else {
                    self.writeln_indented(&format!("{} = {};", ident, rhs));
                }
            }
        } else {
            let default_stem = module
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(module)
                .trim_end_matches(".eve");
            let bind = alias.unwrap_or(default_stem);
            let need_decl = self.declare_var(bind, false, line)?;
            let ident = safe_ident(bind);
            if need_decl {
                self.writeln_indented(&format!("let {} = {};", ident, mod_expr));
            } else {
                self.writeln_indented(&format!("{} = {};", ident, mod_expr));
            }
        }
        Ok(())
    }

    fn emit_pattern_bind(
        &mut self,
        pattern: &Pattern,
        val_js: &str,
        is_const: bool,
        allow_reuse_nonconst: bool,
        line: usize,
    ) -> Result<(), EvernightError> {
        match pattern {
            Pattern::Ident(name) => {
                let need_decl = self.declare_var(name, is_const, line)?;
                let ident = safe_ident(name);
                if need_decl {
                    let kw = if is_const { "const" } else { "let" };
                    self.writeln_indented(&format!("{} {} = {};", kw, ident, val_js));
                } else if allow_reuse_nonconst {
                    self.writeln_indented(&format!("{} = {};", ident, val_js));
                }
            }
            Pattern::Wildcard => {
                let _ = self.next_tmp("ign");
                self.writeln_indented(&format!("{};", val_js));
            }
            Pattern::Daftar { items, rest, .. } => {
                let min_needed = items.iter().filter(|it| it.default.is_none()).count();
                let exact_check = !items.is_empty() && items.last().unwrap().default.is_none();
                let arr_tmp = self.next_tmp("dl");
                self.writeln_indented(&format!(
                    "const {} = __ev.destrDaftar({}, {}, {}, {});",
                    arr_tmp, val_js, min_needed, exact_check, line
                ));
                for (idx, item) in items.iter().enumerate() {
                    let elem_tmp = self.next_tmp("de");
                    if let Some(def_expr) = &item.default {
                        let def_js = self.emit_expr(def_expr)?;
                        self.writeln_indented(&format!(
                            "const {} = {} < {}.length ? {}[{}] : ({});",
                            elem_tmp, idx, arr_tmp, arr_tmp, idx, def_js
                        ));
                    } else {
                        self.writeln_indented(&format!(
                            "if ({} >= {}.length) throw __ev.err(\"INDEX\", \"Indeks destructuring {} di luar batas daftar\", {});",
                            idx, arr_tmp, idx, line
                        ));
                        self.writeln_indented(&format!(
                            "const {} = {}[{}];",
                            elem_tmp, arr_tmp, idx
                        ));
                    }
                    self.emit_pattern_bind(
                        &item.pattern,
                        &elem_tmp,
                        is_const,
                        allow_reuse_nonconst,
                        line,
                    )?;
                }
                if let Some(rest_name) = rest {
                    if rest_name != "_" {
                        let rest_expr = format!("{}.slice({})", arr_tmp, items.len());
                        let need_decl = self.declare_var(rest_name, is_const, line)?;
                        let r_ident = safe_ident(rest_name);
                        if need_decl {
                            let kw = if is_const { "const" } else { "let" };
                            self.writeln_indented(&format!("{} {} = {};", kw, r_ident, rest_expr));
                        } else {
                            self.writeln_indented(&format!("{} = {};", r_ident, rest_expr));
                        }
                    }
                }
            }
            Pattern::Kamus { entries, rest, .. } => {
                let obj_tmp = self.next_tmp("dk");
                self.writeln_indented(&format!(
                    "const {} = __ev.destrKamus({}, {});",
                    obj_tmp, val_js, line
                ));
                let mut used_keys = Vec::with_capacity(entries.len());
                for entry in entries {
                    used_keys.push(js_string_literal(&entry.key));
                    let k_lit = js_string_literal(&entry.key);
                    let entry_tmp = self.next_tmp("dv");
                    if let Some(def_expr) = &entry.default {
                        let def_js = self.emit_expr(def_expr)?;
                        self.writeln_indented(&format!(
                            "const {} = Object.prototype.hasOwnProperty.call({}, {}) ? {}[{}] : ({});",
                            entry_tmp, obj_tmp, k_lit, obj_tmp, k_lit, def_js
                        ));
                    } else {
                        self.writeln_indented(&format!(
                            "if (!Object.prototype.hasOwnProperty.call({}, {})) throw __ev.err(\"KEY\", \"Kunci '\" + {} + \"' tidak ditemukan dalam destructuring kamus\", {});",
                            obj_tmp, k_lit, k_lit, line
                        ));
                        self.writeln_indented(&format!(
                            "const {} = {}[{}];",
                            entry_tmp, obj_tmp, k_lit
                        ));
                    }
                    self.emit_pattern_bind(
                        &entry.binding,
                        &entry_tmp,
                        is_const,
                        allow_reuse_nonconst,
                        line,
                    )?;
                }
                if let Some(rest_name) = rest {
                    if rest_name != "_" {
                        let rest_expr =
                            format!("__ev.kamusRest({}, [{}])", obj_tmp, used_keys.join(", "));
                        let need_decl = self.declare_var(rest_name, is_const, line)?;
                        let r_ident = safe_ident(rest_name);
                        if need_decl {
                            let kw = if is_const { "const" } else { "let" };
                            self.writeln_indented(&format!("{} {} = {};", kw, r_ident, rest_expr));
                        } else {
                            self.writeln_indented(&format!("{} = {};", r_ident, rest_expr));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn format_params(&mut self, params: &[Param]) -> Result<String, EvernightError> {
        let mut parts = Vec::with_capacity(params.len());
        for p in params {
            let ident = safe_ident(&p.name);
            if p.is_variadic {
                parts.push(format!("...{}", ident));
            } else if let Some(def_expr) = &p.default {
                // JS parameter defaults dievaluasi saat argumen === `undefined` (bukan `null`),
                // persis meniru perilaku VM di mana eksplisit `kosong` tetap dipertahankan.
                let def_js = self.emit_expr(def_expr)?;
                parts.push(format!("{} = ({})", ident, def_js));
            } else {
                parts.push(ident);
            }
            if let Some(top) = self.scopes.last_mut() {
                top.insert(p.name.clone(), VarInfo { is_const: false });
            }
        }
        Ok(parts.join(", "))
    }

    fn emit_expr(&mut self, expr: &Expr) -> Result<String, EvernightError> {
        match expr {
            Expr::Literal { value, .. } => Ok(match value {
                LiteralValue::Angka(n) => {
                    if n.is_finite() {
                        let mut s = format!("{}", n);
                        if s == "-0" {
                            s = "0".to_string();
                        }
                        s
                    } else if n.is_nan() {
                        "NaN".to_string()
                    } else if n.is_sign_negative() {
                        "(-Infinity)".to_string()
                    } else {
                        "Infinity".to_string()
                    }
                }
                LiteralValue::Teks(s) => js_string_literal(s),
                LiteralValue::Bolean(b) => if *b { "true" } else { "false" }.to_string(),
                LiteralValue::Kosong => "null".to_string(),
            }),
            Expr::StringInterp { parts, .. } => {
                if parts.is_empty() {
                    return Ok("\"\"".to_string());
                }
                let mut chunks = Vec::with_capacity(parts.len());
                for p in parts {
                    match p {
                        InterpPart::Teks(t) => chunks.push(js_string_literal(t)),
                        InterpPart::Ekspresi(e) => {
                            let e_js = self.emit_expr(e)?;
                            chunks.push(format!("__ev.toStr({})", e_js));
                        }
                    }
                }
                Ok(format!("({})", chunks.join(" + ")))
            }
            Expr::Identifier { name, line } => {
                if self.find_var_effective(name).is_some() {
                    Ok(safe_ident(name))
                } else if is_global_builtin(name) {
                    Ok(format!("__ev.b.{}", name))
                } else {
                    Ok(format!(
                        "(() => {{ throw __ev.err(\"VARIABLE\", {}, {}); }})()",
                        js_string_literal(&format!("Variabel '{}' tidak didefinisikan", name)),
                        line
                    ))
                }
            }
            Expr::Binary {
                left,
                op,
                right,
                line,
            } => {
                let l_js = self.emit_expr(left)?;
                let r_js = self.emit_expr(right)?;
                Ok(match op {
                    BinaryOp::Tambah => format!("__ev.add({}, {}, {})", l_js, r_js, line),
                    BinaryOp::Kurang => format!("__ev.sub({}, {}, {})", l_js, r_js, line),
                    BinaryOp::Kali => format!("__ev.mul({}, {}, {})", l_js, r_js, line),
                    BinaryOp::Bagi => format!("__ev.div({}, {}, {})", l_js, r_js, line),
                    BinaryOp::Modulo => format!("__ev.modulo({}, {}, {})", l_js, r_js, line),
                    BinaryOp::Pangkat => format!("__ev.pow({}, {}, {})", l_js, r_js, line),
                    BinaryOp::SamaDengan => format!("__ev.eq({}, {})", l_js, r_js),
                    BinaryOp::TidakSama => format!("__ev.neq({}, {})", l_js, r_js),
                    BinaryOp::KurangDari => format!("__ev.lt({}, {}, {})", l_js, r_js, line),
                    BinaryOp::KurangSama => format!("__ev.le({}, {}, {})", l_js, r_js, line),
                    BinaryOp::LebihDari => format!("__ev.gt({}, {}, {})", l_js, r_js, line),
                    BinaryOp::LebihSama => format!("__ev.ge({}, {}, {})", l_js, r_js, line),
                    BinaryOp::Dan => {
                        format!("(__ev.truthy({}) ? __ev.truthy({}) : false)", l_js, r_js)
                    }
                    BinaryOp::Atau => {
                        format!("(__ev.truthy({}) ? true : __ev.truthy({}))", l_js, r_js)
                    }
                    BinaryOp::Dalam => format!("__ev.inOp({}, {}, {})", l_js, r_js, line),
                    BinaryOp::BukanDalam => format!("!__ev.inOp({}, {}, {})", l_js, r_js, line),
                })
            }
            Expr::Unary { op, expr, line } => {
                let e_js = self.emit_expr(expr)?;
                Ok(match op {
                    UnaryOp::Minus => format!("__ev.neg({}, {})", e_js, line),
                    UnaryOp::Bukan => format!("!__ev.truthy({})", e_js),
                })
            }
            Expr::Assign {
                target,
                op,
                value,
                line,
            } => {
                let val_js = self.emit_expr(value)?;
                match op {
                    AssignOp::Assign => match target.as_ref() {
                        Expr::Identifier { name, .. } => {
                            let Some(info) = self.find_var_effective(name) else {
                                return Ok(format!(
                                    "(() => {{ const __t = {}; throw __ev.err(\"VARIABLE\", {}, {}); }})()",
                                    val_js,
                                    js_string_literal(&format!(
                                        "Variabel '{}' belum dideklarasikan!",
                                        name
                                    )),
                                    line
                                ));
                            };
                            if info.is_const {
                                let msg = format!(
                                    "Tidak dapat mengubah nilai konstanta 'tetap' '{}'!",
                                    name
                                );
                                if self.scopes.len() == 1 {
                                    return Ok(format!(
                                        "(() => {{ const __t = {}; throw __ev.err(\"VARIABLE\", {}, {}); }})()",
                                        val_js,
                                        js_string_literal(&msg),
                                        line
                                    ));
                                }
                                return Err(EvernightError::bahaya("VARIABLE", *line, 0, msg));
                            }
                            Ok(format!("({} = {})", safe_ident(name), val_js))
                        }
                        Expr::Index {
                            target: t,
                            index: i,
                            ..
                        } => {
                            let t_js = self.emit_expr(t)?;
                            let i_js = self.emit_expr(i)?;
                            Ok(format!(
                                "__ev.setIdx({}, {}, {}, {})",
                                t_js, i_js, val_js, line
                            ))
                        }
                        Expr::Property {
                            target: t, name, ..
                        } => {
                            let t_js = self.emit_expr(t)?;
                            Ok(format!(
                                "__ev.setProp({}, {}, {}, {})",
                                t_js,
                                js_string_literal(name),
                                val_js,
                                line
                            ))
                        }
                        _ => Err(EvernightError::bahaya(
                            "SYNTAX",
                            *line,
                            0,
                            "Target penugasan harus berupa variabel, indeks, atau properti",
                        )),
                    },
                    AssignOp::TambahAssign
                    | AssignOp::KurangAssign
                    | AssignOp::KaliAssign
                    | AssignOp::BagiAssign => {
                        let Expr::Identifier { name, .. } = target.as_ref() else {
                            return Err(EvernightError::bahaya(
                                "SYNTAX",
                                *line,
                                0,
                                "Target penugasan gabungan harus berupa variabel",
                            ));
                        };
                        let Some(info) = self.find_var_effective(name) else {
                            return Ok(format!(
                                "(() => {{ throw __ev.err(\"VARIABLE\", {}, {}); }})()",
                                js_string_literal(&format!(
                                    "Variabel '{}' belum dideklarasikan!",
                                    name
                                )),
                                line
                            ));
                        };
                        if info.is_const {
                            let msg =
                                format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name);
                            if self.scopes.len() == 1 {
                                return Ok(format!(
                                    "(() => {{ throw __ev.err(\"VARIABLE\", {}, {}); }})()",
                                    js_string_literal(&msg),
                                    line
                                ));
                            }
                            return Err(EvernightError::bahaya("VARIABLE", *line, 0, msg));
                        }
                        let ident = safe_ident(name);
                        let helper = match op {
                            AssignOp::TambahAssign => "add",
                            AssignOp::KurangAssign => "sub",
                            AssignOp::KaliAssign => "mul",
                            AssignOp::BagiAssign => "div",
                            AssignOp::Assign => unreachable!(),
                        };
                        Ok(format!(
                            "({} = __ev.{}({}, {}, {}))",
                            ident, helper, ident, val_js, line
                        ))
                    }
                }
            }
            Expr::Call { callee, args, line } => {
                let callee_js = self.emit_expr(callee)?;
                let args_js = self.format_call_args(args, *line)?;
                Ok(format!(
                    "__ev.callVal({}, [{}], {})",
                    callee_js, args_js, line
                ))
            }
            Expr::Index {
                target,
                index,
                line,
            } => {
                let t_js = self.emit_expr(target)?;
                let i_js = self.emit_expr(index)?;
                Ok(format!("__ev.getIdx({}, {}, {})", t_js, i_js, line))
            }
            Expr::Slice {
                target,
                start,
                end,
                step,
                line,
            } => {
                let t_js = self.emit_expr(target)?;
                let s_js = match start {
                    Some(e) => self.emit_expr(e)?,
                    None => "null".to_string(),
                };
                let e_js = match end {
                    Some(e) => self.emit_expr(e)?,
                    None => "null".to_string(),
                };
                let st_js = match step {
                    Some(e) => self.emit_expr(e)?,
                    None => "null".to_string(),
                };
                Ok(format!(
                    "__ev.slice({}, {}, {}, {}, {})",
                    t_js, s_js, e_js, st_js, line
                ))
            }
            Expr::Property { target, name, line } => {
                let t_js = self.emit_expr(target)?;
                Ok(format!(
                    "__ev.getProp({}, {}, {})",
                    t_js,
                    js_string_literal(name),
                    line
                ))
            }
            Expr::ArrayLiteral { elements, line } => {
                let mut parts = Vec::with_capacity(elements.len());
                for elem in elements {
                    match elem {
                        ArrayElem::Item(e) => parts.push(self.emit_expr(e)?),
                        ArrayElem::Spread(e) => {
                            let e_js = self.emit_expr(e)?;
                            parts.push(format!("...__ev.spreadArr({}, {})", e_js, line));
                        }
                    }
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            Expr::DictLiteral { entries, line } => {
                let mut parts = Vec::with_capacity(entries.len());
                for entry in entries {
                    match entry {
                        DictEntry::Pair(k, v) => {
                            let k_js = self.emit_expr(k)?;
                            let v_js = self.emit_expr(v)?;
                            parts.push(format!("[__ev.dictKey({}, {})]: {}", k_js, line, v_js));
                        }
                        DictEntry::Spread(e) => {
                            let e_js = self.emit_expr(e)?;
                            parts.push(format!("...__ev.spreadObj({}, {})", e_js, line));
                        }
                    }
                }
                Ok(format!("({{ {} }})", parts.join(", ")))
            }
            Expr::FuncExpr { params, body, .. } => {
                let mut sub = JsGen::new(self.opts);
                sub.indent = self.indent + 1;
                sub.tmp_seq = self.tmp_seq;
                sub.scopes = self.scopes.clone();
                sub.root_forward_vars = self.root_forward_vars.clone();
                sub.push_scope();
                let param_js = sub.format_params(params)?;
                sub.emit_block_contents(&body.statements, false)?;
                sub.pop_scope();
                self.tmp_seq = sub.tmp_seq;
                self.used_modules.extend(sub.used_modules);
                self.impor_relatif.extend(sub.impor_relatif);

                let mut pad = String::new();
                for _ in 0..self.indent {
                    pad.push_str("  ");
                }
                Ok(format!(
                    "(function ({}) {{\n{}{}  return null;\n{}}})",
                    param_js, sub.out, pad, pad
                ))
            }
            Expr::IfExpr {
                condition,
                then_branch,
                elif_branches,
                else_branch,
                ..
            } => {
                let cond_js = self.emit_expr(condition)?;
                let then_js = self.emit_if_branch_expr(then_branch)?;
                let mut elif_js_list = Vec::with_capacity(elif_branches.len());
                for (ec, eb) in elif_branches {
                    let c = self.emit_expr(ec)?;
                    let b = self.emit_if_branch_expr(eb)?;
                    elif_js_list.push((c, b));
                }
                let else_js = self.emit_if_branch_expr(else_branch)?;
                let mut expr_str = format!("(__ev.truthy({}) ? {} : ", cond_js, then_js);
                for (c, b) in elif_js_list {
                    let _ = write!(expr_str, "(__ev.truthy({}) ? {} : ", c, b);
                }
                expr_str.push_str(&else_js);
                for _ in 0..elif_branches.len() {
                    expr_str.push(')');
                }
                expr_str.push(')');
                Ok(expr_str)
            }
            Expr::NullCoalesce { left, right, .. } => {
                let l_js = self.emit_expr(left)?;
                let r_js = self.emit_expr(right)?;
                let t = self.next_tmp("nc");
                Ok(format!(
                    "((({}) => ({} !== null && {} !== undefined ? {} : {}))({}))",
                    t, t, t, t, r_js, l_js
                ))
            }
            Expr::OptionalChain { base, steps, .. } => {
                let base_js = self.emit_expr(base)?;
                let cur = self.next_tmp("oc");
                let mut body = format!("let {} = {};\n", cur, base_js);
                for step in steps {
                    if step.is_optional {
                        let _ = writeln!(
                            body,
                            "if ({} === null || {} === undefined) return null;",
                            cur, cur
                        );
                    }
                    match &step.kind {
                        OptionalKind::Property(name) => {
                            let _ = writeln!(
                                body,
                                "{} = __ev.getProp({}, {}, {});",
                                cur,
                                cur,
                                js_string_literal(name),
                                step.line
                            );
                        }
                        OptionalKind::Index(idx_expr) => {
                            let i_js = self.emit_expr(idx_expr)?;
                            let _ = writeln!(
                                body,
                                "{} = __ev.getIdx({}, {}, {});",
                                cur, cur, i_js, step.line
                            );
                        }
                        OptionalKind::Slice {
                            start,
                            end,
                            step: st,
                        } => {
                            let s_js = match start {
                                Some(e) => self.emit_expr(e)?,
                                None => "null".to_string(),
                            };
                            let e_js = match end {
                                Some(e) => self.emit_expr(e)?,
                                None => "null".to_string(),
                            };
                            let st_js = match st {
                                Some(e) => self.emit_expr(e)?,
                                None => "null".to_string(),
                            };
                            let _ = writeln!(
                                body,
                                "{} = __ev.slice({}, {}, {}, {}, {});",
                                cur, cur, s_js, e_js, st_js, step.line
                            );
                        }
                        OptionalKind::Call(args) => {
                            let args_js = self.format_call_args(args, step.line)?;
                            let _ = writeln!(
                                body,
                                "{} = __ev.callVal({}, [{}], {});",
                                cur, cur, args_js, step.line
                            );
                        }
                    }
                }
                let _ = write!(body, "return {};", cur);
                Ok(format!("(() => {{\n{} }})()", body))
            }
            Expr::ListComp {
                element,
                binding,
                iter,
                filter,
                line,
            } => {
                let mut sub = JsGen::new(self.opts);
                sub.tmp_seq = self.tmp_seq;
                sub.scopes = self.scopes.clone();
                sub.root_forward_vars = self.root_forward_vars.clone();
                let res_var = sub.next_tmp("lc");
                let iter_var = sub.next_tmp("li");
                let iter_expr = match iter.as_ref() {
                    ForIter::Range { start, end } => {
                        let s_js = sub.emit_expr(start)?;
                        let e_js = sub.emit_expr(end)?;
                        format!("__ev.iterRange({}, {}, {})", s_js, e_js, line)
                    }
                    ForIter::Collection(coll) => {
                        let c_js = sub.emit_expr(coll)?;
                        format!("__ev.iterColl({}, {})", c_js, line)
                    }
                };
                sub.writeln_indented(&format!("const {} = [];", res_var));
                sub.writeln_indented(&format!("for (const {} of {}) {{", iter_var, iter_expr));
                sub.indent += 1;
                sub.push_scope();
                sub.emit_pattern_bind(binding, &iter_var, false, true, *line)?;
                if let Some(f_expr) = filter {
                    let f_js = sub.emit_expr(f_expr)?;
                    let elem_js = sub.emit_expr(element)?;
                    sub.writeln_indented(&format!("if (__ev.truthy({})) {{", f_js));
                    sub.writeln_indented(&format!("  {}.push({});", res_var, elem_js));
                    sub.writeln_indented("}");
                } else {
                    let elem_js = sub.emit_expr(element)?;
                    sub.writeln_indented(&format!("{}.push({});", res_var, elem_js));
                }
                sub.pop_scope();
                sub.indent -= 1;
                sub.writeln_indented("}");
                sub.writeln_indented(&format!("return {};", res_var));
                self.tmp_seq = sub.tmp_seq;
                self.used_modules.extend(sub.used_modules);
                self.impor_relatif.extend(sub.impor_relatif);
                Ok(format!("(() => {{\n{}}})()", sub.out))
            }
            Expr::DictComp {
                key,
                value,
                binding,
                iter,
                filter,
                line,
            } => {
                let mut sub = JsGen::new(self.opts);
                sub.tmp_seq = self.tmp_seq;
                sub.scopes = self.scopes.clone();
                sub.root_forward_vars = self.root_forward_vars.clone();
                let res_var = sub.next_tmp("dc");
                let iter_var = sub.next_tmp("di");
                let iter_expr = match iter.as_ref() {
                    ForIter::Range { start, end } => {
                        let s_js = sub.emit_expr(start)?;
                        let e_js = sub.emit_expr(end)?;
                        format!("__ev.iterRange({}, {}, {})", s_js, e_js, line)
                    }
                    ForIter::Collection(coll) => {
                        let c_js = sub.emit_expr(coll)?;
                        format!("__ev.iterColl({}, {})", c_js, line)
                    }
                };
                sub.writeln_indented(&format!("const {} = {{}};", res_var));
                sub.writeln_indented(&format!("for (const {} of {}) {{", iter_var, iter_expr));
                sub.indent += 1;
                sub.push_scope();
                sub.emit_pattern_bind(binding, &iter_var, false, true, *line)?;
                if let Some(f_expr) = filter {
                    let f_js = sub.emit_expr(f_expr)?;
                    let k_js = sub.emit_expr(key)?;
                    let v_js = sub.emit_expr(value)?;
                    sub.writeln_indented(&format!("if (__ev.truthy({})) {{", f_js));
                    sub.writeln_indented(&format!(
                        "  {}[__ev.dictKey({}, {})] = {};",
                        res_var, k_js, line, v_js
                    ));
                    sub.writeln_indented("}");
                } else {
                    let k_js = sub.emit_expr(key)?;
                    let v_js = sub.emit_expr(value)?;
                    sub.writeln_indented(&format!(
                        "{}[__ev.dictKey({}, {})] = {};",
                        res_var, k_js, line, v_js
                    ));
                }
                sub.pop_scope();
                sub.indent -= 1;
                sub.writeln_indented("}");
                sub.writeln_indented(&format!("return {};", res_var));
                self.tmp_seq = sub.tmp_seq;
                self.used_modules.extend(sub.used_modules);
                self.impor_relatif.extend(sub.impor_relatif);
                Ok(format!("(() => {{\n{}}})()", sub.out))
            }
        }
    }

    fn format_call_args(
        &mut self,
        args: &[CallArg],
        line: usize,
    ) -> Result<String, EvernightError> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            match a {
                CallArg::Positional(e) => out.push(self.emit_expr(e)?),
                CallArg::Spread(e) => {
                    let e_js = self.emit_expr(e)?;
                    out.push(format!("...__ev.spreadArr({}, {})", e_js, line));
                }
            }
        }
        Ok(out.join(", "))
    }

    fn emit_if_branch_expr(&mut self, branch: &IfBranch) -> Result<String, EvernightError> {
        match branch {
            IfBranch::Expr(e) => self.emit_expr(e),
            IfBranch::Block(block) => {
                if block.statements.is_empty() {
                    return Ok("null".to_string());
                }
                let mut sub = JsGen::new(self.opts);
                sub.tmp_seq = self.tmp_seq;
                sub.scopes = self.scopes.clone();
                sub.root_forward_vars = self.root_forward_vars.clone();
                sub.push_scope();
                let len = block.statements.len();
                let (prefix, last_ret) = match &block.statements[len - 1] {
                    Statement::ExprStatement { expr, .. } => {
                        (&block.statements[..len - 1], Some(expr))
                    }
                    _ => (&block.statements[..], None),
                };
                sub.predeclare_functions(prefix);
                for s in prefix {
                    sub.emit_stmt(s)?;
                }
                let ret_js = match last_ret {
                    Some(e) => sub.emit_expr(e)?,
                    None => "null".to_string(),
                };
                sub.writeln_indented(&format!("return {};", ret_js));
                sub.pop_scope();
                self.tmp_seq = sub.tmp_seq;
                self.used_modules.extend(sub.used_modules);
                self.impor_relatif.extend(sub.impor_relatif);
                Ok(format!("(() => {{\n{}}})()", sub.out))
            }
        }
    }
}

fn collect_pattern_names(pattern: &Pattern, is_const: bool, map: &mut HashMap<String, bool>) {
    match pattern {
        Pattern::Ident(name) => {
            map.entry(name.clone()).or_insert(is_const);
        }
        Pattern::Wildcard => {}
        Pattern::Daftar { items, rest, .. } => {
            for item in items {
                collect_pattern_names(&item.pattern, is_const, map);
            }
            if let Some(r) = rest {
                if r != "_" {
                    map.entry(r.clone()).or_insert(is_const);
                }
            }
        }
        Pattern::Kamus { entries, rest, .. } => {
            for entry in entries {
                collect_pattern_names(&entry.binding, is_const, map);
            }
            if let Some(r) = rest {
                if r != "_" {
                    map.entry(r.clone()).or_insert(is_const);
                }
            }
        }
    }
}
