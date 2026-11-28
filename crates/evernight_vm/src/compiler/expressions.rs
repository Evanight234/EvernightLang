use super::*;

fn builtin_id(name: &str) -> Option<u8> {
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
        // Utility functions (62-74)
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
        _ => return None,
    })
}

impl Compiler {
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
            Expr::Identifier { name, line } => {
                // Constants pi & e (global, before local resolution)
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
                        if resolved == "cetak" {
                            for arg in args {
                                self.compile_expression(arg)?;
                            }
                            self.emit_u8(OpCode::Cetak as u8, *line);
                            self.emit_u8(args.len() as u8, *line);
                            return Ok(());
                        }
                        if resolved == "baca" || resolved == "baca_angka" {
                            for arg in args {
                                self.compile_expression(arg)?;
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
                                self.compile_expression(arg)?;
                            }
                            self.emit_u8(OpCode::PanggilBuiltin as u8, *line);
                            self.emit_u8(id, *line);
                            self.emit_u8(args.len() as u8, *line);
                            return Ok(());
                        }
                    }
                }

                self.compile_expression(callee)?;
                for arg in args {
                    self.compile_expression(arg)?;
                }
                self.emit_u8(OpCode::Panggil as u8, *line);
                self.emit_u8(args.len() as u8, *line);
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
                for elem in elements {
                    self.compile_expression(elem)?;
                }
                self.emit_u8(OpCode::BuatDaftar as u8, *line);
                self.emit_u16(elements.len() as u16, *line);
                Ok(())
            }
            Expr::DictLiteral { entries, line } => {
                for (key, value) in entries {
                    self.compile_expression(key)?;
                    self.compile_expression(value)?;
                }
                self.emit_u8(OpCode::BuatKamus as u8, *line);
                self.emit_u16(entries.len() as u16, *line);
                Ok(())
            }
            Expr::FuncExpr { params, body, line } => {
                let proto = self.compile_function("<anonim>", params, body, *line)?;
                self.emit_closure(proto, *line);
                Ok(())
            }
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
                Expr::Slice { .. } => {
                    return Err(EvernightError::bahaya(
                        "SYNTAX",
                        line,
                        0,
                        "Target penugasan tidak mendukung slicing",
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
