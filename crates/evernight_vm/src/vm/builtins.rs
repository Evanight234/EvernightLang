use super::*;
impl Vm {
    pub(super) fn run_builtin(
        &mut self,

        rchunk: &Rc<Chunk>,

        id: u8,

        mut args: Vec<Value>,

        line: usize,
    ) -> Result<(), EvernightError> {
        macro_rules! s {
            ($i:expr) => {
                match args.get($i) {
                    Some(Value::Teks(s)) => s.clone(),

                    _ => return self.raise(rchunk, "TYPE", "Argumen harus bertipe teks", line),
                }
            };
        }

        macro_rules! a {
            ($i:expr) => {
                match args.get($i) {
                    Some(Value::Angka(n)) => *n,

                    _ => return self.raise(rchunk, "TYPE", "Argumen harus bertipe angka", line),
                }
            };
        }

        macro_rules! d_r {
            ($pos:expr, $nama:expr) => {
                match args.get($pos) {
                    Some(Value::Daftar(d)) => d.clone(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            &format!("Argumen {} {} harus berupa daftar", $pos + 1, $nama),
                            line,
                        )
                    }
                }
            };
        }

        macro_rules! k_r {
            ($pos:expr, $nama:expr) => {
                match args.get($pos) {
                    Some(Value::Kamus(m)) => m.clone(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            &format!("Argumen {} {} harus berupa kamus", $pos + 1, $nama),
                            line,
                        )
                    }
                }
            };
        }

        if (40..=43).contains(&id) {
            return self.run_higher_order(id, args, rchunk, line);
        }

        let hasil = match id {
            0 => Value::Teks(s!(0).to_uppercase()),

            1 => Value::Teks(s!(0).to_lowercase()),

            2 => Value::Teks(s!(0).trim().to_string()),

            3 => {
                let teks = s!(0);

                let chars: Vec<char> = teks.chars().collect();

                let len = chars.len() as f64;

                let mut start = a!(1) as i64;

                let mut end = match args.get(2) {
                    Some(_) => a!(2) as i64,

                    None => len as i64,
                };

                if start < 0 {
                    start += len as i64;
                }

                if end < 0 {
                    end += len as i64;
                }

                let (start, end) = (
                    start.clamp(0, len as i64) as usize,
                    end.clamp(0, len as i64) as usize,
                );

                if start >= end {
                    Value::Teks(String::new())
                } else {
                    Value::Teks(chars[start..end].iter().collect())
                }
            }

            4 => {
                let items: Vec<Value> = s!(0)
                    .split(&s!(1))
                    .map(|x| Value::Teks(x.to_string()))
                    .collect();

                Value::Daftar(Rc::new(RefCell::new(items)))
            }

            5 => {
                let lst = match args.first() {
                    Some(Value::Daftar(l)) => l.borrow(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 1 gabung harus berupa daftar",
                            line,
                        )
                    }
                };

                use std::fmt::Write;
                let sep = s!(1);
                let mut teks = String::new();
                for (i, item) in lst.iter().enumerate() {
                    if i > 0 {
                        teks.push_str(&sep);
                    }
                    write!(teks, "{item}").expect("menulis ke String");
                }
                Value::Teks(teks)
            }

            6 => Value::Teks(s!(0).replace(&s!(1), &s!(2))),

            7 => Value::Bolean(s!(0).contains(&s!(1))),

            8 => Value::Bolean(s!(0).starts_with(&s!(1))),

            9 => Value::Bolean(s!(0).ends_with(&s!(1))),

            10 => {
                let n = a!(1) as i64;

                if n <= 0 {
                    Value::Teks(String::new())
                } else {
                    let teks = s!(0);
                    if teks.len().saturating_mul(n as usize) > 10_000_000 {
                        return self.raise(
                            rchunk,
                            "MEMORY",
                            "Panjang pengulangan teks melebihi batas memori",
                            line,
                        );
                    }
                    Value::Teks(teks.repeat(n as usize))
                }
            }

            11 => {
                let mut hasil = s!(0);

                for (i, arg) in args.iter().enumerate().skip(1) {
                    hasil = hasil.replace(&format!("{{{}}}", i - 1), &arg.to_string());
                }

                Value::Teks(hasil)
            }

            12 => {
                let x = a!(0);

                if x < 0.0 {
                    return self.raise(
                        rchunk,
                        "MATH",
                        "Akar kuadrat tidak terdefinisi untuk angka negatif",
                        line,
                    );
                }

                Value::Angka(x.sqrt())
            }

            13 => Value::Angka(a!(0).powf(a!(1))),

            14 => Value::Angka(a!(0).floor()),

            15 => Value::Angka(a!(0).ceil()),

            16 => Value::Angka(a!(0).round()),

            17 => Value::Angka(a!(0).round()),

            18 => Value::Angka(a!(0).abs()),

            19 => Value::Angka(a!(0).abs()),

            20 => Value::Angka(self.next_acak(a!(0) as i64, a!(1) as i64)),

            21 => {
                let x = a!(0);

                if x <= 0.0 {
                    return self.raise(
                        rchunk,
                        "MATH",
                        "Logaritma tidak terdefinisi untuk angka nol atau negatif",
                        line,
                    );
                }

                Value::Angka(x.ln())
            }

            22 => {
                let x = a!(0);

                match self.hitung_faktorial(x) {
                    Ok(hasil) => Value::Angka(hasil),

                    Err(msg) => return self.raise(rchunk, "JUMLAH", msg, line),
                }
            }

            23 => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "min membutuhkan minimal 2 argumen angka",
                        line,
                    );
                }
                let mut m = a!(0);
                for i in 1..args.len() {
                    m = m.min(a!(i));
                }
                Value::Angka(m)
            }

            24 => {
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "max membutuhkan minimal 2 argumen angka",
                        line,
                    );
                }
                let mut m = a!(0);
                for i in 1..args.len() {
                    m = m.max(a!(i));
                }
                Value::Angka(m)
            }

            25 => Value::Angka(a!(0).sin()),

            26 => Value::Angka(a!(0).cos()),

            27 => Value::Angka(a!(0).tan()),

            28 => {
                let daftar = d_r!(0, "tambah");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "tambah membutuhkan 2 argumen (daftar, nilai)",
                        line,
                    );
                }

                self.cycles.watch(&daftar);
                daftar.borrow_mut().push(args.swap_remove(1));

                Value::Kosong
            }

            29 => {
                let daftar = d_r!(0, "sisip");
                self.cycles.watch(&daftar);

                let mut list = daftar.borrow_mut();

                let len = list.len() as i64;

                let mut idx = a!(1) as i64;

                if idx < 0 {
                    idx += len;
                }

                if idx < 0 || idx > len {
                    return self.raise(
                        rchunk,
                        "INDEX",
                        &format!("Indeks {} di luar batas daftar [0..{}]", idx, len),
                        line,
                    );
                }

                if args.len() < 3 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "sisip butuh 3 argumen (daftar, indeks, nilai)",
                        line,
                    );
                }

                list.insert(idx as usize, args.swap_remove(2));

                Value::Kosong
            }

            30 => {
                let daftar = d_r!(0, "hapus");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "hapus membutuhkan 2 argumen (daftar, nilai)",
                        line,
                    );
                }

                let mut list = daftar.borrow_mut();

                if let Some(pos) = list.iter().position(|x| nilai_sama(x, &args[1])) {
                    list.remove(pos);
                }

                Value::Kosong
            }

            31 => {
                let daftar = d_r!(0, "urutkan");

                let list = daftar.borrow();

                let mut nilai: Vec<Value> = list.iter().cloned().collect();

                let semua_angka = nilai.iter().all(|v| matches!(v, Value::Angka(_)));

                let semua_teks = nilai.iter().all(|v| matches!(v, Value::Teks(_)));

                if !semua_angka && !semua_teks {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "urutkan hanya untuk daftar angka atau daftar teks",
                        line,
                    );
                }

                nilai.sort_by(urut_banding);

                Value::Daftar(Rc::new(RefCell::new(nilai)))
            }

            32 => {
                let daftar = d_r!(0, "balik");

                let mut nilai: Vec<Value> = daftar.borrow().iter().cloned().collect();

                nilai.reverse();

                Value::Daftar(Rc::new(RefCell::new(nilai)))
            }

            33 => {
                let daftar = d_r!(0, "unik");

                let mut nilai: Vec<Value> = Vec::new();

                for v in daftar.borrow().iter() {
                    if !nilai.iter().any(|x| nilai_sama(x, v)) {
                        nilai.push(v.clone());
                    }
                }

                Value::Daftar(Rc::new(RefCell::new(nilai)))
            }

            34 => {
                let daftar = d_r!(0, "jumlah");

                let mut total = 0.0;

                for v in daftar.borrow().iter() {
                    match v {
                        Value::Angka(n) => total += n,

                        other => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                &format!("jumlah hanya menerima angka, bukan {}", other),
                                line,
                            )
                        }
                    }
                }

                Value::Angka(total)
            }

            35 => {
                let daftar = d_r!(0, "rata_rata");

                let list = daftar.borrow();

                if list.is_empty() {
                    return self.raise(
                        rchunk,
                        "JUMLAH",
                        "rata_rata dari daftar kosong tidak terdefinisi",
                        line,
                    );
                }

                let mut total = 0.0;

                for v in list.iter() {
                    match v {
                        Value::Angka(n) => total += n,

                        other => {
                            return self.raise(
                                rchunk,
                                "TYPE",
                                &format!("rata_rata hanya menerima angka, bukan {}", other),
                                line,
                            )
                        }
                    }
                }

                Value::Angka(total / list.len() as f64)
            }

            36 => {
                let a = d_r!(0, "gabung_larik");

                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "gabung_larik butuh 2 argumen (daftar, daftar)",
                        line,
                    );
                }

                let b = match args.get(1) {
                    Some(Value::Daftar(b)) => b,

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 2 gabung_larik harus berupa daftar",
                            line,
                        )
                    }
                };

                let mut nilai = Vec::with_capacity(a.borrow().len() + b.borrow().len());
                nilai.extend(a.borrow().iter().cloned());
                nilai.extend(b.borrow().iter().cloned());

                Value::Daftar(Rc::new(RefCell::new(nilai)))
            }

            37 => {
                let daftar = d_r!(0, "iris");

                let list = daftar.borrow();

                let len = list.len() as i64;

                let mut start = a!(1) as i64;

                let mut end = match args.get(2) {
                    Some(Value::Angka(_)) => a!(2) as i64,

                    _ => len,
                };

                if start < 0 {
                    start += len;
                }

                if end < 0 {
                    end += len;
                }

                let (start, end) = (start.clamp(0, len) as usize, end.clamp(0, len) as usize);

                if start >= end {
                    Value::Daftar(Rc::new(RefCell::new(Vec::new())))
                } else {
                    Value::Daftar(Rc::new(RefCell::new(list[start..end].to_vec())))
                }
            }

            38 => {
                let daftar = d_r!(0, "cari");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "cari membutuhkan 2 argumen (daftar, target)",
                        line,
                    );
                }

                let list = daftar.borrow();

                match list.iter().position(|x| nilai_sama(x, &args[1])) {
                    Some(i) => Value::Angka(i as f64),

                    None => Value::Angka(-1.0),
                }
            }

            39 => {
                let daftar = d_r!(0, "ada");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "ada membutuhkan 2 argumen (daftar, target)",
                        line,
                    );
                }

                let found = daftar.borrow().iter().any(|x| nilai_sama(x, &args[1]));

                Value::Bolean(found)
            }

            44 => {
                let kamus = k_r!(0, "kunci");

                let mut kunci: Vec<Value> = kamus
                    .borrow()
                    .keys()
                    .map(|k| Value::Teks(k.clone()))
                    .collect();

                kunci.sort_by(urut_banding);

                Value::Daftar(Rc::new(RefCell::new(kunci)))
            }

            45 => {
                let kamus = k_r!(0, "nilai");

                let mut pasangan: Vec<(String, Value)> = kamus
                    .borrow()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();

                pasangan.sort_by(|x, y| x.0.cmp(&y.0));

                Value::Daftar(Rc::new(RefCell::new(
                    pasangan.into_iter().map(|(_, v)| v).collect(),
                )))
            }

            46 => {
                let kamus = k_r!(0, "pasangan");

                let mut pasangan: Vec<(String, Value)> = kamus
                    .borrow()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();

                pasangan.sort_by(|x, y| x.0.cmp(&y.0));

                let pasangan = pasangan
                    .into_iter()
                    .map(|(k, v)| Value::Daftar(Rc::new(RefCell::new(vec![Value::Teks(k), v]))))
                    .collect();

                Value::Daftar(Rc::new(RefCell::new(pasangan)))
            }

            47 => {
                let kamus = k_r!(0, "ada_kunci");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "ada_kunci membutuhkan 2 argumen (kamus, kunci)",
                        line,
                    );
                }

                let found = kamus.borrow().contains_key(&kunci_teks(&args[1]));

                Value::Bolean(found)
            }

            48 => {
                let kamus = k_r!(0, "hapus_kunci");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "hapus_kunci membutuhkan 2 argumen (kamus, kunci)",
                        line,
                    );
                }

                kamus.borrow_mut().remove(&kunci_teks(&args[1]));

                Value::Kosong
            }

            49 => {
                let kamus = k_r!(0, "dapatkan");
                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "dapatkan membutuhkan minimal 2 argumen (kamus, kunci)",
                        line,
                    );
                }

                let k = kunci_teks(&args[1]);

                let hasil = match kamus.borrow().get(&k) {

                    Some(v) => v.clone(),

                    None => match args.get(2) {

                        Some(bawaan) => bawaan.clone(),

                        None => return self.raise(rchunk, "KEY", &format!("Kunci '{k}' tidak ditemukan (gunakan argumen ketiga untuk nilai bawaan)"), line),

                    },

                };

                hasil
            }

            50 => {
                let kamus = k_r!(0, "setel");

                if args.len() < 3 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "setel butuh 3 argumen (kamus, kunci, nilai)",
                        line,
                    );
                }

                self.cycles.watch(&kamus);
                kamus
                    .borrow_mut()
                    .insert(kunci_teks(&args[1]), args.swap_remove(2));

                Value::Kosong
            }

            51 => {
                let a = k_r!(0, "gabung_objek");

                if args.len() < 2 {
                    return self.raise(
                        rchunk,
                        "TYPE",
                        "gabung_objek butuh 2 argumen (kamus, kamus)",
                        line,
                    );
                }

                let b = match args.get(1) {
                    Some(Value::Kamus(b)) => b,

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 2 gabung_objek harus berupa kamus",
                            line,
                        )
                    }
                };

                let mut gabungan = a.borrow().clone();

                for (k, v) in b.borrow().iter() {
                    gabungan.insert(k.clone(), v.clone());
                }

                Value::Kamus(Rc::new(RefCell::new(gabungan)))
            }

            52 => {
                let path = s!(0);

                let resolved = self.resolve_sandbox(&path)?;

                match std::fs::read_to_string(&resolved) {
                    Ok(isi) => Value::Teks(isi),

                    Err(e) => {
                        return self.raise(
                            rchunk,
                            "FILE",
                            &format!("Gagal membaca berkas '{}': {}", path, e),
                            line,
                        )
                    }
                }
            }

            53 => {
                let path = s!(0);

                let isi = match args.get(1) {
                    Some(Value::Teks(t)) => t.as_str(),

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 2 tulis_file harus berupa teks",
                            line,
                        )
                    }
                };

                let resolved = self.resolve_sandbox(&path)?;

                match std::fs::write(&resolved, isi) {
                    Ok(()) => Value::Kosong,

                    Err(e) => {
                        return self.raise(
                            rchunk,
                            "FILE",
                            &format!("Gagal menulis berkas '{}': {}", path, e),
                            line,
                        )
                    }
                }
            }

            54 => {
                let path = s!(0);

                // Jalur tak dapat diakses tetap harus menghasilkan satu nilai di stack.
                Value::Bolean(self.resolve_sandbox(&path).is_ok_and(|p| p.is_file()))
            }

            55 => {
                let nama = s!(0);

                let bawaan = args.get(1);

                match std::env::var(&nama) {
                    Ok(v) => Value::Teks(v),

                    Err(_) => {
                        if let Some(bawaan) = bawaan {
                            Value::Teks(match bawaan {
                                Value::Teks(t) => t.clone(),

                                other => other.to_string(),
                            })
                        } else {
                            return self.raise(
                                rchunk,
                                "ENV",
                                &format!("Variabel lingkungan '{}' tidak ditemukan", nama),
                                line,
                            );
                        }
                    }
                }
            }

            56 => {
                let nama = s!(0);

                let nilai = s!(1);
                if nama.is_empty() || nama.contains(['=', '\0']) || nilai.contains('\0') {
                    return self.raise(
                        rchunk,
                        "ENV",
                        "Nama atau nilai variabel lingkungan tidak valid",
                        line,
                    );
                }

                std::env::set_var(&nama, &nilai);

                Value::Kosong
            }

            57 => {
                let milis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as f64)
                    .unwrap_or(0.0);

                Value::Angka(milis)
            }

            58 => {
                let ts = match args.first() {
                    Some(Value::Angka(n)) => *n as i64,

                    Some(_) => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 1 tanggal_sekarang harus berupa angka (timestamp)",
                            line,
                        )
                    }

                    None => std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0),
                };

                Value::Teks(iso_8601(ts))
            }

            59 => {
                let ts = match args.first() {
                    Some(Value::Angka(n)) => *n as i64,

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "Argumen 1 format_tanggal harus berupa angka (timestamp)",
                            line,
                        )
                    }
                };

                let pola = s!(1);

                let (y, mo, d) = civil_from_days(ts.div_euclid(86400000));

                let detik = ts.div_euclid(1000);

                let jam = detik.rem_euclid(86400) / 3600;

                let menit = detik.rem_euclid(3600) / 60;

                let dtk = detik.rem_euclid(60);

                let mut hasil = String::new();

                let mut sisa_pola = pola.as_str();

                while !sisa_pola.is_empty() {
                    if sisa_pola.starts_with("YYYY") {
                        hasil.push_str(&format!("{:04}", y));

                        sisa_pola = &sisa_pola[4..];
                    } else if sisa_pola.starts_with("MM") {
                        hasil.push_str(&format!("{:02}", mo));

                        sisa_pola = &sisa_pola[2..];
                    } else if sisa_pola.starts_with("DD") {
                        hasil.push_str(&format!("{:02}", d));

                        sisa_pola = &sisa_pola[2..];
                    } else if sisa_pola.starts_with("HH") {
                        hasil.push_str(&format!("{:02}", jam));

                        sisa_pola = &sisa_pola[2..];
                    } else if sisa_pola.starts_with("mm") {
                        hasil.push_str(&format!("{:02}", menit));

                        sisa_pola = &sisa_pola[2..];
                    } else if sisa_pola.starts_with("ss") {
                        hasil.push_str(&format!("{:02}", dtk));

                        sisa_pola = &sisa_pola[2..];
                    } else {
                        let c = sisa_pola.chars().next().unwrap();

                        hasil.push(c);

                        sisa_pola = &sisa_pola[c.len_utf8()..];
                    }
                }

                Value::Teks(hasil)
            }

            60 => {
                let dt = a!(0);

                if dt < 0.0 {
                    return self.raise(rchunk, "WAKTU", "tunda tidak menerima nilai negatif", line);
                }

                std::thread::sleep(std::time::Duration::from_secs_f64(dt));

                Value::Kosong
            }

            61 => {
                let t1 = a!(0);

                let t2 = a!(1);

                Value::Angka((t2 - t1).abs())
            }

            62 => Value::Bolean(matches!(args.first(), Some(Value::Angka(_)))),

            63 => Value::Bolean(matches!(args.first(), Some(Value::Teks(_)))),

            64 => Value::Bolean(matches!(args.first(), Some(Value::Daftar(_)))),

            65 => Value::Bolean(matches!(args.first(), Some(Value::Kamus(_)))),

            66 | 67 | 72 => {
                let nilai = match args.first() {
                    Some(v) => v,

                    None => return self.raise(rchunk, "TYPE", "Argumen harus berupa nilai", line),
                };

                Value::Bolean(nilai.is_truthy())
            }

            68 | 73 => {
                let nilai = match args.first() {
                    Some(v) => v,

                    None => return self.raise(rchunk, "TYPE", "Argumen harus berupa nilai", line),
                };

                match nilai {
                    Value::Teks(t) => Value::Daftar(Rc::new(RefCell::new(
                        t.chars()
                            .map(|c| Value::Teks(c.to_string()))
                            .collect::<Vec<_>>(),
                    ))),

                    Value::Daftar(d) => Value::Daftar(Rc::new(RefCell::new(d.borrow().clone()))),

                    Value::Kamus(k) => {
                        let mut kunci: Vec<String> = k.borrow().keys().cloned().collect();

                        kunci.sort();

                        Value::Daftar(Rc::new(RefCell::new(
                            kunci.into_iter().map(Value::Teks).collect::<Vec<_>>(),
                        )))
                    }

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "ke_larik hanya untuk teks, daftar, atau kamus",
                            line,
                        )
                    }
                }
            }

            69 => {
                let nilai = match args.first() {
                    Some(v) => v,

                    None => return self.raise(rchunk, "TYPE", "salin membutuhkan 1 argumen", line),
                };

                let mut visited = HashMap::new();

                salin_nilai(nilai, &mut visited)
            }

            70 => {
                let nilai = match args.first() {
                    Some(v) => v,

                    None => return self.raise(rchunk, "TYPE", "angka membutuhkan 1 argumen", line),
                };

                match nilai {
                    Value::Angka(n) => Value::Angka(*n),

                    Value::Bolean(b) => Value::Angka(if *b { 1.0 } else { 0.0 }),

                    Value::Teks(t) => match t.trim().parse::<f64>() {
                        Ok(n) => Value::Angka(n),

                        Err(_) => {
                            return self.raise(
                                rchunk,
                                "NaN",
                                &format!("Gagal mengonversi teks '{}' menjadi angka", t),
                                line,
                            )
                        }
                    },

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "angka hanya untuk angka, teks, atau bolean",
                            line,
                        )
                    }
                }
            }

            71 => {
                let nilai = match args.first() {
                    Some(v) => v,

                    None => return self.raise(rchunk, "TYPE", "teks membutuhkan 1 argumen", line),
                };

                Value::Teks(nilai.to_string())
            }

            74 => {
                let nilai = match args.first() {
                    Some(v) => v,

                    None => return self.raise(rchunk, "TYPE", "kamus membutuhkan 1 argumen", line),
                };

                match nilai {
                    Value::Kamus(k) => Value::Kamus(Rc::new(RefCell::new(k.borrow().clone()))),

                    Value::Daftar(d) => {
                        let mut hasil = HashMap::new();

                        for (i, e) in d.borrow().iter().enumerate() {
                            match e {

                                Value::Daftar(p) => {

                                    let pb = p.borrow();

                                    if pb.len() != 2 {

                                        return self.raise(

                                            rchunk,

                                            "TYPE",

                                            &format!(

                                                "Pasangan pada indeks {} harus berukuran 2 [kunci, nilai]",

                                                i

                                            ),

                                            line,

                                        );

                                    }

                                    hasil.insert(kunci_teks(&pb[0]), pb[1].clone());

                                }

                                _ => {

                                    return self.raise(

                                        rchunk,

                                        "TYPE",

                                        &format!(

                                            "Elemen pada indeks {} kamus() harus berupa pasangan [kunci, nilai]",

                                            i

                                        ),

                                        line,

                                    )

                                }

                            }
                        }

                        Value::Kamus(Rc::new(RefCell::new(hasil)))
                    }

                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "kamus hanya untuk kamus atau daftar pasangan",
                            line,
                        )
                    }
                }
            }

            75 => {
                let list: Vec<Value> = self
                    .program_args
                    .iter()
                    .map(|s| Value::Teks(s.clone()))
                    .collect();

                Value::Daftar(Rc::new(RefCell::new(list)))
            }

            76 => {
                let nilai = match args.first() {
                    Some(v) => v,
                    None => {
                        return self.raise(rchunk, "TYPE", "panjang membutuhkan 1 argumen", line)
                    }
                };
                match nilai {
                    Value::Daftar(d) => Value::Angka(d.borrow().len() as f64),
                    Value::Teks(s) => Value::Angka(s.chars().count() as f64),
                    Value::Kamus(k) => Value::Angka(k.borrow().len() as f64),
                    Value::Larik(l) => Value::Angka(l.borrow().panjang() as f64),
                    Value::Tabel(t) => Value::Angka(t.borrow().jumlah_baris() as f64),
                    _ => {
                        return self.raise(
                            rchunk,
                            "TYPE",
                            "panjang() hanya berlaku untuk daftar, teks, kamus, larik, atau tabel",
                            line,
                        )
                    }
                }
            }

            _ => return self.raise(rchunk, "RUNTIME", "Builtin tak dikenal", line),
        };

        self.stack.push(hasil);

        Ok(())
    }
}
