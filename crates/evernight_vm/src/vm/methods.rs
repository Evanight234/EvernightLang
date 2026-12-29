use super::*;
impl Vm {
    pub(super) fn panggil_metode_asli(
        &mut self,

        rchunk: &Rc<Chunk>,

        id: u16,

        name: &str,

        target: Value,

        args: Vec<Value>,

        line: usize,
    ) -> Result<(), EvernightError> {
        if crate::web::is_web_method(id) {
            return crate::web::panggil_metode_web(self, rchunk, id, name, target, args, line);
        }

        match target {
            Value::Larik(arr_rc) => match id {
                crate::matra::MATRA_METHOD_KE_DAFTAR => {
                    let res = arr_rc.borrow().ke_value();

                    self.stack.push(res);

                    Ok(())
                }

                crate::matra::MATRA_METHOD_TRANSPOSISI => match arr_rc.borrow().transposisi() {
                    Ok(res) => {
                        self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "MATH", &e, line),
                },

                crate::matra::MATRA_METHOD_JUMLAH => {
                    let sumbu = match parse_sumbu_opt(&args, 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match arr_rc.borrow().jumlah(sumbu) {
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

                crate::matra::MATRA_METHOD_RATA_RATA => {
                    let sumbu = match parse_sumbu_opt(&args, 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match arr_rc.borrow().rata_rata(sumbu) {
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

                crate::matra::MATRA_METHOD_MIN => {
                    let sumbu = match parse_sumbu_opt(&args, 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match arr_rc.borrow().min(sumbu) {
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

                crate::matra::MATRA_METHOD_MAX => {
                    let sumbu = match parse_sumbu_opt(&args, 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match arr_rc.borrow().max(sumbu) {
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

                crate::matra::MATRA_METHOD_TITIK => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode titik() memerlukan 1 argumen larik lawan",
                            line,
                        );
                    }

                    let other = match MatraArray::dari_value(&args[0]) {
                        Ok(v) => v,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    };

                    let a = arr_rc.borrow();

                    match a.titik(&other) {
                        Ok(res) => {
                            if a.bentuk.len() == 1 && other.bentuk.len() == 1 {
                                self.stack.push(Value::Angka(res.data[0]));
                            } else {
                                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                            }

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "MATH", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_UBAH_BENTUK => {
                    let shape = match parse_bentuk_args(&args, 0) {
                        Ok(s) => s,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match arr_rc.borrow().ubah_bentuk(&shape) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "TYPE", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_RATAKAN => {
                    let res = arr_rc.borrow().ratakan();

                    self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode asli larik '{}' tak dikenal (ID {})", name, id),
                    line,
                ),
            },

            Value::Tabel(tabel_rc) => match id {
                crate::matra::MATRA_METHOD_KEPALA => {
                    let n = if let Some(v) = args.first() {
                        match v {
                            Value::Angka(num) => *num as usize,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Argumen kepala() harus berupa angka",
                                    line,
                                )
                            }
                        }
                    } else {
                        5
                    };

                    let res = tabel_rc.borrow().kepala(n);

                    self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_EKOR => {
                    let n = if let Some(v) = args.first() {
                        match v {
                            Value::Angka(num) => *num as usize,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Argumen ekor() harus berupa angka",
                                    line,
                                )
                            }
                        }
                    } else {
                        5
                    };

                    let res = tabel_rc.borrow().ekor(n);

                    self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_BARIS => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "baris() memerlukan indeks baris", line);
                    }

                    let r = match args[0] {
                        Value::Angka(num) => {
                            if num < 0.0 || num.fract() != 0.0 {
                                return self.raise(
                                    rchunk,
                                    "ARG",
                                    "Indeks baris harus berupa bilangan bulat non-negatif",
                                    line,
                                );
                            }

                            num as usize
                        }

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Indeks baris harus berupa angka",
                                line,
                            )
                        }
                    };

                    match tabel_rc.borrow().ambil_baris(r) {
                        Ok(row_map) => {
                            self.stack
                                .push(Value::Kamus(Rc::new(RefCell::new(row_map))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "INDEX", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_PILIH_KOLOM => {
                    let names = match parse_arg_kolom_list(&args) {
                        Ok(n) => n,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match tabel_rc.borrow().pilih_kolom(&names) {
                        Ok(res) => {
                            self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "KEY", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_HAPUS_KOLOM => {
                    let names = match parse_arg_kolom_list(&args) {
                        Ok(n) => n,

                        Err(e) => return self.raise(rchunk, "ARG", &e, line),
                    };

                    match tabel_rc.borrow().kecuali(&names) {
                        Ok(res) => {
                            self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "KEY", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_GANTI_NAMA => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "ganti_nama_kolom() memerlukan argumen pemetaan",
                            line,
                        );
                    }

                    let mapping = if let Value::Kamus(k) = &args[0] {
                        let mut map = HashMap::new();

                        for (old_k, v) in k.borrow().iter() {
                            map.insert(old_k.clone(), v.to_string());
                        }

                        map
                    } else if args.len() >= 2 {
                        let old_k = match &args[0] {
                            Value::Teks(s) => s.clone(),

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Nama kolom lama harus berupa teks",
                                    line,
                                )
                            }
                        };

                        let new_k = match &args[1] {
                            Value::Teks(s) => s.clone(),

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Nama kolom baru harus berupa teks",
                                    line,
                                )
                            }
                        };

                        let mut map = HashMap::new();

                        map.insert(old_k, new_k);

                        map
                    } else {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen ganti_nama_kolom() harus berupa kamus atau 2 teks",
                            line,
                        );
                    };

                    let res = tabel_rc.borrow().ganti_nama_kolom(&mapping);

                    self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_URUTKAN => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "urutkan() memerlukan nama kolom", line);
                    }

                    let col_name = match &args[0] {
                        Value::Teks(s) => s.as_str(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Nama kolom pengurutan harus berupa teks",
                                line,
                            )
                        }
                    };

                    let menaik = if let Some(b) = args.get(1) {
                        match b {
                            Value::Bolean(val) => *val,

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Arah pengurutan harus berupa boolean (benar/salah)",
                                    line,
                                )
                            }
                        }
                    } else {
                        true
                    };

                    match tabel_rc.borrow().urutkan(col_name, menaik) {
                        Ok(res) => {
                            self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "KEY", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_SARING => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "saring() memerlukan argumen mask kondisi",
                            line,
                        );
                    }

                    let mask = match &args[0] {
                        Value::Daftar(d) => {
                            let mut m = Vec::new();

                            for item in d.borrow().iter() {
                                m.push(item.is_truthy());
                            }

                            m
                        }

                        Value::Larik(l) => l
                            .borrow()
                            .data
                            .iter()
                            .map(|&n| n != 0.0 && !n.is_nan())
                            .collect(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Mask saring() harus berupa daftar boolean atau Larik",
                                line,
                            )
                        }
                    };

                    match tabel_rc.borrow().saring_dengan_mask(&mask) {
                        Ok(res) => {
                            self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "ARG", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_ADA_KOSONG => {
                    let res = tabel_rc.borrow().ada_kosong();

                    self.stack.push(Value::Bolean(res));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_BUANG_KOSONG => {
                    let res = tabel_rc.borrow().buang_kosong();

                    self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_ISI_KOSONG => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "isi_kosong() memerlukan nilai pengganti",
                            line,
                        );
                    }

                    let res = match &args[0] {
                        Value::Kamus(k) => {
                            let mut map = HashMap::new();

                            for (key, v) in k.borrow().iter() {
                                map.insert(key.clone(), v.clone());
                            }

                            tabel_rc.borrow().isi_kosong_per_kolom(&map)
                        }

                        other => tabel_rc.borrow().isi_kosong(other),
                    };

                    self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_KE_LARIK => {
                    let cols_opt = if let Some(v) = args.first() {
                        let names = match parse_arg_kolom_list(std::slice::from_ref(v)) {
                            Ok(n) => n,

                            Err(e) => return self.raise(rchunk, "ARG", &e, line),
                        };

                        Some(names)
                    } else {
                        None
                    };

                    match tabel_rc.borrow().ke_larik(cols_opt.as_deref()) {
                        Ok(arr) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(arr))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "TYPE", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_KE_DAFTAR => {
                    let res = tabel_rc.borrow().ke_daftar();

                    self.stack.push(res);

                    Ok(())
                }

                crate::matra::MATRA_METHOD_DESKRIPSI => {
                    let res = tabel_rc.borrow().deskripsi();

                    self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_KELOMPOKKAN => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "kelompokkan() memerlukan kolom pengelompokan",
                            line,
                        );
                    }

                    let col_name = match &args[0] {
                        Value::Teks(s) => s.as_str(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Nama kolom pengelompokan harus berupa teks",
                                line,
                            )
                        }
                    };

                    let op_name = if let Some(v) = args.get(1) {
                        match v {
                            Value::Teks(s) => s.as_str(),

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Operasi agregasi harus berupa teks",
                                    line,
                                )
                            }
                        }
                    } else {
                        "rata_rata"
                    };

                    match tabel_rc
                        .borrow()
                        .kelompokkan_dan_agregasi(col_name, op_name)
                    {
                        Ok(res) => {
                            self.stack.push(Value::Tabel(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "MATH", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_TULIS_CSV => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "tulis_csv() memerlukan path berkas",
                            line,
                        );
                    }

                    let path_str = match &args[0] {
                        Value::Teks(s) => s.as_str(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Path berkas harus berupa teks",
                                line,
                            )
                        }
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

                    let csv_str = tabel_rc.borrow().ke_csv(sep);

                    let resolved = self.resolve_sandbox(path_str)?;

                    match std::fs::write(&resolved, csv_str) {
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

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode asli tabel '{}' tak dikenal (ID {})", name, id),
                    line,
                ),
            },

            Value::Transformer(trans_rc) => match id {
                crate::matra::MATRA_METHOD_TRANSFORMER_SESUAIKAN => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode sesuaikan membutuhkan argumen data X",
                            line,
                        );
                    }

                    let mut trans = trans_rc.borrow_mut();

                    if trans.jenis == JenisTransformer::PengekodLabel {
                        let labels = match ekstrak_vektor_string(&args[0]) {
                            Ok(l) => l,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        let _ = trans.sesuaikan_label(&labels);
                    } else {
                        let arr = match &args[0] {
                            Value::Larik(l) => l.borrow().clone(),

                            Value::Tabel(t) => match t.borrow().ke_larik(None) {
                                Ok(a) => a,

                                Err(e) => return self.raise(rchunk, "DATA", &e, line),
                            },

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Data untuk sesuaikan harus berupa Larik atau Tabel",
                                    line,
                                )
                            }
                        };

                        if let Err(e) = trans.sesuaikan(&arr) {
                            return self.raise(rchunk, "DATA", &e, line);
                        }
                    }

                    drop(trans);

                    if name == "sesuaikan_transformasi" || name == "fit_transform" {
                        let trans = trans_rc.borrow();

                        if trans.jenis == JenisTransformer::PengekodLabel {
                            let labels = match ekstrak_vektor_string(&args[0]) {
                                Ok(l) => l,

                                Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                            };

                            match trans.transformasi_label(&labels) {
                                Ok(res) => {
                                    self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                                    Ok(())
                                }

                                Err(e) => self.raise(rchunk, "DATA", &e, line),
                            }
                        } else {
                            let arr = match &args[0] {
                                Value::Larik(l) => l.borrow().clone(),

                                Value::Tabel(t) => match t.borrow().ke_larik(None) {
                                    Ok(a) => a,

                                    Err(e) => return self.raise(rchunk, "DATA", &e, line),
                                },

                                _ => unreachable!(),
                            };

                            match trans.transformasi(&arr) {
                                Ok(res) => {
                                    self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                                    Ok(())
                                }

                                Err(e) => self.raise(rchunk, "DATA", &e, line),
                            }
                        }
                    } else {
                        self.stack.push(Value::Transformer(trans_rc.clone()));

                        Ok(())
                    }
                }

                crate::matra::MATRA_METHOD_TRANSFORMER_TRANSFORMASI => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode transformasi butuh argumen data X",
                            line,
                        );
                    }

                    let trans = trans_rc.borrow();

                    if trans.jenis == JenisTransformer::PengekodLabel {
                        let labels = match ekstrak_vektor_string(&args[0]) {
                            Ok(l) => l,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        match trans.transformasi_label(&labels) {
                            Ok(res) => {
                                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                                Ok(())
                            }

                            Err(e) => self.raise(rchunk, "DATA", &e, line),
                        }
                    } else {
                        let arr = match &args[0] {
                            Value::Larik(l) => l.borrow().clone(),

                            Value::Tabel(t) => match t.borrow().ke_larik(None) {
                                Ok(a) => a,

                                Err(e) => return self.raise(rchunk, "DATA", &e, line),
                            },

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Data untuk transformasi harus Larik atau Tabel",
                                    line,
                                )
                            }
                        };

                        match trans.transformasi(&arr) {
                            Ok(res) => {
                                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                                Ok(())
                            }

                            Err(e) => self.raise(rchunk, "DATA", &e, line),
                        }
                    }
                }

                crate::matra::MATRA_METHOD_TRANSFORMER_INVERS => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode invers_transformasi butuh argumen data",
                            line,
                        );
                    }

                    let trans = trans_rc.borrow();

                    if trans.jenis == JenisTransformer::PengekodLabel {
                        let ids = match ekstrak_vektor_f64(&args[0]) {
                            Ok(v) => v,

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        };

                        match trans.invers_transformasi_label(&ids) {
                            Ok(lbls) => {
                                let items: Vec<Value> = lbls.into_iter().map(Value::Teks).collect();

                                self.stack.push(Value::Daftar(Rc::new(RefCell::new(items))));

                                Ok(())
                            }

                            Err(e) => self.raise(rchunk, "DATA", &e, line),
                        }
                    } else {
                        let arr = match &args[0] {
                            Value::Larik(l) => l.borrow().clone(),

                            _ => {
                                return self.raise(
                                    rchunk,
                                    "TYPE",
                                    "Data invers harus berupa Larik",
                                    line,
                                )
                            }
                        };

                        match trans.invers_transformasi(&arr) {
                            Ok(res) => {
                                self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                                Ok(())
                            }

                            Err(e) => self.raise(rchunk, "DATA", &e, line),
                        }
                    }
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode transformer '{}' tak dikenal", name),
                    line,
                ),
            },

            Value::Pipa(pipa_rc) => match id {
                crate::matra::MATRA_METHOD_PIPA_TAMBAH => {
                    if args.len() < 2 {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "pipa.tambah butuh (nama, langkah)",
                            line,
                        );
                    }

                    let nama = args[0].to_string();

                    pipa_rc.borrow_mut().tambah(nama, args[1].clone());

                    self.stack.push(Value::Pipa(pipa_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PIPA_LATIH => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "pipa.latih butuh data X", line);
                    }

                    let y_val = args.get(1).unwrap_or(&Value::Kosong);

                    match pipa_rc.borrow_mut().latih(&args[0], y_val) {
                        Ok(()) => {
                            self.stack.push(Value::Pipa(pipa_rc.clone()));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_PIPA_TRANSFORMASI => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "pipa.transformasi butuh data X", line);
                    }

                    match pipa_rc.borrow().transformasi(&args[0]) {
                        Ok(val) => {
                            self.stack.push(val);

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_PIPA_PREDIKSI => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "pipa.prediksi butuh data X", line);
                    }

                    match pipa_rc.borrow().prediksi(&args[0]) {
                        Ok(val) => {
                            self.stack.push(val);

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode pipa '{}' tak dikenal", name),
                    line,
                ),
            },

            Value::Model(model_rc) => match id {
                crate::matra::MATRA_METHOD_MODEL_LATIH => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode model.latih membutuhkan data X",
                            line,
                        );
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        Value::Tabel(t) => match t.borrow().ke_larik(None) {
                            Ok(a) => a,

                            Err(e) => return self.raise(rchunk, "DATA", &e, line),
                        },

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Data X harus berupa Larik atau Tabel",
                                line,
                            )
                        }
                    };

                    let targets = if args.len() > 1 {
                        match ekstrak_vektor_f64(&args[1]) {
                            Ok(v) => Some(v),

                            Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                        }
                    } else {
                        None
                    };

                    if let Err(e) = model_rc.borrow_mut().latih(&arr, targets.as_deref()) {
                        return self.raise(rchunk, "DATA", &e, line);
                    }

                    self.stack.push(Value::Model(model_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_MODEL_PREDIKSI => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode model.prediksi membutuhkan data X",
                            line,
                        );
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        Value::Tabel(t) => match t.borrow().ke_larik(None) {
                            Ok(a) => a,

                            Err(e) => return self.raise(rchunk, "DATA", &e, line),
                        },

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Data X harus berupa Larik atau Tabel",
                                line,
                            )
                        }
                    };

                    match model_rc.borrow().prediksi(&arr) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_MODEL_PREDIKSI_PROBA => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "Metode prediksi_probabilitas butuh data X",
                            line,
                        );
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        Value::Tabel(t) => match t.borrow().ke_larik(None) {
                            Ok(a) => a,

                            Err(e) => return self.raise(rchunk, "DATA", &e, line),
                        },

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Data X harus berupa Larik atau Tabel",
                                line,
                            )
                        }
                    };

                    match model_rc.borrow().prediksi_probabilitas(&arr) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_MODEL_SKOR => {
                    if args.len() < 2 {
                        return self.raise(rchunk, "ARG", "Metode skor butuh (X, y)", line);
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        Value::Tabel(t) => match t.borrow().ke_larik(None) {
                            Ok(a) => a,

                            Err(e) => return self.raise(rchunk, "DATA", &e, line),
                        },

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Data X harus Larik atau Tabel",
                                line,
                            )
                        }
                    };

                    let targets = match ekstrak_vektor_f64(&args[1]) {
                        Ok(v) => v,

                        Err(e) => return self.raise(rchunk, "TYPE", &e, line),
                    };

                    match model_rc.borrow().skor(&arr, &targets) {
                        Ok(s) => {
                            self.stack.push(Value::Angka(s));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode pipa '{}' tak dikenal", name),
                    line,
                ),
            },

            Value::Grafik(plot_rc) => match id {
                crate::matra::MATRA_METHOD_PLOT_JUDUL => {
                    let judul = if let Some(v) = args.first() {
                        v.to_string()
                    } else {
                        String::new()
                    };

                    plot_rc.borrow_mut().set_judul(judul);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_LABEL_X => {
                    let lbl = if let Some(v) = args.first() {
                        v.to_string()
                    } else {
                        String::new()
                    };

                    plot_rc.borrow_mut().set_label_x(lbl);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_LABEL_Y => {
                    let lbl = if let Some(v) = args.first() {
                        v.to_string()
                    } else {
                        String::new()
                    };

                    plot_rc.borrow_mut().set_label_y(lbl);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_WARNA => {
                    let w = if let Some(v) = args.first() {
                        v.to_string()
                    } else {
                        "#4F46E5".to_string()
                    };

                    plot_rc.borrow_mut().set_warna(w);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_WARNA_LATAR => {
                    let w = if let Some(v) = args.first() {
                        v.to_string()
                    } else {
                        "#1E1E2E".to_string()
                    };

                    plot_rc.borrow_mut().set_warna_latar(w);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_GRID => {
                    let g = if let Some(v) = args.first() {
                        v.is_truthy()
                    } else {
                        true
                    };

                    plot_rc.borrow_mut().set_grid(g);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_UKURAN => {
                    if args.len() < 2 {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "ukuran() memerlukan 2 argumen: lebar dan tinggi",
                            line,
                        );
                    }

                    let lebar = match args[0] {
                        Value::Angka(n) if n > 0.0 => n as u32,

                        _ => {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Lebar harus berupa angka positif",
                                line,
                            )
                        }
                    };

                    let tinggi = match args[1] {
                        Value::Angka(n) if n > 0.0 => n as u32,

                        _ => {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "Tinggi harus berupa angka positif",
                                line,
                            )
                        }
                    };

                    plot_rc.borrow_mut().set_ukuran(lebar, tinggi);

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_SIMPAN_SVG => {
                    if args.is_empty() {
                        return self.raise(
                            rchunk,
                            "ARG",
                            "simpan_svg() memerlukan path berkas",
                            line,
                        );
                    }

                    let path_str = match &args[0] {
                        Value::Teks(s) => s.as_str(),

                        _ => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                "Path berkas harus berupa teks",
                                line,
                            )
                        }
                    };

                    let svg_str = plot_rc.borrow().ke_svg();

                    let resolved = self.resolve_sandbox(path_str)?;

                    match std::fs::write(&resolved, svg_str) {
                        Ok(()) => {
                            self.stack.push(Value::Grafik(plot_rc.clone()));

                            Ok(())
                        }

                        Err(e) => self.raise(
                            rchunk,
                            "FILE",
                            &format!("Gagal menyimpan berkas SVG '{}': {}", path_str, e),
                            line,
                        ),
                    }
                }

                crate::matra::MATRA_METHOD_PLOT_KE_SVG => {
                    let svg_str = plot_rc.borrow().ke_svg();

                    self.stack.push(Value::Teks(svg_str));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PLOT_TAMPIL => {
                    let terminal_str = plot_rc.borrow().tampil_terminal();

                    if let Some(ref mut out) = self.captured_output {
                        out.push(terminal_str);
                    } else {
                        println!("{}", terminal_str);
                    }

                    self.stack.push(Value::Grafik(plot_rc.clone()));

                    Ok(())
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode asli grafik '{}' tak dikenal (ID {})", name, id),
                    line,
                ),
            },

            Value::ModelSyaraf(model_rc) => match id {
                crate::matra::MATRA_METHOD_SYARAF_MAJU => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "maju() butuh input data X", line);
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        _ => return self.raise(rchunk, "TYPE", "Input harus Larik", line),
                    };

                    match model_rc.borrow_mut().maju(&arr) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_SYARAF_MUNDUR => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "mundur() butuh gradien output", line);
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        _ => return self.raise(rchunk, "TYPE", "Input gradien harus Larik", line),
                    };

                    match model_rc.borrow_mut().mundur(&arr) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_SYARAF_PREDIKSI => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "prediksi() butuh input data X", line);
                    }

                    let arr = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),

                        _ => return self.raise(rchunk, "TYPE", "Input harus Larik", line),
                    };

                    match model_rc.borrow_mut().prediksi(&arr) {
                        Ok(res) => {
                            self.stack.push(Value::Larik(Rc::new(RefCell::new(res))));
                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_SYARAF_MODE_LATIH => {
                    model_rc.borrow_mut().mode_latih();

                    self.stack.push(Value::Kosong);

                    Ok(())
                }

                crate::matra::MATRA_METHOD_SYARAF_MODE_EVAL => {
                    model_rc.borrow_mut().mode_evaluasi();

                    self.stack.push(Value::Kosong);

                    Ok(())
                }

                crate::matra::MATRA_METHOD_SYARAF_SIMPAN => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "simpan() butuh path berkas", line);
                    }

                    let p = args[0].to_string();

                    let resolved = self.resolve_sandbox(&p)?;

                    match model_rc.borrow_mut().simpan(&resolved) {
                        Ok(()) => {
                            self.stack.push(Value::Kosong);
                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "FILE", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_SYARAF_MUAT => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "muat() butuh path berkas", line);
                    }

                    let p = args[0].to_string();

                    let resolved = self.resolve_sandbox(&p)?;

                    match model_rc.borrow_mut().muat(&resolved) {
                        Ok(()) => {
                            self.stack.push(Value::Kosong);
                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "FILE", &e, line),
                    }
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode ModelSyaraf '{}' tak dikenal", name),
                    line,
                ),
            },

            Value::Pengoptimal(optim_rc) => match id {
                crate::matra::MATRA_METHOD_OPTIM_LANGKAH => match optim_rc.borrow_mut().langkah() {
                    Ok(()) => {
                        self.stack.push(Value::Kosong);
                        Ok(())
                    }

                    Err(e) => self.raise(rchunk, "DATA", &e, line),
                },

                crate::matra::MATRA_METHOD_OPTIM_NOL_GRAD => {
                    match optim_rc.borrow_mut().nol_gradien() {
                        Ok(()) => {
                            self.stack.push(Value::Kosong);
                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode Pengoptimal '{}' tak dikenal", name),
                    line,
                ),
            },

            Value::Pelatih(pelatih_rc) => match id {
                crate::matra::MATRA_METHOD_PELATIH_PASANG_CB => {
                    if args.is_empty() {
                        return self.raise(rchunk, "ARG", "pasang_callback butuh callback", line);
                    }

                    if let Value::Daftar(d) = &args[0] {
                        for item in d.borrow().iter() {
                            if let Value::Callback(cb) = item {
                                pelatih_rc.borrow_mut().pasang_callback(cb.clone());
                            }
                        }
                    } else if let Value::Callback(cb) = &args[0] {
                        pelatih_rc.borrow_mut().pasang_callback(cb.clone());
                    }

                    self.stack.push(Value::Pelatih(pelatih_rc.clone()));

                    Ok(())
                }

                crate::matra::MATRA_METHOD_PELATIH_LATIH => {
                    let (xl, yl, putaran, batch, xv, yv) = if !args.is_empty()
                        && matches!(args[0], Value::Kamus(_))
                    {
                        if let Value::Kamus(k) = &args[0] {
                            let map = k.borrow();

                            let (x_latih, y_latih) = match map.get("data_latih") {
                                Some(Value::Daftar(d)) => {
                                    let items = d.borrow();

                                    if items.len() < 2 {
                                        return self.raise(
                                            rchunk,
                                            "ARG",
                                            "data_latih butuh [X, y]",
                                            line,
                                        );
                                    }

                                    let x = match &items[0] {
                                        Value::Larik(l) => l.borrow().clone(),
                                        _ => {
                                            return self.raise(
                                                rchunk,
                                                "TYPE",
                                                "X harus Larik",
                                                line,
                                            )
                                        }
                                    };

                                    let y = match &items[1] {
                                        Value::Larik(l) => l.borrow().clone(),
                                        _ => {
                                            return self.raise(
                                                rchunk,
                                                "TYPE",
                                                "y harus Larik",
                                                line,
                                            )
                                        }
                                    };

                                    (x, y)
                                }

                                _ => {
                                    return self.raise(
                                        rchunk,
                                        "ARG",
                                        "latih butuh 'data_latih': [X, y]",
                                        line,
                                    )
                                }
                            };

                            let (x_val, y_val) = match map.get("data_validasi") {
                                Some(Value::Daftar(d)) => {
                                    let items = d.borrow();

                                    if items.len() >= 2 {
                                        let x = match &items[0] {
                                            Value::Larik(l) => Some(l.borrow().clone()),
                                            _ => None,
                                        };

                                        let y = match &items[1] {
                                            Value::Larik(l) => Some(l.borrow().clone()),
                                            _ => None,
                                        };

                                        (x, y)
                                    } else {
                                        (None, None)
                                    }
                                }

                                _ => (None, None),
                            };

                            let put = map
                                .get("putaran")
                                .and_then(|v| v.as_angka().map(|n| n as usize))
                                .unwrap_or(20);

                            let bsz = map
                                .get("ukuran_batch")
                                .and_then(|v| v.as_angka().map(|n| n as usize))
                                .unwrap_or(32);

                            (x_latih, y_latih, put, bsz, x_val, y_val)
                        } else {
                            unreachable!()
                        }
                    } else {
                        if args.len() < 2 {
                            return self.raise(
                                rchunk,
                                "ARG",
                                "latih butuh (X_latih, y_latih)",
                                line,
                            );
                        }

                        let xl = match &args[0] {
                            Value::Larik(l) => l.borrow().clone(),
                            _ => return self.raise(rchunk, "TYPE", "X_latih harus Larik", line),
                        };

                        let yl = match &args[1] {
                            Value::Larik(l) => l.borrow().clone(),
                            _ => return self.raise(rchunk, "TYPE", "y_latih harus Larik", line),
                        };

                        let put = args
                            .get(2)
                            .and_then(|v| v.as_angka().map(|n| n as usize))
                            .unwrap_or(20);

                        let bsz = args
                            .get(3)
                            .and_then(|v| v.as_angka().map(|n| n as usize))
                            .unwrap_or(32);

                        let xv = match args.get(4) {
                            Some(Value::Larik(l)) => Some(l.borrow().clone()),
                            _ => None,
                        };

                        let yv = match args.get(5) {
                            Some(Value::Larik(l)) => Some(l.borrow().clone()),
                            _ => None,
                        };

                        (xl, yl, put, bsz, xv, yv)
                    };

                    match pelatih_rc.borrow_mut().latih(
                        &xl,
                        &yl,
                        putaran,
                        batch,
                        xv.as_ref(),
                        yv.as_ref(),
                    ) {
                        Ok(riwayat) => {
                            let mut m = HashMap::new();

                            for (k, vec) in riwayat {
                                let items: Vec<Value> = vec.into_iter().map(Value::Angka).collect();

                                m.insert(k, Value::Daftar(Rc::new(RefCell::new(items))));
                            }

                            self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                crate::matra::MATRA_METHOD_PELATIH_EVALUASI => {
                    if args.len() < 2 {
                        return self.raise(rchunk, "ARG", "evaluasi butuh (X, y)", line);
                    }

                    let x = match &args[0] {
                        Value::Larik(l) => l.borrow().clone(),
                        _ => return self.raise(rchunk, "TYPE", "X harus Larik", line),
                    };

                    let y = match &args[1] {
                        Value::Larik(l) => l.borrow().clone(),
                        _ => return self.raise(rchunk, "TYPE", "y harus Larik", line),
                    };

                    match pelatih_rc.borrow().evaluasi(&x, &y) {
                        Ok(res) => {
                            let mut m = HashMap::new();

                            for (k, v) in res {
                                m.insert(k, Value::Angka(v));
                            }

                            self.stack.push(Value::Kamus(Rc::new(RefCell::new(m))));

                            Ok(())
                        }

                        Err(e) => self.raise(rchunk, "DATA", &e, line),
                    }
                }

                _ => self.raise(
                    rchunk,
                    "RUNTIME",
                    &format!("Metode Pelatih '{}' tak dikenal", name),
                    line,
                ),
            },

            Value::Daftar(list_rc) => {
                use crate::coll_methods::*;
                match id {
                    DAFTAR_METHOD_AMBIL => {
                        let mut list = list_rc.borrow_mut();
                        if list.is_empty() {
                            return self.raise(
                                rchunk,
                                "INDEX",
                                "Tidak dapat mengambil elemen dari daftar kosong",
                                line,
                            );
                        }
                        let val = if args.is_empty() {
                            list.pop().unwrap()
                        } else {
                            let idx = match &args[0] {
                                Value::Angka(n) if n.is_finite() && n.fract() == 0.0 => *n as i64,
                                _ => {
                                    return self.raise(
                                        rchunk,
                                        "TYPE",
                                        "Indeks metode ambil harus berupa bilangan bulat",
                                        line,
                                    )
                                }
                            };
                            let len = list.len() as i64;
                            let actual = if idx < 0 { len + idx } else { idx };
                            if actual < 0 || actual >= len {
                                return self.raise(
                                    rchunk,
                                    "INDEX",
                                    &format!(
                                        "Indeks {} di luar batas daftar [0..{}]",
                                        idx,
                                        len - 1
                                    ),
                                    line,
                                );
                            }
                            list.remove(actual as usize)
                        };
                        self.stack.push(val);
                        Ok(())
                    }
                    DAFTAR_METHOD_BERSIHKAN => {
                        list_rc.borrow_mut().clear();
                        self.stack.push(Value::Kosong);
                        Ok(())
                    }
                    _ => {
                        let builtin_opt: Option<u8> = match id {
                            DAFTAR_METHOD_TAMBAH => Some(28),
                            DAFTAR_METHOD_SISIP => Some(29),
                            DAFTAR_METHOD_HAPUS => Some(30),
                            DAFTAR_METHOD_URUTKAN => Some(31),
                            DAFTAR_METHOD_BALIK => Some(32),
                            DAFTAR_METHOD_UNIK => Some(33),
                            DAFTAR_METHOD_JUMLAH => Some(34),
                            DAFTAR_METHOD_RATA_RATA => Some(35),
                            DAFTAR_METHOD_GABUNG_LARIK => Some(36),
                            DAFTAR_METHOD_GABUNG => Some(5),
                            DAFTAR_METHOD_IRIS => Some(37),
                            DAFTAR_METHOD_CARI => Some(38),
                            DAFTAR_METHOD_ADA => Some(39),
                            DAFTAR_METHOD_PETA => Some(40),
                            DAFTAR_METHOD_SARING => Some(41),
                            DAFTAR_METHOD_LIPAT => Some(42),
                            DAFTAR_METHOD_SETIAP => Some(43),
                            DAFTAR_METHOD_SALIN => Some(69),
                            _ => None,
                        };
                        if let Some(bid) = builtin_opt {
                            let mut full_args = Vec::with_capacity(args.len() + 1);
                            full_args.push(Value::Daftar(list_rc));
                            full_args.extend(args);
                            self.run_builtin(rchunk, bid, full_args, line)
                        } else {
                            self.raise(
                                rchunk,
                                "RUNTIME",
                                &format!("Metode daftar '{}' tak dikenal", name),
                                line,
                            )
                        }
                    }
                }
            }

            Value::Teks(s) => {
                use crate::coll_methods::*;
                match id {
                    TEKS_METHOD_BALIK => {
                        let reversed: String = s.chars().rev().collect();
                        self.stack.push(Value::Teks(reversed));
                        Ok(())
                    }
                    _ => {
                        let builtin_opt: Option<u8> = match id {
                            TEKS_METHOD_BESAR => Some(0),
                            TEKS_METHOD_KECIL => Some(1),
                            TEKS_METHOD_BERSIH => Some(2),
                            TEKS_METHOD_POTONG => Some(3),
                            TEKS_METHOD_PECAH => Some(4),
                            TEKS_METHOD_GANTI => Some(6),
                            TEKS_METHOD_MENGANDUNG => Some(7),
                            TEKS_METHOD_MULAI_DENGAN => Some(8),
                            TEKS_METHOD_AKHIR_DENGAN => Some(9),
                            TEKS_METHOD_ULANG => Some(10),
                            TEKS_METHOD_FORMAT => Some(11),
                            _ => None,
                        };
                        if let Some(bid) = builtin_opt {
                            let mut full_args = Vec::with_capacity(args.len() + 1);
                            full_args.push(Value::Teks(s));
                            full_args.extend(args);
                            self.run_builtin(rchunk, bid, full_args, line)
                        } else {
                            self.raise(
                                rchunk,
                                "RUNTIME",
                                &format!("Metode teks '{}' tak dikenal", name),
                                line,
                            )
                        }
                    }
                }
            }

            Value::Kamus(map_rc) => {
                use crate::coll_methods::*;
                match id {
                    KAMUS_METHOD_BERSIHKAN => {
                        map_rc.borrow_mut().clear();
                        self.stack.push(Value::Kosong);
                        Ok(())
                    }
                    _ => {
                        let builtin_opt: Option<u8> = match id {
                            KAMUS_METHOD_KUNCI => Some(44),
                            KAMUS_METHOD_NILAI => Some(45),
                            KAMUS_METHOD_PASANGAN => Some(46),
                            KAMUS_METHOD_ADA_KUNCI => Some(47),
                            KAMUS_METHOD_HAPUS_KUNCI => Some(48),
                            KAMUS_METHOD_DAPATKAN => Some(49),
                            KAMUS_METHOD_SETEL => Some(50),
                            KAMUS_METHOD_GABUNG => Some(51),
                            KAMUS_METHOD_SALIN => Some(69),
                            _ => None,
                        };
                        if let Some(bid) = builtin_opt {
                            let mut full_args = Vec::with_capacity(args.len() + 1);
                            full_args.push(Value::Kamus(map_rc));
                            full_args.extend(args);
                            self.run_builtin(rchunk, bid, full_args, line)
                        } else {
                            self.raise(
                                rchunk,
                                "RUNTIME",
                                &format!("Metode kamus '{}' tak dikenal", name),
                                line,
                            )
                        }
                    }
                }
            }

            _ => self.raise(
                rchunk,
                "TYPE",
                &format!(
                    "Metode '{}' hanya berlaku untuk larik, tabel, atau grafik",
                    name
                ),
                line,
            ),
        }
    }
}
