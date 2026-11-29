(function (g) {
  if (!g.__ev) return;
  const ev = g.__ev;
  const HOST = ev.HOST;

  const PROP_MAP = {
    warna: "color",
    latar: "background",
    warna_latar: "background-color",
    latar_gambar: "background-image",
    opasitas: "opacity",
    filter: "filter",
    latar_buram: "backdrop-filter",
    huruf: "font-family",
    font: "font-family",
    ukuran_huruf: "font-size",
    ukuran_teks: "font-size",
    tebal_huruf: "font-weight",
    tebal: "font-weight",
    tinggi_baris: "line-height",
    jarak_huruf: "letter-spacing",
    rata_teks: "text-align",
    dekorasi_teks: "text-decoration",
    ubah_teks: "text-transform",
    spasi: "white-space",
    lebar: "width",
    tinggi: "height",
    lebar_min: "min-width",
    lebar_maks: "max-width",
    tinggi_min: "min-height",
    tinggi_maks: "max-height",
    jarak_dalam: "padding",
    bantalan: "padding",
    bantalan_atas: "padding-top",
    bantalan_kanan: "padding-right",
    bantalan_bawah: "padding-bottom",
    bantalan_kiri: "padding-left",
    jarak_luar: "margin",
    margin: "margin",
    margin_atas: "margin-top",
    margin_kanan: "margin-right",
    margin_bawah: "margin-bottom",
    margin_kiri: "margin-left",
    atas: "top",
    kanan: "right",
    bawah: "bottom",
    kiri: "left",
    ukuran_kotak: "box-sizing",
    luapan: "overflow",
    luapan_x: "overflow-x",
    luapan_y: "overflow-y",
    garis_tepi: "border",
    bingkai: "border",
    bingkai_atas: "border-top",
    bingkai_kanan: "border-right",
    bingkai_bawah: "border-bottom",
    bingkai_kiri: "border-left",
    sudut: "border-radius",
    radius_sudut: "border-radius",
    bayangan: "box-shadow",
    bayangan_teks: "text-shadow",
    garis_luar: "outline",
    tampilan: "display",
    arah_fleks: "flex-direction",
    arah: "flex-direction",
    bungkus_fleks: "flex-wrap",
    rata_utama: "justify-content",
    rata_silang: "align-items",
    rata_diri: "align-self",
    celah: "gap",
    jarak: "gap",
    kolom_kisi: "grid-template-columns",
    baris_kisi: "grid-template-rows",
    fleks: "flex",
    posisi: "position",
    lapisan: "z-index",
    z: "z-index",
    kursor: "cursor",
    transisi: "transition",
    transformasi: "transform",
    animasi: "animation",
    pilih_teks: "user-select",
    klik_tembus: "pointer-events",
  };

  const UNITLESS = new Set([
    "opacity",
    "font-weight",
    "z-index",
    "flex",
    "flex-grow",
    "flex-shrink",
    "line-height",
    "order",
    "scale",
    "zoom",
  ]);

  const VAL_MAP = {
    fleks: "flex",
    kisi: "grid",
    blok: "block",
    sebaris: "inline",
    sebaris_fleks: "inline-flex",
    sembunyi: "none",
    tidak_ada: "none",
    baris: "row",
    kolom: "column",
    baris_balik: "row-reverse",
    kolom_balik: "column-reverse",
    bungkus: "wrap",
    jangan: "nowrap",
    tengah: "center",
    awal: "flex-start",
    akhir: "flex-end",
    antara: "space-between",
    sekitar: "space-around",
    merata: "space-evenly",
    regang: "stretch",
    relatif: "relative",
    mutlak: "absolute",
    tetap: "fixed",
    lengket: "sticky",
    tunjuk: "pointer",
    gerak: "move",
    larang: "not-allowed",
    potong: "hidden",
    gulir: "scroll",
    otomatis: "auto",
    kotak_batas: "border-box",
  };

  const PSEUDO_MAP = {
    saat_sorot: ":hover",
    saat_fokus: ":focus-visible",
    saat_aktif: ":active",
    saat_nonaktif: ":disabled",
  };

  const rules = [];
  let styleEl = null;

  function toCssProp(k) {
    if (Object.prototype.hasOwnProperty.call(PROP_MAP, k)) return PROP_MAP[k];
    if (k.startsWith("--")) return k;
    return k.replace(/_/g, "-");
  }

  function toCssVal(cssProp, rawVal) {
    if (rawVal === null || rawVal === undefined) return "";
    if (typeof rawVal === "number") {
      if (UNITLESS.has(cssProp) || rawVal === 0) return String(rawVal);
      return rawVal + "px";
    }
    const s = ev.toStr(rawVal);
    if (Object.prototype.hasOwnProperty.call(VAL_MAP, s)) return VAL_MAP[s];
    return s;
  }

  function syncStyleTag() {
    if (typeof document === "undefined" || !document) return;
    if (!styleEl || !styleEl.parentNode) {
      const head = document.head || document.documentElement;
      if (!head || typeof document.createElement !== "function") return;
      styleEl = document.createElement("style");
      if (typeof styleEl.setAttribute === "function") {
        styleEl.setAttribute("data-evernight-gaya", "true");
      }
      if (typeof head.appendChild === "function") head.appendChild(styleEl);
    }
    styleEl.textContent = rules.join("\n");
  }

  function buildDecls(propsObj, baseSel, extraBlocks) {
    if (!propsObj || typeof propsObj !== "object") return [];
    const decls = [];
    for (const k of Object.keys(propsObj)) {
      if (Object.prototype.hasOwnProperty.call(PSEUDO_MAP, k)) {
        if (baseSel && extraBlocks && propsObj[k] && typeof propsObj[k] === "object") {
          const nestedSel = baseSel + PSEUDO_MAP[k];
          const sub = buildDecls(propsObj[k], null, null);
          if (sub.length > 0) {
            extraBlocks.push(nestedSel + " { " + sub.join("; ") + "; }");
          }
        }
        continue;
      }
      const cssProp = toCssProp(k);
      const cssVal = toCssVal(cssProp, propsObj[k]);
      decls.push(cssProp + ": " + cssVal);
    }
    return decls;
  }

  function formatRule(sel, propsObj) {
    const extra = [];
    const decls = buildDecls(propsObj, sel, extra);
    const out = [];
    if (decls.length > 0) out.push(sel + " { " + decls.join("; ") + "; }");
    for (let i = 0; i < extra.length; i++) out.push(extra[i]);
    return out;
  }

  function inlineDeclsString(propsObj) {
    return buildDecls(propsObj, null, null).join("; ");
  }

  function applyInlineToElement(rawEl, propsObj) {
    if (!rawEl || !propsObj || typeof propsObj !== "object") return;
    for (const k of Object.keys(propsObj)) {
      if (Object.prototype.hasOwnProperty.call(PSEUDO_MAP, k)) continue;
      const cssProp = toCssProp(k);
      const cssVal = toCssVal(cssProp, propsObj[k]);
      if (rawEl.style && typeof rawEl.style.setProperty === "function") {
        rawEl.style.setProperty(cssProp, cssVal);
      } else if (rawEl.style) {
        const camel = cssProp.replace(/-([a-z])/g, function (_, c) { return c.toUpperCase(); });
        rawEl.style[camel] = cssVal;
      }
    }
  }

  const gayaMod = {
    [HOST]: true,
    reset: function () {
      rules.push("*, *::before, *::after { box-sizing: border-box; }");
      rules.push("html, body { margin: 0; padding: 0; }");
      syncStyleTag();
      return gayaMod;
    },
    tema: function (tokens) {
      if (!tokens || typeof tokens !== "object") {
        throw ev.err("TYPE", "gaya.tema membutuhkan kamus token", 0);
      }
      const vars = [];
      for (const k of Object.keys(tokens)) {
        const varName = k.startsWith("--") ? k : "--" + k.replace(/_/g, "-");
        vars.push(varName + ": " + ev.toStr(tokens[k]));
      }
      if (vars.length > 0) {
        rules.push(":root { " + vars.join("; ") + "; }");
        syncStyleTag();
      }
      return gayaMod;
    },
    var: function (nama) {
      const clean = String(nama).startsWith("--") ? nama : "--" + String(nama).replace(/_/g, "-");
      return "var(" + clean + ")";
    },
    aturan: function (selektor, props) {
      const built = formatRule(String(selektor), props);
      for (let i = 0; i < built.length; i++) rules.push(built[i]);
      syncStyleTag();
      return gayaMod;
    },
    kelas: function (nama, props) {
      const cleanName = String(nama).replace(/^\./, "");
      const built = formatRule("." + cleanName, props);
      for (let i = 0; i < built.length; i++) rules.push(built[i]);
      syncStyleTag();
      return cleanName;
    },
    saat_sorot: function (sel, props) {
      return gayaMod.aturan(String(sel) + ":hover", props);
    },
    saat_fokus: function (sel, props) {
      return gayaMod.aturan(String(sel) + ":focus-visible", props);
    },
    saat_aktif: function (sel, props) {
      return gayaMod.aturan(String(sel) + ":active", props);
    },
    responsif: function (batasAtauKueri, petaSelektor) {
      const cond = typeof batasAtauKueri === "number"
        ? "(max-width: " + batasAtauKueri + "px)"
        : String(batasAtauKueri);
      const inner = [];
      if (petaSelektor && typeof petaSelektor === "object") {
        for (const sel of Object.keys(petaSelektor)) {
          const built = formatRule(sel, petaSelektor[sel]);
          for (let i = 0; i < built.length; i++) inner.push("  " + built[i]);
        }
      }
      rules.push("@media " + cond + " {\n" + inner.join("\n") + "\n}");
      syncStyleTag();
      return gayaMod;
    },
    kunci_animasi: function (nama, bingkai) {
      const steps = [];
      if (bingkai && typeof bingkai === "object") {
        for (const k of Object.keys(bingkai)) {
          const keyLabel = k === "dari" ? "from" : (k === "ke" ? "to" : k);
          const decls = buildDecls(bingkai[k], null, null);
          steps.push("  " + keyLabel + " { " + decls.join("; ") + "; }");
        }
      }
      rules.push("@keyframes " + String(nama) + " {\n" + steps.join("\n") + "\n}");
      syncStyleTag();
      return String(nama);
    },
    gradien: function (arah) {
      const colors = Array.prototype.slice.call(arguments, 1).map(ev.toStr);
      return "linear-gradient(" + String(arah) + ", " + colors.join(", ") + ")";
    },
    terapkan: function (el, props) {
      const raw = el && el.asli ? el.asli : el;
      applyInlineToElement(raw, props);
      return el;
    },
    ke_css: function () {
      return rules.join("\n");
    },
    bersihkan: function () {
      rules.length = 0;
      syncStyleTag();
      return gayaMod;
    },
  };

  ev.gayaInline = inlineDeclsString;
  ev.gayaApply = applyInlineToElement;
  ev.registerMod("gaya", gayaMod);
})(typeof globalThis !== "undefined" ? globalThis : window);
