use super::*;

pub const BUILTIN_FN_CETAK: u16 = 200;
pub const BUILTIN_FN_BACA: u16 = 201;
pub const BUILTIN_FN_BACA_ANGKA: u16 = 202;
pub const BUILTIN_FN_BERSIHKAN: u16 = 203;
pub const BUILTIN_FN_BASE: u16 = 300;

pub(crate) fn builtin_id(name: &str) -> Option<u8> {
    Some(match name {
        // String functions (0-11)
        "besar" => 0,
        "kecil" => 1,
        "bersih" => 2,
        "potong" => 3,
        "pecah" => 4,
        "gabung" => 5,
        "ganti" => 6,
        "mengandung" => 7,
        "mulai_dengan" => 8,
        "akhir_dengan" => 9,
        "ulang_teks" => 10,
        "format" => 11,
        // Math functions (12-27)
        "akar" => 12,
        "pangkat" => 13,
        "bulat_bawah" => 14,
        "bulat_atas" => 15,
        "pembulatan" => 16,
        "bundar" => 17,
        "mutlak" => 18,
        "abs" => 19,
        "acak_antara" => 20,
        "log" => 21,
        "faktorial" => 22,
        "min" => 23,
        "max" => 24,
        "sin" => 25,
        "cos" => 26,
        "tan" => 27,
        // List functions (28-43)
        "tambah" => 28,
        "sisip" => 29,
        "hapus" => 30,
        "urutkan" => 31,
        "balik" => 32,
        "unik" => 33,
        "jumlah" => 34,
        "rata_rata" => 35,
        "gabung_larik" => 36,
        "iris" => 37,
        "cari" => 38,
        "ada" => 39,
        "peta" => 40,
        "saring" => 41,
        "lipat" => 42,
        "setiap" => 43,
        // Dictionary functions (44-51)
        "kunci" => 44,
        "nilai" => 45,
        "pasangan" => 46,
        "ada_kunci" => 47,
        "hapus_kunci" => 48,
        "dapatkan" => 49,
        "setel" => 50,
        "gabung_objek" => 51,
        // System functions (52-61)
        "baca_file" => 52,
        "tulis_file" => 53,
        "ada_file" => 54,
        "env" => 55,
        "atur_env" => 56,
        "waktu_sekarang" => 57,
        "tanggal_sekarang" => 58,
        "format_tanggal" => 59,
        "tunda" => 60,
        "selisih_waktu" => 61,
        // Utility functions (62-76)
        "adalah_angka" => 62,
        "adalah_teks" => 63,
        "adalah_daftar" => 64,
        "adalah_kamus" => 65,
        "ke_boolean" => 66,
        "e_boolean" => 67,
        "ke_larik" => 68,
        "salin" => 69,
        "angka" => 70,
        "teks" => 71,
        "bolean" => 72,
        "daftar" => 73,
        "kamus" => 74,
        "argumen" => 75,
        "panjang" => 76,
        _ => return None,
    })
}

fn stmt_defines_locals(stmt: &Statement) -> bool {
    match stmt {
        Statement::VarDecl { .. }
        | Statement::DestructureDecl { .. }
        | Statement::FuncDecl { .. }
        | Statement::ForStatement { .. }
        | Statement::TryCatchStatement { .. }
        | Statement::ImportStatement { .. } => true,
        Statement::IfStatement {
            then_branch,
            elif_branches,
            else_branch,
            ..
        } => {
            block_needs_locals_frame(then_branch)
                || elif_branches
                    .iter()
                    .any(|(_, b)| block_needs_locals_frame(b))
                || else_branch.as_ref().is_some_and(block_needs_locals_frame)
        }
        Statement::MatchStatement {
            cases,
            wildcard,
            default,
            ..
        } => {
            cases.iter().any(|(_, b)| block_needs_locals_frame(b))
                || wildcard.as_ref().is_some_and(block_needs_locals_frame)
                || default.as_ref().is_some_and(block_needs_locals_frame)
        }
        Statement::WhileStatement { body, .. } => block_needs_locals_frame(body),
        Statement::Block(b) => block_needs_locals_frame(b),
        _ => false,
    }
}

fn block_needs_locals_frame(block: &Block) -> bool {
    block.statements.iter().any(stmt_defines_locals)
}

impl Compiler {
    fn compile_call_args_list(
        &mut self,
        args: &[CallArg],
        line: usize,
    ) -> Result<(), EvernightError> {
        self.emit_u8(OpCode::BuatDaftar as u8, line);
        self.emit_u16(0, line);
        for arg in args {
            match arg {
                CallArg::Positional(e) => {
                    self.emit_u8(OpCode::Dup as u8, line);
                    self.compile_expression(e)?;
                    self.emit_u8(OpCode::TambahDaftar as u8, line);
                    self.emit_u8(OpCode::Pop as u8, line);
                }
                CallArg::Spread(e) => {
                    self.compile_expression(e)?;
                    self.emit_u8(OpCode::SebarDaftar as u8, line);
                }
            }
        }
        Ok(())
    }

    fn compile_if_branch(&mut self, branch: &IfBranch, line: usize) -> Result<(), EvernightError> {
        match branch {
            IfBranch::Expr(e) => self.compile_expression(e),
            IfBranch::Block(block) => {
                if block_needs_locals_frame(block) {
                    let transformed_stmts =
                        if let Some(Statement::ExprStatement { expr, line: el }) =
                            block.statements.last()
                        {
                            let mut v = block.statements[..block.statements.len() - 1].to_vec();
                            v.push(Statement::ReturnStatement {
                                value: Some(expr.clone()),
                                line: *el,
                            });
                            v
                        } else {
                            block.statements.clone()
                        };
                    let wrapped = Block {
                        statements: transformed_stmts,
                        line: block.line,
                    };
                    let proto = self.compile_function("<jika_blok>", &[], &wrapped, line)?;
                    self.emit_closure(proto, line);
                    self.emit_u8(OpCode::Panggil as u8, line);
                    self.emit_u8(0, line);
                    Ok(())
                } else if block.statements.is_empty() {
                    self.emit_constant(Value::Kosong, line);
                    Ok(())
                } else {
                    let len = block.statements.len();
                    if let Statement::ExprStatement { expr, .. } = &block.statements[len - 1] {
                        self.compile_statement_list(&block.statements[..len - 1], line)?;
                        self.compile_expression(expr)?;
                    } else {
                        self.compile_statement_list(&block.statements, line)?;
                        self.emit_constant(Value::Kosong, line);
                    }
                    Ok(())
                }
            }
        }
    }

    fn compile_comprehension(
        &mut self,
        is_dict: bool,
        binding: &Pattern,
        iter: &ForIter,
        filter: Option<&Expr>,
        emit_body: impl FnOnce(&mut Self, u16, usize) -> Result<(), EvernightError>,
        line: usize,
    ) -> Result<(), EvernightError> {
        let mut fs = FuncState::new();
        fs.declared_fns = self.state().declared_fns.clone();
        fs.builtin_aliases = self.state().builtin_aliases.clone();
        self.states.push(fs);

        let result = (|| -> Result<(), EvernightError> {
            let res_slot = self.define_local("(komp_hasil)".to_string(), line, false);
            self.mark_used("(komp_hasil)");
            if is_dict {
                self.emit_u8(OpCode::BuatKamus as u8, line);
            } else {
                self.emit_u8(OpCode::BuatDaftar as u8, line);
            }
            self.emit_u16(0, line);
            self.emit_u8(OpCode::SimpanLokal as u8, line);
            self.emit_u16(res_slot as u16, line);

            let iter_scope = self.state().locals.len();
            self.state_mut().scope_depth += 1;

            match iter {
                ForIter::Range { start, end } => {
                    let counter_slot = self.define_local("(counter)".to_string(), line, false);
                    self.mark_used("(counter)");

                    self.compile_expression(start)?;
                    self.emit_u8(OpCode::SimpanLokal as u8, line);
                    self.emit_u16(counter_slot as u16, line);

                    let start_ip = self.current_chunk().code_len();

                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(counter_slot as u16, line);
                    self.compile_expression(end)?;
                    self.emit_binary_op(&BinaryOp::KurangSama, line);
                    let exit_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, line);

                    let body_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(counter_slot as u16, line);
                    self.compile_pattern_bind(binding, false, false, line)?;

                    let mut filter_jump = None;
                    if let Some(f_expr) = filter {
                        self.compile_expression(f_expr)?;
                        filter_jump = Some(self.emit_jump(OpCode::LompatJikaSalah as u8, line));
                    }

                    emit_body(self, res_slot as u16, line)?;

                    if let Some(fj) = filter_jump {
                        self.patch_jump(fj);
                    }

                    self.pop_locals_until(body_scope, line);
                    self.state_mut().scope_depth -= 1;

                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(counter_slot as u16, line);
                    self.emit_constant(Value::Angka(1.0), line);
                    self.emit_binary_op(&BinaryOp::Tambah, line);
                    self.emit_u8(OpCode::SimpanLokal as u8, line);
                    self.emit_u16(counter_slot as u16, line);

                    self.emit_loop(start_ip, line);
                    self.patch_jump(exit_jump);
                }
                ForIter::Collection(collection) => {
                    let tmp = self.define_local("(koleksi)".to_string(), line, false);
                    self.mark_used("(koleksi)");
                    self.compile_expression(collection)?;
                    self.emit_u8(OpCode::SimpanLokal as u8, line);
                    self.emit_u16(tmp as u16, line);

                    let idx = self.define_local("(indeks)".to_string(), line, false);
                    self.mark_used("(indeks)");
                    self.emit_constant(Value::Angka(0.0), line);
                    self.emit_u8(OpCode::SimpanLokal as u8, line);
                    self.emit_u16(idx as u16, line);

                    let start_ip = self.current_chunk().code_len();

                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(idx as u16, line);
                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(tmp as u16, line);
                    self.emit_u8(OpCode::PanjangDaftar as u8, line);
                    self.emit_binary_op(&BinaryOp::KurangDari, line);
                    let exit_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, line);

                    let body_scope = self.state().locals.len();
                    self.state_mut().scope_depth += 1;
                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(tmp as u16, line);
                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(idx as u16, line);
                    self.emit_u8(OpCode::AmbilIndeks as u8, line);
                    self.compile_pattern_bind(binding, false, false, line)?;

                    let mut filter_jump = None;
                    if let Some(f_expr) = filter {
                        self.compile_expression(f_expr)?;
                        filter_jump = Some(self.emit_jump(OpCode::LompatJikaSalah as u8, line));
                    }

                    emit_body(self, res_slot as u16, line)?;

                    if let Some(fj) = filter_jump {
                        self.patch_jump(fj);
                    }

                    self.pop_locals_until(body_scope, line);
                    self.state_mut().scope_depth -= 1;

                    self.emit_u8(OpCode::AmbilLokal as u8, line);
                    self.emit_u16(idx as u16, line);
                    self.emit_constant(Value::Angka(1.0), line);
                    self.emit_binary_op(&BinaryOp::Tambah, line);
                    self.emit_u8(OpCode::SimpanLokal as u8, line);
                    self.emit_u16(idx as u16, line);

                    self.emit_loop(start_ip, line);
                    self.patch_jump(exit_jump);
                }
            }

            self.pop_locals_until(iter_scope, line);
            self.state_mut().scope_depth -= 1;

            self.emit_u8(OpCode::AmbilLokal as u8, line);
            self.emit_u16(res_slot as u16, line);
            self.emit_u8(OpCode::Kembali as u8, line);
            self.emit_u8(OpCode::Henti as u8, line);
            Ok(())
        })();

        let finished = self.states.pop().unwrap();
        result?;

        let upvalue_descs = finished
            .upvalues
            .into_iter()
            .map(|u| UpvalueDesc {
                is_local: u.is_local,
                index: u.index,
            })
            .collect();

        let proto = Rc::new(FunctionProto {
            name: "<komp>".to_string(),
            arity: 0,
            min_arity: 0,
            is_variadic: false,
            default_offsets: vec![0],
            chunk: Rc::new(finished.chunk),
            upvalue_descs,
        });

        self.emit_closure(proto, line);
        self.emit_u8(OpCode::Panggil as u8, line);
        self.emit_u8(0, line);
        Ok(())
    }

    pub(crate) fn compile_expression(&mut self, expr: &Expr) -> Result<(), EvernightError> {
        match expr {
            Expr::Literal { value: lit, line } => {
                let val = match lit {
                    LiteralValue::Angka(n) => Value::Angka(*n),
                    LiteralValue::Teks(s) => Value::Teks(s.clone()),
                    LiteralValue::Bolean(b) => Value::Bolean(*b),
                    LiteralValue::Kosong => Value::Kosong,
                };
                self.emit_constant(val, *line);
                Ok(())
            }
            Expr::StringInterp { parts, line } => {
                if parts.is_empty() {
                    self.emit_constant(Value::Teks(String::new()), *line);
                    return Ok(());
                }
                for part in parts {
                    match part {
                        InterpPart::Teks(s) => {
                            self.emit_constant(Value::Teks(s.clone()), *line);
                        }
                        InterpPart::Ekspresi(e) => {
                            self.compile_expression(e)?;
                        }
                    }
                }
                self.emit_u8(OpCode::GabungTeks as u8, *line);
                self.emit_u16(parts.len() as u16, *line);
                Ok(())
            }
            Expr::Identifier { name, line } => {
                let resolved_const = self
                    .state()
                    .builtin_aliases
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| name.clone());
                let loc = self.resolve_var(name);
                if (resolved_const == "pi" || resolved_const == "e")
                    && matches!(loc, VarLocation::Global)
                    && !self.state().declared_fns.contains(name)
                {
                    let val = if resolved_const == "pi" {
                        std::f64::consts::PI
                    } else {
                        std::f64::consts::E
                    };
                    self.emit_constant(Value::Angka(val), *line);
                    return Ok(());
                }

                match loc {
                    VarLocation::Local { slot, .. } => {
                        self.note_read(name);
                        self.emit_u8(OpCode::AmbilLokal as u8, *line);
                        self.emit_u16(slot, *line);
                    }
                    VarLocation::Upvalue { slot, .. } => {
                        self.emit_u8(OpCode::AmbilUpvalue as u8, *line);
                        self.emit_u16(slot, *line);
                    }
                    VarLocation::Global => {
                        let name_idx = self
                            .current_chunk_mut()
                            .add_constant(Value::Teks(name.clone()));
                        self.emit_u8(OpCode::AmbilGlobalNama as u8, *line);
                        self.emit_u16(name_idx, *line);
                    }
                }
                Ok(())
            }
            Expr::Binary {
                left,
                op,
                right,
                line,
            } => {
                match op {
                    BinaryOp::Dan => {
                        self.compile_expression(left)?;
                        let jump_false_1 = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);
                        self.compile_expression(right)?;
                        let jump_false_2 = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);
                        self.emit_constant(Value::Bolean(true), *line);
                        let jump_end = self.emit_jump(OpCode::Lompat as u8, *line);
                        self.patch_jump(jump_false_1);
                        self.patch_jump(jump_false_2);
                        self.emit_constant(Value::Bolean(false), *line);
                        self.patch_jump(jump_end);
                    }
                    BinaryOp::Atau => {
                        self.compile_expression(left)?;
                        let jump_true_1 = self.emit_jump(OpCode::LompatJikaBenar as u8, *line);
                        self.compile_expression(right)?;
                        let jump_true_2 = self.emit_jump(OpCode::LompatJikaBenar as u8, *line);
                        self.emit_constant(Value::Bolean(false), *line);
                        let jump_end = self.emit_jump(OpCode::Lompat as u8, *line);
                        self.patch_jump(jump_true_1);
                        self.patch_jump(jump_true_2);
                        self.emit_constant(Value::Bolean(true), *line);
                        self.patch_jump(jump_end);
                    }
                    BinaryOp::BukanDalam => {
                        self.compile_expression(left)?;
                        self.compile_expression(right)?;
                        self.emit_u8(OpCode::Dalam as u8, *line);
                        self.emit_u8(OpCode::Bukan as u8, *line);
                    }
                    _ => {
                        self.compile_expression(left)?;
                        self.compile_expression(right)?;
                        self.emit_binary_op(op, *line);
                    }
                }
                Ok(())
            }
            Expr::Unary {
                op,
                expr: inner,
                line,
            } => {
                self.compile_expression(inner)?;
                match op {
                    UnaryOp::Minus => {
                        self.emit_u8(OpCode::Negatif as u8, *line);
                    }
                    UnaryOp::Bukan => {
                        self.emit_u8(OpCode::Bukan as u8, *line);
                    }
                }
                Ok(())
            }
            Expr::Assign {
                target,
                op,
                value,
                line,
            } => self.compile_assign(target, op, value, *line),
            Expr::Call { callee, args, line } => {
                let has_spread = args.iter().any(|a| matches!(a, CallArg::Spread(_)));

                if let Expr::Identifier { name, .. } = callee.as_ref() {
                    let shadowed = !matches!(self.resolve_var(name), VarLocation::Global)
                        || self.state().declared_fns.contains(name);
                    if !shadowed {
                        let resolved = self
                            .state()
                            .builtin_aliases
                            .get(name)
                            .cloned()
                            .unwrap_or_else(|| name.clone());

                        if !has_spread {
                            if resolved == "cetak" {
                                for arg in args {
                                    let CallArg::Positional(e) = arg else {
                                        unreachable!();
                                    };
                                    self.compile_expression(e)?;
                                }
                                self.emit_u8(OpCode::Cetak as u8, *line);
                                self.emit_u8(args.len() as u8, *line);
                                return Ok(());
                            }
                            if resolved == "baca" || resolved == "baca_angka" {
                                for arg in args {
                                    let CallArg::Positional(e) = arg else {
                                        unreachable!();
                                    };
                                    self.compile_expression(e)?;
                                }
                                let op = if resolved == "baca" {
                                    OpCode::Baca
                                } else {
                                    OpCode::BacaAngka
                                };
                                self.emit_u8(op as u8, *line);
                                self.emit_u8(args.len() as u8, *line);
                                return Ok(());
                            }
                            if resolved == "bersihkan" {
                                self.emit_u8(OpCode::Bersihkan as u8, *line);
                                return Ok(());
                            }
                            if let Some(id) = builtin_id(&resolved) {
                                for arg in args {
                                    let CallArg::Positional(e) = arg else {
                                        unreachable!();
                                    };
                                    self.compile_expression(e)?;
                                }
                                self.emit_u8(OpCode::PanggilBuiltin as u8, *line);
                                self.emit_u8(id, *line);
                                self.emit_u8(args.len() as u8, *line);
                                return Ok(());
                            }
                        } else {
                            let fn_asli_id = match resolved.as_str() {
                                "cetak" => Some(BUILTIN_FN_CETAK),
                                "baca" => Some(BUILTIN_FN_BACA),
                                "baca_angka" => Some(BUILTIN_FN_BACA_ANGKA),
                                "bersihkan" => Some(BUILTIN_FN_BERSIHKAN),
                                other => builtin_id(other).map(|bid| BUILTIN_FN_BASE + bid as u16),
                            };
                            if let Some(id) = fn_asli_id {
                                self.emit_constant(Value::FungsiAsli { name: resolved, id }, *line);
                                self.compile_call_args_list(args, *line)?;
                                self.emit_u8(OpCode::PanggilSebar as u8, *line);
                                return Ok(());
                            }
                        }
                    }
                }

                self.compile_expression(callee)?;
                if !has_spread {
                    for arg in args {
                        let CallArg::Positional(e) = arg else {
                            unreachable!();
                        };
                        self.compile_expression(e)?;
                    }
                    self.emit_u8(OpCode::Panggil as u8, *line);
                    self.emit_u8(args.len() as u8, *line);
                } else {
                    self.compile_call_args_list(args, *line)?;
                    self.emit_u8(OpCode::PanggilSebar as u8, *line);
                }
                Ok(())
            }
            Expr::Index {
                target,
                index,
                line,
            } => {
                self.compile_expression(target)?;
                self.compile_expression(index)?;
                self.emit_u8(OpCode::AmbilIndeks as u8, *line);
                Ok(())
            }
            Expr::Slice {
                target,
                start,
                end,
                step,
                line,
            } => {
                self.compile_expression(target)?;
                if let Some(s) = start {
                    self.compile_expression(s)?;
                } else {
                    self.emit_constant(Value::Kosong, *line);
                }
                if let Some(e) = end {
                    self.compile_expression(e)?;
                } else {
                    self.emit_constant(Value::Kosong, *line);
                }
                if let Some(st) = step {
                    self.compile_expression(st)?;
                } else {
                    self.emit_constant(Value::Kosong, *line);
                }
                self.emit_u8(OpCode::AmbilIris as u8, *line);
                Ok(())
            }
            Expr::Property { target, name, line } => {
                self.compile_expression(target)?;
                self.emit_constant(Value::Teks(name.clone()), *line);
                self.emit_u8(OpCode::AmbilKunci as u8, *line);
                Ok(())
            }
            Expr::ArrayLiteral { elements, line } => {
                let has_spread = elements.iter().any(|e| matches!(e, ArrayElem::Spread(_)));
                if !has_spread {
                    for elem in elements {
                        let ArrayElem::Item(e) = elem else {
                            unreachable!();
                        };
                        self.compile_expression(e)?;
                    }
                    self.emit_u8(OpCode::BuatDaftar as u8, *line);
                    self.emit_u16(elements.len() as u16, *line);
                } else {
                    self.emit_u8(OpCode::BuatDaftar as u8, *line);
                    self.emit_u16(0, *line);
                    for elem in elements {
                        match elem {
                            ArrayElem::Item(e) => {
                                self.emit_u8(OpCode::Dup as u8, *line);
                                self.compile_expression(e)?;
                                self.emit_u8(OpCode::TambahDaftar as u8, *line);
                                self.emit_u8(OpCode::Pop as u8, *line);
                            }
                            ArrayElem::Spread(e) => {
                                self.compile_expression(e)?;
                                self.emit_u8(OpCode::SebarDaftar as u8, *line);
                            }
                        }
                    }
                }
                Ok(())
            }
            Expr::DictLiteral { entries, line } => {
                let has_spread = entries.iter().any(|e| matches!(e, DictEntry::Spread(_)));
                if !has_spread {
                    for entry in entries {
                        let DictEntry::Pair(key, value) = entry else {
                            unreachable!();
                        };
                        self.compile_expression(key)?;
                        self.compile_expression(value)?;
                    }
                    self.emit_u8(OpCode::BuatKamus as u8, *line);
                    self.emit_u16(entries.len() as u16, *line);
                } else {
                    self.emit_u8(OpCode::BuatKamus as u8, *line);
                    self.emit_u16(0, *line);
                    for entry in entries {
                        match entry {
                            DictEntry::Pair(key, value) => {
                                self.emit_u8(OpCode::Dup as u8, *line);
                                self.compile_expression(key)?;
                                self.compile_expression(value)?;
                                self.emit_u8(OpCode::SimpanKunci as u8, *line);
                                self.emit_u8(OpCode::Pop as u8, *line);
                            }
                            DictEntry::Spread(e) => {
                                self.compile_expression(e)?;
                                self.emit_u8(OpCode::SebarKamus as u8, *line);
                            }
                        }
                    }
                }
                Ok(())
            }
            Expr::FuncExpr { params, body, line } => {
                let proto = self.compile_function("<anonim>", params, body, *line)?;
                self.emit_closure(proto, *line);
                Ok(())
            }
            Expr::IfExpr {
                condition,
                then_branch,
                elif_branches,
                else_branch,
                line,
            } => {
                self.compile_expression(condition)?;
                let then_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);
                self.compile_if_branch(then_branch, *line)?;
                let mut end_jumps = vec![self.emit_jump(OpCode::Lompat as u8, *line)];
                self.patch_jump(then_jump);

                for (elif_cond, elif_branch) in elif_branches {
                    self.compile_expression(elif_cond)?;
                    let elif_jump = self.emit_jump(OpCode::LompatJikaSalah as u8, *line);
                    self.compile_if_branch(elif_branch, *line)?;
                    end_jumps.push(self.emit_jump(OpCode::Lompat as u8, *line));
                    self.patch_jump(elif_jump);
                }

                self.compile_if_branch(else_branch, *line)?;
                for j in end_jumps {
                    self.patch_jump(j);
                }
                Ok(())
            }
            Expr::NullCoalesce { left, right, line } => {
                self.compile_expression(left)?;
                let jump_not_null = self.emit_jump(OpCode::LompatJikaBukanKosong as u8, *line);
                self.emit_u8(OpCode::Pop as u8, *line);
                self.compile_expression(right)?;
                self.patch_jump(jump_not_null);
                Ok(())
            }
            Expr::OptionalChain { base, steps, .. } => {
                self.compile_expression(base)?;
                let mut nil_jumps = Vec::new();

                for step in steps {
                    if step.is_optional {
                        nil_jumps.push(self.emit_jump(OpCode::LompatJikaKosong as u8, step.line));
                    }
                    match &step.kind {
                        OptionalKind::Property(name) => {
                            self.emit_constant(Value::Teks(name.clone()), step.line);
                            self.emit_u8(OpCode::AmbilKunci as u8, step.line);
                        }
                        OptionalKind::Index(idx_expr) => {
                            self.compile_expression(idx_expr)?;
                            self.emit_u8(OpCode::AmbilIndeks as u8, step.line);
                        }
                        OptionalKind::Slice {
                            start,
                            end,
                            step: st,
                        } => {
                            if let Some(s) = start {
                                self.compile_expression(s)?;
                            } else {
                                self.emit_constant(Value::Kosong, step.line);
                            }
                            if let Some(e) = end {
                                self.compile_expression(e)?;
                            } else {
                                self.emit_constant(Value::Kosong, step.line);
                            }
                            if let Some(stp) = st {
                                self.compile_expression(stp)?;
                            } else {
                                self.emit_constant(Value::Kosong, step.line);
                            }
                            self.emit_u8(OpCode::AmbilIris as u8, step.line);
                        }
                        OptionalKind::Call(args) => {
                            let has_spread = args.iter().any(|a| matches!(a, CallArg::Spread(_)));
                            if !has_spread {
                                for arg in args {
                                    let CallArg::Positional(e) = arg else {
                                        unreachable!();
                                    };
                                    self.compile_expression(e)?;
                                }
                                self.emit_u8(OpCode::Panggil as u8, step.line);
                                self.emit_u8(args.len() as u8, step.line);
                            } else {
                                self.compile_call_args_list(args, step.line)?;
                                self.emit_u8(OpCode::PanggilSebar as u8, step.line);
                            }
                        }
                    }
                }

                for j in nil_jumps {
                    self.patch_jump(j);
                }
                Ok(())
            }
            Expr::ListComp {
                element,
                binding,
                iter,
                filter,
                line,
            } => self.compile_comprehension(
                false,
                binding,
                iter,
                filter.as_deref(),
                |this, res_slot, l| {
                    this.emit_u8(OpCode::AmbilLokal as u8, l);
                    this.emit_u16(res_slot, l);
                    this.compile_expression(element)?;
                    this.emit_u8(OpCode::TambahDaftar as u8, l);
                    this.emit_u8(OpCode::Pop as u8, l);
                    Ok(())
                },
                *line,
            ),
            Expr::DictComp {
                key,
                value,
                binding,
                iter,
                filter,
                line,
            } => self.compile_comprehension(
                true,
                binding,
                iter,
                filter.as_deref(),
                |this, res_slot, l| {
                    this.emit_u8(OpCode::AmbilLokal as u8, l);
                    this.emit_u16(res_slot, l);
                    this.compile_expression(key)?;
                    this.compile_expression(value)?;
                    this.emit_u8(OpCode::SimpanKunci as u8, l);
                    this.emit_u8(OpCode::Pop as u8, l);
                    Ok(())
                },
                *line,
            ),
        }
    }

    fn compile_assign(
        &mut self,
        target: &Expr,
        op: &AssignOp,
        value: &Expr,
        line: usize,
    ) -> Result<(), EvernightError> {
        if op == &AssignOp::Assign {
            self.compile_expression(value)?;
            self.emit_u8(OpCode::Dup as u8, line);
            match target {
                Expr::Identifier { name, .. } => match self.resolve_var(name) {
                    VarLocation::Local { slot, is_const } => {
                        if is_const {
                            return Err(EvernightError::bahaya(
                                "VARIABLE",
                                line,
                                0,
                                format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            ));
                        }
                        self.emit_u8(OpCode::SimpanLokal as u8, line);
                        self.emit_u16(slot, line);
                    }
                    VarLocation::Upvalue { slot, is_const } => {
                        if is_const {
                            return Err(EvernightError::bahaya(
                                "VARIABLE",
                                line,
                                0,
                                format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            ));
                        }
                        self.emit_u8(OpCode::SimpanUpvalue as u8, line);
                        self.emit_u16(slot, line);
                    }
                    VarLocation::Global => {
                        let name_idx = self
                            .current_chunk_mut()
                            .add_constant(Value::Teks(name.clone()));
                        self.emit_u8(OpCode::SimpanGlobalNama as u8, line);
                        self.emit_u16(name_idx, line);
                    }
                },
                Expr::Index { target, index, .. } => {
                    self.compile_expression(target)?;
                    self.compile_expression(index)?;
                    self.compile_expression(value)?;
                    self.emit_u8(OpCode::SimpanIndeks as u8, line);
                }
                Expr::Slice { .. } | Expr::OptionalChain { .. } => {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        line,
                        0,
                        "Target penugasan tidak mendukung slicing atau optional chaining",
                    ))
                }
                Expr::Property { target, name, .. } => {
                    self.compile_expression(target)?;
                    self.emit_constant(Value::Teks(name.clone()), line);
                    self.compile_expression(value)?;
                    self.emit_u8(OpCode::SimpanKunci as u8, line);
                }
                _ => {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        line,
                        0,
                        "Target penugasan harus berupa variabel, indeks, atau properti",
                    ))
                }
            }
            return Ok(());
        }

        let bin = match op {
            AssignOp::TambahAssign => Some(BinaryOp::Tambah),
            AssignOp::KurangAssign => Some(BinaryOp::Kurang),
            AssignOp::KaliAssign => Some(BinaryOp::Kali),
            AssignOp::BagiAssign => Some(BinaryOp::Bagi),
            AssignOp::Assign => None,
        };
        let Some(bin) = bin else {
            return Err(EvernightError::bahaya(
                "SYNTAX",
                line,
                0,
                "Operator penugasan tidak dikenal",
            ));
        };

        let (loc, name_opt) = match target {
            Expr::Identifier { name, .. } => {
                let loc = self.resolve_var(name);
                match loc {
                    VarLocation::Local { slot, is_const } => {
                        if is_const {
                            return Err(EvernightError::bahaya(
                                "VARIABLE",
                                line,
                                0,
                                format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            ));
                        }
                        self.note_read(name);
                        self.emit_u8(OpCode::AmbilLokal as u8, line);
                        self.emit_u16(slot, line);
                    }
                    VarLocation::Upvalue { slot, is_const } => {
                        if is_const {
                            return Err(EvernightError::bahaya(
                                "VARIABLE",
                                line,
                                0,
                                format!("Tidak dapat mengubah nilai konstanta 'tetap' '{}'!", name),
                            ));
                        }
                        self.emit_u8(OpCode::AmbilUpvalue as u8, line);
                        self.emit_u16(slot, line);
                    }
                    VarLocation::Global => {
                        let name_idx = self
                            .current_chunk_mut()
                            .add_constant(Value::Teks(name.clone()));
                        self.emit_u8(OpCode::AmbilGlobalNama as u8, line);
                        self.emit_u16(name_idx, line);
                    }
                }
                (loc, name.clone())
            }
            _ => {
                return Err(EvernightError::bahaya(
                    "SYNTAX",
                    line,
                    0,
                    "Target penugasan harus berupa variabel",
                ))
            }
        };

        self.compile_expression(value)?;
        self.emit_binary_op(&bin, line);
        self.emit_u8(OpCode::Dup as u8, line);

        match loc {
            VarLocation::Local { slot, .. } => {
                self.emit_u8(OpCode::SimpanLokal as u8, line);
                self.emit_u16(slot, line);
            }
            VarLocation::Upvalue { slot, .. } => {
                self.emit_u8(OpCode::SimpanUpvalue as u8, line);
                self.emit_u16(slot, line);
            }
            VarLocation::Global => {
                let name_idx = self.current_chunk_mut().add_constant(Value::Teks(name_opt));
                self.emit_u8(OpCode::SimpanGlobalNama as u8, line);
                self.emit_u16(name_idx, line);
            }
        }
        Ok(())
    }
}
