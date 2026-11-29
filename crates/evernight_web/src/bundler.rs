use crate::runtime::{rakit_runtime, RuntimeOptions};
use crate::transpiler::{
    is_builtin_frontend_module, js_string_literal, transpile_ast, TranspileOptions,
};
use evernight_core::ast::Statement;
use evernight_core::errors::EvernightError;
use evernight_core::{Lexer, Parser};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct BundleOutput {
    pub js: String,
    pub modul_terpakai: BTreeSet<String>,
    pub berkas_terbundel: Vec<PathBuf>,
}

/// Membundel skrip `.eve` beserta seluruh `impor` berkas relatifnya ke satu bundel JS.
pub fn bundle_source(
    sumber: &str,
    base_dir: Option<&Path>,
    sertakan_runtime: bool,
) -> Result<BundleOutput, EvernightError> {
    bundle_source_with_opts(sumber, base_dir, sertakan_runtime, false)
}

pub fn bundle_source_with_opts(
    sumber: &str,
    base_dir: Option<&Path>,
    sertakan_runtime: bool,
    sertakan_runtime_penuh: bool,
) -> Result<BundleOutput, EvernightError> {
    let mut ctx = BundleCtx::new(base_dir)?;
    let entry_dir = base_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let entry_js = ctx.compile_entry(sumber, &entry_dir)?;
    ctx.finalize(&entry_js, sertakan_runtime, sertakan_runtime_penuh)
}

/// Membundel berkas `.eve` dari disk beserta dependensi relatif di dalam direktori induknya.
pub fn bundle_file(
    entry_path: &Path,
    sertakan_runtime: bool,
) -> Result<BundleOutput, EvernightError> {
    let src = fs::read_to_string(entry_path).map_err(|e| {
        EvernightError::bahaya(
            "FILE",
            0,
            0,
            format!("Gagal membaca berkas '{}': {}", entry_path.display(), e),
        )
    })?;
    let base_dir = entry_path.parent().unwrap_or_else(|| Path::new("."));
    let canon_entry = entry_path.canonicalize().ok();
    let mut output = bundle_source(&src, Some(base_dir), sertakan_runtime)?;
    if let Some(p) = canon_entry {
        if !output.berkas_terbundel.contains(&p) {
            output.berkas_terbundel.push(p);
        }
    }
    Ok(output)
}

struct CompiledModule {
    id: String,
    js_body: String,
}

struct BundleCtx {
    canon_base: Option<PathBuf>,
    visiting: HashSet<PathBuf>,
    visited_ids: HashMap<PathBuf, String>,
    modules: Vec<CompiledModule>,
    used_modules: BTreeSet<String>,
    files: Vec<PathBuf>,
    id_seq: usize,
}

impl BundleCtx {
    fn new(base_dir: Option<&Path>) -> Result<Self, EvernightError> {
        let canon_base = match base_dir {
            Some(d) => Some(d.canonicalize().map_err(|e| {
                EvernightError::bahaya(
                    "FILE",
                    0,
                    0,
                    format!("Direktori dasar '{}' tidak valid: {}", d.display(), e),
                )
            })?),
            None => None,
        };
        Ok(Self {
            canon_base,
            visiting: HashSet::new(),
            visited_ids: HashMap::new(),
            modules: Vec::new(),
            used_modules: BTreeSet::new(),
            files: Vec::new(),
            id_seq: 0,
        })
    }

    fn compile_entry(&mut self, sumber: &str, cur_dir: &Path) -> Result<String, EvernightError> {
        let mut lexer = Lexer::new(sumber);
        let tokens = lexer.scan_tokens()?;
        let ast = Parser::new(tokens).parse()?;
        let peta_impor = self.resolve_ast_imports(&ast, cur_dir)?;

        let out = transpile_ast(
            &ast,
            &TranspileOptions {
                sertakan_runtime: false,
                bungkus_iife: false,
                komentar_baris: false,
                mode_modul: false,
                sertakan_runtime_penuh: false,
                peta_impor,
            },
        )?;
        self.used_modules.extend(out.modul_terpakai);
        Ok(out.js)
    }

    fn compile_module_file(
        &mut self,
        canon_path: PathBuf,
        line: usize,
    ) -> Result<String, EvernightError> {
        if let Some(existing) = self.visited_ids.get(&canon_path) {
            return Ok(existing.clone());
        }
        if self.visiting.contains(&canon_path) {
            return Err(EvernightError::bahaya(
                "FILE",
                line,
                0,
                format!("Siklus impor terdeteksi pada '{}'", canon_path.display()),
            ));
        }

        self.visiting.insert(canon_path.clone());
        let src = fs::read_to_string(&canon_path).map_err(|e| {
            EvernightError::bahaya(
                "FILE",
                line,
                0,
                format!("Gagal membaca modul '{}': {}", canon_path.display(), e),
            )
        })?;
        let mut lexer = Lexer::new(&src);
        let tokens = lexer.scan_tokens()?;
        let ast = Parser::new(tokens).parse()?;

        let mod_dir = canon_path.parent().unwrap_or_else(|| Path::new("."));
        let peta_impor = self.resolve_ast_imports(&ast, mod_dir)?;

        let out = transpile_ast(
            &ast,
            &TranspileOptions {
                sertakan_runtime: false,
                bungkus_iife: false,
                komentar_baris: false,
                mode_modul: true,
                sertakan_runtime_penuh: false,
                peta_impor,
            },
        )?;
        self.used_modules.extend(out.modul_terpakai);

        self.id_seq += 1;
        let mod_id = format!("mod_{}", self.id_seq);
        self.visiting.remove(&canon_path);
        self.visited_ids.insert(canon_path.clone(), mod_id.clone());
        self.files.push(canon_path);
        self.modules.push(CompiledModule {
            id: mod_id.clone(),
            js_body: out.js,
        });
        Ok(mod_id)
    }

    fn resolve_ast_imports(
        &mut self,
        ast: &[Statement],
        cur_dir: &Path,
    ) -> Result<HashMap<String, String>, EvernightError> {
        let mut collected = Vec::new();
        collect_imports_from_stmts(ast, &mut collected);
        let mut peta = HashMap::new();
        for (module, line) in collected {
            if module == "web" || is_builtin_frontend_module(&module) {
                continue;
            }
            let Some(ref canon_base) = self.canon_base else {
                return Err(EvernightError::bahaya(
                    "FILE",
                    line,
                    0,
                    format!(
                        "Impor berkas relatif '{}' memerlukan direktori proyek",
                        module
                    ),
                ));
            };
            let rel_file = if module.ends_with(".eve") {
                module.clone()
            } else {
                format!("{}.eve", module)
            };
            let canon_target =
                resolve_sandboxed_file(canon_base, cur_dir, &rel_file, &module, "impor", line)?;
            let mod_id = self.compile_module_file(canon_target, line)?;
            peta.insert(module, mod_id);
        }
        Ok(peta)
    }

    fn finalize(
        self,
        entry_js: &str,
        sertakan_runtime: bool,
        sertakan_runtime_penuh: bool,
    ) -> Result<BundleOutput, EvernightError> {
        let mut out = String::new();
        if sertakan_runtime {
            let rt_opts = if sertakan_runtime_penuh {
                RuntimeOptions::semua()
            } else {
                RuntimeOptions::from_used_modules(&self.used_modules)
            };
            out.push_str(&rakit_runtime(&rt_opts));
            out.push('\n');
        }

        out.push_str("(function () {\n\"use strict\";\n");
        if !self.modules.is_empty() {
            out.push_str("const __ev_mods = Object.create(null);\n");
            out.push_str("const __ev_cache = Object.create(null);\n");
            out.push_str(
                "function __ev_req(id) {\n  if (Object.prototype.hasOwnProperty.call(__ev_cache, id)) return __ev_cache[id];\n  const m = __ev_mods[id]();\n  __ev_cache[id] = m;\n  return m;\n}\n",
            );
            for m in &self.modules {
                out.push_str(&format!(
                    "__ev_mods[{}] = function () {{\n{}\n}};\n",
                    js_string_literal(&m.id),
                    m.js_body
                ));
            }
        }
        out.push_str(entry_js);
        out.push_str("\n})();\n");

        Ok(BundleOutput {
            js: out,
            modul_terpakai: self.used_modules,
            berkas_terbundel: self.files,
        })
    }
}

fn collect_imports_from_stmts(stmts: &[Statement], out: &mut Vec<(String, usize)>) {
    for stmt in stmts {
        match stmt {
            Statement::ImportStatement { module, line, .. } => {
                out.push((module.clone(), *line));
            }
            Statement::FuncDecl { body, .. } => {
                collect_imports_from_stmts(&body.statements, out);
            }
            Statement::IfStatement {
                then_branch,
                elif_branches,
                else_branch,
                ..
            } => {
                collect_imports_from_stmts(&then_branch.statements, out);
                for (_, b) in elif_branches {
                    collect_imports_from_stmts(&b.statements, out);
                }
                if let Some(b) = else_branch {
                    collect_imports_from_stmts(&b.statements, out);
                }
            }
            Statement::MatchStatement {
                cases,
                wildcard,
                default,
                ..
            } => {
                for (_, b) in cases {
                    collect_imports_from_stmts(&b.statements, out);
                }
                if let Some(b) = wildcard {
                    collect_imports_from_stmts(&b.statements, out);
                }
                if let Some(b) = default {
                    collect_imports_from_stmts(&b.statements, out);
                }
            }
            Statement::WhileStatement { body, .. } | Statement::ForStatement { body, .. } => {
                collect_imports_from_stmts(&body.statements, out);
            }
            Statement::TryCatchStatement {
                try_block,
                catch_block,
                finally_block,
                ..
            } => {
                collect_imports_from_stmts(&try_block.statements, out);
                collect_imports_from_stmts(&catch_block.statements, out);
                if let Some(b) = finally_block {
                    collect_imports_from_stmts(&b.statements, out);
                }
            }
            Statement::Block(b) => collect_imports_from_stmts(&b.statements, out),
            _ => {}
        }
    }
}

pub(crate) fn resolve_sandboxed_file(
    canon_base: &Path,
    cur_dir: &Path,
    rel_file: &str,
    raw_label: &str,
    kind_label: &str,
    line: usize,
) -> Result<PathBuf, EvernightError> {
    let rel_path = Path::new(rel_file);
    if rel_path.is_absolute() {
        return Err(EvernightError::bahaya(
            "SECURITY",
            line,
            0,
            format!(
                "Akses {} '{}' di luar direktori proyek ditolak!",
                kind_label, raw_label
            ),
        ));
    }
    let canon_cur = cur_dir
        .canonicalize()
        .unwrap_or_else(|_| cur_dir.to_path_buf());
    let lexical = normalize_lexical(&canon_cur.join(rel_path));
    if !lexical.starts_with(canon_base) {
        return Err(EvernightError::bahaya(
            "SECURITY",
            line,
            0,
            format!(
                "Akses {} '{}' di luar direktori proyek ditolak!",
                kind_label, raw_label
            ),
        ));
    }
    let joined = cur_dir.join(rel_path);
    let canon_target = joined.canonicalize().map_err(|e| {
        EvernightError::bahaya(
            "FILE",
            line,
            0,
            format!(
                "Berkas {} '{}' tidak ditemukan: {}",
                kind_label, raw_label, e
            ),
        )
    })?;
    if !canon_target.starts_with(canon_base) {
        return Err(EvernightError::bahaya(
            "SECURITY",
            line,
            0,
            format!(
                "Akses {} '{}' di luar direktori proyek ditolak!",
                kind_label, raw_label
            ),
        ));
    }
    Ok(canon_target)
}

fn normalize_lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut stack: Vec<Component<'_>> = Vec::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(stack.last(), Some(Component::Normal(_))) {
                    stack.pop();
                } else if !matches!(
                    stack.last(),
                    Some(Component::RootDir | Component::Prefix(_))
                ) {
                    stack.push(comp);
                }
            }
            other => stack.push(other),
        }
    }
    stack.iter().collect()
}
