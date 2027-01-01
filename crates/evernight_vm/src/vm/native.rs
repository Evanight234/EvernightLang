use super::*;
impl Vm {
    pub(super) fn panggil_fungsi_asli(
        &mut self,

        rchunk: &Rc<Chunk>,

        id: u16,

        name: &str,

        args: Vec<Value>,

        line: usize,
    ) -> Result<(), EvernightError> {
        match id {
            crate::matra::MATRA_FN_LARIK => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "larik() memerlukan minimal 1 argumen", line);
                }

                let mut arr = match MatraArray::dari_value(&args[0]) {
                    Ok(a) => a,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                if args.len() > 1 {
                    let shape = match parse_bentuk_args(&args, 1) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    arr = match arr.ubah_bentuk(&shape) {
                        Ok(a) => a,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    };
                }

                self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                Ok(())
            }

            crate::matra::MATRA_FN_NOL => {
                let shape = match parse_bentuk_args(&args, 0) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                let arr = MatraArray::nol(&shape);

                self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                Ok(())
            }

            crate::matra::MATRA_FN_SATU => {
                let shape = match parse_bentuk_args(&args, 0) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                let arr = MatraArray::satu(&shape);

                self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                Ok(())
            }

            crate::matra::MATRA_FN_PENUH => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "penuh() memerlukan argumen bentuk dan nilai",
                        line,
                    );
                }

                let (shape, val) = if let Value::Daftar(_) = &args[0] {
                    let s = match parse_bentuk_args(&args[..1], 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    let v = match &args[1] {
                        Value::Angka(n) => *n,

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Nilai penuh harus berupa angka",
                                line,
                            )
                        }
                    };

                    (s, v)
                } else {
                    let v = match args.last().unwrap() {
                        Value::Angka(n) => *n,

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Nilai penuh harus berupa angka",
                                line,
                            )
                        }
                    };

                    let s = match parse_bentuk_args(&args[..args.len() - 1], 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    (s, v)
                };

                let arr = MatraArray::penuh(&shape, val);

                self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                Ok(())
            }

            crate::matra::MATRA_FN_RENTANG => {
                let (mulai, selesai, langkah) = match args.len() {
                    0 => {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "rentang() memerlukan minimal 1 argumen",
                            line,
                        )
                    }

                    1 => {
                        let sel = match args[0] {
                            Value::Angka(n) => n,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Batas rentang harus berupa angka",
                                    line,
                                )
                            }
                        };

                        (0.0, sel, 1.0)
                    }

                    2 => {
                        let mul = match args[0] {
                            Value::Angka(n) => n,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Batas mulai harus berupa angka",
                                    line,
                                )
                            }
                        };

                        let sel = match args[1] {
                            Value::Angka(n) => n,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Batas selesai harus berupa angka",
                                    line,
                                )
                            }
                        };

                        (mul, sel, 1.0)
                    }

                    _ => {
                        let mul = match args[0] {
                            Value::Angka(n) => n,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Batas mulai harus berupa angka",
                                    line,
                                )
                            }
                        };

                        let sel = match args[1] {
                            Value::Angka(n) => n,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Batas selesai harus berupa angka",
                                    line,
                                )
                            }
                        };

                        let lkg = match args[2] {
                            Value::Angka(n) => n,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Langkah rentang harus berupa angka",
                                    line,
                                )
                            }
                        };

                        (mul, sel, lkg)
                    }
                };

                match MatraArray::rentang(mulai, selesai, langkah) {
                    Ok(arr) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_SPASI_LINEAR => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "spasi_linear() memerlukan minimal argumen mulai dan selesai",
                        line,
                    );
                }

                let mulai = match args[0] {
                    Value::Angka(n) => n,

                    _ => {
                        return self.raise(rchunk, "TYPE", "Argumen mulai harus berupa angka", line)
                    }
                };

                let selesai = match args[1] {
                    Value::Angka(n) => n,

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen selesai harus berupa angka",
                            line,
                        )
                    }
                };

                let jumlah = if let Some(j_val) = args.get(2) {
                    match j_val {
                        Value::Angka(n) => {
                            if *n < 0.0 || n.fract() != 0.0 {
                                return self.raise(
                                    rchunk,
                                    "ARG",
                                    "Jumlah titik harus bilangan bulat positif",
                                    line,
                                );
                            }

                            *n as usize
                        }

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Jumlah titik harus berupa angka",
                                line,
                            )
                        }
                    }
                } else {
                    50
                };

                match MatraArray::spasi_linear(mulai, selesai, jumlah) {
                    Ok(arr) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_IDENTITAS => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "identitas() memerlukan ukuran N", line);
                }

                let n = match args[0] {
                    Value::Angka(num) => {
                        if num < 0.0 || num.fract() != 0.0 {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Ukuran identitas harus bilangan bulat positif",
                                line,
                            );
                        }

                        num as usize
                    }

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Ukuran identitas harus berupa angka",
                            line,
                        )
                    }
                };

                let arr = MatraArray::identitas(n);

                self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                Ok(())
            }

            crate::matra::MATRA_FN_ACAK => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "acak() memerlukan argumen bentuk", line);
                }

                let seed = self.next_acak(1, i64::MAX) as u64;

                let shape = match parse_bentuk_args(&args, 0) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                let arr = MatraArray::acak(&shape, seed);

                self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                Ok(())
            }

            crate::matra::MATRA_FN_TITIK => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "titik() memerlukan 2 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let b = match MatraArray::dari_value(&args[1]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.titik(&b) {
                    Ok(res) => {
                        if a.bentuk.len() == 1 && b.bentuk.len() == 1 {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_TRANSPOSISI => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "transposisi() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.transposisi() {
                    Ok(res) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_INVERS => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "invers() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.invers() {
                    Ok(res) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_DETERMINAN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "determinan() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.determinan() {
                    Ok(det) => {
                        self.stack.push(Value::Angka(det));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_JUMLAH => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "jumlah() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let sumbu = match parse_sumbu_opt(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.jumlah(sumbu) {
                    Ok(res) => {
                        if sumbu.is_none() {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_RATA_RATA => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "rata_rata() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let sumbu = match parse_sumbu_opt(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.rata_rata(sumbu) {
                    Ok(res) => {
                        if sumbu.is_none() {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_MIN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "min() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let sumbu = match parse_sumbu_opt(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.min(sumbu) {
                    Ok(res) => {
                        if sumbu.is_none() {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_MAX => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "max() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let sumbu = match parse_sumbu_opt(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.max(sumbu) {
                    Ok(res) => {
                        if sumbu.is_none() {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_MEDIAN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "median() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.median() {
                    Ok(m) => {
                        self.stack.push(Value::Angka(m));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_VARIAN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "varian() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let sumbu = match parse_sumbu_opt(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.varian(sumbu) {
                    Ok(res) => {
                        if sumbu.is_none() {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_DEVIASI_STANDAR => {
                if args.is_empty() {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "deviasi_standar() memerlukan 1 argumen",
                        line,
                    );
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let sumbu = match parse_sumbu_opt(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.deviasi_standar(sumbu) {
                    Ok(res) => {
                        if sumbu.is_none() {
                            self.stack.push(Value::Angka(res.data[0]));
                        } else {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                        }

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_UBAH_BENTUK => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "ubah_bentuk() memerlukan argumen larik dan bentuk baru",
                        line,
                    );
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let shape = match parse_bentuk_args(&args, 1) {
                    Ok(s) => s,

                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };

                match a.ubah_bentuk(&shape) {
                    Ok(res) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "TYPE", &e, line),
                }
            }

            crate::matra::MATRA_FN_RATAKAN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "ratakan() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let res = a.ratakan();

                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                Ok(())
            }

            crate::matra::MATRA_FN_GABUNG => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "gabung() memerlukan minimal 2 argumen",
                        line,
                    );
                }

                if let Value::Daftar(list_rc) = &args[0] {
                    let list = list_rc.borrow();

                    if list.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Daftar larik untuk digabung tidak boleh kosong",
                            line,
                        );
                    }

                    let sumbu = match parse_sumbu_opt(&args, 1) {
                        Ok(Some(s)) => s,

                        Ok(None) => 0,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    let mut gabungan = match MatraArray::dari_value(&list[0]) {
                        Ok(v) => v,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    };

                    for item in list.iter().skip(1) {
                        let next = match MatraArray::dari_value(item) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        gabungan = match gabungan.gabung(&next, sumbu) {
                            Ok(g) => g,

                            Err(e) => return self.raise(rchunk, "MATH", &e, line),
                        };
                    }

                    self.stack
                        .push(Value::Larik(Rc::new(RefCell::new(gabungan))));

                    Ok(())
                } else {
                    let a = match MatraArray::dari_value(&args[0]) {
                        Ok(v) => v,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    };

                    let b = match MatraArray::dari_value(&args[1]) {
                        Ok(v) => v,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    };

                    let sumbu = match parse_sumbu_opt(&args, 2) {
                        Ok(Some(s)) => s,

                        Ok(None) => 0,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match a.gabung(&b, sumbu) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "MATH", &e, line),
                    }
                }
            }

            crate::matra::MATRA_FN_AKAR => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "akar() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.akar() {
                    Ok(res) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_MUTLAK => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "mutlak() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let res = a.mutlak();

                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                Ok(())
            }

            crate::matra::MATRA_FN_SIN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "sin() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let res = a.sin();

                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                Ok(())
            }

            crate::matra::MATRA_FN_COS => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "cos() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let res = a.cos();

                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                Ok(())
            }

            crate::matra::MATRA_FN_TAN => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "tan() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let res = a.tan();

                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                Ok(())
            }

            crate::matra::MATRA_FN_EXP => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "exp() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let res = a.exp();

                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                Ok(())
            }

            crate::matra::MATRA_FN_LOG => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "log() memerlukan 1 argumen", line);
                }

                let a = match MatraArray::dari_value(&args[0]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match a.log() {
                    Ok(res) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                }
            }

            crate::matra::MATRA_FN_TABEL => {
                let tabel = match args.len() {

                    0 => MatraTabel::kosong(),

                    1 => match &args[0] {

                        Value::Kamus(k) => match MatraTabel::dari_kamus(&k.borrow()) {

                            Ok(t) => t,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),

                        },

                        Value::Daftar(d) => match MatraTabel::dari_daftar_rekaman(&d.borrow()) {

                            Ok(t) => t,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),

                        },

                        Value::Larik(l) => match MatraTabel::dari_larik(&l.borrow(), None) {

                            Ok(t) => t,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),

                        },

                        Value::Tabel(t) => t.borrow().clone(),

                        _ => {

                            return self.raise(

                                rchunk,

                                "TYPE",

                                "Argumen tabel() harus berupa kamus, daftar rekaman, atau larik",

                                line,

                            )

                        }

                    },

                    2 => match (&args[0], &args[1]) {

                        (Value::Larik(l), Value::Daftar(names)) => {

                            let nama_cols = match parse_arg_kolom_list(&[Value::Daftar(names.clone())]) {

                                Ok(n) => n,

                                Err(e) => return self.raise(rchunk, "ARG", &e, line),

                            };

                            match MatraTabel::dari_larik(&l.borrow(), Some(nama_cols)) {

                                Ok(t) => t,

                                Err(e) => return self.raise(rchunk, "TYPE", &e, line),

                            }

                        }

                        (Value::Daftar(names), Value::Daftar(cols)) => {

                            let nama_cols = match parse_arg_kolom_list(&[Value::Daftar(names.clone())]) {

                                Ok(n) => n,

                                Err(e) => return self.raise(rchunk, "ARG", &e, line),

                            };

                            let mut data_cols = Vec::new();

                            for c in cols.borrow().iter() {

                                match c {

                                    Value::Daftar(d) => data_cols.push(d.borrow().clone()),

                                    Value::Larik(l) => data_cols.push(

                                        l.borrow().data.iter().map(|n| Value::Angka(*n)).collect(),

                                    ),

                                    _ => return self.raise(rchunk, "TYPE", "Kolom tabel harus berupa daftar", line),

                                }

                            }

                            match MatraTabel::baru(nama_cols, data_cols) {

                                Ok(t) => t,

                                Err(e) => return self.raise(rchunk, "ARG", &e, line),

                            }

                        }

                        _ => {

                            return self.raise(

                                rchunk,

                                "TYPE",

                                "tabel() dengan 2 argumen membutuhkan (larik, daftar_nama) atau (daftar_nama, daftar_kolom)",

                                line,

                            )

                        }

                    },

                    _ => return self.raise(rchunk, "ARG", "tabel() menerima maksimal 2 argumen", line),

                };

                self.stack.push(Value::Tabel(Rc::new(RefCell::new(tabel))));

                Ok(())
            }

            crate::matra::MATRA_FN_BACA_CSV => {
                if args.is_empty() {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "baca_csv() membutuhkan argumen path berkas",
                        line,
                    );
                }

                let path_str = match &args[0] {
                    Value::Teks(s) => s.as_str(),

                    _ => return self.raise(rchunk, "TYPE", "Path berkas harus berupa teks", line),
                };

                let sep = if let Some(sep_val) = args.get(1) {
                    match sep_val {
                        Value::Teks(s) => s.chars().next(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Pemisah CSV harus berupa teks",
                                line,
                            )
                        }
                    }
                } else {
                    None
                };

                let resolved = self.resolve_sandbox(path_str)?;

                let isi = match std::fs::read_to_string(&resolved) {
                    Ok(s) => s,

                    Err(e) => {
                        return self.raise(
                            rchunk,
                            "FILE",
                            &format!("Gagal membaca berkas CSV '{}': {}", path_str, e),
                            line,
                        )
                    }
                };

                match MatraTabel::parse_csv(&isi, sep) {
                    Ok(t) => {
                        self.stack.push(Value::Tabel(Rc::new(RefCell::new(t))));

                        Ok(())
                    }

                    Err(e) => {
                        self.raise(rchunk, "FILE", &format!("Gagal mem-parse CSV: {}", e), line)
                    }
                }
            }

            crate::matra::MATRA_FN_TULIS_CSV => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "tulis_csv() memerlukan tabel dan path berkas",
                        line,
                    );
                }

                let tabel = match &args[0] {
                    Value::Tabel(t) => t.borrow(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 1 tulis_csv() harus berupa TabelData",
                            line,
                        )
                    }
                };

                let path_str = match &args[1] {
                    Value::Teks(s) => s.as_str(),

                    _ => return self.raise(rchunk, "TYPE", "Path berkas harus berupa teks", line),
                };

                let sep = if let Some(sep_val) = args.get(2) {
                    match sep_val {
                        Value::Teks(s) => s.chars().next(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Pemisah CSV harus berupa teks",
                                line,
                            )
                        }
                    }
                } else {
                    None
                };

                let csv_data = tabel.ke_csv(sep);

                let resolved = self.resolve_sandbox(path_str)?;

                match std::fs::write(&resolved, csv_data) {
                    Ok(()) => {
                        self.stack.push(Value::Kosong);

                        Ok(())
                    }

                    Err(e) => self.raise(
                        rchunk,
                        "FILE",
                        &format!("Gagal menulis berkas CSV '{}': {}", path_str, e),
                        line,
                    ),
                }
            }

            crate::matra::MATRA_FN_GRAFIK_GARIS => {
                let (x, y) = match args.len() {
                    0 => {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "garis() membutuhkan data Y atau (X, Y)",
                            line,
                        )
                    }

                    1 => {
                        let y_vec = match ekstrak_vektor_f64(&args[0]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        let x_vec: Vec<f64> = (0..y_vec.len()).map(|i| i as f64).collect();

                        (x_vec, y_vec)
                    }

                    _ => {
                        let x_vec = match ekstrak_vektor_f64(&args[0]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        let y_vec = match ekstrak_vektor_f64(&args[1]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        (x_vec, y_vec)
                    }
                };

                match MatraPlot::garis(x, y) {
                    Ok(plot) => {
                        self.stack.push(Value::Grafik(Rc::new(RefCell::new(plot))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_GRAFIK_SEBAR => {
                let (x, y) = match args.len() {
                    0 => {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "sebar() membutuhkan data Y atau (X, Y)",
                            line,
                        )
                    }

                    1 => {
                        let y_vec = match ekstrak_vektor_f64(&args[0]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        let x_vec: Vec<f64> = (0..y_vec.len()).map(|i| i as f64).collect();

                        (x_vec, y_vec)
                    }

                    _ => {
                        let x_vec = match ekstrak_vektor_f64(&args[0]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        let y_vec = match ekstrak_vektor_f64(&args[1]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        (x_vec, y_vec)
                    }
                };

                match MatraPlot::sebar(x, y) {
                    Ok(plot) => {
                        self.stack.push(Value::Grafik(Rc::new(RefCell::new(plot))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_GRAFIK_BATANG => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "batang() membutuhkan daftar kategori dan nilai",
                        line,
                    );
                }

                let kat = match ekstrak_vektor_string(&args[0]) {
                    Ok(k) => k,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let val = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match MatraPlot::batang(kat, val) {
                    Ok(plot) => {
                        self.stack.push(Value::Grafik(Rc::new(RefCell::new(plot))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_GRAFIK_HISTOGRAM => {
                if args.is_empty() {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "histogram() membutuhkan sekumpulan data numerik",
                        line,
                    );
                }

                let data = match ekstrak_vektor_f64(&args[0]) {
                    Ok(d) => d,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let bin = if let Some(b_val) = args.get(1) {
                    match b_val {
                        Value::Angka(n) => *n as usize,

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Jumlah bin harus berupa angka",
                                line,
                            )
                        }
                    }
                } else {
                    10
                };

                match MatraPlot::histogram(data, bin) {
                    Ok(plot) => {
                        self.stack.push(Value::Grafik(Rc::new(RefCell::new(plot))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_GRAFIK_KONFUSI => {
                if args.is_empty() {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "matriks_konfusi() membutuhkan matriks 2D",
                        line,
                    );
                }

                let m = match ekstrak_matriks_f64(&args[0]) {
                    Ok(mat) => mat,

                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let label = if let Some(l_val) = args.get(1) {
                    match ekstrak_vektor_string(l_val) {
                        Ok(l) => l,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    }
                } else {
                    Vec::new()
                };

                match MatraPlot::matriks_konfusi(m, label) {
                    Ok(plot) => {
                        self.stack.push(Value::Grafik(Rc::new(RefCell::new(plot))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_PISAH_DATA => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "pisah_data membutuhkan minimal 2 argumen: (X, y)",
                        line,
                    );
                }

                let rasio = if args.len() > 2 {
                    match &args[2] {
                        Value::Angka(n) => *n,

                        _ => 0.2,
                    }
                } else {
                    0.2
                };

                let acak = if args.len() > 3 {
                    match &args[3] {
                        Value::Angka(n) => Some(*n as u64),

                        _ => Some(42),
                    }
                } else {
                    Some(42)
                };

                let strat = if args.len() > 4 {
                    args[4].is_truthy()
                } else {
                    false
                };

                match crate::matra::pisah_data(&args[0], &args[1], rasio, acak, strat) {
                    Ok((x_tr, x_te, y_tr, y_te)) => {
                        self.stack.push(Value::Daftar(Rc::new(RefCell::new(vec![
                            x_tr, x_te, y_tr, y_te,
                        ]))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_K_LIPAT | crate::matra::MATRA_FN_STRATA => {
                let map = match crate::matra::validasi::konfigurasi(
                    &args,
                    id == crate::matra::MATRA_FN_STRATA,
                ) {
                    Ok(map) => map,
                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };
                let dict = Rc::new(RefCell::new(map));
                self.cycles.watch(&dict);
                self.stack.push(Value::Kamus(dict));
                Ok(())
            }
            crate::matra::MATRA_FN_VALIDASI_SILANG => {
                let values = match crate::matra::validasi::evaluasi(&args) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "ARG", &e, line),
                };
                let data = Rc::new(RefCell::new(values));
                self.cycles.watch(&data);
                self.stack.push(Value::Daftar(data));
                Ok(())
            }
            crate::matra::MATRA_FN_SMOTE => {
                if args.len() >= 2 {
                    // Dipanggil langsung: SMOTE(X, y, k=5, rasio=1.0, seed=42)

                    let k_nn = if args.len() > 2 {
                        match &args[2] {
                            Value::Angka(n) => *n as usize,

                            _ => 5,
                        }
                    } else {
                        5
                    };

                    let rasio = if args.len() > 3 {
                        match &args[3] {
                            Value::Angka(n) => *n,

                            _ => 1.0,
                        }
                    } else {
                        1.0
                    };

                    let seed = if args.len() > 4 {
                        match &args[4] {
                            Value::Angka(n) => Some(*n as u64),

                            _ => Some(42),
                        }
                    } else {
                        Some(42)
                    };

                    let smote = match Smote::new(k_nn, rasio, seed) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match smote.sesuaikan(&args[0], &args[1]) {
                        Ok((x_res, y_res)) => {
                            self.stack
                                .push(Value::Daftar(Rc::new(RefCell::new(vec![x_res, y_res]))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                } else {
                    let mut map = HashMap::new();

                    map.insert("tipe".to_string(), Value::Teks("SMOTE".to_string()));

                    let dict = Rc::new(RefCell::new(map));
                    self.cycles.watch(&dict);
                    self.stack.push(Value::Kamus(dict));

                    Ok(())
                }
            }

            crate::matra::MATRA_FN_STANDARISASI => {
                self.stack.push(Value::Transformer(Rc::new(RefCell::new(
                    MatraTransformer::standarisasi(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_MIN_MAKS => {
                let bawah = if !args.is_empty() {
                    match &args[0] {
                        Value::Angka(n) => *n,

                        _ => 0.0,
                    }
                } else {
                    0.0
                };

                let atas = if args.len() > 1 {
                    match &args[1] {
                        Value::Angka(n) => *n,

                        _ => 1.0,
                    }
                } else {
                    1.0
                };

                self.stack.push(Value::Transformer(Rc::new(RefCell::new(
                    MatraTransformer::min_maks(bawah, atas),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_PENGEKOD_LABEL => {
                self.stack.push(Value::Transformer(Rc::new(RefCell::new(
                    MatraTransformer::pengekod_label(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_EKSPOR_PIPA | crate::matra::MATRA_FN_IMPOR_PIPA => {
                let hasil = match (id, args.as_slice()) {
                    (crate::matra::MATRA_FN_EKSPOR_PIPA, [Value::Pipa(p)]) => {
                        p.borrow().bundel().map(Value::Teks)
                    }
                    (crate::matra::MATRA_FN_IMPOR_PIPA, [Value::Teks(s)]) => {
                        PipaKerja::dari_bundel(s).map(|p| Value::Pipa(Rc::new(RefCell::new(p))))
                    }
                    _ => Err(
                        "Gunakan matra.alur.ekspor(pipa) atau matra.alur.impor_bundel(teks)".into(),
                    ),
                };
                match hasil {
                    Ok(v) => {
                        self.stack.push(v);
                        Ok(())
                    }
                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }
            crate::matra::MATRA_FN_PIPA_KERJA => {
                let mut langkah = Vec::new();

                if !args.is_empty() {
                    if let Value::Daftar(d) = &args[0] {
                        for (idx, item) in d.borrow().iter().enumerate() {
                            if let Value::Daftar(pair) = item {
                                let p = pair.borrow();

                                if p.len() >= 2 {
                                    langkah.push((p[0].to_string(), p[1].clone()));
                                } else if p.len() == 1 {
                                    langkah.push((format!("langkah_{}", idx), p[0].clone()));
                                }
                            } else {
                                langkah.push((format!("langkah_{}", idx), item.clone()));
                            }
                        }
                    }
                }

                self.stack
                    .push(Value::Pipa(Rc::new(RefCell::new(PipaKerja::new(langkah)))));

                Ok(())
            }

            crate::matra::MATRA_FN_CEK_KEBOCORAN => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "cek_kebocoran butuh 2 argumen: (X_latih, X_uji)",
                        line,
                    );
                }

                match crate::matra::cek_kebocoran(&args[0], &args[1]) {
                    Ok(val) => {
                        self.stack.push(val);

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_CEK_PERGESERAN => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "cek_pergeseran butuh minimal 2 argumen: (X_latih, X_uji, ambang?)",
                        line,
                    );
                }

                let ambang = if args.len() > 2 {
                    match &args[2] {
                        Value::Angka(n) => Some(*n),

                        _ => None,
                    }
                } else {
                    None
                };

                match crate::matra::cek_pergeseran(&args[0], &args[1], ambang) {
                    Ok(val) => {
                        self.stack.push(val);

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_PENCARIAN_KISI => {
                let mut ruang = HashMap::new();

                if !args.is_empty() {
                    if let Value::Kamus(k) = &args[0] {
                        for (key, val) in k.borrow().iter() {
                            if let Value::Daftar(d) = val {
                                ruang.insert(key.clone(), d.borrow().clone());
                            }
                        }
                    }
                }

                let kisi = PencarianKisi::new(ruang);

                let mut map = HashMap::new();

                let combos: Vec<Value> = kisi
                    .daftar_kombinasi()
                    .into_iter()
                    .map(|c| Value::Kamus(Rc::new(RefCell::new(c))))
                    .collect();

                map.insert(
                    "kombinasi".to_string(),
                    Value::Daftar(Rc::new(RefCell::new(combos))),
                );

                map.insert(
                    "jumlah".to_string(),
                    Value::Angka(kisi.daftar_kombinasi().len() as f64),
                );

                let dict = Rc::new(RefCell::new(map));
                self.cycles.watch(&dict);
                self.stack.push(Value::Kamus(dict));

                Ok(())
            }

            crate::matra::MATRA_FN_TALA_BAYES => {
                let mut ruang = HashMap::new();

                if !args.is_empty() {
                    if let Value::Kamus(k) = &args[0] {
                        for (key, val) in k.borrow().iter() {
                            if let Value::Daftar(d) = val {
                                ruang.insert(key.clone(), d.borrow().clone());
                            }
                        }
                    }
                }

                let iterasi = if args.len() > 1 {
                    match &args[1] {
                        Value::Angka(n) => *n as usize,

                        _ => 10,
                    }
                } else {
                    10
                };

                let bayes = TalaBayes::new(ruang, iterasi, Some(42));

                let saran = bayes.saran_parameter();

                let mut map = HashMap::new();

                map.insert(
                    "saran".to_string(),
                    Value::Kamus(Rc::new(RefCell::new(saran))),
                );

                map.insert("iterasi".to_string(), Value::Angka(iterasi as f64));

                let dict = Rc::new(RefCell::new(map));
                self.cycles.watch(&dict);
                self.stack.push(Value::Kamus(dict));

                Ok(())
            }

            crate::matra::MATRA_FN_REGRESI_LINEAR => {
                let laju = args.first().and_then(|v| v.as_angka());

                let iter = args.get(1).and_then(|v| v.as_angka().map(|n| n as usize));

                self.stack.push(Value::Model(Rc::new(RefCell::new(
                    MatraModel::regresi_linear(laju, iter),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_REGRESI_LOGISTIK => {
                let laju = args.first().and_then(|v| v.as_angka());

                let iter = args.get(1).and_then(|v| v.as_angka().map(|n| n as usize));

                self.stack.push(Value::Model(Rc::new(RefCell::new(
                    MatraModel::regresi_logistik(laju, iter),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_KNN_KLASIFIKASI => {
                let k = args
                    .first()
                    .and_then(|v| v.as_angka().map(|n| n as usize))
                    .unwrap_or(5);

                let metrik = args.get(1).map(|v| v.to_string());

                self.stack.push(Value::Model(Rc::new(RefCell::new(
                    MatraModel::knn_klasifikasi(k, metrik),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_KNN_REGRESI => {
                let k = args
                    .first()
                    .and_then(|v| v.as_angka().map(|n| n as usize))
                    .unwrap_or(5);

                let metrik = args.get(1).map(|v| v.to_string());

                self.stack.push(Value::Model(Rc::new(RefCell::new(
                    MatraModel::knn_regresi(k, metrik),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_POHON_KEPUTUSAN => {
                let max_d = args.first().and_then(|v| v.as_angka().map(|n| n as usize));

                let min_s = args.get(1).and_then(|v| v.as_angka().map(|n| n as usize));

                let is_klas = args.get(2).map(|v| v.is_truthy()).unwrap_or(true);

                self.stack.push(Value::Model(Rc::new(RefCell::new(
                    MatraModel::pohon_keputusan(max_d, min_s, is_klas),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_HUTAN_ACAK => {
                let n_trees = args
                    .first()
                    .and_then(|v| v.as_angka().map(|n| n as usize))
                    .unwrap_or(10);

                let max_d = args.get(1).and_then(|v| v.as_angka().map(|n| n as usize));

                let seed = args.get(2).and_then(|v| v.as_angka().map(|n| n as u64));

                let is_klas = args.get(3).map(|v| v.is_truthy()).unwrap_or(true);

                self.stack
                    .push(Value::Model(Rc::new(RefCell::new(MatraModel::hutan_acak(
                        n_trees, max_d, seed, is_klas,
                    )))));

                Ok(())
            }

            crate::matra::MATRA_FN_KMEANS => {
                let k = args
                    .first()
                    .and_then(|v| v.as_angka().map(|n| n as usize))
                    .unwrap_or(3);

                let iter = args.get(1).and_then(|v| v.as_angka().map(|n| n as usize));

                let seed = args.get(2).and_then(|v| v.as_angka().map(|n| n as u64));

                self.stack
                    .push(Value::Model(Rc::new(RefCell::new(MatraModel::kmeans(
                        k, iter, seed,
                    )))));

                Ok(())
            }

            crate::matra::MATRA_FN_METRIK_AKURASI => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "akurasi membutuhkan (y_asli, y_pred)", line);
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::akurasi(&ya, &yp) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_PRESISI => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "presisi membutuhkan (y_asli, y_pred, target_kelas?)",
                        line,
                    );
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let target = args.get(2).and_then(|v| v.as_angka());

                match crate::matra::metrik::presisi(&ya, &yp, target) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_RECALL => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "recall membutuhkan (y_asli, y_pred, target_kelas?)",
                        line,
                    );
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let target = args.get(2).and_then(|v| v.as_angka());

                match crate::matra::metrik::recall(&ya, &yp, target) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_F1 => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "f1_skor membutuhkan (y_asli, y_pred, target_kelas?)",
                        line,
                    );
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let target = args.get(2).and_then(|v| v.as_angka());

                match crate::matra::metrik::f1_skor(&ya, &yp, target) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_KONFUSI => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "matriks_konfusi membutuhkan (y_asli, y_pred)",
                        line,
                    );
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::matriks_konfusi(&ya, &yp) {
                    Ok((matrix, _labels)) => {
                        let rows = matrix.len();

                        let cols = if rows > 0 { matrix[0].len() } else { 0 };

                        let mut flat = Vec::with_capacity(rows * cols);

                        for r in matrix {
                            flat.extend_from_slice(&r);
                        }

                        self.stack.push(Value::Larik(Rc::new(RefCell::new(
                            MatraArray::dari_vektor_2d(flat, rows, cols),
                        ))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_LAPORAN => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "ARG",
                        "laporan_klasifikasi membutuhkan (y_asli, y_pred)",
                        line,
                    );
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::laporan_klasifikasi(&ya, &yp) {
                    Ok(s) => {
                        self.stack.push(Value::Teks(s));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_MSE => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "mse butuh (y_asli, y_pred)", line);
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::mse(&ya, &yp) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_RMSE => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "rmse butuh (y_asli, y_pred)", line);
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::rmse(&ya, &yp) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_MAE => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "mae butuh (y_asli, y_pred)", line);
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::mae(&ya, &yp) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_R2 => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "r2_skor butuh (y_asli, y_pred)", line);
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::r2_skor(&ya, &yp) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_METRIK_MAPE => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "mape butuh (y_asli, y_pred)", line);
                }

                let ya = match ekstrak_vektor_f64(&args[0]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                let yp = match ekstrak_vektor_f64(&args[1]) {
                    Ok(v) => v,
                    Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                };

                match crate::matra::metrik::mape(&ya, &yp) {
                    Ok(val) => {
                        self.stack.push(Value::Angka(val));
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "ARG", &e, line),
                }
            }

            crate::matra::MATRA_FN_LINEAR => {
                if args.len() < 2 {
                    return self.raise(rchunk, "ARG", "Linear butuh (in_fitur, out_fitur)", line);
                }

                let in_f = match args[0].as_angka() {
                    Some(n) if n > 0.0 => n as usize,
                    _ => return self.raise(rchunk, "ARG", "in_fitur harus angka positif", line),
                };

                let out_f = match args[1].as_angka() {
                    Some(n) if n > 0.0 => n as usize,
                    _ => return self.raise(rchunk, "ARG", "out_fitur harus angka positif", line),
                };

                let seed = args.get(2).and_then(|v| v.as_angka().map(|n| n as u64));

                self.stack
                    .push(Value::Lapisan(Rc::new(RefCell::new(MatraLapisan::linear(
                        in_f, out_f, seed,
                    )))));

                Ok(())
            }

            crate::matra::MATRA_FN_RELU => {
                self.stack
                    .push(Value::Lapisan(Rc::new(RefCell::new(MatraLapisan::relu()))));

                Ok(())
            }

            crate::matra::MATRA_FN_SIGMOID => {
                self.stack.push(Value::Lapisan(Rc::new(RefCell::new(
                    MatraLapisan::sigmoid(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_TANH => {
                self.stack
                    .push(Value::Lapisan(Rc::new(RefCell::new(MatraLapisan::tanh()))));

                Ok(())
            }

            crate::matra::MATRA_FN_SOFTMAX => {
                self.stack.push(Value::Lapisan(Rc::new(RefCell::new(
                    MatraLapisan::softmax(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_DROPOUT => {
                let prob = args.first().and_then(|v| v.as_angka()).unwrap_or(0.2);

                self.stack.push(Value::Lapisan(Rc::new(RefCell::new(
                    MatraLapisan::dropout(prob),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_MODEL_SYARAF => {
                let mut lapisan_vec = Vec::new();

                if !args.is_empty() {
                    if let Value::Daftar(d) = &args[0] {
                        for item in d.borrow().iter() {
                            if let Value::Lapisan(l) = item {
                                lapisan_vec.push(l.borrow().clone());
                            }
                        }
                    }
                }

                self.stack.push(Value::ModelSyaraf(Rc::new(RefCell::new(
                    MatraJaringan::new(lapisan_vec),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_LOSS_MSE => {
                self.stack.push(Value::FungsiKerugian(Rc::new(RefCell::new(
                    MatraLoss::mse(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_LOSS_BCE => {
                self.stack.push(Value::FungsiKerugian(Rc::new(RefCell::new(
                    MatraLoss::bce(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_LOSS_CROSS_ENTROPY => {
                self.stack.push(Value::FungsiKerugian(Rc::new(RefCell::new(
                    MatraLoss::cross_entropy(),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_OPTIM_SGD => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "SGD butuh argumen model", line);
                }

                let model_rc = match &args[0] {
                    Value::ModelSyaraf(m) => m.clone(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen pertama SGD harus berupa ModelSyaraf",
                            line,
                        )
                    }
                };

                let lr = args.get(1).and_then(|v| v.as_angka()).unwrap_or(0.01);

                let momentum = args.get(2).and_then(|v| v.as_angka());

                self.stack.push(Value::Pengoptimal(Rc::new(RefCell::new(
                    MatraOptimizer::sgd(model_rc, lr, momentum),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_OPTIM_ADAM => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "Adam butuh argumen model", line);
                }

                let model_rc = match &args[0] {
                    Value::ModelSyaraf(m) => m.clone(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen pertama Adam harus berupa ModelSyaraf",
                            line,
                        )
                    }
                };

                let lr = args.get(1).and_then(|v| v.as_angka()).unwrap_or(0.001);

                let b1 = args.get(2).and_then(|v| v.as_angka());

                let b2 = args.get(3).and_then(|v| v.as_angka());

                self.stack.push(Value::Pengoptimal(Rc::new(RefCell::new(
                    MatraOptimizer::adam(model_rc, lr, b1, b2),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_PELATIH => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "Pelatih butuh argumen konfigurasi", line);
                }

                let (model_rc, optim_rc, loss_obj, metrik_list) = if let Value::Kamus(k) = &args[0]
                {
                    let map = k.borrow();

                    let m = match map.get("model") {
                        Some(Value::ModelSyaraf(m_rc)) => m_rc.clone(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Pelatih membutuhkan 'model': ModelSyaraf",
                                line,
                            )
                        }
                    };

                    let opt = match map.get("pengoptimal") {
                        Some(Value::Pengoptimal(o_rc)) => o_rc.clone(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Pelatih membutuhkan 'pengoptimal': Pengoptimal",
                                line,
                            )
                        }
                    };

                    let l = match map.get("kerugian") {
                        Some(Value::FungsiKerugian(fk)) => fk.borrow().clone(),

                        _ => MatraLoss::mse(),
                    };

                    let m_names = match map.get("metrik") {
                        Some(Value::Daftar(d)) => {
                            Some(d.borrow().iter().map(|item| item.to_string()).collect())
                        }

                        _ => None,
                    };

                    (m, opt, l, m_names)
                } else {
                    let m = match args.first() {
                        Some(Value::ModelSyaraf(m_rc)) => m_rc.clone(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Argumen 1 Pelatih harus ModelSyaraf",
                                line,
                            )
                        }
                    };

                    let opt = match args.get(1) {
                        Some(Value::Pengoptimal(o_rc)) => o_rc.clone(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Argumen 2 Pelatih harus Pengoptimal",
                                line,
                            )
                        }
                    };

                    let l = match args.get(2) {
                        Some(Value::FungsiKerugian(fk)) => fk.borrow().clone(),

                        _ => MatraLoss::mse(),
                    };

                    let m_names = match args.get(3) {
                        Some(Value::Daftar(d)) => {
                            Some(d.borrow().iter().map(|item| item.to_string()).collect())
                        }

                        _ => None,
                    };

                    (m, opt, l, m_names)
                };

                self.stack
                    .push(Value::Pelatih(Rc::new(RefCell::new(MatraPelatih::new(
                        model_rc,
                        optim_rc,
                        loss_obj,
                        metrik_list,
                    )))));

                Ok(())
            }

            crate::matra::MATRA_FN_CB_BERHENTI_AWAL => {
                let pantau = args.first().map(|v| v.to_string());

                let kesabaran = args.get(1).and_then(|v| v.as_angka().map(|n| n as usize));

                let min_delta = args.get(2).and_then(|v| v.as_angka());

                let mode = args.get(3).map(|v| v.to_string());

                self.stack.push(Value::Callback(Rc::new(RefCell::new(
                    MatraCallback::berhenti_awal(
                        pantau.as_deref(),
                        kesabaran,
                        min_delta,
                        mode.as_deref(),
                    ),
                ))));

                Ok(())
            }

            crate::matra::MATRA_FN_CB_SIMPAN_TERBAIK => {
                if args.is_empty() {
                    return self.raise(rchunk, "ARG", "SimpanTerbaik butuh path berkas", line);
                }
                let raw_path = args[0].to_string();
                let resolved = {
                    let p = self.resolve_sandbox(&raw_path)?;
                    p.to_string_lossy().to_string()
                };
                let pantau = args.get(1).map(|v| v.to_string());
                let mode = args.get(2).map(|v| v.to_string());
                self.stack.push(Value::Callback(Rc::new(RefCell::new(
                    MatraCallback::simpan_terbaik(&resolved, pantau.as_deref(), mode.as_deref()),
                ))));
                Ok(())
            }
            crate::matra::MATRA_FN_CB_PENCATAT_RIWAYAT => {
                let resolved_opt = if let Some(v) = args.first() {
                    let raw = v.to_string();
                    {
                        let p = self.resolve_sandbox(&raw)?;
                        Some(p.to_string_lossy().to_string())
                    }
                } else {
                    None
                };
                self.stack.push(Value::Callback(Rc::new(RefCell::new(
                    MatraCallback::pencatat_riwayat(resolved_opt.as_deref()),
                ))));
                Ok(())
            }

            #[cfg(feature = "sqlite")]
            crate::sqlite::LIST | crate::sqlite::WRITE => {
                let Some(Value::Teks(file)) = args.first() else {
                    return self.raise(rchunk, "TYPE", "Path SQLite harus teks", line);
                };
                let path = self.resolve_sandbox(file)?;
                match crate::sqlite::run(id, path, &args) {
                    Ok(value) => {
                        self.stack.push(value);
                        Ok(())
                    }
                    Err(msg) => self.raise(rchunk, "SQLITE", msg, line),
                }
            }
            crate::json_mod::JSON_FN_URAI => {
                let s = match args.first() {
                    Some(Value::Teks(t)) => t.as_str(),
                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "json.urai membutuhkan argumen teks",
                            line,
                        )
                    }
                };
                match crate::json_mod::urai_teks_json(s) {
                    Ok(v) => {
                        self.stack.push(v);
                        Ok(())
                    }
                    Err(e) => self.raise(rchunk, "JSON", &e, line),
                }
            }

            crate::json_mod::JSON_FN_TULIS => {
                let val = match args.first() {
                    Some(v) => v,
                    None => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "json.tulis membutuhkan minimal 1 argumen",
                            line,
                        )
                    }
                };
                let rapi = match args.get(1) {
                    Some(Value::Bolean(b)) => *b,
                    Some(_) => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen kedua json.tulis (rapi) harus bolean",
                            line,
                        )
                    }
                    None => false,
                };
                match crate::json_mod::tulis_teks_json(val, rapi) {
                    Ok(teks) => {
                        self.stack.push(Value::Teks(teks));
                        Ok(())
                    }
                    Err(e) => self.raise(rchunk, "JSON", &e, line),
                }
            }

            crate::json_mod::JSON_FN_BACA_FILE => {
                let path = match args.first() {
                    Some(Value::Teks(t)) => t.clone(),
                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "json.baca_file membutuhkan path teks",
                            line,
                        )
                    }
                };
                let resolved = self.resolve_sandbox(&path)?;
                let isi = match std::fs::read_to_string(&resolved) {
                    Ok(s) => s,
                    Err(e) => {
                        return self.raise(
                            rchunk,
                            "FILE",
                            &format!("Gagal membaca berkas '{}': {}", path, e),
                            line,
                        )
                    }
                };
                match crate::json_mod::urai_teks_json(&isi) {
                    Ok(v) => {
                        self.stack.push(v);
                        Ok(())
                    }
                    Err(e) => self.raise(rchunk, "JSON", &e, line),
                }
            }

            crate::json_mod::JSON_FN_TULIS_FILE => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "json.tulis_file membutuhkan (path, nilai, rapi?)",
                        line,
                    );
                }
                let path = match &args[0] {
                    Value::Teks(t) => t.clone(),
                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 1 json.tulis_file harus berupa teks path",
                            line,
                        )
                    }
                };
                let rapi = match args.get(2) {
                    Some(Value::Bolean(b)) => *b,
                    Some(_) => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen ketiga json.tulis_file (rapi) harus bolean",
                            line,
                        )
                    }
                    None => true,
                };
                let teks = match crate::json_mod::tulis_teks_json(&args[1], rapi) {
                    Ok(s) => s,
                    Err(e) => return self.raise(rchunk, "JSON", &e, line),
                };
                let resolved = self.resolve_sandbox(&path)?;
                match std::fs::write(&resolved, teks) {
                    Ok(()) => {
                        self.stack.push(Value::Kosong);
                        Ok(())
                    }
                    Err(e) => self.raise(
                        rchunk,
                        "FILE",
                        &format!("Gagal menulis berkas '{}': {}", path, e),
                        line,
                    ),
                }
            }

            id if crate::web::is_web_fn(id) => {
                crate::web::panggil_fungsi_web(self, rchunk, id, args, line)
            }

            _ => self.raise(
                rchunk,
                "RUNTIME",
                &format!("Fungsi asli '{}' tak dikenal (ID {})", name, id),
                line,
            ),
        }
    }
}
