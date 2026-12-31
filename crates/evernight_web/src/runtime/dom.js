(function (g) {
  if (!g.__ev) return;
  const ev = g.__ev;
  const HOST = ev.HOST;

  const EVENT_MAP = {
    klik: "click",
    klik_ganda: "dblclick",
    input: "input",
    ubah: "change",
    kirim: "submit",
    tombol_tekan: "keydown",
    tombol_lepas: "keyup",
    mouse_gerak: "mousemove",
    mouse_tekan: "mousedown",
    mouse_lepas: "mouseup",
    mouse_masuk: "mouseenter",
    mouse_keluar: "mouseleave",
    sorot: "mouseover",
    fokus: "focus",
    buram: "blur",
    gulir: "scroll",
    ubah_ukuran: "resize",
    muat: "load",
  };

  let currentObserver = null;

  function resolveEventName(nama) {
    const s = String(nama);
    return Object.prototype.hasOwnProperty.call(EVENT_MAP, s) ? EVENT_MAP[s] : s;
  }

  function wrapEvent(e) {
    const rawTarget = e && e.target ? e.target : null;
    return {
      [HOST]: true,
      target: rawTarget ? wrapEl(rawTarget) : null,
      nilai: rawTarget && "value" in rawTarget ? rawTarget.value : "",
      tombol: e && e.key !== undefined ? e.key : "",
      kode: e && e.code !== undefined ? e.code : "",
      x: e && typeof e.clientX === "number" ? e.clientX : 0,
      y: e && typeof e.clientY === "number" ? e.clientY : 0,
      asli: e,
      cegah_bawaan: function () {
        if (e && typeof e.preventDefault === "function") e.preventDefault();
        return null;
      },
      hentikan_sebaran: function () {
        if (e && typeof e.stopPropagation === "function") e.stopPropagation();
        return null;
      },
    };
  }

  function unwrapNode(child) {
    if (child === null || child === undefined) return null;
    if (child[HOST] && child.asli) return child.asli;
    if (typeof document !== "undefined" && child instanceof g.Node) return child;
    if (typeof child === "string" || typeof child === "number" || typeof child === "boolean") {
      if (typeof document !== "undefined" && typeof document.createTextNode === "function") {
        return document.createTextNode(ev.toStr(child));
      }
    }
    return null;
  }

  const nodeEffects = new WeakMap();
  // Pemilik melepaskan efek dan permintaan. Disposer manual juga
  // menghapus dirinya agar elemen berumur panjang tidak menumpuk referensi.
  function own(node, stop) {
    if (!nodeEffects.has(node)) nodeEffects.set(node, new Set());
    const stops = nodeEffects.get(node);
    function dispose() {
      if (stops.delete(dispose)) stop();
      return null;
    }
    stops.add(dispose);
    return dispose;
  }

  function bindEffect(node, fn) {
    return own(node, createEffect(fn));
  }

  function releaseChildren(node) {
    for (const child of Array.from(node.childNodes || [])) releaseTree(child);
  }

  function releaseTree(node) {
    const stops = nodeEffects.get(node);
    if (stops) {
      nodeEffects.delete(node);
      for (const stop of stops) stop();
    }
    const listeners = listenerStore.get(node);
    if (listeners) {
      listenerStore.delete(node);
      if (typeof node.removeEventListener === "function") {
        for (const item of listeners) node.removeEventListener(item.domEv, item.bound);
      }
    }
    releaseChildren(node);
  }

  function appendAny(rawParent, items, insertFirst) {
    if (!rawParent) return;
    const flat = [];
    for (let i = 0; i < items.length; i++) {
      const it = items[i];
      if (Array.isArray(it)) {
        for (let j = 0; j < it.length; j++) flat.push(it[j]);
      } else {
        flat.push(it);
      }
    }
    if (insertFirst) flat.reverse();

    for (let i = 0; i < flat.length; i++) {
      const item = flat[i];
      if (item === null || item === undefined) continue;
      if (item && item.__evIsSignal && typeof document !== "undefined" && typeof document.createTextNode === "function") {
        const tn = document.createTextNode("");
        bindEffect(tn, function () { tn.textContent = ev.toStr(item.ambil()); });
        if (insertFirst && rawParent.firstChild) rawParent.insertBefore(tn, rawParent.firstChild);
        else rawParent.appendChild(tn);
        continue;
      }
      if (typeof item === "function" && typeof document !== "undefined" && typeof document.createTextNode === "function") {
        const tn = document.createTextNode("");
        bindEffect(tn, function () { tn.textContent = ev.toStr(item()); });
        if (insertFirst && rawParent.firstChild) rawParent.insertBefore(tn, rawParent.firstChild);
        else rawParent.appendChild(tn);
        continue;
      }
      const node = unwrapNode(item);
      if (node) {
        if (insertFirst && rawParent.firstChild) rawParent.insertBefore(node, rawParent.firstChild);
        else rawParent.appendChild(node);
      }
    }
  }

  const listenerStore = new WeakMap();

  function getElListeners(raw) {
    let list = listenerStore.get(raw);
    if (!list) {
      list = [];
      listenerStore.set(raw, list);
    }
    return list;
  }

  function wrapEl(raw) {
    if (!raw) return null;
    if (raw[HOST] && raw.asli) return raw;
    if (raw.__evWrapper) return raw.__evWrapper;

    const w = {
      [HOST]: true,
      asli: raw,
      ke_teks: function () { return "<elemen " + (raw.tagName ? raw.tagName.toLowerCase() : "dom") + ">"; },
      teks: function (s) {
        if (arguments.length === 0) return raw.textContent || "";
        releaseChildren(raw);
        raw.textContent = ev.toStr(s);
        return w;
      },
      html: function (s) {
        if (arguments.length === 0) return raw.innerHTML || "";
        releaseChildren(raw);
        raw.innerHTML = ev.toStr(s);
        return w;
      },
      nilai: function (v) {
        if (arguments.length === 0) return raw.value !== undefined ? raw.value : "";
        raw.value = v === null || v === undefined ? "" : ev.toStr(v);
        return w;
      },
      atribut: function (k, v) {
        const key = String(k);
        if (arguments.length === 1) {
          return typeof raw.getAttribute === "function" ? raw.getAttribute(key) : null;
        }
        if (v === null || v === undefined || v === false) {
          if (typeof raw.removeAttribute === "function") raw.removeAttribute(key);
        } else if (typeof raw.setAttribute === "function") {
          raw.setAttribute(key, v === true ? "" : ev.toStr(v));
        }
        return w;
      },
      hapus_atribut: function (k) {
        if (typeof raw.removeAttribute === "function") raw.removeAttribute(String(k));
        return w;
      },
      data: function (k, v) {
        if (arguments.length === 1) return w.atribut("data-" + k);
        return w.atribut("data-" + k, v);
      },
      kelas: function (k) {
        if (arguments.length === 0) return raw.className || "";
        raw.className = ev.toStr(k);
        return w;
      },
      tambah_kelas: function () {
        if (raw.classList && typeof raw.classList.add === "function") {
          raw.classList.add.apply(raw.classList, Array.prototype.map.call(arguments, String));
        } else {
          const cur = (raw.className || "").split(/\s+/).filter(Boolean);
          for (let i = 0; i < arguments.length; i++) {
            const c = String(arguments[i]);
            if (cur.indexOf(c) === -1) cur.push(c);
          }
          raw.className = cur.join(" ");
        }
        return w;
      },
      hapus_kelas: function () {
        if (raw.classList && typeof raw.classList.remove === "function") {
          raw.classList.remove.apply(raw.classList, Array.prototype.map.call(arguments, String));
        } else {
          const rm = new Set(Array.prototype.map.call(arguments, String));
          raw.className = (raw.className || "").split(/\s+/).filter(function (c) {
            return c && !rm.has(c);
          }).join(" ");
        }
        return w;
      },
      balik_kelas: function (k) {
        const cls = String(k);
        if (raw.classList && typeof raw.classList.toggle === "function") {
          raw.classList.toggle(cls);
        } else if (w.punya_kelas(cls)) {
          w.hapus_kelas(cls);
        } else {
          w.tambah_kelas(cls);
        }
        return w;
      },
      punya_kelas: function (k) {
        const cls = String(k);
        if (raw.classList && typeof raw.classList.contains === "function") {
          return raw.classList.contains(cls);
        }
        return (raw.className || "").split(/\s+/).indexOf(cls) !== -1;
      },
      gaya: function (kAtauPeta, val) {
        if (kAtauPeta && typeof kAtauPeta === "object" && typeof ev.gayaApply === "function") {
          ev.gayaApply(raw, kAtauPeta);
        } else if (typeof kAtauPeta === "string" && arguments.length >= 2) {
          if (typeof ev.gayaApply === "function") {
            const tmp = {};
            tmp[kAtauPeta] = val;
            ev.gayaApply(raw, tmp);
          } else if (raw.style) {
            raw.style[kAtauPeta] = ev.toStr(val);
          }
        }
        return w;
      },
      pasang: function () {
        appendAny(raw, Array.prototype.slice.call(arguments), false);
        return w;
      },
      sisip_awal: function () {
        appendAny(raw, Array.prototype.slice.call(arguments), true);
        return w;
      },
      kosongkan: function () {
        releaseChildren(raw);
        raw.textContent = "";
        return w;
      },
      hapus: function () {
        releaseTree(raw);
        if (typeof raw.remove === "function") raw.remove();
        else if (raw.parentNode && typeof raw.parentNode.removeChild === "function") {
          raw.parentNode.removeChild(raw);
        }
        return w;
      },
      ganti_dengan: function (baru) {
        const n = unwrapNode(baru);
        if (n && raw.parentNode && typeof raw.parentNode.replaceChild === "function") {
          raw.parentNode.replaceChild(n, raw);
          if (n !== raw) releaseTree(raw);
        }
        return w;
      },
      induk: function () {
        return raw.parentElement ? wrapEl(raw.parentElement) : null;
      },
      anak: function () {
        const arr = raw.children ? Array.from(raw.children) : [];
        return arr.map(wrapEl);
      },
      cari: function (sel) {
        if (typeof raw.querySelector !== "function") return null;
        return wrapEl(raw.querySelector(String(sel)));
      },
      cari_semua: function (sel) {
        if (typeof raw.querySelectorAll !== "function") return [];
        return Array.from(raw.querySelectorAll(String(sel))).map(wrapEl);
      },
      fokus: function () {
        if (typeof raw.focus === "function") raw.focus();
        return w;
      },
      kotak: function () {
        if (typeof raw.getBoundingClientRect !== "function") {
          return { x: 0, y: 0, lebar: 0, tinggi: 0, atas: 0, kanan: 0, bawah: 0, kiri: 0 };
        }
        const r = raw.getBoundingClientRect();
        return {
          x: r.left, y: r.top, lebar: r.width, tinggi: r.height,
          atas: r.top, kanan: r.right, bawah: r.bottom, kiri: r.left,
        };
      },
      saat: function (namaEv, fn) {
        if (typeof fn !== "function") throw ev.err("TYPE", "Handler event .saat harus berupa fungsi", 0);
        const domEv = resolveEventName(namaEv);
        const bound = function (e) { fn(wrapEvent(e)); };
        getElListeners(raw).push({ domEv: domEv, fn: fn, bound: bound });
        if (typeof raw.addEventListener === "function") raw.addEventListener(domEv, bound);
        return w;
      },
      lepas: function (namaEv, fn) {
        const domEv = resolveEventName(namaEv);
        const list = getElListeners(raw);
        for (let i = list.length - 1; i >= 0; i--) {
          if (list[i].domEv === domEv && (!fn || list[i].fn === fn)) {
            if (typeof raw.removeEventListener === "function") {
              raw.removeEventListener(domEv, list[i].bound);
            }
            list.splice(i, 1);
          }
        }
        return w;
      },
    };

    try { raw.__evWrapper = w; } catch (_) {}
    return w;
  }

  // ---- Sinyal & Reaktivitas ----
  let batchDepth = 0;
  const pendingEffects = new Set();

  function flushEffects() {
    while (pendingEffects.size > 0) {
      const batch = Array.from(pendingEffects);
      pendingEffects.clear();
      for (let i = 0; i < batch.length; i++) {
        batch[i]();
      }
    }
  }

  function createSignal(awal) {
    let value = awal;
    const subs = new Set();

    function notify() {
      batchDepth++;
      try {
        const snap = Array.from(subs);
        for (let i = 0; i < snap.length; i++) {
          const sub = snap[i];
          if (!sub || !sub.__evIsEffect || sub.__evComputed) {
            if (typeof sub === "function") sub(value);
          } else {
            pendingEffects.add(sub);
          }
        }
        if (batchDepth === 1) {
          flushEffects();
        }
      } finally {
        batchDepth--;
      }
    }

    const sig = {
      [HOST]: true,
      __evIsSignal: true,
      ambil: function () {
        if (currentObserver) currentObserver.track(sig, subs);
        return value;
      },
      atur: function (v) {
        if (ev.eq(value, v)) return v;
        value = v;
        notify();
        return v;
      },
      ubah: function (fn) {
        if (typeof fn !== "function") throw ev.err("TYPE", "sinyal.ubah membutuhkan fungsi", 0);
        return sig.atur(fn(value));
      },
      jumlah_pelanggan: function () { return subs.size; },
      langganan: function (fn) {
        if (typeof fn !== "function") throw ev.err("TYPE", "sinyal.langganan membutuhkan fungsi", 0);
        subs.add(fn);
        return function () { subs.delete(fn); return null; };
      },
      get nilai() { return sig.ambil(); },
      set nilai(v) { sig.atur(v); },
    };
    return sig;
  }

  function createEffect(fn, isComputed) {
    if (typeof fn !== "function") throw ev.err("TYPE", "dom.efek membutuhkan fungsi", 0);
    let cleanups = [];
    let disposed = false;

    function cleanup() {
      for (let i = 0; i < cleanups.length; i++) {
        cleanups[i].delete(run);
      }
      cleanups = [];
    }

    function run() {
      if (disposed) return;
      cleanup();
      const prev = currentObserver;
      const obs = {
        track: function (_sig, subs) {
          if (!subs.has(run)) {
            subs.add(run);
            cleanups.push(subs);
          }
        },
      };
      currentObserver = obs;
      try {
        fn();
      } finally {
        currentObserver = prev;
      }
    }
    run.__evIsEffect = true;
    run.__evComputed = !!isComputed;

    try {
      run();
    } catch (err) {
      cleanup();
      throw err;
    }
    return function () {
      disposed = true;
      cleanup();
      return null;
    };
  }

  function createComputed(fn) {
    if (typeof fn !== "function") throw ev.err("TYPE", "dom.hitung membutuhkan fungsi", 0);
    const out = createSignal(null);
    out.henti = createEffect(function () {
      out.atur(fn());
    }, true);
    return out;
  }

  function buatElemen(tag, attrs) {
    if (typeof document === "undefined" || typeof document.createElement !== "function") {
      throw ev.err("RUNTIME", "Lingkungan DOM tidak tersedia", 0);
    }
    const raw = document.createElement(String(tag));
    const el = wrapEl(raw);
    const childrenStart = (attrs && ev.isPlainKamus(attrs)) ? 2 : 1;

    if (childrenStart === 2) {
      for (const k of Object.keys(attrs)) {
        const val = attrs[k];
        if (k === "kelas" || k === "class") {
          if (val && val.__evIsSignal) {
            bindEffect(el.asli, function () { el.kelas(val.ambil()); });
          } else {
            el.kelas(val);
          }
        } else if (k === "gaya" || k === "style") {
          if (typeof val === "string") {
            el.atribut("style", val);
          } else if (val && typeof val === "object") {
            el.gaya(val);
          }
        } else if (k === "nilai" || k === "value") {
          if (val && val.__evIsSignal) {
            bindEffect(el.asli, function () { el.nilai(val.ambil()); });
          } else {
            el.nilai(val);
          }
        } else if (k === "teks") {
          if (val && val.__evIsSignal) {
            bindEffect(el.asli, function () { el.teks(val.ambil()); });
          } else {
            el.teks(val);
          }
        } else if (k.startsWith("saat_")) {
          const evKey = k.slice(5);
          el.saat(evKey, val);
        } else if (val && val.__evIsSignal) {
          bindEffect(el.asli, function () { el.atribut(k, val.ambil()); });
        } else {
          el.atribut(k, val);
        }
      }
    }

    const rest = Array.prototype.slice.call(arguments, childrenStart);
    appendAny(raw, rest, false);
    return el;
  }

  // ---- HTTP Client wrapper (`fetch`) ----
  const latestRequests = new WeakMap();
  function makeFetchHandle(url, opsi, saatOk, saatErr) {
    if (typeof g.fetch !== "function") {
      throw ev.err("RUNTIME", "API fetch() browser tidak tersedia", 0);
    }
    const o = opsi && typeof opsi === "object" ? opsi : {};
    const fetchOpts = {
      method: o.metode ? String(o.metode).toUpperCase() : (o.json !== undefined || o.isi !== undefined ? "POST" : "GET"),
      headers: {},
    };
    if (o.kepala && typeof o.kepala === "object") {
      for (const k of Object.keys(o.kepala)) fetchOpts.headers[k] = ev.toStr(o.kepala[k]);
    }
    if (o.json !== undefined) {
      fetchOpts.body = JSON.stringify(o.json);
      if (!fetchOpts.headers["Content-Type"] && !fetchOpts.headers["content-type"]) {
        fetchOpts.headers["Content-Type"] = "application/json";
      }
    } else if (o.isi !== undefined) {
      fetchOpts.body = ev.toStr(o.isi);
    }

    let okCb = typeof saatOk === "function" ? saatOk : null;
    let errCb = typeof saatErr === "function" ? saatErr : null;

    const owner = o.pemilik ? o.pemilik.asli || o.pemilik : null;
    if (owner && !owner.nodeType) throw ev.err("TYPE", "pemilik harus elemen DOM", 0);
    const scope = owner || g;
    const key = o.kunci_terbaru == null ? null : String(o.kunci_terbaru);
    let requests;
    let cancelled = false, settled = false;
    const controller = typeof g.AbortController === "function" ? new g.AbortController() : null;
    if (controller) fetchOpts.signal = controller.signal;
    function cancel() {
      if (!settled && !cancelled) {
        cancelled = true;
        if (requests && requests.get(key) === stop) requests.delete(key);
        okCb = errCb = null;
        if (controller) controller.abort();
      }
      return null;
    }

    const pending = g.fetch(String(url), fetchOpts);
    const stop = owner ? own(owner, cancel) : cancel;
    if (key !== null) {
      if (!latestRequests.has(scope)) latestRequests.set(scope, new Map());
      requests = latestRequests.get(scope);
      const previous = requests.get(key);
      if (previous) previous();
      requests.set(key, stop);
    }
    const promise = pending.then(function (resp) {
      if (cancelled) return null;
      return resp.text().then(function (txt) {
        if (cancelled) return null;
        const resObj = {
          [HOST]: true,
          status: resp.status,
          ok: !!resp.ok,
          isi: txt,
          json: function () {
            try { return JSON.parse(txt); } catch (e) { throw ev.err("JSON", e.message, 0); }
          },
        };
        if (okCb) okCb(resObj);
        return resObj;
      });
    }).catch(function (err) {
      if (cancelled) return null;
      const msg = ev.catchMsg(err);
      if (errCb) errCb(msg);
      return null;
    }).finally(function () {
      settled = true;
      if (requests && requests.get(key) === stop) requests.delete(key);
      okCb = errCb = null;
      stop();
    });

    const handle = {
      [HOST]: true,
      asli: promise,
      batal: stop,
      lalu: function (fn) {
        if (typeof fn === "function") {
          const prev = okCb;
          okCb = function (r) { if (prev) prev(r); return fn(r); };
        }
        return handle;
      },
      tangkap: function (fn) {
        if (typeof fn === "function") {
          const prev = errCb;
          errCb = function (e) { if (prev) prev(e); return fn(e); };
        }
        return handle;
      },
    };
    return handle;
  }

  // ---- SPA Router ----
  let routerState = null;
  let routerListening = false;
  function syncRoute() {
    const path = currentHashOrPath();
    if (!routerState || path === routerState.currentPath) return;
    routerState.currentPath = path;
    evalRouter(routerState.peta, path);
  }

  function matchRoutePattern(pattern, path) {
    if (pattern === "*") return {};
    const pSeg = String(pattern).split("/").filter(Boolean);
    const aSeg = String(path).split("/").filter(Boolean);
    const params = {};
    for (let i = 0; i < pSeg.length; i++) {
      const ps = pSeg[i];
      if (ps.startsWith("*")) {
        params[ps.slice(1) || "sisa"] = aSeg.slice(i).join("/");
        return params;
      }
      if (i >= aSeg.length) return null;
      if (ps.startsWith(":")) {
        params[ps.slice(1)] = decodeURIComponent(aSeg[i]);
      } else if (ps !== aSeg[i]) {
        return null;
      }
    }
    return pSeg.length === aSeg.length ? params : null;
  }

  function currentHashOrPath() {
    if (typeof g.location === "undefined" || !g.location) return "/";
    if (g.location.hash && g.location.hash.startsWith("#")) {
      const h = g.location.hash.slice(1);
      return h.startsWith("/") ? h : "/" + h;
    }
    return g.location.pathname || "/";
  }

  function evalRouter(peta, path) {
    if (!peta || typeof peta !== "object") return;
    for (const pat of Object.keys(peta)) {
      if (pat === "*") continue;
      const params = matchRoutePattern(pat, path);
      if (params !== null && typeof peta[pat] === "function") {
        peta[pat](params, path);
        return;
      }
    }
    if (typeof peta["*"] === "function") peta["*"]({}, path);
  }

  const domMod = {
    [HOST]: true,
    pilih: function (sel) {
      if (typeof document === "undefined" || typeof document.querySelector !== "function") return null;
      return wrapEl(document.querySelector(String(sel)));
    },
    pilih_semua: function (sel) {
      if (typeof document === "undefined" || typeof document.querySelectorAll !== "function") return [];
      return Array.from(document.querySelectorAll(String(sel))).map(wrapEl);
    },
    akar: function () {
      if (typeof document === "undefined") return null;
      return wrapEl(document.body || document.documentElement);
    },
    kepala: function () {
      if (typeof document === "undefined") return null;
      return wrapEl(document.head);
    },
    judul: function (teks) {
      if (typeof document === "undefined") return "";
      if (arguments.length === 0) return document.title || "";
      document.title = ev.toStr(teks);
      return document.title;
    },
    buat: buatElemen,
    elemen: buatElemen,
    teks_simpul: function (s) {
      if (typeof document === "undefined" || typeof document.createTextNode !== "function") return null;
      return wrapEl(document.createTextNode(ev.toStr(s)));
    },
    pasang: function (target) {
      const el = typeof target === "string" ? domMod.pilih(target) : wrapEl(target && target.asli ? target.asli : target);
      if (!el) throw ev.err("KEY", "Target dom.pasang tidak ditemukan", 0);
      appendAny(el.asli, Array.prototype.slice.call(arguments, 1), false);
      return el;
    },
    sinyal: createSignal,
    hitung: createComputed,
    efek: createEffect,
    ikat_teks: function (el, sumber) {
      const target = wrapEl(el && el.asli ? el.asli : el);
      return bindEffect(target.asli, function () {
        const val = typeof sumber === "function" ? sumber() : sumber.ambil();
        target.teks(val);
      });
    },
    ikat_atribut: function (el, nama, sumber) {
      const target = wrapEl(el && el.asli ? el.asli : el);
      return bindEffect(target.asli, function () {
        const val = typeof sumber === "function" ? sumber() : sumber.ambil();
        target.atribut(nama, val);
      });
    },
    ikat_daftar: function (wadah, sumberDaftar, renderFn) {
      const target = wrapEl(wadah && wadah.asli ? wadah.asli : wadah);
      if (typeof renderFn !== "function") throw ev.err("TYPE", "dom.ikat_daftar butuh fungsi render", 0);
      return bindEffect(target.asli, function () {
        const list = sumberDaftar && sumberDaftar.__evIsSignal
          ? sumberDaftar.ambil()
          : (typeof sumberDaftar === "function" ? sumberDaftar() : sumberDaftar);
        target.kosongkan();
        if (Array.isArray(list)) {
          for (let i = 0; i < list.length; i++) {
            const node = renderFn(list[i], i);
            if (node !== null && node !== undefined) target.pasang(node);
          }
        }
      });
    },
    tampilkan_jika: function (wadah, kondisi, buatFn) {
      const target = wrapEl(wadah && wadah.asli ? wadah.asli : wadah);
      if (typeof buatFn !== "function") throw ev.err("TYPE", "dom.tampilkan_jika butuh fungsi render", 0);
      return bindEffect(target.asli, function () {
        const v = kondisi && kondisi.__evIsSignal ? kondisi.ambil() : (typeof kondisi === "function" ? kondisi() : kondisi);
        target.kosongkan();
        if (ev.truthy(v)) {
          const built = buatFn();
          if (built !== null && built !== undefined) target.pasang(built);
        }
      });
    },
    ambil_api: makeFetchHandle,
    simpan_lokal: function (k, v) {
      if (typeof g.localStorage === "undefined" || !g.localStorage) return null;
      g.localStorage.setItem(String(k), JSON.stringify(v));
      return null;
    },
    baca_lokal: function (k, bawaan) {
      if (typeof g.localStorage === "undefined" || !g.localStorage) {
        return arguments.length >= 2 ? bawaan : null;
      }
      const raw = g.localStorage.getItem(String(k));
      if (raw === null || raw === undefined) return arguments.length >= 2 ? bawaan : null;
      try { return JSON.parse(raw); } catch (_) { return raw; }
    },
    hapus_lokal: function (k) {
      if (typeof g.localStorage !== "undefined" && g.localStorage) g.localStorage.removeItem(String(k));
      return null;
    },
    tunda_panggil: function (ms, fn) {
      if (typeof fn !== "function") throw ev.err("TYPE", "tunda_panggil butuh fungsi", 0);
      return setTimeout(fn, Number(ms) || 0);
    },
    ulang_tiap: function (ms, fn) {
      if (typeof fn !== "function") throw ev.err("TYPE", "ulang_tiap butuh fungsi", 0);
      return setInterval(fn, Number(ms) || 16);
    },
    henti_ulang: function (id) {
      clearInterval(id);
      clearTimeout(id);
      return null;
    },
    jalur_sekarang: function () {
      return routerState ? routerState.currentPath : currentHashOrPath();
    },
    rute: function (petaRute, opsi) {
      const o = opsi && typeof opsi === "object" ? opsi : {};
      const initPath = o.jalur_awal ? String(o.jalur_awal) : currentHashOrPath();
      routerState = { peta: petaRute, currentPath: initPath };
      if (!routerListening && typeof g.addEventListener === "function") {
        g.addEventListener("hashchange", syncRoute);
        routerListening = true;
      }
      evalRouter(petaRute, initPath);
      return domMod;
    },
    navigasi: function (jalur) {
      const j = String(jalur).startsWith("/") ? String(jalur) : "/" + String(jalur);
      if (typeof g.location !== "undefined" && g.location && "hash" in g.location) {
        g.location.hash = "#" + j;
      }
      if (routerState) {
        routerState.currentPath = j;
        evalRouter(routerState.peta, j);
      }
      return domMod;
    },
  };

  ev.registerMod("dom", domMod);
})(typeof globalThis !== "undefined" ? globalThis : window);
