(function (g) {
  "use strict";
  if (g.__ev && g.__ev.__initialized) return;

  const HOST = Symbol.for("evernight.host");
  const MOD_MAP = Object.create(null);

  function evErr(code, msg, line) {
    const ln = line || 0;
    const e = new Error("BAHAYA [" + code + "]: Baris " + ln + " - " + msg);
    e.__evCode = code;
    e.__evMsg = String(msg);
    e.__evLine = ln;
    return e;
  }

  function catchMsg(e) {
    if (e && typeof e === "object" && e.__evMsg !== undefined) return String(e.__evMsg);
    if (e instanceof Error) return e.message;
    return String(e);
  }

  function isPlainKamus(v) {
    if (v === null || typeof v !== "object" || Array.isArray(v) || v[HOST]) return false;
    const proto = Object.getPrototypeOf(v);
    return proto === Object.prototype || proto === null;
  }

  function isHostObj(v) {
    return v !== null && typeof v === "object" && !Array.isArray(v) && (Boolean(v[HOST]) || !isPlainKamus(v));
  }

  function truthy(v) {
    if (v === null || v === undefined || v === false || v === 0 || v === "") return false;
    if (typeof v === "number") return v !== 0;
    if (Array.isArray(v)) return v.length > 0;
    if (isPlainKamus(v)) return Object.keys(v).length > 0;
    return true;
  }

  function formatNum(n) {
    if (Object.is(n, -0)) n = 0;
    if (Number.isNaN(n)) return "NaN";
    if (!Number.isFinite(n)) return n > 0 ? "inf" : "-inf";
    if (Math.trunc(n) === n && n >= -9007199254740992 && n <= 9007199254740992) {
      return n.toFixed(0);
    }
    return String(n);
  }

  function toStr(v) {
    if (v === null || v === undefined) return "kosong";
    if (typeof v === "boolean") return v ? "benar" : "salah";
    if (typeof v === "number") return formatNum(v);
    if (typeof v === "string") return v;
    if (typeof v === "function") return "<fungsi " + (v.__evName || v.name || "anonim") + ">";
    if (Array.isArray(v)) {
      return "[" + v.map(toStr).join(", ") + "]";
    }
    if (isHostObj(v)) {
      return typeof v.ke_teks === "function" ? v.ke_teks() : (v.__evDesc || "<objek web>");
    }
    const keys = Object.keys(v);
    return "{" + keys.map(function (k) { return k + ": " + toStr(v[k]); }).join(", ") + "}";
  }

  function checkNum(n, line, op) {
    if (typeof n !== "number") {
      throw evErr("TYPE", "Nilai harus berupa angka untuk '" + op + "'", line);
    }
    if (Number.isNaN(n)) {
      throw evErr("NaN", "Hasil operasi matematika tidak valid (Bukan Angka)!", line);
    }
    return n;
  }

  function add(a, b, line) {
    if (typeof a === "number" && typeof b === "number") {
      return checkNum(a + b, line, "+");
    }
    if (typeof a === "string" || typeof b === "string") {
      return toStr(a) + toStr(b);
    }
    throw evErr("TYPE", "Operator '+' tidak valid untuk tipe ini", line);
  }

  function sub(a, b, line) {
    if (typeof a === "number" && typeof b === "number") {
      return checkNum(a - b, line, "-");
    }
    throw evErr("TYPE", "Operator '-' tidak valid untuk tipe ini", line);
  }

  function mul(a, b, line) {
    if (typeof a === "number" && typeof b === "number") {
      return checkNum(a * b, line, "*");
    }
    if ((Array.isArray(a) && typeof b === "number") || (typeof a === "number" && Array.isArray(b))) {
      const arr = Array.isArray(a) ? a : b;
      const n = Array.isArray(a) ? b : a;
      if (!Number.isFinite(n) || Math.trunc(n) !== n) {
        throw evErr("TYPE", "Pengali pengulangan daftar harus berupa bilangan bulat", line);
      }
      if (n <= 0) return [];
      const total = arr.length * n;
      if (total > 10000000) {
        throw evErr("MEMORY", "Ukuran pengulangan daftar melebihi batas memori", line);
      }
      const out = [];
      for (let i = 0; i < n; i++) {
        for (let j = 0; j < arr.length; j++) out.push(arr[j]);
      }
      return out;
    }
    if ((typeof a === "string" && typeof b === "number") || (typeof a === "number" && typeof b === "string")) {
      const s = typeof a === "string" ? a : b;
      const n = typeof a === "string" ? b : a;
      if (!Number.isFinite(n) || Math.trunc(n) !== n) {
        throw evErr("TYPE", "Pengali pengulangan teks harus berupa bilangan bulat", line);
      }
      if (n <= 0) return "";
      if (s.length * n > 10000000) {
        throw evErr("MEMORY", "Panjang pengulangan teks melebihi batas memori", line);
      }
      return s.repeat(n);
    }
    throw evErr("TYPE", "Operator '*' tidak valid untuk tipe ini", line);
  }

  function div(a, b, line) {
    if (typeof a === "number" && typeof b === "number") {
      if (b === 0) throw evErr("DIVISION", "Pembagian dengan nol", line);
      return checkNum(a / b, line, "/");
    }
    throw evErr("TYPE", "Operator '/' tidak valid untuk tipe ini", line);
  }

  function mod(a, b, line) {
    if (typeof a === "number" && typeof b === "number") {
      if (b === 0) throw evErr("DIVISION", "Pembagian dengan nol", line);
      return checkNum(a % b, line, "%");
    }
    throw evErr("TYPE", "Operator '%' tidak valid untuk tipe ini", line);
  }

  function pow(a, b, line) {
    if (typeof a === "number" && typeof b === "number") {
      return checkNum(Math.pow(a, b), line, "**");
    }
    throw evErr("TYPE", "Operator '**' tidak valid untuk tipe ini", line);
  }

  function neg(a, line) {
    if (typeof a === "number") {
      return checkNum(-a, line, "-");
    }
    throw evErr("TYPE", "Operator '-' tidak valid untuk tipe ini", line);
  }

  function eq(a, b) {
    if (a === undefined) a = null;
    if (b === undefined) b = null;
    return a === b;
  }

  function neq(a, b) {
    return !eq(a, b);
  }

  function deepEq(a, b) {
    if (a === b) return true;
    if ((a === null || a === undefined) && (b === null || b === undefined)) return true;
    if (typeof a !== typeof b || a === null || b === null) return false;
    if (Array.isArray(a) && Array.isArray(b)) {
      if (a.length !== b.length) return false;
      for (let i = 0; i < a.length; i++) {
        if (!deepEq(a[i], b[i])) return false;
      }
      return true;
    }
    if (isPlainKamus(a) && isPlainKamus(b)) {
      const ka = Object.keys(a);
      const kb = Object.keys(b);
      if (ka.length !== kb.length) return false;
      for (let i = 0; i < ka.length; i++) {
        const k = ka[i];
        if (!Object.prototype.hasOwnProperty.call(b, k)) return false;
        if (!deepEq(a[k], b[k])) return false;
      }
      return true;
    }
    return false;
  }

  function cmpPair(a, b, op, line) {
    if (typeof a === "number" && typeof b === "number") return true;
    if (typeof a === "string" && typeof b === "string") return true;
    throw evErr("TYPE", "Operator '" + op + "' tidak valid untuk tipe ini", line);
  }
  function lt(a, b, line) { cmpPair(a, b, "<", line); return a < b; }
  function le(a, b, line) { cmpPair(a, b, "<=", line); return a <= b; }
  function gt(a, b, line) { cmpPair(a, b, ">", line); return a > b; }
  function ge(a, b, line) { cmpPair(a, b, ">=", line); return a >= b; }

  function inOp(item, coll, line) {
    if (typeof coll === "string") {
      if (typeof item !== "string") {
        throw evErr("TYPE", "Pencarian dalam teks membutuhkan substring bertipe teks", line);
      }
      return coll.indexOf(item) !== -1;
    }
    if (Array.isArray(coll)) {
      for (let i = 0; i < coll.length; i++) {
        if (deepEq(coll[i], item)) return true;
      }
      return false;
    }
    if (isPlainKamus(coll)) {
      if (typeof item !== "string") {
        throw evErr("TYPE", "Pencarian dalam kamus membutuhkan kunci bertipe teks", line);
      }
      return Object.prototype.hasOwnProperty.call(coll, item);
    }
    throw evErr("TYPE", "Operator 'dalam' membutuhkan teks, daftar, atau kamus di sisi kanan", line);
  }

  function roundRust(n) {
    return n >= 0 ? Math.floor(n + 0.5) : -Math.floor(-n + 0.5);
  }

  function getIdx(target, idx, line) {
    if (Array.isArray(target)) {
      if (typeof idx !== "number") throw evErr("TYPE", "Indeks daftar harus berupa angka", line);
      const raw = roundRust(idx);
      const actual = raw < 0 ? target.length + raw : raw;
      if (actual < 0 || actual >= target.length) {
        throw evErr("INDEX", "Indeks " + raw + " di luar batas daftar [0.." + (target.length - 1) + "]", line);
      }
      return target[actual];
    }
    if (typeof target === "string") {
      if (typeof idx !== "number") throw evErr("TYPE", "Indeks teks harus berupa angka", line);
      const chars = Array.from(target);
      const raw = roundRust(idx);
      const actual = raw < 0 ? chars.length + raw : raw;
      if (actual < 0 || actual >= chars.length) {
        throw evErr("INDEX", "Indeks " + raw + " di luar batas teks [0.." + (chars.length - 1) + "]", line);
      }
      return chars[actual];
    }
    if (isPlainKamus(target) || isHostObj(target)) {
      if (typeof idx !== "string") throw evErr("TYPE", "Kunci kamus harus berupa teks", line);
      if (Object.prototype.hasOwnProperty.call(target, idx) || (isHostObj(target) && idx in target)) {
        const v = target[idx];
        return typeof v === "function" && isHostObj(target) ? v.bind(target) : v;
      }
      throw evErr("KEY", "Kunci '" + idx + "' tidak ditemukan", line);
    }
    throw evErr("TYPE", "Tidak dapat mengindeks tipe ini", line);
  }

  function setIdx(target, idx, val, line) {
    if (Array.isArray(target)) {
      if (typeof idx !== "number") throw evErr("TYPE", "Indeks daftar harus berupa angka", line);
      const raw = roundRust(idx);
      const actual = raw < 0 ? target.length + raw : raw;
      if (actual < 0 || actual >= target.length) {
        throw evErr("INDEX", "Indeks " + raw + " di luar batas daftar [0.." + (target.length - 1) + "]", line);
      }
      target[actual] = val;
      return val;
    }
    if (isPlainKamus(target) || isHostObj(target)) {
      if (typeof idx !== "string") throw evErr("TYPE", "Kunci kamus harus berupa teks", line);
      target[idx] = val;
      return val;
    }
    throw evErr("TYPE", "Tidak dapat menetapkan indeks pada tipe ini", line);
  }

  function delIdx(target, idx, line) {
    if (Array.isArray(target)) {
      if (typeof idx !== "number") throw evErr("TYPE", "Indeks daftar harus berupa angka", line);
      const raw = roundRust(idx);
      const actual = raw < 0 ? target.length + raw : raw;
      if (actual < 0 || actual >= target.length) {
        throw evErr("INDEX", "Indeks " + raw + " di luar batas daftar", line);
      }
      target.splice(actual, 1);
      return;
    }
    if (isPlainKamus(target)) {
      if (typeof idx !== "string") throw evErr("TYPE", "Kunci kamus harus berupa teks", line);
      if (!Object.prototype.hasOwnProperty.call(target, idx)) {
        throw evErr("KEY", "Kunci '" + idx + "' tidak ditemukan untuk dihapus", line);
      }
      delete target[idx];
      return;
    }
    throw evErr("TYPE", "Tidak dapat menghapus indeks pada tipe ini", line);
  }

  function parseSliceInt(v, line) {
    if (v === null || v === undefined) return null;
    if (typeof v === "number" && Number.isFinite(v) && Math.trunc(v) === v) return v;
    throw evErr("TYPE", "Batas slice harus berupa bilangan bulat", line);
  }

  function sliceIndices(len, startV, endV, stepV, line) {
    const startOpt = parseSliceInt(startV, line);
    const endOpt = parseSliceInt(endV, line);
    const stepOpt = parseSliceInt(stepV, line);
    const stepVal = stepOpt === null ? 1 : stepOpt;
    if (stepVal === 0) throw evErr("INDEX", "Langkah slice tidak boleh nol!", line);
    const out = [];
    if (stepVal > 0) {
      let s = startOpt === null ? 0 : startOpt;
      if (s < 0) s += len;
      s = Math.max(0, Math.min(len, s));
      let e = endOpt === null ? len : endOpt;
      if (e < 0) e += len;
      e = Math.max(0, Math.min(len, e));
      for (let i = s; i < e; i += stepVal) out.push(i);
    } else {
      if (len === 0) return out;
      let s = startOpt === null ? len - 1 : (startOpt < 0 ? startOpt + len : startOpt);
      s = Math.max(-1, Math.min(len - 1, s));
      let e = endOpt === null ? -1 : (endOpt < 0 ? endOpt + len : endOpt);
      e = Math.max(-1, Math.min(len - 1, e));
      for (let i = s; i > e; i += stepVal) out.push(i);
    }
    return out;
  }

  function slice(target, start, end, step, line) {
    if (Array.isArray(target)) {
      const idxs = sliceIndices(target.length, start, end, step, line);
      return idxs.map(function (i) { return target[i]; });
    }
    if (typeof target === "string") {
      const chars = Array.from(target);
      const idxs = sliceIndices(chars.length, start, end, step, line);
      return idxs.map(function (i) { return chars[i]; }).join("");
    }
    throw evErr("TYPE", "Tidak dapat melakukan slicing pada tipe ini", line);
  }

  // ---- Builtins ----
  function checkStr(v, fnName, line) {
    if (typeof v !== "string") throw evErr("TYPE", fnName + " membutuhkan teks", line);
    return v;
  }
  function checkArr(v, fnName, line) {
    if (!Array.isArray(v)) throw evErr("TYPE", fnName + " membutuhkan daftar", line);
    return v;
  }
  function checkDict(v, fnName, line) {
    if (!isPlainKamus(v)) throw evErr("TYPE", fnName + " membutuhkan kamus", line);
    return v;
  }
  function checkNumArg(v, fnName, line) {
    if (typeof v !== "number") throw evErr("TYPE", fnName + " membutuhkan angka", line);
    return checkNum(v, line, fnName);
  }

  function deepCopy(v, seen) {
    if (v === null || typeof v !== "object") return v;
    if (isHostObj(v)) return v;
    if (!seen) seen = new WeakMap();
    if (seen.has(v)) return seen.get(v);
    if (Array.isArray(v)) {
      const out = [];
      seen.set(v, out);
      for (let i = 0; i < v.length; i++) out.push(deepCopy(v[i], seen));
      return out;
    }
    const out = {};
    seen.set(v, out);
    const keys = Object.keys(v);
    for (let i = 0; i < keys.length; i++) out[keys[i]] = deepCopy(v[keys[i]], seen);
    return out;
  }

  let rngSeed = (Date.now() ^ 0x5deece66d) >>> 0;

  const B = {
    pi: Math.PI,
    e: Math.E,

    cetak: function () {
      const lineOut = Array.prototype.map.call(arguments, toStr).join("");
      if (typeof B_hook.onPrint === "function") B_hook.onPrint(lineOut);
      else console.log(lineOut);
      return null;
    },
    bersihkan: function () {
      if (typeof B_hook.onClear === "function") B_hook.onClear();
      else if (typeof console.clear === "function") console.clear();
      return null;
    },
    baca: function (promptText) {
      if (typeof g.prompt === "function") {
        const res = g.prompt(promptText !== undefined ? toStr(promptText) : "");
        return res === null ? "" : res;
      }
      return "";
    },
    baca_angka: function (promptText) {
      const s = B.baca(promptText);
      const n = Number(String(s).trim());
      if (String(s).trim() === "" || Number.isNaN(n)) {
        throw evErr("NaN", "Gagal mengonversi masukan '" + s + "' menjadi angka", 0);
      }
      return n;
    },
    argumen: function () { return []; },

    panjang: function (x) {
      if (Array.isArray(x)) return x.length;
      if (typeof x === "string") return Array.from(x).length;
      if (isPlainKamus(x)) return Object.keys(x).length;
      throw evErr("TYPE", "panjang() hanya berlaku untuk daftar, teks, atau kamus", 0);
    },

    // String
    besar: function (s) { return checkStr(s, "besar", 0).toUpperCase(); },
    kecil: function (s) { return checkStr(s, "kecil", 0).toLowerCase(); },
    bersih: function (s) { return checkStr(s, "bersih", 0).trim(); },
    potong: function (s, awal, akhir) {
      const chars = Array.from(checkStr(s, "potong", 0));
      const len = chars.length;
      let a = Math.trunc(checkNumArg(awal, "potong", 0));
      let b = akhir === undefined || akhir === null ? len : Math.trunc(checkNumArg(akhir, "potong", 0));
      if (a < 0) a += len;
      if (b < 0) b += len;
      a = Math.max(0, Math.min(len, a));
      b = Math.max(0, Math.min(len, b));
      return a >= b ? "" : chars.slice(a, b).join("");
    },
    pecah: function (s, sep) {
      const str = checkStr(s, "pecah", 0);
      const p = checkStr(sep, "pecah", 0);
      if (p === "") {
        const chars = Array.from(str);
        return ["", ...chars, ""];
      }
      return str.split(p);
    },
    gabung: function (lst, sep) {
      const arr = checkArr(lst, "gabung", 0);
      const p = checkStr(sep, "gabung", 0);
      return arr.map(toStr).join(p);
    },
    ganti: function (s, lama, baru) {
      return checkStr(s, "ganti", 0).split(checkStr(lama, "ganti", 0)).join(checkStr(baru, "ganti", 0));
    },
    mengandung: function (s, sub) {
      return checkStr(s, "mengandung", 0).indexOf(checkStr(sub, "mengandung", 0)) !== -1;
    },
    mulai_dengan: function (s, pre) {
      return checkStr(s, "mulai_dengan", 0).startsWith(checkStr(pre, "mulai_dengan", 0));
    },
    akhir_dengan: function (s, suf) {
      return checkStr(s, "akhir_dengan", 0).endsWith(checkStr(suf, "akhir_dengan", 0));
    },
    ulang_teks: function (s, n) {
      const str = checkStr(s, "ulang_teks", 0);
      const c = Math.trunc(checkNumArg(n, "ulang_teks", 0));
      return c <= 0 ? "" : str.repeat(c);
    },
    format: function (tpl) {
      let out = checkStr(tpl, "format", 0);
      for (let i = 1; i < arguments.length; i++) {
        out = out.split("{" + (i - 1) + "}").join(toStr(arguments[i]));
      }
      return out;
    },

    // Math
    akar: function (x) {
      const n = checkNumArg(x, "akar", 0);
      if (n < 0) throw evErr("MATH", "Akar kuadrat tidak terdefinisi untuk angka negatif", 0);
      return Math.sqrt(n);
    },
    pangkat: function (a, b) {
      return Math.pow(checkNumArg(a, "pangkat", 0), checkNumArg(b, "pangkat", 0));
    },
    bulat_bawah: function (x) { return Math.floor(checkNumArg(x, "bulat_bawah", 0)); },
    bulat_atas: function (x) { return Math.ceil(checkNumArg(x, "bulat_atas", 0)); },
    pembulatan: function (x) { return roundRust(checkNumArg(x, "pembulatan", 0)); },
    bundar: function (x) { return roundRust(checkNumArg(x, "bundar", 0)); },
    mutlak: function (x) { return Math.abs(checkNumArg(x, "mutlak", 0)); },
    abs: function (x) { return Math.abs(checkNumArg(x, "abs", 0)); },
    acak_antara: function (min, max) {
      let a = Math.trunc(checkNumArg(min, "acak_antara", 0));
      let b = Math.trunc(checkNumArg(max, "acak_antara", 0));
      if (a > b) { const t = a; a = b; b = t; }
      rngSeed = (rngSeed * 1664525 + 1013904223) >>> 0;
      const span = b - a + 1;
      return a + (rngSeed % span);
    },
    log: function (x) {
      const n = checkNumArg(x, "log", 0);
      if (n <= 0) throw evErr("MATH", "Logaritma tidak terdefinisi untuk angka nol atau negatif", 0);
      return Math.log(n);
    },
    faktorial: function (x) {
      const n = checkNumArg(x, "faktorial", 0);
      if (n < 0 || Math.trunc(n) !== n) {
        throw evErr("JUMLAH", "Faktorial hanya untuk bilangan bulat tak-negatif", 0);
      }
      if (n > 170) throw evErr("JUMLAH", "Faktorial melebihi batas angka (maksimal 170)", 0);
      let res = 1;
      for (let i = 2; i <= n; i++) res *= i;
      return res;
    },
    min: function () {
      if (arguments.length < 2) throw evErr("TYPE", "min membutuhkan minimal 2 argumen angka", 0);
      let m = checkNumArg(arguments[0], "min", 0);
      for (let i = 1; i < arguments.length; i++) {
        const v = checkNumArg(arguments[i], "min", 0);
        if (v < m) m = v;
      }
      return m;
    },
    max: function () {
      if (arguments.length < 2) throw evErr("TYPE", "max membutuhkan minimal 2 argumen angka", 0);
      let m = checkNumArg(arguments[0], "max", 0);
      for (let i = 1; i < arguments.length; i++) {
        const v = checkNumArg(arguments[i], "max", 0);
        if (v > m) m = v;
      }
      return m;
    },
    sin: function (x) { return Math.sin(checkNumArg(x, "sin", 0)); },
    cos: function (x) { return Math.cos(checkNumArg(x, "cos", 0)); },
    tan: function (x) { return Math.tan(checkNumArg(x, "tan", 0)); },

    // List
    tambah: function (lst, val) {
      checkArr(lst, "tambah", 0);
      if (arguments.length < 2) throw evErr("TYPE", "tambah membutuhkan 2 argumen (daftar, nilai)", 0);
      lst.push(val);
      return null;
    },
    sisip: function (lst, idx, val) {
      const arr = checkArr(lst, "sisip", 0);
      if (arguments.length < 3) throw evErr("TYPE", "sisip butuh 3 argumen (daftar, indeks, nilai)", 0);
      let i = Math.trunc(checkNumArg(idx, "sisip", 0));
      if (i < 0) i += arr.length;
      if (i < 0 || i > arr.length) throw evErr("INDEX", "Indeks " + i + " di luar batas daftar", 0);
      arr.splice(i, 0, val);
      return null;
    },
    hapus: function (lst, target) {
      const arr = checkArr(lst, "hapus", 0);
      if (arguments.length < 2) throw evErr("TYPE", "hapus membutuhkan 2 argumen (daftar, nilai)", 0);
      for (let i = 0; i < arr.length; i++) {
        if (deepEq(arr[i], target)) { arr.splice(i, 1); break; }
      }
      return null;
    },
    urutkan: function (lst) {
      const arr = checkArr(lst, "urutkan", 0).slice();
      const allNum = arr.every(function (v) { return typeof v === "number"; });
      const allStr = arr.every(function (v) { return typeof v === "string"; });
      if (!allNum && !allStr) throw evErr("TYPE", "urutkan hanya untuk daftar angka atau daftar teks", 0);
      if (allNum) arr.sort(function (a, b) { return a - b; });
      else arr.sort(function (a, b) { return a < b ? -1 : a > b ? 1 : 0; });
      return arr;
    },
    balik: function (lst) {
      if (typeof lst === "string") return Array.from(lst).reverse().join("");
      return checkArr(lst, "balik", 0).slice().reverse();
    },
    unik: function (lst) {
      const arr = checkArr(lst, "unik", 0);
      const out = [];
      for (let i = 0; i < arr.length; i++) {
        let seen = false;
        for (let j = 0; j < out.length; j++) {
          if (deepEq(out[j], arr[i])) { seen = true; break; }
        }
        if (!seen) out.push(arr[i]);
      }
      return out;
    },
    jumlah: function (lst) {
      const arr = checkArr(lst, "jumlah", 0);
      let tot = 0;
      for (let i = 0; i < arr.length; i++) {
        if (typeof arr[i] !== "number") throw evErr("TYPE", "jumlah hanya menerima angka", 0);
        tot += arr[i];
      }
      return tot;
    },
    rata_rata: function (lst) {
      const arr = checkArr(lst, "rata_rata", 0);
      if (arr.length === 0) throw evErr("JUMLAH", "rata_rata dari daftar kosong tidak terdefinisi", 0);
      let tot = 0;
      for (let i = 0; i < arr.length; i++) {
        if (typeof arr[i] !== "number") throw evErr("TYPE", "rata_rata hanya menerima angka", 0);
        tot += arr[i];
      }
      return tot / arr.length;
    },
    gabung_larik: function (a, b) {
      const arrA = checkArr(a, "gabung_larik", 0);
      const arrB = checkArr(b, "gabung_larik", 0);
      return arrA.concat(arrB);
    },
    iris: function (lst, start, end) {
      const arr = checkArr(lst, "iris", 0);
      const len = arr.length;
      let a = Math.trunc(checkNumArg(start, "iris", 0));
      let b = typeof end === "number" ? Math.trunc(end) : len;
      if (a < 0) a += len;
      if (b < 0) b += len;
      a = Math.max(0, Math.min(len, a));
      b = Math.max(0, Math.min(len, b));
      return a >= b ? [] : arr.slice(a, b);
    },
    cari: function (lst, target) {
      const arr = checkArr(lst, "cari", 0);
      if (arguments.length < 2) throw evErr("TYPE", "cari membutuhkan 2 argumen (daftar, target)", 0);
      for (let i = 0; i < arr.length; i++) {
        if (deepEq(arr[i], target)) return i;
      }
      return -1;
    },
    ada: function (lst, target) {
      return B.cari(lst, target) !== -1;
    },
    peta: function (lst, fn) {
      const arr = checkArr(lst, "peta", 0).slice();
      if (typeof fn !== "function") throw evErr("TYPE", "argumen 2 peta harus berupa fungsi", 0);
      return arr.map(function (x) { return fn(x); });
    },
    saring: function (lst, fn) {
      const arr = checkArr(lst, "saring", 0).slice();
      if (typeof fn !== "function") throw evErr("TYPE", "argumen 2 saring harus berupa fungsi", 0);
      return arr.filter(function (x) { return truthy(fn(x)); });
    },
    lipat: function (lst, awal, fn) {
      const arr = checkArr(lst, "lipat", 0).slice();
      if (typeof fn !== "function") throw evErr("TYPE", "argumen 3 lipat harus berupa fungsi", 0);
      let acc = awal;
      for (let i = 0; i < arr.length; i++) acc = fn(acc, arr[i]);
      return acc;
    },
    setiap: function (lst, fn) {
      const arr = checkArr(lst, "setiap", 0).slice();
      if (typeof fn !== "function") throw evErr("TYPE", "argumen 2 setiap harus berupa fungsi", 0);
      for (let i = 0; i < arr.length; i++) fn(arr[i]);
      return null;
    },

    // Dict
    kunci: function (k) {
      return Object.keys(checkDict(k, "kunci", 0)).sort(function (a, b) { return a < b ? -1 : a > b ? 1 : 0; });
    },
    nilai: function (k) {
      const d = checkDict(k, "nilai", 0);
      return B.kunci(d).map(function (key) { return d[key]; });
    },
    pasangan: function (k) {
      const d = checkDict(k, "pasangan", 0);
      return B.kunci(d).map(function (key) { return [key, d[key]]; });
    },
    ada_kunci: function (k, key) {
      return Object.prototype.hasOwnProperty.call(checkDict(k, "ada_kunci", 0), toStr(key));
    },
    hapus_kunci: function (k, key) {
      delete checkDict(k, "hapus_kunci", 0)[toStr(key)];
      return null;
    },
    dapatkan: function (k, key, bawaan) {
      const d = checkDict(k, "dapatkan", 0);
      const ks = toStr(key);
      if (Object.prototype.hasOwnProperty.call(d, ks)) return d[ks];
      if (arguments.length >= 3) return bawaan;
      throw evErr("KEY", "Kunci '" + ks + "' tidak ditemukan", 0);
    },
    setel: function (k, key, val) {
      checkDict(k, "setel", 0)[toStr(key)] = val;
      return null;
    },
    gabung_objek: function (a, b) {
      return Object.assign({}, checkDict(a, "gabung_objek", 0), checkDict(b, "gabung_objek", 0));
    },

    // Time & Utility
    waktu_sekarang: function () { return Date.now(); },
    tanggal_sekarang: function (ts) {
      const d = new Date(ts !== undefined ? checkNumArg(ts, "tanggal_sekarang", 0) : Date.now());
      return d.toISOString().replace("T", " ").replace("Z", "");
    },
    format_tanggal: function (ts, pola) {
      const d = new Date(checkNumArg(ts, "format_tanggal", 0));
      const p2 = function (n) { return String(n).padStart(2, "0"); };
      return checkStr(pola, "format_tanggal", 0)
        .replace(/YYYY/g, String(d.getUTCFullYear()).padStart(4, "0"))
        .replace(/MM/g, p2(d.getUTCMonth() + 1))
        .replace(/DD/g, p2(d.getUTCDate()))
        .replace(/HH/g, p2(d.getUTCHours()))
        .replace(/mm/g, p2(d.getUTCMinutes()))
        .replace(/ss/g, p2(d.getUTCSeconds()));
    },
    tunda: function (detik) {
      const n = checkNumArg(detik, "tunda", 0);
      if (n < 0) throw evErr("WAKTU", "tunda tidak menerima nilai negatif", 0);
      return null;
    },
    selisih_waktu: function (t1, t2) {
      return Math.abs(checkNumArg(t2, "selisih_waktu", 0) - checkNumArg(t1, "selisih_waktu", 0));
    },

    adalah_angka: function (v) { return typeof v === "number"; },
    adalah_teks: function (v) { return typeof v === "string"; },
    adalah_daftar: function (v) { return Array.isArray(v); },
    adalah_kamus: function (v) { return isPlainKamus(v); },
    ke_boolean: function (v) { return truthy(v); },
    e_boolean: function (v) { return truthy(v); },
    bolean: function (v) { return truthy(v); },
    ke_larik: function (v) {
      if (typeof v === "string") return Array.from(v);
      if (Array.isArray(v)) return v.slice();
      if (isPlainKamus(v)) return B.kunci(v);
      throw evErr("TYPE", "ke_larik hanya untuk teks, daftar, atau kamus", 0);
    },
    daftar: function (v) { return B.ke_larik(v); },
    salin: function (v) { return deepCopy(v); },
    angka: function (v) {
      if (typeof v === "number") return v;
      if (typeof v === "boolean") return v ? 1 : 0;
      if (typeof v === "string") {
        const trimmed = v.trim();
        if (trimmed === "") throw evErr("NaN", "Gagal mengonversi teks '" + v + "' menjadi angka", 0);
        const n = Number(trimmed);
        if (Number.isNaN(n)) throw evErr("NaN", "Gagal mengonversi teks '" + v + "' menjadi angka", 0);
        return n;
      }
      throw evErr("TYPE", "angka hanya untuk angka, teks, atau bolean", 0);
    },
    teks: function (v) { return toStr(v); },
    kamus: function (v) {
      if (isPlainKamus(v)) return Object.assign({}, v);
      if (Array.isArray(v)) {
        const out = {};
        for (let i = 0; i < v.length; i++) {
          const item = v[i];
          if (!Array.isArray(item) || item.length !== 2) {
            throw evErr("TYPE", "Elemen pada indeks " + i + " kamus() harus berupa pasangan [kunci, nilai]", 0);
          }
          out[toStr(item[0])] = item[1];
        }
        return out;
      }
      throw evErr("TYPE", "kamus hanya untuk kamus atau daftar pasangan", 0);
    },
  };

  const B_hook = { onPrint: null, onClear: null };

  // Collection methods tables
  const DAFTAR_METHODS = {
    tambah: function (v) { this.push(v); return null; },
    sisip: function (i, v) { return B.sisip(this, i, v); },
    hapus: function (v) { return B.hapus(this, v); },
    ambil: function () {
      if (this.length === 0) throw evErr("INDEX", "Daftar kosong tidak bisa di-ambil()", 0);
      return this.pop();
    },
    bersihkan: function () { this.length = 0; return null; },
    urutkan: function () { return B.urutkan(this); },
    balik: function () { return this.slice().reverse(); },
    unik: function () { return B.unik(this); },
    jumlah: function () { return B.jumlah(this); },
    rata_rata: function () { return B.rata_rata(this); },
    gabung: function (sep) { return B.gabung(this, sep); },
    iris: function (a, b) { return B.iris(this, a, b); },
    cari: function (x) { return B.cari(this, x); },
    ada: function (x) { return B.ada(this, x); },
    peta: function (fn) { return B.peta(this, fn); },
    saring: function (fn) { return B.saring(this, fn); },
    lipat: function (awal, fn) { return B.lipat(this, awal, fn); },
    setiap: function (fn) { return B.setiap(this, fn); },
    salin: function () { return B.salin(this); },
    gabung_larik: function (b) { return B.gabung_larik(this, b); },
  };

  const TEKS_METHODS = {
    besar: function () { return this.toUpperCase(); },
    kecil: function () { return this.toLowerCase(); },
    bersih: function () { return this.trim(); },
    potong: function (a, b) { return B.potong(this, a, b); },
    pecah: function (sep) { return B.pecah(this, sep); },
    ganti: function (l, b) { return B.ganti(this, l, b); },
    mengandung: function (sub) { return this.indexOf(sub) !== -1; },
    mulai_dengan: function (p) { return this.startsWith(p); },
    akhir_dengan: function (s) { return this.endsWith(s); },
    ulang: function (n) { return B.ulang_teks(this, n); },
    ulang_teks: function (n) { return B.ulang_teks(this, n); },
    format: function () { return B.format.apply(null, [this].concat(Array.prototype.slice.call(arguments))); },
    balik: function () { return Array.from(this).reverse().join(""); },
  };

  const KAMUS_METHODS = {
    kunci: function () { return B.kunci(this); },
    nilai: function () { return B.nilai(this); },
    pasangan: function () { return B.pasangan(this); },
    ada_kunci: function (k) { return B.ada_kunci(this, k); },
    hapus_kunci: function (k) { return B.hapus_kunci(this, k); },
    dapatkan: function () {
      const args = [this].concat(Array.prototype.slice.call(arguments));
      return B.dapatkan.apply(null, args);
    },
    setel: function (k, v) { return B.setel(this, k, v); },
    gabung: function (b) { return B.gabung_objek(this, b); },
    gabung_objek: function (b) { return B.gabung_objek(this, b); },
    bersihkan: function () {
      for (const k of Object.keys(this)) delete this[k];
      return null;
    },
    salin: function () { return B.salin(this); },
  };

  function getProp(target, key, line) {
    if (isPlainKamus(target)) {
      if (Object.prototype.hasOwnProperty.call(target, key)) return target[key];
      if (key === "panjang") return Object.keys(target).length;
      if (Object.prototype.hasOwnProperty.call(KAMUS_METHODS, key)) {
        return KAMUS_METHODS[key].bind(target);
      }
      throw evErr("KEY", "Kunci '" + key + "' tidak ditemukan", line);
    }
    if (Array.isArray(target)) {
      if (key === "panjang") return target.length;
      if (Object.prototype.hasOwnProperty.call(DAFTAR_METHODS, key)) {
        return DAFTAR_METHODS[key].bind(target);
      }
      throw evErr("TYPE", "Metode '" + key + "' tidak dikenal untuk daftar", line);
    }
    if (typeof target === "string") {
      if (key === "panjang") return Array.from(target).length;
      if (Object.prototype.hasOwnProperty.call(TEKS_METHODS, key)) {
        return TEKS_METHODS[key].bind(target);
      }
      throw evErr("TYPE", "Metode '" + key + "' tidak dikenal untuk teks", line);
    }
    if (isHostObj(target)) {
      if (key in target && target[key] !== undefined) {
        const v = target[key];
        return typeof v === "function" ? v.bind(target) : v;
      }
      throw evErr("KEY", "Properti atau metode '" + key + "' tidak ditemukan pada objek", line);
    }
    throw evErr("TYPE", "Tidak dapat mengakses properti pada tipe ini", line);
  }

  function setProp(target, key, val, line) {
    if (isPlainKamus(target) || isHostObj(target)) {
      target[key] = val;
      return val;
    }
    throw evErr("TYPE", "Tidak dapat mengatur properti pada tipe ini", line);
  }

  function delKey(target, key, line) {
    if (isPlainKamus(target)) {
      if (!Object.prototype.hasOwnProperty.call(target, key)) {
        throw evErr("KEY", "Kunci '" + key + "' tidak ditemukan", line);
      }
      delete target[key];
      return;
    }
    throw evErr("TYPE", "Target hapus properti harus berupa kamus", line);
  }

  function callVal(fn, args, line) {
    if (typeof fn !== "function") {
      throw evErr("FUNGSI", "Nilai tidak dapat dipanggil sebagai fungsi", line);
    }
    const res = fn.apply(null, args);
    return res === undefined ? null : res;
  }

  function iterRange(start, end, line) {
    const s = checkNumArg(start, "untuk..dari", line);
    const e = checkNumArg(end, "untuk..sampai", line);
    const out = [];
    for (let i = s; i <= e; i += 1) out.push(i);
    return out;
  }

  function iterColl(coll, line) {
    if (Array.isArray(coll)) return coll.slice();
    if (typeof coll === "string") return Array.from(coll);
    throw evErr("TYPE", "Perulangan 'untuk' hanya menerima daftar atau teks", line);
  }

  function spreadArr(v, line) {
    if (Array.isArray(v)) return v;
    throw evErr("TYPE", "Spread '...' dalam daftar/panggilan harus berupa daftar", line);
  }

  function spreadObj(v, line) {
    if (isPlainKamus(v)) return v;
    throw evErr("TYPE", "Spread '...' dalam kamus harus berupa kamus", line);
  }

  function dictKey(v, line) {
    if (typeof v !== "string") {
      throw evErr("TYPE", "Kunci kamus harus berupa teks", line);
    }
    return v;
  }

  function destrDaftar(v, minNeeded, exactCheck, line) {
    if (!Array.isArray(v)) {
      throw evErr("TYPE", "Destructuring daftar membutuhkan nilai bertipe daftar", line);
    }
    if (exactCheck && v.length < minNeeded) {
      throw evErr("INDEX", "Daftar terlalu pendek untuk destructuring (butuh minimal " + minNeeded + ", ada " + v.length + ")", line);
    }
    return v;
  }

  function destrKamus(v, line) {
    if (!isPlainKamus(v)) {
      throw evErr("TYPE", "Destructuring kamus membutuhkan nilai bertipe kamus", line);
    }
    return v;
  }

  function kamusRest(obj, excluded) {
    const out = {};
    const excl = new Set(excluded);
    for (const k of Object.keys(obj)) {
      if (!excl.has(k)) out[k] = obj[k];
    }
    return out;
  }

  function assertCond(cond, msg, line) {
    if (!truthy(cond)) {
      throw evErr("ASSERT", msg !== undefined && msg !== null ? toStr(msg) : "Pernyataan tidak benar!", line);
    }
    return null;
  }

  // ---- Built-in Modules ----
  function registerMod(name, obj) {
    if (obj && typeof obj === "object" && !obj[HOST]) {
      try { obj[HOST] = true; } catch (_) {}
    }
    MOD_MAP[name] = obj;
    return obj;
  }

  function getMod(name, line) {
    if (Object.prototype.hasOwnProperty.call(MOD_MAP, name)) return MOD_MAP[name];
    throw evErr("FILE", "Modul '" + name + "' belum dimuat atau tidak dikenal", line);
  }

  function pick(modObj, sym, modName, line) {
    if (modObj && typeof modObj === "object") {
      if (modObj[HOST]) {
        if ((sym in modObj) && modObj[sym] !== undefined) {
          const v = modObj[sym];
          return typeof v === "function" ? v.bind(modObj) : v;
        }
      } else if (Object.prototype.hasOwnProperty.call(modObj, sym)) {
        return modObj[sym];
      }
    }
    throw evErr("KEY", "Simbol '" + sym + "' tidak ditemukan dalam modul '" + modName + "'", line);
  }

  // JSON stdlib module (parity with evernight_core::json)
  function validateJsonValue(v, line, depth) {
    if (depth > 64) throw evErr("JSON", "Objek terlalu dalam atau siklik untuk JSON!", line);
    if (v === null || typeof v === "boolean" || typeof v === "string") return v;
    if (typeof v === "number") {
      if (!Number.isFinite(v)) throw evErr("JSON", "Angka NaN/Infinity tidak valid di JSON", line);
      return v;
    }
    if (Array.isArray(v)) {
      return v.map(function (item) { return validateJsonValue(item, line, depth + 1); });
    }
    if (isPlainKamus(v)) {
      const out = {};
      const keys = Object.keys(v).sort();
      for (let i = 0; i < keys.length; i++) {
        out[keys[i]] = validateJsonValue(v[keys[i]], line, depth + 1);
      }
      return out;
    }
    throw evErr("JSON", "Tipe nilai tidak dapat diserialisasi ke JSON", line);
  }

  registerMod("json", {
    [HOST]: true,
    urai: function (teks) {
      if (typeof teks !== "string") throw evErr("TYPE", "json.urai membutuhkan argumen teks", 0);
      try {
        return JSON.parse(teks);
      } catch (e) {
        throw evErr("JSON", "Gagal mengurai JSON: " + e.message, 0);
      }
    },
    tulis: function (nilai, rapi) {
      if (arguments.length === 0) {
        throw evErr("TYPE", "json.tulis membutuhkan minimal 1 argumen", 0);
      }
      if (arguments.length >= 2 && typeof rapi !== "boolean") {
        throw evErr("TYPE", "Argumen kedua json.tulis (rapi) harus bolean", 0);
      }
      const clean = validateJsonValue(nilai, 0, 0);
      return rapi ? JSON.stringify(clean, null, 2) + "\n" : JSON.stringify(clean);
    },
  });

  registerMod("matematika", {
    [HOST]: true,
    pi: B.pi, e: B.e,
    akar: B.akar, pangkat: B.pangkat, bulat_bawah: B.bulat_bawah, bulat_atas: B.bulat_atas,
    pembulatan: B.pembulatan, bundar: B.bundar, mutlak: B.mutlak, abs: B.abs,
    acak_antara: B.acak_antara, log: B.log, faktorial: B.faktorial,
    min: B.min, max: B.max, sin: B.sin, cos: B.cos, tan: B.tan,
  });
  registerMod("string", {
    [HOST]: true,
    besar: B.besar, kecil: B.kecil, bersih: B.bersih, potong: B.potong,
    pecah: B.pecah, gabung: B.gabung, ganti: B.ganti, mengandung: B.mengandung,
    mulai_dengan: B.mulai_dengan, akhir_dengan: B.akhir_dengan, ulang_teks: B.ulang_teks, format: B.format,
  });
  registerMod("daftar", {
    [HOST]: true,
    tambah: B.tambah, sisip: B.sisip, hapus: B.hapus, urutkan: B.urutkan,
    balik: B.balik, unik: B.unik, jumlah: B.jumlah, rata_rata: B.rata_rata,
    gabung_larik: B.gabung_larik, iris: B.iris, cari: B.cari, ada: B.ada,
    peta: B.peta, saring: B.saring, lipat: B.lipat, setiap: B.setiap,
  });
  registerMod("kamus", {
    [HOST]: true,
    kunci: B.kunci, nilai: B.nilai, pasangan: B.pasangan, ada_kunci: B.ada_kunci,
    hapus_kunci: B.hapus_kunci, dapatkan: B.dapatkan, setel: B.setel, gabung_objek: B.gabung_objek,
  });
  registerMod("utilitas", {
    [HOST]: true,
    adalah_angka: B.adalah_angka, adalah_teks: B.adalah_teks, adalah_daftar: B.adalah_daftar,
    adalah_kamus: B.adalah_kamus, ke_boolean: B.ke_boolean, e_boolean: B.e_boolean, bolean: B.bolean,
    ke_larik: B.ke_larik, salin: B.salin, angka: B.angka, teks: B.teks, daftar: B.daftar,
    kamus: B.kamus, panjang: B.panjang,
  });
  registerMod("konsol", {
    [HOST]: true,
    cetak: B.cetak, baca: B.baca, baca_angka: B.baca_angka, bersihkan: B.bersihkan,
  });
  registerMod("sistem", {
    [HOST]: true,
    waktu_sekarang: B.waktu_sekarang, tanggal_sekarang: B.tanggal_sekarang,
    format_tanggal: B.format_tanggal, tunda: B.tunda, selisih_waktu: B.selisih_waktu,
    argumen: B.argumen,
  });

  g.__ev = {
    __initialized: true,
    HOST: HOST,
    err: evErr,
    catchMsg: catchMsg,
    isPlainKamus: isPlainKamus,
    truthy: truthy,
    toStr: toStr,
    add: add,
    sub: sub,
    mul: mul,
    div: div,
    modulo: mod,
    pow: pow,
    neg: neg,
    eq: eq,
    neq: neq,
    deepEq: deepEq,
    lt: lt,
    le: le,
    gt: gt,
    ge: ge,
    inOp: inOp,
    getIdx: getIdx,
    setIdx: setIdx,
    delIdx: delIdx,
    slice: slice,
    getProp: getProp,
    setProp: setProp,
    delKey: delKey,
    callVal: callVal,
    iterRange: iterRange,
    iterColl: iterColl,
    spreadArr: spreadArr,
    spreadObj: spreadObj,
    dictKey: dictKey,
    destrDaftar: destrDaftar,
    destrKamus: destrKamus,
    kamusRest: kamusRest,
    assert: assertCond,
    b: B,
    set onPrint(fn) { B_hook.onPrint = fn; },
    get onPrint() { return B_hook.onPrint; },
    set onClear(fn) { B_hook.onClear = fn; },
    get onClear() { return B_hook.onClear; },
    registerMod: registerMod,
    mod: getMod,
    pick: pick,
  };
})(typeof globalThis !== "undefined" ? globalThis : window);
