use evernight_web::{
    proses_berkas_html, proses_html, rakit_runtime, transpile_source, HtmlProcessOptions,
    RuntimeOptions, TranspileOptions,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("evn_fe_{}_{}_{}", prefix, std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("gagal membuat direktori temporer tes frontend");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Harness browser tiruan ringan untuk mengeksekusi modul `dom`, `gaya`, `kanvas`, & `animasi`
/// secara headlessly di Node.js tanpa ketergantungan npm.
const MOCK_BROWSER_HARNESS: &str = r####"
const __mock = {
  drawCalls: [],
  fetchLog: [],
  fetchResponder: null,
  storage: new Map(),
  winListeners: new Map(),
  rafQueue: [],
};

class MockNode {
  constructor(nodeType, tagName) {
    this.nodeType = nodeType;
    this.tagName = tagName ? String(tagName).toUpperCase() : "";
    this.childNodes = [];
    this.parentNode = null;
    this._text = "";
  }
  get parentElement() {
    return this.parentNode && this.parentNode.nodeType === 1 ? this.parentNode : null;
  }
  get firstChild() {
    return this.childNodes.length > 0 ? this.childNodes[0] : null;
  }
  get children() {
    return this.childNodes.filter(function (c) { return c.nodeType === 1; });
  }
  appendChild(node) {
    if (node.parentNode) node.parentNode.removeChild(node);
    node.parentNode = this;
    this.childNodes.push(node);
    return node;
  }
  insertBefore(node, refNode) {
    if (node.parentNode) node.parentNode.removeChild(node);
    const idx = this.childNodes.indexOf(refNode);
    node.parentNode = this;
    if (idx === -1) this.childNodes.push(node);
    else this.childNodes.splice(idx, 0, node);
    return node;
  }
  removeChild(node) {
    const idx = this.childNodes.indexOf(node);
    if (idx !== -1) {
      this.childNodes.splice(idx, 1);
      node.parentNode = null;
    }
    return node;
  }
  replaceChild(newNode, oldNode) {
    const idx = this.childNodes.indexOf(oldNode);
    if (idx !== -1) {
      if (newNode.parentNode) newNode.parentNode.removeChild(newNode);
      oldNode.parentNode = null;
      newNode.parentNode = this;
      this.childNodes[idx] = newNode;
    }
    return oldNode;
  }
  remove() {
    if (this.parentNode) this.parentNode.removeChild(this);
  }
}

class MockTextNode extends MockNode {
  constructor(txt) {
    super(3, "");
    this._text = String(txt === undefined || txt === null ? "" : txt);
  }
  get textContent() { return this._text; }
  set textContent(v) { this._text = String(v === undefined || v === null ? "" : v); }
}

function makeMockCtx2D() {
  const ctx = {
    fillStyle: "#000",
    strokeStyle: "#000",
    lineWidth: 1,
    font: "10px sans-serif",
    textAlign: "start",
    textBaseline: "alphabetic",
    globalAlpha: 1,
  };
  const ops = [
    "save", "restore", "translate", "rotate", "scale", "setTransform",
    "clearRect", "fillRect", "strokeRect", "beginPath", "closePath",
    "moveTo", "lineTo", "arc", "quadraticCurveTo", "fill", "stroke",
    "fillText", "strokeText", "drawImage",
  ];
  for (const op of ops) {
    ctx[op] = function () {
      __mock.drawCalls.push({
        op: op,
        args: Array.prototype.slice.call(arguments),
        fillStyle: ctx.fillStyle,
        strokeStyle: ctx.strokeStyle,
      });
    };
  }
  return ctx;
}

class MockElement extends MockNode {
  constructor(tag) {
    super(1, tag);
    this.attributes = Object.create(null);
    this.style = Object.create(null);
    this.className = "";
    this.innerHTML = "";
    this.value = "";
    this.width = 0;
    this.height = 0;
    this._listeners = new Map();
    this._focused = false;
    this._ctx2d = null;
  }
  get textContent() {
    return this.childNodes.map(function (c) { return c.textContent; }).join("");
  }
  set textContent(v) {
    const s = String(v === undefined || v === null ? "" : v);
    this.childNodes = [];
    if (s !== "") {
      this.appendChild(new MockTextNode(s));
    }
  }
  getAttribute(k) {
    const key = String(k);
    if (key === "class") return this.className || null;
    return Object.prototype.hasOwnProperty.call(this.attributes, key) ? this.attributes[key] : null;
  }
  setAttribute(k, v) {
    const key = String(k);
    const val = String(v);
    this.attributes[key] = val;
    if (key === "id") this.id = val;
    if (key === "class") this.className = val;
  }
  removeAttribute(k) {
    const key = String(k);
    delete this.attributes[key];
    if (key === "id") delete this.id;
    if (key === "class") this.className = "";
  }
  get classList() {
    const self = this;
    return {
      add: function () {
        const cur = (self.className || "").split(/\s+/).filter(Boolean);
        for (const c of arguments) {
          if (cur.indexOf(String(c)) === -1) cur.push(String(c));
        }
        self.className = cur.join(" ");
      },
      remove: function () {
        const rm = new Set(Array.from(arguments, String));
        self.className = (self.className || "").split(/\s+/).filter(function (c) {
          return c && !rm.has(c);
        }).join(" ");
      },
      toggle: function (c) {
        if (this.contains(c)) this.remove(c); else this.add(c);
      },
      contains: function (c) {
        return (self.className || "").split(/\s+/).indexOf(String(c)) !== -1;
      },
    };
  }
  focus() { this._focused = true; }
  getBoundingClientRect() {
    return { x: 0, y: 0, left: 0, top: 0, width: this.width || 100, height: this.height || 50, right: this.width || 100, bottom: this.height || 50 };
  }
  getContext(kind) {
    if (this.tagName === "CANVAS" && kind === "2d") {
      if (!this._ctx2d) this._ctx2d = makeMockCtx2D();
      return this._ctx2d;
    }
    return null;
  }
  addEventListener(type, fn) {
    let list = this._listeners.get(type);
    if (!list) { list = []; this._listeners.set(type, list); }
    list.push(fn);
  }
  removeEventListener(type, fn) {
    const list = this._listeners.get(type);
    if (!list) return;
    const idx = list.indexOf(fn);
    if (idx !== -1) list.splice(idx, 1);
  }
  dispatchEvent(evObj) {
    const e = Object.assign({
      type: "",
      target: this,
      preventDefault: function () { this.defaultPrevented = true; },
      stopPropagation: function () { this.propagationStopped = true; },
    }, evObj || {});
    const list = (this._listeners.get(e.type) || []).slice();
    for (const fn of list) fn(e);
    return e;
  }
  matchesSelector(sel) {
    let s = String(sel).trim();
    const attrParts = [];
    const brIdx = s.indexOf("[");
    if (brIdx !== -1) {
      const tail = s.slice(brIdx);
      s = s.slice(0, brIdx);
      const m = tail.match(/\[[^\]]+\]/g);
      if (m) for (const item of m) attrParts.push(item);
    }
    if (s) {
      if (s.startsWith("#")) { if (this.getAttribute("id") !== s.slice(1)) return false; }
      else if (s.startsWith(".")) { if (!this.classList.contains(s.slice(1))) return false; }
      else if (this.tagName !== s.toUpperCase()) return false;
    }
    for (const p of attrParts) {
      const inner = p.slice(1, -1);
      const eq = inner.indexOf("=");
      if (eq === -1) { if (this.getAttribute(inner) === null) return false; }
      else {
        const k = inner.slice(0, eq).trim();
        const v = inner.slice(eq + 1).trim().replace(/^["']|["']$/g, "");
        if (this.getAttribute(k) !== v) return false;
      }
    }
    return s !== "" || attrParts.length > 0;
  }
  querySelectorAll(sel) {
    const out = [];
    const walk = function (node) {
      for (const ch of node.children) {
        if (ch.matchesSelector(sel)) out.push(ch);
        walk(ch);
      }
    };
    walk(this);
    return out;
  }
  querySelector(sel) {
    return this.querySelectorAll(sel)[0] || null;
  }
}

const docRoot = new MockElement("html");
const docHead = new MockElement("head");
const docBody = new MockElement("body");
docRoot.appendChild(docHead);
docRoot.appendChild(docBody);

globalThis.Node = MockNode;
globalThis.window = globalThis;
globalThis.devicePixelRatio = 1;
globalThis.document = {
  documentElement: docRoot,
  head: docHead,
  body: docBody,
  title: "",
  createElement: function (tag) { return new MockElement(tag); },
  createTextNode: function (txt) { return new MockTextNode(txt); },
  querySelector: function (sel) { return docRoot.querySelector(sel); },
  querySelectorAll: function (sel) { return docRoot.querySelectorAll(sel); },
};
globalThis.location = { pathname: "/", hash: "" };
globalThis.localStorage = {
  getItem: function (k) { return __mock.storage.has(String(k)) ? __mock.storage.get(String(k)) : null; },
  setItem: function (k, v) { __mock.storage.set(String(k), String(v)); },
  removeItem: function (k) { __mock.storage.delete(String(k)); },
};
globalThis.addEventListener = function (type, fn) {
  let list = __mock.winListeners.get(type);
  if (!list) { list = []; __mock.winListeners.set(type, list); }
  list.push(fn);
};
globalThis.removeEventListener = function (type, fn) {
  const list = __mock.winListeners.get(type);
  if (!list) return;
  const idx = list.indexOf(fn);
  if (idx !== -1) list.splice(idx, 1);
};
globalThis.dispatchWindowEvent = function (type, evObj) {
  const list = (__mock.winListeners.get(type) || []).slice();
  for (const fn of list) fn(evObj || {});
};
globalThis.requestAnimationFrame = function (fn) {
  __mock.rafQueue.push(fn);
  return __mock.rafQueue.length;
};
globalThis.cancelAnimationFrame = function () {};
globalThis.fetch = function (url, opts) {
  __mock.fetchLog.push({ url: url, opts: opts });
  if (typeof __mock.fetchResponder === "function") {
    return __mock.fetchResponder(url, opts);
  }
  return Promise.resolve({
    status: 200,
    ok: true,
    text: function () { return Promise.resolve('{"status":"ok","pesan":"halo"}'); },
  });
};
"####;

fn run_eve_in_mock_browser(eve_src: &str, post_js: &str) -> Vec<String> {
    let opts = TranspileOptions {
        sertakan_runtime: false,
        bungkus_iife: true,
        komentar_baris: false,
        mode_modul: false,
        sertakan_runtime_penuh: true,
        ..Default::default()
    };
    let out = transpile_source(eve_src, &opts).expect("gagal transpilasi Evernight frontend");
    let rt = rakit_runtime(&RuntimeOptions::semua());

    let runner = format!(
        "{harness}\n{rt}\nconst __evOut = [];\n__ev.onPrint = function (s) {{ __evOut.push(s); }};\n(async function () {{\n  try {{\n{prog}\n{post}\n    await new Promise(function (r) {{ setTimeout(r, 15); }});\n    process.stdout.write(JSON.stringify({{ ok: true, out: __evOut }}));\n  }} catch (e) {{\n    const msg = (e && e.stack) ? e.stack : String(e);\n    process.stdout.write(JSON.stringify({{ ok: false, err: msg, out: __evOut }}));\n  }}\n}})();\n",
        harness = MOCK_BROWSER_HARNESS,
        rt = rt,
        prog = out.js,
        post = post_js
    );

    run_raw_node_script(&runner)
}

fn run_raw_node_script(script: &str) -> Vec<String> {
    let tmp = TempDir::new("fe_node");
    let js_path = tmp.path().join("fe_runner.js");
    fs::write(&js_path, script).expect("gagal menulis fe_runner.js");

    let output = Command::new("node")
        .arg(&js_path)
        .output()
        .expect("gagal menjalankan node");

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    assert!(
        output.status.success(),
        "Node keluar tidak normal:\nSTDERR:\n{}\nSTDOUT:\n{}",
        stderr,
        stdout
    );

    let parsed = evernight_core::json::parse(stdout.trim())
        .unwrap_or_else(|e| panic!("Gagal parse JSON Node ({}):\n{}", e, stdout));
    let ok = parsed.ambil_bolean("ok").unwrap_or(false);
    if !ok {
        let err = parsed.ambil_teks("err").unwrap_or("unknown");
        panic!("Eksekusi frontend JS gagal:\n{}", err);
    }

    parsed
        .ambil_larik("out")
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.sebagai_teks().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn test_dom_elemen_reaktif_dan_sinyal() {
    let eve = r##"
impor "dom"

variabel hitungan = dom.sinyal(1)
variabel ganda = dom.hitung(fungsi() { kembali hitungan.ambil() * 2 })
variabel jejak_efek = []
variabel henti_efek = dom.efek(fungsi() {
    jejak_efek.tambah(f"{hitungan.ambil()}:{ganda.ambil()}")
})

variabel tombol = dom.buat("button", {
    "id": "btn-aksi",
    "kelas": dom.hitung(fungsi() { kembali "btn-" + hitungan.ambil() }),
    "gaya": { "warna": "#ffffff", "lebar": 120, "tampilan": "fleks" },
    "data_uji": hitungan,
    "saat_klik": fungsi(ev) {
        ev.cegah_bawaan()
        hitungan.ubah(fungsi(v) { kembali v + 1 })
    }
}, "Nilai=", hitungan)

variabel wadah_daftar = dom.buat("ul", {"id": "list"})
variabel daftar_sig = dom.sinyal(["apel", "jeruk"])
dom.ikat_daftar(wadah_daftar, daftar_sig, fungsi(item, idx) {
    kembali dom.buat("li", f"{idx}:{item}")
})

variabel wadah_kondisi = dom.buat("div", {"id": "cond"})
variabel tampil_sig = dom.sinyal(benar)
dom.tampilkan_jika(wadah_kondisi, tampil_sig, fungsi() {
    kembali dom.buat("span", "Muncul!")
})

variabel label_ikat = dom.buat("p", {"id": "lbl"})
dom.ikat_teks(label_ikat, ganda)
dom.ikat_atribut(label_ikat, "aria-nilai", hitungan)

dom.akar().pasang(tombol, wadah_daftar, wadah_kondisi, label_ikat)
dom.judul("Aplikasi Evernight")

cetak("judul=" + dom.judul())
cetak("teks_awal=" + tombol.teks())
cetak("gaya_lebar=" + tombol.asli.style.width + "|disp=" + tombol.asli.style.display)
cetak("anak_list=" + wadah_daftar.anak().panjang)
cetak("kondisi_awal=" + wadah_kondisi.teks())
cetak("label=" + label_ikat.teks() + "|attr=" + label_ikat.atribut("aria-nilai"))

# Klik tombol secara programatik via mock dispatchEvent
tombol.asli.dispatchEvent({"type": "click"})
daftar_sig.atur(["apel", "jeruk", "mangga"])
tampil_sig.atur(salah)
henti_efek()
hitungan.atur(10)

cetak("setelah_klik=" + tombol.teks() + "|kelas=" + tombol.kelas())
cetak("anak_list_baru=" + wadah_daftar.anak().panjang)
cetak("kondisi_sembunyi=" + wadah_kondisi.teks())
cetak("label_baru=" + label_ikat.teks())
cetak("jejak_efek=" + jejak_efek)

variabel sorot_count = 0
fungsi on_sorot(e) { sorot_count += 1 }
tombol.saat("sorot", on_sorot)
tombol.asli.dispatchEvent({"type": "mouseover"})
tombol.lepas("sorot", on_sorot)
tombol.asli.dispatchEvent({"type": "mouseover"})
cetak("sorot_count=" + sorot_count)
"##;

    let out = run_eve_in_mock_browser(eve, "");
    assert_eq!(
        out,
        vec![
            "judul=Aplikasi Evernight",
            "teks_awal=Nilai=1",
            "gaya_lebar=120px|disp=flex",
            "anak_list=2",
            "kondisi_awal=Muncul!",
            "label=2|attr=1",
            "setelah_klik=Nilai=10|kelas=btn-10",
            "anak_list_baru=3",
            "kondisi_sembunyi=",
            "label_baru=20",
            "jejak_efek=[1:2, 2:4]",
            "sorot_count=1",
        ]
    );
}

#[test]
fn test_dom_penyimpanan_lokal_dan_ambil_api() {
    let eve = r#"
impor "dom"

dom.simpan_lokal("skor_tertinggi", {"nama": "Rama", "poin": 950})
variabel dimuat = dom.baca_lokal("skor_tertinggi")
cetak("baca_lokal=" + dimuat.nama + ":" + dimuat.poin)
dom.hapus_lokal("skor_tertinggi")
cetak("setelah_hapus=" + dom.baca_lokal("skor_tertinggi", "kosong_fallback"))

dom.ambil_api("/api/salam", {
    "metode": "POST",
    "json": {"pengguna": "Sari"}
}).lalu(fungsi(res) {
    variabel data = res.json()
    cetak(f"api_ok={res.ok}:{res.status}:{data.status}:{data.pesan}")
})

dom.ambil_api("/api/gagal").tangkap(fungsi(err) {
    cetak("api_err=" + err)
})
"#;

    let custom_harness_hook = r#"
    __mock.fetchResponder = function (url) {
      if (url === "/api/gagal") {
        return Promise.reject(new Error("jaringan terputus"));
      }
      return Promise.resolve({
        status: 201,
        ok: true,
        text: function () { return Promise.resolve('{"status":"ok","pesan":"berhasil"}'); },
      });
    };
    "#;
    let opts = TranspileOptions {
        sertakan_runtime: false,
        bungkus_iife: true,
        komentar_baris: false,
        mode_modul: false,
        sertakan_runtime_penuh: true,
        ..Default::default()
    };
    let tr = transpile_source(eve, &opts).unwrap();
    let rt = rakit_runtime(&RuntimeOptions::semua());
    let script = format!(
        "{harness}\n{hook}\n{rt}\nconst __evOut = [];\n__ev.onPrint = function (s) {{ __evOut.push(s); }};\n(async function () {{\n  try {{\n{prog}\n    await new Promise(function (r) {{ setTimeout(r, 20); }});\n    process.stdout.write(JSON.stringify({{ ok: true, out: __evOut }}));\n  }} catch (e) {{\n    process.stdout.write(JSON.stringify({{ ok: false, err: String(e), out: __evOut }}));\n  }}\n}})();\n",
        harness = MOCK_BROWSER_HARNESS,
        hook = custom_harness_hook,
        rt = rt,
        prog = tr.js
    );
    let out = run_raw_node_script(&script);
    assert_eq!(
        out,
        vec![
            "baca_lokal=Rama:950",
            "setelah_hapus=kosong_fallback",
            "api_ok=benar:201:ok:berhasil",
            "api_err=jaringan terputus",
        ]
    );
}

#[test]
fn test_dom_router_spa() {
    let eve = r#"
impor "dom"

dom.rute({
    "/": fungsi(p, jalur) { cetak("halaman_beranda:" + jalur) },
    "/pengguna/:id": fungsi(p, jalur) { cetak("profil:" + p.id + "@" + jalur) },
    "*": fungsi(p, jalur) { cetak("tidak_ditemukan:" + jalur) },
})

cetak("awal=" + dom.jalur_sekarang())
dom.navigasi("/pengguna/42")
cetak("tengah=" + dom.jalur_sekarang())
dom.navigasi("/halaman/khayal")
"#;

    let post_js = r##"
    globalThis.location.hash = "#/pengguna/99";
    globalThis.dispatchWindowEvent("hashchange");
    "##;
    let out = run_eve_in_mock_browser(eve, post_js);
    assert_eq!(
        out,
        vec![
            "halaman_beranda:/",
            "awal=/",
            "profil:42@/pengguna/42",
            "tengah=/pengguna/42",
            "tidak_ditemukan:/halaman/khayal",
            "profil:99@/pengguna/99",
        ]
    );
}

#[test]
fn test_gaya_tema_aturan_kelas_responsif_dan_animasi() {
    let eve = r##"
impor "dom"
impor "gaya"

gaya.reset()
gaya.tema({
    "utama": "#6D28D9",
    "latar_gelap": "#0F172A",
})
variabel kls = gaya.kelas("kartu", {
    "tampilan": "fleks",
    "arah_fleks": "kolom",
    "rata_utama": "antara",
    "rata_silang": "tengah",
    "celah": 16,
    "bantalan": 24,
    "latar": gaya.gradien("135deg", gaya.var("utama"), "#1E293B"),
    "opasitas": 0.9,
    "lapisan": 5,
    "kursor": "tunjuk",
    "saat_sorot": { "opasitas": 1, "radius_sudut": 12 },
    "saat_fokus": { "garis_luar": "2px solid #fff" },
})
gaya.aturan(".kisi-produk", {
    "tampilan": "kisi",
    "kolom_kisi": "repeat(3, 1fr)",
    "celah": 12,
})
gaya.responsif(768, {
    ".kisi-produk": { "kolom_kisi": "1fr", "bantalan": 8 }
})
variabel anim_nama = gaya.kunci_animasi("muncul", {
    "dari": { "opasitas": 0 },
    "ke": { "opasitas": 1 },
})

variabel el = dom.buat("div", {"kelas": kls})
gaya.terapkan(el, {"lebar": 300, "tebal_huruf": 700})

cetak("kls=" + kls + "|anim=" + anim_nama)
cetak("inline_w=" + el.asli.style.width + "|fw=" + el.asli.style.fontWeight)

variabel css = gaya.ke_css()
cetak("has_root=" + css.mengandung(":root { --utama: #6D28D9; --latar-gelap: #0F172A; }"))
cetak("has_flex=" + css.mengandung("display: flex; flex-direction: column; justify-content: space-between; align-items: center; gap: 16px; padding: 24px"))
cetak("has_grad=" + css.mengandung("linear-gradient(135deg, var(--utama), #1E293B)"))
cetak("has_hover=" + css.mengandung(".kartu:hover { opacity: 1; border-radius: 12px; }"))
cetak("has_focus=" + css.mengandung(".kartu:focus-visible { outline: 2px solid #fff; }"))
cetak("has_media=" + css.mengandung("@media (max-width: 768px)"))
cetak("has_keyframes=" + css.mengandung("@keyframes muncul") + ":" + css.mengandung("from { opacity: 0; }"))

variabel tag_gaya = dom.pilih("style[data-evernight-gaya=true]")
cetak("style_tag_sinkron=" + (tag_gaya != kosong))
"##;

    let out = run_eve_in_mock_browser(eve, "");
    assert_eq!(
        out,
        vec![
            "kls=kartu|anim=muncul",
            "inline_w=300px|fw=700",
            "has_root=benar",
            "has_flex=benar",
            "has_grad=benar",
            "has_hover=benar",
            "has_focus=benar",
            "has_media=benar",
            "has_keyframes=benar:benar",
            "style_tag_sinkron=benar",
        ]
    );
}

#[test]
fn test_kanvas_objek2d_arah_dan_navigasi() {
    let eve = r#"
impor "kanvas"

variabel kapal = kanvas.persegi({"x": 0, "y": 0, "lebar": 20, "tinggi": 20})
kapal.atur_sudut(90).gerak_maju(10).putar(90).gerak_maju(5)
cetak("pos=" + pembulatan(kapal.x) + "," + pembulatan(kapal.y) + "|sudut=" + kapal.sudut)

variabel penunjuk = kanvas.lingkaran({"x": 0, "y": 0, "radius": 10})
penunjuk.hadapkan_ke(100, 100)
cetak("hadap=" + pembulatan(penunjuk.sudut))

variabel target = kanvas.persegi({"x": 30, "y": 40})
cetak("jarak=" + penunjuk.jarak_ke(target) + "|arah=" + pembulatan(penunjuk.arah_ke(target)))

kapal.atur_posisi(0, 0).gerak_arah(0, 25)
cetak("gerak_arah=" + pembulatan(kapal.x) + "," + pembulatan(kapal.y))
"#;

    let out = run_eve_in_mock_browser(eve, "");
    assert_eq!(
        out,
        vec![
            "pos=-5,10|sudut=180",
            "hadap=45",
            "jarak=50|arah=53",
            "gerak_arah=25,0",
        ]
    );
}

#[test]
fn test_kanvas_fisika_tabrakan_dan_titik() {
    let eve = r#"
impor "kanvas"

variabel bola = kanvas.lingkaran({"x": 195, "y": 100, "radius": 10, "gravitasi": 0, "gesekan": 0})
bola.dorong(200, 0)
bola.perbarui_fisika(0.1)
bola.pantul_tepi(200, 200, 0.5)
cetak("bola_x=" + bola.x + "|vx=" + bola.vx)

variabel c1 = kanvas.lingkaran({"x": 50, "y": 50, "radius": 20})
variabel c2 = kanvas.lingkaran({"x": 75, "y": 50, "radius": 10})
variabel kotak = kanvas.persegi({"x": 100, "y": 50, "lebar": 40, "tinggi": 40})
cetak("hit_cc=" + c1.tabrakan(c2) + "|hit_ck=" + c2.tabrakan(kotak))
cetak("titik_c=" + c1.titik_di_dalam(60, 50) + "|titik_luar=" + c1.titik_di_dalam(80, 50))
cetak("titik_k=" + kotak.titik_di_dalam(115, 65))

variabel label = kanvas.teks({"teks": "Skor: 0", "x": 10, "y": 10})
label.teks = "Skor: 100"
cetak("teks_obj=" + label.teks)
"#;

    let out = run_eve_in_mock_browser(eve, "");
    assert_eq!(
        out,
        vec![
            "bola_x=190|vx=-100",
            "hit_cc=benar|hit_ck=benar",
            "titik_c=benar|titik_luar=salah",
            "titik_k=benar",
            "teks_obj=Skor: 100",
        ]
    );
}

#[test]
fn test_kanvas_panggung_grup_partikel_kamera_dan_input() {
    let eve = r##"
impor "kanvas"

variabel p = kanvas.buat({"lebar": 400, "tinggi": 300, "latar": "#112233"})
variabel pemain = kanvas.persegi({"x": 150, "y": 150, "lebar": 20, "tinggi": 20, "warna": "#22C55E", "tag": "pemain"})
variabel grup_obj = kanvas.grup({"x": 200, "y": 120})
grup_obj.tambah(
    kanvas.kotak_bulat({"lebar": 40, "tinggi": 20}),
    kanvas.bintang({"sisi": 5, "radius": 15}),
    kanvas.poligon({"sisi": 6, "radius": 12}),
    kanvas.garis({"panjang": 50}),
    kanvas.teks({"teks": "UI"})
)
p.tambah(pemain, grup_obj)
p.kamera.ikuti(pemain, 0.5)
p.kamera.guncang(5, 0.2)

variabel parts = p.ledakan(100, 100, {"jumlah": 4, "hidup": 0.03, "kecepatan": 50})
cetak("part_awal=" + p.cari_tag("partikel").panjang)

p.simulasikan_tombol("spasi", benar)
cetak("spasi=" + p.tombol_ditekan("spasi"))

variabel langkah_terpanggil = 0
p.langkah(0.02, fungsi(dt) { langkah_terpanggil += 1 })
cetak("part_tengah=" + p.cari_tag("partikel").panjang + "|cb=" + langkah_terpanggil)

p.langkah(0.02)
cetak("part_habis=" + p.cari_tag("partikel").panjang)
cetak("cari_pemain=" + p.cari_tag("pemain").panjang)
"##;

    let post = r##"
    __evOut.push("draw_ok=" + (__mock.drawCalls.some(function (c) { return c.op === "fillRect" && c.fillStyle === "#22C55E"; }) ? "benar" : "salah"));
    "##;
    let out = run_eve_in_mock_browser(eve, post);
    assert_eq!(
        out,
        vec![
            "part_awal=4",
            "spasi=benar",
            "part_tengah=4|cb=1",
            "part_habis=0",
            "cari_pemain=1",
            "draw_ok=benar",
        ]
    );

    // Uji khusus keydown "ArrowRight" -> tombol_ditekan("panah_kanan")
    let eve_key = r#"
impor "kanvas"
variabel p = kanvas.buat(100, 100)
p.saat_tombol(fungsi(tombol, ditekan) {
    cetak("event_key=" + tombol + "|tekan=" + ditekan + "|panah=" + p.tombol_ditekan("panah_kanan"))
})
"#;
    let key_post = r#"
    globalThis.dispatchWindowEvent("keydown", { key: "ArrowRight", code: "ArrowRight" });
    "#;
    let key_out = run_eve_in_mock_browser(eve_key, key_post);
    assert_eq!(
        key_out,
        vec!["event_key=arrowright|tekan=benar|panah=benar"]
    );
}

#[test]
fn test_animasi_12_kurva_yoyo_urutan_paralel_dan_pegas() {
    let eve = r#"
impor "animasi"
impor "kanvas"
impor "dom"

variabel nama_kurva = [
    "linear", "masuk_kuadrat", "keluar_kuadrat", "masuk_keluar_kuadrat",
    "masuk_kubik", "keluar_kubik", "masuk_keluar_kubik",
    "masuk_sinus", "keluar_sinus", "masuk_keluar_sinus",
    "elastik", "pantul"
]
variabel kurva_ok = benar
untuk nk dalam nama_kurva {
    variabel fn_k = animasi.kurva[nk]
    jika mutlak(fn_k(0)) > 0.001 atau mutlak(fn_k(1) - 1) > 0.001 {
        kurva_ok = salah
    }
}
cetak("kurva_12_ok=" + kurva_ok)

variabel objek = kanvas.persegi({"x": 0, "y": 0})
variabel t_obj = animasi.tween(objek, {"x": 100}, 1.0, {"kurva": "linear"})
t_obj.langkah(0.5)
cetak("obj_tengah=" + pembulatan(objek.x))
t_obj.langkah(0.5)
cetak("obj_akhir=" + pembulatan(objek.x) + "|selesai=" + t_obj.selesai)

variabel k_biasa = {"nilai": 0}
variabel t_yoyo = animasi.tween(k_biasa, {"nilai": 100}, 1.0, {"bolak_balik": benar, "ulang": 1})
t_yoyo.langkah(0.5)
variabel p1 = pembulatan(k_biasa.nilai)
t_yoyo.langkah(1.0)
variabel p2 = pembulatan(k_biasa.nilai)
t_yoyo.langkah(0.5)
cetak("yoyo=" + p1 + ":" + p2 + ":" + pembulatan(k_biasa.nilai) + "|done=" + t_yoyo.selesai)

variabel el = dom.buat("div")
variabel t_dom = animasi.tween(el, {"x": 80, "opasitas": 0.5}, 0.5)
t_dom.langkah(0.5)
cetak("dom_anim=" + el.asli.style.transform + "|op=" + el.asli.style.opacity)

variabel state = {"a": 0, "b": 0}
variabel ur = animasi.urutan(
    animasi.tween(state, {"a": 10}, 0.5),
    animasi.tween(state, {"b": 20}, 0.5)
)
ur.langkah(0.5)
variabel ur_tengah = f"{state.a}:{state.b}"
ur.langkah(0.5)
cetak("urutan=" + ur_tengah + "->" + f"{state.a}:{state.b}|done=" + ur.selesai)

variabel state_p = {"x": 0, "y": 0}
variabel par = animasi.paralel(
    animasi.tween(state_p, {"x": 50}, 0.5),
    animasi.tween(state_p, {"y": 60}, 1.0)
)
par.langkah(0.5)
variabel par_tengah = f"{state_p.x}:{state_p.y}:{par.selesai}"
par.langkah(0.5)
cetak("paralel=" + par_tengah + "->" + f"{state_p.x}:{state_p.y}:{par.selesai}")

variabel kotak_pegas = {"x": 0}
variabel pegas_selesai = salah
variabel pg = animasi.pegas(kotak_pegas, {"x": 100}, {
    "kekakuan": 180,
    "redaman": 22,
    "saat_selesai": fungsi() { pegas_selesai = benar }
})
untuk _i dari 0 sampai 600 {
    jika pg.selesai { berhenti }
    pg.langkah(0.016)
}
cetak("pegas=" + pembulatan(kotak_pegas.x) + "|done=" + pg.selesai + "|cb=" + pegas_selesai)
"#;

    let out = run_eve_in_mock_browser(eve, "");
    assert_eq!(
        out,
        vec![
            "kurva_12_ok=benar",
            "obj_tengah=50",
            "obj_akhir=100|selesai=benar",
            "yoyo=50:50:0|done=benar",
            "dom_anim=translate(80px, 0px) rotate(0deg) scale(1, 1)|op=0.5",
            "urutan=10:0->10:20|done=benar",
            "paralel=50:30:salah->50:60:benar",
            "pegas=100|done=benar|cb=benar",
        ]
    );
}

#[test]
fn test_html_proses_inline_style_dan_eksekusi_node() {
    let html_input = r##"<!DOCTYPE html>
<html>
<head>
  <title>Demo</title>
  <style type="text/evernight">
    gaya.kelas("kotak", { "lebar": 40, "warna_latar": "#111827" })
  </style>
</head>
<body>
  <script type="text/evernight">
    impor "dom"
    impor "gaya"
    variabel el = dom.buat("div", {"kelas": "kotak"}, "Isi")
    dom.akar().pasang(el)
    cetak("html_ok:" + el.teks() + "|css=" + gaya.ke_css().mengandung(".kotak { width: 40px;"))
  </script>
</body>
</html>"##;

    let processed =
        proses_html(html_input, None, &HtmlProcessOptions::default()).expect("proses_html gagal");

    assert_eq!(processed.jumlah_skrip_eve, 2);
    assert!(processed.modul_terpakai.contains("gaya"));
    assert!(processed.modul_terpakai.contains("dom"));
    assert!(!processed.modul_terpakai.contains("kanvas"));
    assert!(processed
        .html
        .contains("<script data-evernight-runtime=\"true\">"));
    assert!(processed
        .html
        .contains("<script data-evernight-gaya-script=\"true\">"));
    assert!(processed.html.contains("<script data-evernight=\"true\">"));

    // Tree-shaking: `kanvas` & `animasi` tidak boleh ikut disuntikkan ke HTML.
    assert!(!processed.html.contains("registerMod(\"kanvas\""));
    assert!(!processed.html.contains("registerMod(\"animasi\""));

    // Ekstrak seluruh tag <script> terkompilasi (runtime tag pertama lalu skrip pengguna).
    let mut script_bodies = Vec::new();
    let mut scan = processed.html.as_str();
    while let Some(open_idx) = scan.find("<script") {
        let after_open = &scan[open_idx..];
        let Some(gt) = after_open.find('>') else {
            break;
        };
        let body_start = &after_open[gt + 1..];
        let Some(close_idx) = body_start.find("</script>") else {
            break;
        };
        script_bodies.push(body_start[..close_idx].to_string());
        scan = &body_start[close_idx + "</script>".len()..];
    }
    assert_eq!(script_bodies.len(), 3);

    let hooked_runner = format!(
        "{harness}\n{rt}\nconst __evOut = [];\n__ev.onPrint = function (s) {{ __evOut.push(s); }};\n{rest}\nprocess.stdout.write(JSON.stringify({{ ok: true, out: __evOut }}));\n",
        harness = MOCK_BROWSER_HARNESS,
        rt = script_bodies[0],
        rest = script_bodies[1..].join("\n")
    );
    let out = run_raw_node_script(&hooked_runner);
    assert_eq!(out, vec!["html_ok:Isi|css=benar"]);
}

#[test]
fn test_html_berkas_eksternal_bundling_dan_keamanan() {
    let tmp = TempDir::new("html_ext");
    fs::write(
        tmp.path().join("komponen.eve"),
        r#"
fungsi salam_komponen(nama) {
    kembali "Komponen " + nama
}
"#,
    )
    .unwrap();
    fs::write(
        tmp.path().join("app.eve"),
        r#"
impor "./komponen.eve" sebagai k
impor "dom"
cetak(k.salam_komponen("Nusantara"))
"#,
    )
    .unwrap();
    let html_path = tmp.path().join("index.html");
    fs::write(
        &html_path,
        r#"<!DOCTYPE html><html><body><script type="text/evernight" src="./app.eve"></script></body></html>"#,
    )
    .unwrap();

    let out = proses_berkas_html(&html_path, &HtmlProcessOptions::default())
        .expect("proses_berkas_html gagal");
    assert_eq!(out.jumlah_skrip_eve, 1);
    assert!(out.berkas_terkait.len() >= 2);
    assert!(out.modul_terpakai.contains("dom"));
    assert!(out.html.contains("Komponen "));

    // Traversal ../ harus ditolak dengan BAHAYA [SECURITY]
    let jahat_html = tmp.path().join("jahat.html");
    fs::write(
        &jahat_html,
        r#"<script type="text/evernight" src="../rahasia.eve"></script>"#,
    )
    .unwrap();
    let err_sec = proses_berkas_html(&jahat_html, &HtmlProcessOptions::default())
        .expect_err("traversal HTML seharusnya ditolak");
    assert_eq!(err_sec.code, "SECURITY");

    // Tag <script type="text/evernight"> tidak ditutup harus gagal BAHAYA [SYNTAX]
    let rusak = r#"<script type="text/evernight">cetak(1)"#;
    let err_syn = proses_html(rusak, None, &HtmlProcessOptions::default())
        .expect_err("tag script tidak ditutup seharusnya gagal");
    assert_eq!(err_syn.code, "SYNTAX");
}

#[test]
fn test_html_escape_closing_script_dan_live_reload() {
    let tmp = TempDir::new("html_escape");
    fs::write(
        tmp.path().join("xss.eve"),
        "cetak(\"</script><SCRIPT>alert(1)</SCRIPT>\")\n",
    )
    .unwrap();
    let html_path = tmp.path().join("index.html");
    fs::write(
        &html_path,
        r#"<!DOCTYPE html>
<html><body>
  <script type="text/evernight" src="./xss.eve"></script>
</body></html>"#,
    )
    .unwrap();

    let opts = HtmlProcessOptions {
        sisipkan_live_reload: true,
        komentar_baris: true,
        sertakan_runtime_penuh: false,
    };
    let res = proses_berkas_html(&html_path, &opts).expect("proses_berkas_html gagal");
    assert!(res.html.contains("\\x3c/script>"));
    assert!(res.html.contains("\\x3c/SCRIPT>"));
    assert_eq!(res.html.matches("</script>").count(), 3);
    assert!(res.html.contains("data-evernight-livereload=\"true\""));
    assert!(res.html.contains("/__evernight_reload"));

    let plain_html = "<html><body><h1>Halo</h1><script>console.log(1)</script></body></html>";
    let plain_out = proses_html(plain_html, None, &HtmlProcessOptions::default()).unwrap();
    assert_eq!(plain_out.jumlah_skrip_eve, 0);
    assert_eq!(plain_out.html, plain_html);
}

#[test]
fn test_transpiler_tolak_modul_web_server() {
    let err = transpile_source("impor \"web\"", &TranspileOptions::default())
        .expect_err("impor 'web' harus ditolak oleh kompiler frontend");
    assert_eq!(err.code, "FILE");
    assert!(err.message.contains("dom"));
}

#[test]
fn sinyal_otomatis_berhenti_setelah_hapus() {
    let out = run_eve_in_mock_browser(
        r#"
impor "dom"
variabel s = dom.sinyal(1)
variabel a = dom.buat("div", {"teks":s})
variabel b = dom.buat("div", {"teks":s})
a.hapus()
s.atur(2)
cetak(a.teks())
cetak(b.teks())
"#,
        "",
    );
    assert_eq!(out, ["1", "2"]);
}

#[test]
fn dom_siklus_seribu_lepas_efek() {
    let js = r#"
    const d = __ev.mod("dom"), s = d.sinyal("x"), root = d.buat("main");
    let calls = 0, clicks = 0;
    const read = () => { calls++; return s.ambil(); };
    for (let i = 0; i < 1000; i++) {
      const row = d.buat("div");
      root.pasang(row);
      row.saat("klik", () => clicks++);
      d.ikat_teks(row, read);
      d.ikat_atribut(row, "title", read);
      if (i % 3 === 0) row.hapus();
      else if (i % 3 === 1) root.kosongkan();
      else row.ganti_dengan(d.buat("p"));
      row.asli.dispatchEvent({type:"click"});
    }
    if (s.jumlah_pelanggan() !== 0) throw new Error("pelanggan tertahan");
    __evOut.push(String(calls));
    s.atur("y");
    __evOut.push(String(calls), String(clicks));
    const stop = d.ikat_teks(root, read);
    stop(); stop();
    root.hapus(); s.atur("z");
    if (s.jumlah_pelanggan() !== 0) throw new Error("pelanggan tertahan");
    __evOut.push(String(calls));
    "#;
    assert_eq!(
        run_eve_in_mock_browser("impor \"dom\"", js),
        ["2000", "2000", "0", "2001"]
    );
}

#[test]
fn dom_siklus_fetch_terbaru_dan_batal() {
    let js = r#"
    const d = __ev.mod("dom"), jobs = [], panel = d.buat("div");
    __mock.fetchResponder = (url, opts) => new Promise((resolve,reject) => jobs.push({resolve,reject,opts}));
    const opts = {pemilik:panel, kunci_terbaru:"pencarian"};
    const request = () => d.ambil_api("/cari",opts).lalu(x=>__evOut.push(x.isi)).tangkap(e=>__evOut.push("galat"));
    let finish;
    const a=request();
    jobs[0].resolve({text:()=>new Promise(res=>{finish=res;})});
    await Promise.resolve();
    const b=request();
    jobs[1].resolve({text:async()=>"baru"});
    await b.asli;
    finish("lama");
    await a.asli;
    const c=request();
    panel.hapus();
    jobs[2].reject(new Error("stale"));
    await c.asli;
    const x=d.ambil_api("/lain").lalu(()=>__evOut.push("batal"));
    x.batal(); x.batal();
    jobs[3].resolve({text:async()=>"diabaikan"});
    await x.asli;
    __evOut.push(jobs.map(j=>Number(j.opts.signal.aborted)).join(""));
    "#;
    assert_eq!(
        run_eve_in_mock_browser("impor \"dom\"", js),
        ["baru", "1011"]
    );
}

#[test]
fn dom_siklus_router_kembali_dan_fokus() {
    let js = r##"
    const d=__ev.mod("dom"), input=d.buat("input");
    d.rute({"/":()=>{}});
    d.rute({"/":()=>{input.fokus();__evOut.push("awal");},"/dua":()=>__evOut.push("dua")});
    d.navigasi("/dua"); globalThis.dispatchWindowEvent("hashchange");
    globalThis.location.hash="#/"; globalThis.dispatchWindowEvent("hashchange");
    __evOut.push(String(__mock.winListeners.get("hashchange").length),String(input.asli._focused));
    "##;
    assert_eq!(
        run_eve_in_mock_browser("impor \"dom\"", js),
        ["awal", "dua", "awal", "1", "true"]
    );
}

#[test]
fn dom_siklus_form_daftar_dan_komputasi() {
    let src = r#"
impor "dom"
variabel nilai = dom.sinyal("")
variabel panjang_teks = dom.hitung(fungsi(){ kembali panjang(nilai.ambil()) })
variabel kotak = dom.buat("input", {"id":"pesan", "aria-label":"Isi pesan", "saat_input":fungsi(e){ nilai.atur(e.nilai) }})
variabel daftar = dom.sinyal([])
variabel panel = dom.buat("ul", {"aria-live":"polite"})
variabel formulir = dom.buat("form", {"saat_kirim":fungsi(e){
    e.cegah_bawaan()
    daftar.atur([nilai.ambil()])
    kotak.fokus()
}}, kotak, panel)
dom.ikat_daftar(panel,daftar,fungsi(item, i){ kembali dom.buat("li",item) })
kotak.nilai("Halo")
kotak.asli.dispatchEvent({"type":"input"})
variabel evt = formulir.asli.dispatchEvent({"type":"submit"})
cetak(evt.defaultPrevented)
cetak(kotak.asli._focused)
cetak(kotak.atribut("aria-label"))
cetak(panel.atribut("aria-live"))
cetak(panel.teks())
cetak(panjang_teks.ambil())
cetak(daftar.jumlah_pelanggan())
formulir.hapus()
panjang_teks.henti()
cetak(daftar.jumlah_pelanggan())
cetak(nilai.jumlah_pelanggan())
"#;
    assert_eq!(
        run_eve_in_mock_browser(src, ""),
        [
            "benar",
            "benar",
            "Isi pesan",
            "polite",
            "Halo",
            "4",
            "1",
            "0",
            "0"
        ]
    );
}

#[test]
fn dom_siklus_permintaan_independen_tanpa_abortcontroller() {
    let js = r#"
    const d=__ev.mod("dom");
    globalThis.AbortController=undefined;
    __mock.fetchResponder=(url)=>Promise.resolve({text:async()=>url});
    const request=(url,owner)=> d.ambil_api(url,{pemilik:owner,kunci_terbaru:"tampilan"}).lalu(r=>__evOut.push(r.isi));
    const a=d.buat("div"), b=d.buat("div");
    const old=request("lama",a), other=request("lain",b), current=request("baru",a);
    await Promise.all([old.asli,other.asli,current.asli]);
    __evOut.sort();
    "#;
    assert_eq!(
        run_eve_in_mock_browser("impor \"dom\"", js),
        ["baru", "lain"]
    );
}
