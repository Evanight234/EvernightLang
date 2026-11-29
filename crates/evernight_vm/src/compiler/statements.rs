use super::*;

fn stdlib_module_members(module: &str) -> Option<&'static [&'static str]> {
    match module {
        "konsol" => Some(&["cetak", "baca", "baca_angka", "bersihkan"]),
        "string" => Some(&[
            "besar",
            "kecil",
            "bersih",
            "potong",
            "pecah",
            "gabung",
            "ganti",
            "mengandung",
            "mulai_dengan",
            "akhir_dengan",
            "ulang_teks",
            "format",
        ]),
        "matematika" => Some(&[
            "akar",
            "pangkat",
            "bulat_bawah",
            "bulat_atas",
            "pembulatan",
            "bundar",
            "mutlak",
            "abs",
            "acak_antara",
            "log",
            "faktorial",
            "min",
            "max",
            "sin",
            "cos",
            "tan",
            "pi",
            "e",
        ]),
        "daftar" => Some(&[
            "tambah",
            "sisip",
            "hapus",
            "urutkan",
            "balik",
            "unik",
            "jumlah",
            "rata_rata",
            "gabung_larik",
            "iris",
            "cari",
            "ada",
            "peta",
            "saring",
            "lipat",
            "setiap",
        ]),
        "kamus" => Some(&[
            "kunci",
            "nilai",
            "pasangan",
            "ada_kunci",
            "hapus_kunci",
            "dapatkan",
            "setel",
            "gabung_objek",
        ]),
        "sistem" => Some(&[
            "baca_file",
            "tulis_file",
            "ada_file",
            "env",
            "atur_env",
            "waktu_sekarang",
            "tanggal_sekarang",
            "format_tanggal",
            "tunda",
            "selisih_waktu",
            "argumen",
        ]),
        "utilitas" => Some(&[
            "adalah_angka",
            "adalah_teks",
            "adalah_daftar",
            "adalah_kamus",
            "ke_boolean",
            "e_boolean",
            "ke_larik",
            "salin",
            "angka",
            "teks",
            "bolean",
            "daftar",
            "kamus",
            "panjang",
        ]),
        _ => None,
    }
}

impl Compiler {
    pub(crate) fn emit_bind_variable(
        &mut self,
        name: &str,
        is_const: bool,
        is_global_scope: bool,
        line: usize,
    ) -> Result<(), EvernightError> {
        if is_global_scope {
            let name_idx = self
                .current_chunk_mut()
                .add_constant(Value::Teks(name.to_string()));
            if is_const {
                self.emit_u8(OpCode::DeklarasiKonstantaGlobal as u8, line);
            } else {
                self.emit_u8(OpCode::SimpanGlobalNama as u8, line);
            }
            self.emit_u16(name_idx, line);
        } else {
            let cur_depth = self.state().scope_depth;
            let already_const = self
                .state()
                .locals
                .iter()
                .rev()
                .any(|l| l.name == name && l.scope_depth == cur_depth && l.is_const);
            if already_const {
                return Err(EvernightError::bahaya(
                    "VARIABLE",
                    line,
                    0,
                    format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                ));
            }
            let slot = self.define_local(name.to_string(), line, is_const);
            self.emit_u8(OpCode::SimpanLokal as u8, line);
            self.emit_u16(slot as u16, line);
        }
        Ok(())
    }

    /// Konsumsi nilai teratas di stack dan ikat ke seluruh nama dalam `pattern`.
    pub(crate) fn compile_pattern_bind(
        &mut self,
        pattern: &Pattern,
        is_const: bool,
        is_global_scope: bool,
        line: usize,
    ) -> Result<(), EvernightError> {
        match pattern {
            Pattern::Wildcard => {
                self.emit_u8(OpCode::Pop as u8, line);
                Ok(())
            }
            Pattern::Ident(name) => self.emit_bind_variable(name, is_const, is_global_scope, line),
            Pattern::Daftar {
                items,
                rest,
                line: pat_line,
            } => {
                let l = *pat_line;
                let required_len = items
                    .iter()
                    .rposition(|it| it.default.is_none())
                    .map_or(0, |i| i + 1);
                self.emit_u8(OpCode::CekDaftarMinimal as u8, l);
                self.emit_u16(required_len as u16, l);

                let tmp_slot = self.define_local("(pola_daftar)".to_string(), l, false);
                self.mark_used("(pola_daftar)");
                self.emit_u8(OpCode::SimpanLokal as u8, l);
                self.emit_u16(tmp_slot as u16, l);

                for (idx, item) in items.iter().enumerate() {
                    self.emit_u8(OpCode::AmbilLokal as u8, l);
                    self.emit_u16(tmp_slot as u16, l);
                    self.emit_constant(Value::Angka(idx as f64), l);
                    self.emit_u8(OpCode::AmbilIndeksAtauKosong as u8, l);

                    if let Some(def_expr) = &item.default {
                        let jump_ok = self.emit_jump(OpCode::LompatJikaBukanKosong as u8, l);
                        self.emit_u8(OpCode::Pop as u8, l);
                        self.compile_expression(def_expr)?;
                        self.patch_jump(jump_ok);
                    }

                    self.compile_pattern_bind(&item.pattern, is_const, is_global_scope, l)?;
                }

                if let Some(rest_name) = rest {
                    if rest_name != "_" {
                        self.emit_u8(OpCode::AmbilLokal as u8, l);
                        self.emit_u16(tmp_slot as u16, l);
                        self.emit_constant(Value::Angka(items.len() as f64), l);
                        self.emit_constant(Value::Kosong, l);
                        self.emit_constant(Value::Kosong, l);
                        self.emit_u8(OpCode::AmbilIris as u8, l);
                        self.emit_bind_variable(rest_name, is_const, is_global_scope, l)?;
                    }
                }

                // Kosongkan referensi di slot temporer agar Rc cepat dilepas.
                self.emit_constant(Value::Kosong, l);
                self.emit_u8(OpCode::SimpanLokal as u8, l);
                self.emit_u16(tmp_slot as u16, l);
                Ok(())
            }
            Pattern::Kamus {
                entries,
                rest,
                line: pat_line,
            } => {
                let l = *pat_line;
                let tmp_slot = self.define_local("(pola_kamus)".to_string(), l, false);
                self.mark_used("(pola_kamus)");
                self.emit_u8(OpCode::SimpanLokal as u8, l);
                self.emit_u16(tmp_slot as u16, l);

                // Validasi awal bahwa nilai target bertipe Kamus (bukan teks/angka/daftar).
                self.emit_u8(OpCode::AmbilLokal as u8, l);
                self.emit_u16(tmp_slot as u16, l);
                self.emit_u8(OpCode::KamusSisa as u8, l);
                self.emit_u16(0, l);
                self.emit_u8(OpCode::Pop as u8, l);

                for entry in entries {
                    if let Some(def_expr) = &entry.default {
                        self.emit_constant(Value::Teks(entry.key.clone()), l);
                        self.emit_u8(OpCode::AmbilLokal as u8, l);
                        self.emit_u16(tmp_slot as u16, l);
                        self.emit_u8(OpCode::Dalam as u8, l);
                        let jump_ada = self.emit_jump(OpCode::LompatJikaBenar as u8, l);
                        self.compile_expression(def_expr)?;
                        let jump_selesai = self.emit_jump(OpCode::Lompat as u8, l);

                        self.patch_jump(jump_ada);
                        self.emit_u8(OpCode::AmbilLokal as u8, l);
                        self.emit_u16(tmp_slot as u16, l);
                        self.emit_constant(Value::Teks(entry.key.clone()), l);
                        self.emit_u8(OpCode::AmbilKunci as u8, l);
                        self.patch_jump(jump_selesai);
                    } else {
                        self.emit_u8(OpCode::AmbilLokal as u8, l);
                        self.emit_u16(tmp_slot as u16, l);
                        self.emit_constant(Value::Teks(entry.key.clone()), l);
                        self.emit_u8(OpCode::AmbilKunci as u8, l);
                    }
                    self.compile_pattern_bind(&entry.binding, is_const, is_global_scope, l)?;
                }

                if let Some(rest_name) = rest {
                    if rest_name != "_" {
                        self.emit_u8(OpCode::AmbilLokal as u8, l);
                        self.emit_u16(tmp_slot as u16, l);
                        for entry in entries {
                            self.emit_constant(Value::Teks(entry.key.clone()), l);
                        }
                        self.emit_u8(OpCode::KamusSisa as u8, l);
                        self.emit_u16(entries.len() as u16, l);
                        self.emit_bind_variable(rest_name, is_const, is_global_scope, l)?;
                    }
                }

                self.emit_constant(Value::Kosong, l);
                self.emit_u8(OpCode::SimpanLokal as u8, l);
                self.emit_u16(tmp_slot as u16, l);
                Ok(())
            }
        }
    }

    pub(crate) fn compile_statement(&mut self, stmt: &Statement) -> Result<(), EvernightError> {
        match stmt {
            Statement::VarDecl {
                name,
                init,
                is_const,
                line,
            } => {
                if let Some(expr) = init {
                    self.compile_expression(expr)?;
                } else {
                    self.emit_constant(Value::Kosong, *line);
                }
                let is_global_scope = self.states.len() == 1 && self.state().scope_depth == 0;
                self.emit_bind_variable(name, *is_const, is_global_scope, *line)
            }
            Statement::DestructureDecl {
                pattern,
                init,
                is_const,
                line,
            } => {
                self.compile_expression(init)?;
                let is_global_scope = self.states.len() == 1 && self.state().scope_depth == 0;
                if is_global_scope {
                    let temp_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.compile_pattern_bind(pattern, *is_const, true, *line)?;
                    self.pop_locals_until(temp_scope, *line);
                    self.state_mut().scope_depth -= 1;
                } else {
                    self.compile_pattern_bind(pattern, *is_const, false, *line)?;
                }
                Ok(())
            }
            Statement::ExprStatement { expr, line } => {
                self.compile_expression(expr)?;
                self.emit_u8(OpCode::Pop as u8, *line);
                Ok(())
            }
            Statement::ReturnStatement { value, line } => {
                if let Some(val) = value {
                    self.compile_expression(val)?;
                } else {
                    self.emit_constant(Value::Kosong, *line);
                }
                self.emit_u8(OpCode::Kembali as u8, *line);
                Ok(())
            }
            Statement::Block(block) => {
                let scope = self.state().locals.len();
                self.state_mut().scope_depth += 1;
                self.compile_statement_list(&block.statements, block.line)?;
                self.pop_locals_until(scope, block.line);
                self.state_mut().scope_depth -= 1;
                Ok(())
            }
            Statement::IfStatement {
                condition,
                then_branch,
                elif_branches,
                else_branch,
                line,
            } => {
                self.compile_expression(condition)?;
                let then_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);

                let then_scope = self.state().locals.len();
                self.state_mut().scope_depth += 1;
                self.compile_statement_list(&then_branch.statements, *line)?;
                self.pop_locals_until(then_scope, *line);
                self.state_mut().scope_depth -= 1;

                let mut end_jumps = vec![];
                if !elif_branches.is_empty() || else_branch.is_some() {
                    end_jumps.push(self.emit_jump(OpCode::Lompat as u8, *line));
                }
                self.patch_jump(then_jump);

                for (elif_cond, elif_body) in elif_branches {
                    self.compile_expression(elif_cond)?;
                    let elif_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);

                    let elif_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.compile_statement_list(&elif_body.statements, *line)?;
                    self.pop_locals_until(elif_scope, *line);
                    self.state_mut().scope_depth -= 1;

                    end_jumps.push(self.emit_jump(OpCode::Lompat as u8, *line));
                    self.patch_jump(elif_jump);
                }

                if let Some(else_body) = else_branch {
                    let else_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.compile_statement_list(&else_body.statements, *line)?;
                    self.pop_locals_until(else_scope, *line);
                    self.state_mut().scope_depth -= 1;
                }

                for jump in end_jumps {
                    self.patch_jump(jump);
                }
                Ok(())
            }
            Statement::WhileStatement {
                condition,
                body,
                line,
            } => {
                let start_ip = self.current_chunk().code_len();
                let body_scope = self.state().locals.len();
                self.state_mut().loop_stack.push(LoopInfo {
                    continue_ip: Some(start_ip),
                    continue_jumps: Vec::new(),
                    depth: body_scope,
                    break_jumps: Vec::new(),
                });

                self.compile_expression(condition)?;
                let exit_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);

                self.state_mut().scope_depth += 1;
                self.compile_statement_list(&body.statements, *line)?;
                self.pop_locals_until(body_scope, *line);
                self.state_mut().scope_depth -= 1;

                self.emit_loop(start_ip, *line);

                let loop_info = self.state_mut().loop_stack.pop().unwrap();
                self.patch_jump(exit_jump);
                for jump in &loop_info.break_jumps {
                    self.patch_jump(*jump);
                }
                Ok(())
            }
            Statement::ForStatement {
                binding,
                iter,
                body,
                line,
            } => match iter {
                ForIter::Range { start, end } => {
                    let scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    let counter_slot = self.define_local("(counter)".to_string(), *line, false);
                    self.mark_used("(counter)");

                    self.compile_expression(start)?;
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(counter_slot as u16, *line);

                    let start_ip = self.current_chunk().code_len();

                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(counter_slot as u16, *line);
                    self.compile_expression(end)?;
                    self.emit_binary_op(&BinaryOp::KurangSama, *line);
                    let exit_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);

                    let body_scope = self.state().locals.len();
                    self.state_mut().loop_stack.push(LoopInfo {
                        continue_ip: None,
                        continue_jumps: Vec::new(),
                        depth: body_scope,
                        break_jumps: Vec::new(),
                    });

                    self.state_mut().scope_depth += 1;
                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(counter_slot as u16, *line);
                    self.compile_pattern_bind(binding, false, false, *line)?;

                    self.compile_statement_list(&body.statements, *line)?;
                    self.pop_locals_until(body_scope, *line);
                    self.state_mut().scope_depth -= 1;

                    let cont_jumps: Vec<usize> = self
                        .state_mut()
                        .loop_stack
                        .last_mut()
                        .map(|info| std::mem::take(&mut info.continue_jumps))
                        .unwrap_or_default();
                    for jump in cont_jumps {
                        self.patch_jump(jump);
                    }

                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(counter_slot as u16, *line);
                    self.emit_constant(Value::Angka(1.0), *line);
                    self.emit_binary_op(&BinaryOp::Tambah, *line);
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(counter_slot as u16, *line);

                    self.emit_loop(start_ip, *line);

                    let loop_info = self.state_mut().loop_stack.pop().unwrap();
                    self.patch_jump(exit_jump);
                    for jump in &loop_info.break_jumps {
                        self.patch_jump(*jump);
                    }
                    self.pop_locals_until(scope, *line);
                    self.state_mut().scope_depth -= 1;
                    Ok(())
                }
                ForIter::Collection(collection) => {
                    let scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    let tmp = self.define_local("(koleksi)".to_string(), *line, false);
                    self.mark_used("(koleksi)");
                    self.compile_expression(collection)?;
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(tmp as u16, *line);

                    let idx = self.define_local("(indeks)".to_string(), *line, false);
                    self.mark_used("(indeks)");
                    self.emit_constant(Value::Angka(0.0), *line);
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(idx as u16, *line);

                    let start_ip = self.current_chunk().code_len();

                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(idx as u16, *line);
                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(tmp as u16, *line);
                    self.emit_u8(OpCode::PanjangDaftar as u8, *line);
                    self.emit_binary_op(&BinaryOp::KurangDari, *line);
                    let exit_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);

                    let body_scope = self.state().locals.len();
                    self.state_mut().loop_stack.push(LoopInfo {
                        continue_ip: None,
                        continue_jumps: Vec::new(),
                        depth: body_scope,
                        break_jumps: Vec::new(),
                    });

                    self.state_mut().scope_depth += 1;
                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(tmp as u16, *line);
                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(idx as u16, *line);
                    self.emit_u8(OpCode::AmbilIndeks as u8, *line);
                    self.compile_pattern_bind(binding, false, false, *line)?;

                    self.compile_statement_list(&body.statements, *line)?;
                    self.pop_locals_until(body_scope, *line);
                    self.state_mut().scope_depth -= 1;

                    let cont_jumps: Vec<usize> = self
                        .state_mut()
                        .loop_stack
                        .last_mut()
                        .map(|info| std::mem::take(&mut info.continue_jumps))
                        .unwrap_or_default();
                    for jump in cont_jumps {
                        self.patch_jump(jump);
                    }

                    self.emit_u8(OpCode::AmbilLokal as u8, *line);
                    self.emit_u16(idx as u16, *line);
                    self.emit_constant(Value::Angka(1.0), *line);
                    self.emit_binary_op(&BinaryOp::Tambah, *line);
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(idx as u16, *line);

                    self.emit_loop(start_ip, *line);

                    let loop_info = self.state_mut().loop_stack.pop().unwrap();
                    self.patch_jump(exit_jump);
                    for jump in &loop_info.break_jumps {
                        self.patch_jump(*jump);
                    }
                    self.pop_locals_until(scope, *line);
                    self.state_mut().scope_depth -= 1;
                    Ok(())
                }
            },
            Statement::FuncDecl {
                name,
                params,
                body,
                line,
            } => {
                self.state_mut().declared_fns.insert(name.clone());
                self.state_mut().builtin_aliases.remove(name);
                if self.states.len() == 1 && self.state().scope_depth == 0 {
                    let proto = self.compile_function(name, params, body, *line)?;
                    let name_idx = self
                        .current_chunk_mut()
                        .add_constant(Value::Teks(name.clone()));
                    self.emit_closure(proto, *line);
                    self.emit_u8(OpCode::SimpanGlobalNama as u8, *line);
                    self.emit_u16(name_idx, *line);
                } else {
                    let slot = self.define_local(name.clone(), *line, false);
                    self.emit_constant(Value::Kosong, *line);
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(slot as u16, *line);
                    let proto = self.compile_function(name, params, body, *line)?;
                    self.emit_closure(proto, *line);
                    self.emit_u8(OpCode::SimpanLokal as u8, *line);
                    self.emit_u16(slot as u16, *line);
                }
                Ok(())
            }
            Statement::BreakStatement { line } => {
                let Some(depth) = self.state().loop_stack.last().map(|l| l.depth) else {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        *line,
                        0,
                        "'berhenti' di luar loop",
                    ));
                };
                self.emit_pops_down_to(depth, *line);
                let jump = self.emit_jump(OpCode::Lompat as u8, *line);
                if let Some(info) = self.state_mut().loop_stack.last_mut() {
                    info.break_jumps.push(jump);
                }
                Ok(())
            }
            Statement::ContinueStatement { line } => {
                let Some((depth, continue_ip)) = self
                    .state()
                    .loop_stack
                    .last()
                    .map(|l| (l.depth, l.continue_ip))
                else {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        *line,
                        0,
                        "'lanjut' di luar loop",
                    ));
                };
                self.emit_pops_down_to(depth, *line);
                if let Some(target_ip) = continue_ip {
                    self.emit_loop(target_ip, *line);
                } else {
                    let jump = self.emit_jump(OpCode::Lompat as u8, *line);
                    if let Some(info) = self.state_mut().loop_stack.last_mut() {
                        info.continue_jumps.push(jump);
                    }
                }
                Ok(())
            }
            Statement::HapusStatement { target, line } => match target {
                Expr::Index { target, index, .. } => {
                    self.compile_expression(target)?;
                    self.compile_expression(index)?;
                    self.emit_u8(OpCode::HapusIndeks as u8, *line);
                    Ok(())
                }
                Expr::Property { target, name, .. } => {
                    self.compile_expression(target)?;
                    self.emit_constant(Value::Teks(name.clone()), *line);
                    self.emit_u8(OpCode::HapusKunci as u8, *line);
                    Ok(())
                }
                _ => Err(EvernightError::bahaya(
                    "SYNTAX",
                    *line,
                    0,
                    "Target 'hapus' harus berupa indeks daftar atau kunci kamus",
                )),
            },
            Statement::MatchStatement {
                expr,
                cases,
                wildcard,
                default,
                line,
            } => {
                self.compile_expression(expr)?;

                let mut end_jumps = vec![];
                for (pattern, body) in cases {
                    self.emit_u8(OpCode::Dup as u8, *line);
                    self.compile_expression(pattern)?;
                    self.emit_u8(OpCode::SamaDengan as u8, *line);
                    let skip = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);
                    self.emit_u8(OpCode::Pop as u8, *line);

                    let body_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.compile_statement_list(&body.statements, *line)?;
                    self.pop_locals_until(body_scope, *line);
                    self.state_mut().scope_depth -= 1;

                    end_jumps.push(self.emit_jump(OpCode::Lompat as u8, *line));
                    self.patch_jump(skip);
                }

                self.emit_u8(OpCode::Pop as u8, *line);

                let fallback = wildcard.as_ref().or(default.as_ref());
                if let Some(fb) = fallback {
                    let fb_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.compile_statement_list(&fb.statements, *line)?;
                    self.pop_locals_until(fb_scope, *line);
                    self.state_mut().scope_depth -= 1;
                }

                for jump in end_jumps {
                    self.patch_jump(jump);
                }
                Ok(())
            }
            Statement::TryCatchStatement {
                try_block,
                catch_var,
                catch_block,
                finally_block,
                line,
            } => {
                let handler = self.emit_jump(OpCode::BuatHandler as u8, *line);
                let try_scope = self.state().locals.len();
                self.state_mut().scope_depth += 1;
                self.compile_statement_list(&try_block.statements, *line)?;
                self.pop_locals_until(try_scope, *line);
                self.state_mut().scope_depth -= 1;
                self.emit_u8(OpCode::PopHandler as u8, *line);

                let skip = self.emit_jump(OpCode::Lompat as u8, *line);
                self.patch_jump(handler);

                let catch_scope = self.state().locals.len();
                self.state_mut().scope_depth += 1;
                let slot = self.define_local(catch_var.clone(), *line, false);
                self.mark_used(catch_var);
                self.emit_u8(OpCode::SimpanLokal as u8, *line);
                self.emit_u16(slot as u16, *line);
                self.compile_statement_list(&catch_block.statements, *line)?;
                self.pop_locals_until(catch_scope, *line);
                self.state_mut().scope_depth -= 1;
                self.patch_jump(skip);

                if let Some(fb) = finally_block {
                    let fb_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.compile_statement_list(&fb.statements, *line)?;
                    self.pop_locals_until(fb_scope, *line);
                    self.state_mut().scope_depth -= 1;
                }
                Ok(())
            }
            Statement::ThrowStatement { expr, line } => {
                self.compile_expression(expr)?;
                self.emit_u8(OpCode::Lempar as u8, *line);
                Ok(())
            }
            Statement::AssertStatement {
                condition,
                message,
                line,
            } => {
                if let Some(msg) = message {
                    self.compile_expression(msg)?;
                }
                self.compile_expression(condition)?;
                let flag = if message.is_some() { 1u16 } else { 0xFFFF };
                self.emit_u8(OpCode::Pastikan as u8, *line);
                self.emit_u16(flag, *line);
                Ok(())
            }
            Statement::ImportStatement {
                module,
                alias,
                items,
                line,
            } => {
                if let Some(items) = items {
                    if let Some(members) = stdlib_module_members(module.as_str()) {
                        for item in items {
                            if !members.contains(&item.name.as_str()) {
                                return Err(EvernightError::bahaya(
                                    "KEY",
                                    *line,
                                    0,
                                    format!(
                                        "Simbol '{}' tidak ditemukan dalam modul '{}'",
                                        item.name, module
                                    ),
                                ));
                            }
                            if let Some(al) = &item.alias {
                                let st = self.state_mut();
                                st.declared_fns.remove(al);
                                st.builtin_aliases.insert(al.clone(), item.name.clone());
                            }
                        }
                        return Ok(());
                    }

                    self.emit_constant(Value::Teks(module.clone()), *line);
                    self.emit_u8(OpCode::ImporModul as u8, *line);

                    if self.states.len() == 1 && self.state().scope_depth == 0 {
                        for item in items {
                            self.emit_u8(OpCode::Dup as u8, *line);
                            self.emit_constant(Value::Teks(item.name.clone()), *line);
                            self.emit_u8(OpCode::AmbilKunci as u8, *line);
                            let bind_name = item.alias.as_ref().unwrap_or(&item.name);
                            {
                                let st = self.state_mut();
                                st.declared_fns.insert(bind_name.clone());
                                st.builtin_aliases.remove(bind_name);
                            }
                            let bind_idx = self
                                .current_chunk_mut()
                                .add_constant(Value::Teks(bind_name.clone()));
                            self.emit_u8(OpCode::SimpanGlobalNama as u8, *line);
                            self.emit_u16(bind_idx, *line);
                        }
                        self.emit_u8(OpCode::Pop as u8, *line);
                    } else {
                        let mod_slot = self.define_local("(impor_mod)".to_string(), *line, false);
                        self.mark_used("(impor_mod)");
                        self.emit_u8(OpCode::SimpanLokal as u8, *line);
                        self.emit_u16(mod_slot as u16, *line);
                        for item in items {
                            self.emit_u8(OpCode::AmbilLokal as u8, *line);
                            self.emit_u16(mod_slot as u16, *line);
                            self.emit_constant(Value::Teks(item.name.clone()), *line);
                            self.emit_u8(OpCode::AmbilKunci as u8, *line);
                            let bind_name = item.alias.as_ref().unwrap_or(&item.name);
                            {
                                let st = self.state_mut();
                                st.declared_fns.insert(bind_name.clone());
                                st.builtin_aliases.remove(bind_name);
                            }
                            let slot = self.define_local(bind_name.clone(), *line, false);
                            self.emit_u8(OpCode::SimpanLokal as u8, *line);
                            self.emit_u16(slot as u16, *line);
                        }
                    }
                    return Ok(());
                }

                match module.as_str() {
                    "konsol" | "string" | "matematika" | "daftar" | "kamus" | "sistem"
                    | "utilitas" => {}
                    _ => {
                        // Modul berkas, `matra`, dan `json` — di-resolve di VM (lazy-load + cache).
                        let mount = alias.clone().unwrap_or_else(|| {
                            let base = module.rsplit(['/', '\\']).next().unwrap_or(module);
                            base.strip_suffix(".eve").unwrap_or(base).to_string()
                        });
                        self.emit_constant(Value::Teks(module.clone()), *line);
                        self.emit_u8(OpCode::ImporModul as u8, *line);
                        if self.states.len() == 1 && self.state().scope_depth == 0 {
                            let mount_idx = self
                                .current_chunk_mut()
                                .add_constant(Value::Teks(mount.clone()));
                            self.emit_u8(OpCode::SimpanGlobalNama as u8, *line);
                            self.emit_u16(mount_idx, *line);
                        } else {
                            let slot = self.define_local(mount, *line, false);
                            self.emit_u8(OpCode::SimpanLokal as u8, *line);
                            self.emit_u16(slot as u16, *line);
                        }
                    }
                }
                Ok(())
            }
        }
    }
}
