(function (g) {
  if (!g.__ev) return;
  const ev = g.__ev;
  const HOST = ev.HOST;

  const KEY_ALIASES = {
    panah_kiri: "arrowleft",
    panah_kanan: "arrowright",
    panah_atas: "arrowup",
    panah_bawah: "arrowdown",
    spasi: " ",
    enter: "enter",
    masuk: "enter",
    escape: "escape",
    esc: "escape",
  };

  function normKey(k) {
    const s = String(k).toLowerCase();
    return Object.prototype.hasOwnProperty.call(KEY_ALIASES, s) ? KEY_ALIASES[s] : s;
  }

  function makeObjek2D(jenis, opts, targetArr) {
    const o = opts && typeof opts === "object" ? opts : {};
    const obj = {
      [HOST]: true,
      jenis: jenis,
      x: typeof o.x === "number" ? o.x : 0,
      y: typeof o.y === "number" ? o.y : 0,
      lebar: typeof o.lebar === "number" ? o.lebar : (typeof o.radius === "number" ? o.radius * 2 : 50),
      tinggi: typeof o.tinggi === "number" ? o.tinggi : (typeof o.radius === "number" ? o.radius * 2 : 50),
      radius: typeof o.radius === "number" ? o.radius : 25,
      radius_dalam: typeof o.radius_dalam === "number" ? o.radius_dalam : (typeof o.radius === "number" ? o.radius * 0.45 : 12),
      radius_sudut: typeof o.radius_sudut === "number" ? o.radius_sudut : (typeof o.sudut_lengkung === "number" ? o.sudut_lengkung : 10),
      sisi: typeof o.sisi === "number" ? Math.max(3, Math.trunc(o.sisi)) : 5,
      sudut: typeof o.sudut === "number" ? o.sudut : 0,
      skala_x: typeof o.skala_x === "number" ? o.skala_x : (typeof o.skala === "number" ? o.skala : 1),
      skala_y: typeof o.skala_y === "number" ? o.skala_y : (typeof o.skala === "number" ? o.skala : 1),
      opasitas: typeof o.opasitas === "number" ? o.opasitas : 1,
      warna: o.warna !== undefined ? String(o.warna) : "#7F77DD",
      warna_garis: o.warna_garis !== undefined ? String(o.warna_garis) : null,
      tebal_garis: typeof o.tebal_garis === "number" ? o.tebal_garis : 2,
      vx: typeof o.vx === "number" ? o.vx : 0,
      vy: typeof o.vy === "number" ? o.vy : 0,
      kecepatan_putar: typeof o.kecepatan_putar === "number" ? o.kecepatan_putar : 0,
      gravitasi: typeof o.gravitasi === "number" ? o.gravitasi : 0,
      gesekan: typeof o.gesekan === "number" ? o.gesekan : 0,
      terlihat: o.terlihat !== undefined ? !!o.terlihat : true,
      lapisan: typeof o.lapisan === "number" ? o.lapisan : 0,
      tag: o.tag !== undefined ? String(o.tag) : "",
      data: o.data && typeof o.data === "object" ? o.data : {},
      anak: Array.isArray(o.anak) ? o.anak.slice() : [],
      teks_isi: o.teks !== undefined ? ev.toStr(o.teks) : (o.isi !== undefined ? ev.toStr(o.isi) : ""),
      get teks() { return obj.teks_isi; },
      set teks(v) { obj.teks_isi = ev.toStr(v); },
      ukuran_huruf: typeof o.ukuran_huruf === "number" ? o.ukuran_huruf : (typeof o.ukuran === "number" ? o.ukuran : 18),
      huruf: o.huruf !== undefined ? String(o.huruf) : "sans-serif",
      rata_teks: o.rata_teks !== undefined ? String(o.rata_teks) : "center",
      titik: Array.isArray(o.titik) ? o.titik.slice() : [],
      panjang_garis: typeof o.panjang === "number" ? o.panjang : (typeof o.lebar === "number" ? o.lebar : 80),
      sumber: o.sumber !== undefined ? String(o.sumber) : "",
      _img: null,
      _sisa_hidup: typeof o.hidup === "number" ? o.hidup : -1,
      _panggung: null,

      ke_teks: function () { return "<objek2d " + obj.jenis + ">"; },
      atur_posisi: function (x, y) { obj.x = Number(x) || 0; obj.y = Number(y) || 0; return obj; },
      geser: function (dx, dy) { obj.x += Number(dx) || 0; obj.y += Number(dy) || 0; return obj; },
      atur_sudut: function (deg) { obj.sudut = Number(deg) || 0; return obj; },
      putar: function (deltaDeg) { obj.sudut += Number(deltaDeg) || 0; return obj; },
      gerak_maju: function (jarak) {
        const d = Number(jarak) || 0;
        const rad = (obj.sudut * Math.PI) / 180;
        obj.x += Math.cos(rad) * d;
        obj.y += Math.sin(rad) * d;
        return obj;
      },
      gerak_arah: function (deg, jarak) {
        const d = Number(jarak) || 0;
        const rad = ((Number(deg) || 0) * Math.PI) / 180;
        obj.x += Math.cos(rad) * d;
        obj.y += Math.sin(rad) * d;
        return obj;
      },
      dorong: function (gaya, deg) {
        const d = deg === undefined || deg === null ? obj.sudut : Number(deg) || 0;
        const f = Number(gaya) || 0;
        const rad = (d * Math.PI) / 180;
        obj.vx += Math.cos(rad) * f;
        obj.vy += Math.sin(rad) * f;
        return obj;
      },
      hadapkan_ke: function (txOrObj, ty) {
        let tx, targetY;
        if (txOrObj && typeof txOrObj === "object") {
          tx = Number(txOrObj.x) || 0;
          targetY = Number(txOrObj.y) || 0;
        } else {
          tx = Number(txOrObj) || 0;
          targetY = Number(ty) || 0;
        }
        obj.sudut = (Math.atan2(targetY - obj.y, tx - obj.x) * 180) / Math.PI;
        return obj;
      },
      jarak_ke: function (lainOrX, y) {
        let tx, ty;
        if (lainOrX && typeof lainOrX === "object") {
          tx = Number(lainOrX.x) || 0;
          ty = Number(lainOrX.y) || 0;
        } else {
          tx = Number(lainOrX) || 0;
          ty = Number(y) || 0;
        }
        return Math.hypot(tx - obj.x, ty - obj.y);
      },
      arah_ke: function (lainOrX, y) {
        let tx, ty;
        if (lainOrX && typeof lainOrX === "object") {
          tx = Number(lainOrX.x) || 0;
          ty = Number(lainOrX.y) || 0;
        } else {
          tx = Number(lainOrX) || 0;
          ty = Number(y) || 0;
        }
        return (Math.atan2(ty - obj.y, tx - obj.x) * 180) / Math.PI;
      },
      perbarui_fisika: function (dt) {
        const d = typeof dt === "number" && dt > 0 ? dt : 0;
        obj.vy += obj.gravitasi * d;
        if (obj.gesekan > 0) {
          const damp = Math.max(0, 1 - obj.gesekan * d);
          obj.vx *= damp;
          obj.vy *= damp;
        }
        obj.x += obj.vx * d;
        obj.y += obj.vy * d;
        obj.sudut += obj.kecepatan_putar * d;
        return obj;
      },
      pantul_tepi: function (lebarArea, tinggiArea, elastisitas) {
        const e = typeof elastisitas === "number" ? elastisitas : 1;
        const hw = obj.jenis === "lingkaran" || obj.jenis === "bintang" || obj.jenis === "partikel"
          ? obj.radius * Math.abs(obj.skala_x)
          : (obj.lebar * Math.abs(obj.skala_x)) / 2;
        const hh = obj.jenis === "lingkaran" || obj.jenis === "bintang" || obj.jenis === "partikel"
          ? obj.radius * Math.abs(obj.skala_y)
          : (obj.tinggi * Math.abs(obj.skala_y)) / 2;
        if (obj.x - hw < 0) { obj.x = hw; if (obj.vx < 0) obj.vx = -obj.vx * e; }
        else if (obj.x + hw > lebarArea) { obj.x = lebarArea - hw; if (obj.vx > 0) obj.vx = -obj.vx * e; }
        if (obj.y - hh < 0) { obj.y = hh; if (obj.vy < 0) obj.vy = -obj.vy * e; }
        else if (obj.y + hh > tinggiArea) { obj.y = tinggiArea - hh; if (obj.vy > 0) obj.vy = -obj.vy * e; }
        return obj;
      },
      tabrakan: function (lain) {
        if (!lain || typeof lain !== "object") return false;
        const isCircleA = obj.jenis === "lingkaran" || obj.jenis === "partikel";
        const isCircleB = lain.jenis === "lingkaran" || lain.jenis === "partikel";
        if (isCircleA && isCircleB) {
          const rSum = obj.radius * Math.abs(obj.skala_x) + lain.radius * Math.abs(lain.skala_x);
          return Math.hypot(obj.x - lain.x, obj.y - lain.y) <= rSum;
        }
        if (isCircleA && !isCircleB) {
          return circleRectHit(obj, lain);
        }
        if (!isCircleA && isCircleB) {
          return circleRectHit(lain, obj);
        }
        const aw = (obj.lebar * Math.abs(obj.skala_x)) / 2;
        const ah = (obj.tinggi * Math.abs(obj.skala_y)) / 2;
        const bw = (lain.lebar * Math.abs(lain.skala_x)) / 2;
        const bh = (lain.tinggi * Math.abs(lain.skala_y)) / 2;
        return Math.abs(obj.x - lain.x) <= aw + bw && Math.abs(obj.y - lain.y) <= ah + bh;
      },
      titik_di_dalam: function (px, py) {
        const x = Number(px) || 0;
        const y = Number(py) || 0;
        if (obj.jenis === "lingkaran" || obj.jenis === "bintang" || obj.jenis === "partikel") {
          return Math.hypot(x - obj.x, y - obj.y) <= obj.radius * Math.abs(obj.skala_x);
        }
        const hw = (obj.lebar * Math.abs(obj.skala_x)) / 2;
        const hh = (obj.tinggi * Math.abs(obj.skala_y)) / 2;
        return x >= obj.x - hw && x <= obj.x + hw && y >= obj.y - hh && y <= obj.y + hh;
      },
      tambah: function () {
        for (let i = 0; i < arguments.length; i++) obj.anak.push(arguments[i]);
        return obj;
      },
      hapus: function () {
        if (obj._panggung) obj._panggung.hapus(obj);
        else if (targetArr) {
          const idx = targetArr.indexOf(obj);
          if (idx !== -1) targetArr.splice(idx, 1);
        }
        return obj;
      },
    };
    return obj;
  }

  function circleRectHit(c, r) {
    const rad = c.radius * Math.abs(c.skala_x);
    const hw = (r.lebar * Math.abs(r.skala_x)) / 2;
    const hh = (r.tinggi * Math.abs(r.skala_y)) / 2;
    const closestX = Math.max(r.x - hw, Math.min(c.x, r.x + hw));
    const closestY = Math.max(r.y - hh, Math.min(c.y, r.y + hh));
    return Math.hypot(c.x - closestX, c.y - closestY) <= rad;
  }

  function drawRoundedRectPath(ctx, x, y, w, h, r) {
    const rad = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    if (typeof ctx.roundRect === "function") {
      ctx.roundRect(x, y, w, h, rad);
      return;
    }
    ctx.moveTo(x + rad, y);
    ctx.lineTo(x + w - rad, y);
    ctx.quadraticCurveTo(x + w, y, x + w, y + rad);
    ctx.lineTo(x + w, y + h - rad);
    ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h);
    ctx.lineTo(x + rad, y + h);
    ctx.quadraticCurveTo(x, y + h, x, y + h - rad);
    ctx.lineTo(x, y + rad);
    ctx.quadraticCurveTo(x, y, x + rad, y);
    ctx.closePath();
  }

  function drawObjek(ctx, obj) {
    if (!obj || !obj.terlihat || obj.opasitas <= 0) return;
    ctx.save();
    ctx.translate(obj.x, obj.y);
    if (obj.sudut !== 0) ctx.rotate((obj.sudut * Math.PI) / 180);
    if (obj.skala_x !== 1 || obj.skala_y !== 1) ctx.scale(obj.skala_x, obj.skala_y);
    if (obj.opasitas < 1) ctx.globalAlpha *= obj.opasitas;

    if (obj.jenis === "persegi") {
      if (obj.warna && obj.warna !== "none") {
        ctx.fillStyle = obj.warna;
        ctx.fillRect(-obj.lebar / 2, -obj.tinggi / 2, obj.lebar, obj.tinggi);
      }
      if (obj.warna_garis && obj.tebal_garis > 0) {
        ctx.strokeStyle = obj.warna_garis;
        ctx.lineWidth = obj.tebal_garis;
        ctx.strokeRect(-obj.lebar / 2, -obj.tinggi / 2, obj.lebar, obj.tinggi);
      }
    } else if (obj.jenis === "kotak_bulat") {
      drawRoundedRectPath(ctx, -obj.lebar / 2, -obj.tinggi / 2, obj.lebar, obj.tinggi, obj.radius_sudut);
      if (obj.warna && obj.warna !== "none") { ctx.fillStyle = obj.warna; ctx.fill(); }
      if (obj.warna_garis && obj.tebal_garis > 0) {
        ctx.strokeStyle = obj.warna_garis;
        ctx.lineWidth = obj.tebal_garis;
        ctx.stroke();
      }
    } else if (obj.jenis === "lingkaran" || obj.jenis === "partikel") {
      ctx.beginPath();
      ctx.arc(0, 0, Math.max(0, obj.radius), 0, Math.PI * 2);
      if (obj.warna && obj.warna !== "none") { ctx.fillStyle = obj.warna; ctx.fill(); }
      if (obj.warna_garis && obj.tebal_garis > 0) {
        ctx.strokeStyle = obj.warna_garis;
        ctx.lineWidth = obj.tebal_garis;
        ctx.stroke();
      }
    } else if (obj.jenis === "bintang") {
      const spikes = obj.sisi;
      const outer = obj.radius;
      const inner = obj.radius_dalam;
      ctx.beginPath();
      for (let i = 0; i < spikes * 2; i++) {
        const r = i % 2 === 0 ? outer : inner;
        const a = (i * Math.PI) / spikes - Math.PI / 2;
        const px = Math.cos(a) * r;
        const py = Math.sin(a) * r;
        if (i === 0) ctx.moveTo(px, py);
        else ctx.lineTo(px, py);
      }
      ctx.closePath();
      if (obj.warna && obj.warna !== "none") { ctx.fillStyle = obj.warna; ctx.fill(); }
      if (obj.warna_garis && obj.tebal_garis > 0) {
        ctx.strokeStyle = obj.warna_garis;
        ctx.lineWidth = obj.tebal_garis;
        ctx.stroke();
      }
    } else if (obj.jenis === "poligon") {
      ctx.beginPath();
      if (obj.titik.length >= 2) {
        for (let i = 0; i < obj.titik.length; i++) {
          const p = obj.titik[i];
          const px = Array.isArray(p) ? p[0] : p.x;
          const py = Array.isArray(p) ? p[1] : p.y;
          if (i === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }
      } else {
        for (let i = 0; i < obj.sisi; i++) {
          const a = (i * Math.PI * 2) / obj.sisi - Math.PI / 2;
          const px = Math.cos(a) * obj.radius;
          const py = Math.sin(a) * obj.radius;
          if (i === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }
      }
      ctx.closePath();
      if (obj.warna && obj.warna !== "none") { ctx.fillStyle = obj.warna; ctx.fill(); }
      if (obj.warna_garis && obj.tebal_garis > 0) {
        ctx.strokeStyle = obj.warna_garis;
        ctx.lineWidth = obj.tebal_garis;
        ctx.stroke();
      }
    } else if (obj.jenis === "garis") {
      ctx.beginPath();
      if (obj.titik.length >= 2) {
        for (let i = 0; i < obj.titik.length; i++) {
          const p = obj.titik[i];
          const px = Array.isArray(p) ? p[0] : p.x;
          const py = Array.isArray(p) ? p[1] : p.y;
          if (i === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }
      } else {
        ctx.moveTo(-obj.panjang_garis / 2, 0);
        ctx.lineTo(obj.panjang_garis / 2, 0);
      }
      ctx.strokeStyle = obj.warna_garis || obj.warna;
      ctx.lineWidth = obj.tebal_garis;
      ctx.stroke();
    } else if (obj.jenis === "teks") {
      ctx.font = obj.ukuran_huruf + "px " + obj.huruf;
      ctx.textAlign = obj.rata_teks;
      ctx.textBaseline = "middle";
      if (obj.warna && obj.warna !== "none") {
        ctx.fillStyle = obj.warna;
        ctx.fillText(obj.teks_isi, 0, 0);
      }
      if (obj.warna_garis && obj.tebal_garis > 0) {
        ctx.strokeStyle = obj.warna_garis;
        ctx.lineWidth = obj.tebal_garis;
        ctx.strokeText(obj.teks_isi, 0, 0);
      }
    } else if (obj.jenis === "gambar") {
      if (!obj._img && obj.sumber && typeof g.Image === "function") {
        obj._img = new g.Image();
        obj._img.src = obj.sumber;
      }
      if (obj._img && obj._img.complete && typeof ctx.drawImage === "function") {
        ctx.drawImage(obj._img, -obj.lebar / 2, -obj.tinggi / 2, obj.lebar, obj.tinggi);
      }
    } else if (obj.jenis === "grup") {
      const sorted = obj.anak.slice().sort(function (a, b) { return (a.lapisan || 0) - (b.lapisan || 0); });
      for (let i = 0; i < sorted.length; i++) drawObjek(ctx, sorted[i]);
    }

    ctx.restore();
  }

  function buatPanggung(targetAtauOpsi, lebarArg, tinggiArg) {
    let canvasEl = null;
    let width = typeof lebarArg === "number" ? lebarArg : 800;
    let height = typeof tinggiArg === "number" ? tinggiArg : 500;
    let bg = "#111216";

    if (targetAtauOpsi && typeof targetAtauOpsi === "object" && !targetAtauOpsi[HOST] && !targetAtauOpsi.getContext) {
      if (typeof targetAtauOpsi.lebar === "number") width = targetAtauOpsi.lebar;
      if (typeof targetAtauOpsi.tinggi === "number") height = targetAtauOpsi.tinggi;
      if (targetAtauOpsi.latar) bg = String(targetAtauOpsi.latar);
      if (targetAtauOpsi.kanvas) targetAtauOpsi = targetAtauOpsi.kanvas;
    }

    if (typeof targetAtauOpsi === "string" && typeof document !== "undefined") {
      canvasEl = document.querySelector(targetAtauOpsi);
    } else if (targetAtauOpsi && targetAtauOpsi[HOST] && targetAtauOpsi.asli) {
      canvasEl = targetAtauOpsi.asli;
    } else if (targetAtauOpsi && typeof targetAtauOpsi.getContext === "function") {
      canvasEl = targetAtauOpsi;
    }

    if (!canvasEl && typeof document !== "undefined" && typeof document.createElement === "function") {
      canvasEl = document.createElement("canvas");
      if (document.body && typeof document.body.appendChild === "function") {
        document.body.appendChild(canvasEl);
      }
    }

    const dpr = typeof g.devicePixelRatio === "number" && g.devicePixelRatio > 0 ? g.devicePixelRatio : 1;
    if (canvasEl) {
      canvasEl.width = Math.round(width * dpr);
      canvasEl.height = Math.round(height * dpr);
      if (canvasEl.style) {
        canvasEl.style.width = width + "px";
        canvasEl.style.height = height + "px";
      }
    }
    const ctx = canvasEl && typeof canvasEl.getContext === "function" ? canvasEl.getContext("2d") : null;

    const objek = [];
    const pressedKeys = new Set();
    let bgColor = bg;
    let running = false;
    let paused = false;
    let rafId = null;
    let lastTs = null;
    let userUpdateFn = null;

    const mouse = { [HOST]: true, x: 0, y: 0, ditekan: false };
    let clickHandlers = [];
    let moveHandlers = [];
    let keyHandlers = [];

    let shakeAmp = 0;
    let shakeTime = 0;
    let shakeTotal = 0;
    let followTarget = null;
    let followSmooth = 0.15;

    const kamera = {
      [HOST]: true,
      x: 0,
      y: 0,
      zoom: 1,
      sudut: 0,
      ikuti: function (obj, kehalusan) {
        followTarget = obj || null;
        if (typeof kehalusan === "number") followSmooth = Math.max(0.01, Math.min(1, kehalusan));
        return kamera;
      },
      guncang: function (intensitas, durasiDetik) {
        shakeAmp = Number(intensitas) || 6;
        shakeTotal = typeof durasiDetik === "number" && durasiDetik > 0 ? durasiDetik : 0.25;
        shakeTime = shakeTotal;
        return kamera;
      },
      ke_dunia: function (sx, sy) {
        const z = kamera.zoom || 1;
        return {
          x: (Number(sx) - width / 2) / z + width / 2 + kamera.x,
          y: (Number(sy) - height / 2) / z + height / 2 + kamera.y,
        };
      },
    };

    if (canvasEl && typeof canvasEl.addEventListener === "function") {
      canvasEl.addEventListener("mousemove", function (e) {
        const rect = typeof canvasEl.getBoundingClientRect === "function"
          ? canvasEl.getBoundingClientRect()
          : { left: 0, top: 0 };
        mouse.x = (e.clientX || 0) - rect.left;
        mouse.y = (e.clientY || 0) - rect.top;
        for (let i = 0; i < moveHandlers.length; i++) moveHandlers[i](mouse.x, mouse.y);
      });
      canvasEl.addEventListener("mousedown", function () { mouse.ditekan = true; });
      canvasEl.addEventListener("mouseup", function () { mouse.ditekan = false; });
      canvasEl.addEventListener("click", function (e) {
        const rect = typeof canvasEl.getBoundingClientRect === "function"
          ? canvasEl.getBoundingClientRect()
          : { left: 0, top: 0 };
        const cx = (e.clientX || 0) - rect.left;
        const cy = (e.clientY || 0) - rect.top;
        mouse.x = cx;
        mouse.y = cy;
        for (let i = 0; i < clickHandlers.length; i++) clickHandlers[i](cx, cy);
      });
    }

    if (typeof g.addEventListener === "function") {
      g.addEventListener("keydown", function (e) {
        const nk = normKey(e && e.key ? e.key : "");
        pressedKeys.add(nk);
        for (let i = 0; i < keyHandlers.length; i++) keyHandlers[i](nk, true);
      });
      g.addEventListener("keyup", function (e) {
        const nk = normKey(e && e.key ? e.key : "");
        pressedKeys.delete(nk);
        for (let i = 0; i < keyHandlers.length; i++) keyHandlers[i](nk, false);
      });
    }

    const panggung = {
      [HOST]: true,
      lebar: width,
      tinggi: height,
      kanvas: canvasEl,
      konteks: ctx,
      kamera: kamera,
      mouse: mouse,
      objek: objek,

      latar: function (warna) { bgColor = String(warna); return panggung; },
      tambah: function () {
        for (let i = 0; i < arguments.length; i++) {
          const item = arguments[i];
          if (item && typeof item === "object") {
            item._panggung = panggung;
            objek.push(item);
          }
        }
        return panggung;
      },
      hapus: function (obj) {
        const idx = objek.indexOf(obj);
        if (idx !== -1) objek.splice(idx, 1);
        return panggung;
      },
      cari_tag: function (tag) {
        const t = String(tag);
        return objek.filter(function (o) { return o.tag === t; });
      },
      bersihkan: function () {
        objek.length = 0;
        return panggung;
      },
      tombol_ditekan: function (nama) {
        return pressedKeys.has(normKey(nama));
      },
      saat_klik: function (fn) { if (typeof fn === "function") clickHandlers.push(fn); return panggung; },
      saat_gerak_mouse: function (fn) { if (typeof fn === "function") moveHandlers.push(fn); return panggung; },
      saat_tombol: function (fn) { if (typeof fn === "function") keyHandlers.push(fn); return panggung; },
      simulasikan_tombol: function (nama, tekan) {
        const nk = normKey(nama);
        if (tekan) pressedKeys.add(nk);
        else pressedKeys.delete(nk);
        return panggung;
      },
      ledakan: function (x, y, opsi) {
        const o = opsi && typeof opsi === "object" ? opsi : {};
        const count = typeof o.jumlah === "number" ? Math.max(1, Math.trunc(o.jumlah)) : 16;
        const speed = typeof o.kecepatan === "number" ? o.kecepatan : 160;
        const color = o.warna ? String(o.warna) : "#F59E0B";
        const r = typeof o.radius === "number" ? o.radius : 4;
        const life = typeof o.hidup === "number" ? o.hidup : 0.7;
        const grav = typeof o.gravitasi === "number" ? o.gravitasi : 120;
        const dibuat = [];
        for (let i = 0; i < count; i++) {
          const angle = (i / count) * Math.PI * 2;
          const spd = speed * (0.6 + ((i % 5) * 0.12));
          const p = makeObjek2D("partikel", {
            x: x,
            y: y,
            radius: r,
            warna: color,
            vx: Math.cos(angle) * spd,
            vy: Math.sin(angle) * spd,
            gravitasi: grav,
            hidup: life,
            tag: "partikel",
          });
          p._umur_awal = life;
          panggung.tambah(p);
          dibuat.push(p);
        }
        return dibuat;
      },
      gambar_sekali: function () {
        if (!ctx) return panggung;
        ctx.save();
        if (typeof ctx.setTransform === "function") ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
        if (bgColor && bgColor !== "transparent") {
          ctx.fillStyle = bgColor;
          ctx.fillRect(0, 0, width, height);
        } else if (typeof ctx.clearRect === "function") {
          ctx.clearRect(0, 0, width, height);
        }

        let sx = 0, sy = 0;
        if (shakeTime > 0 && shakeTotal > 0) {
          const factor = shakeTime / shakeTotal;
          sx = Math.sin(shakeTime * 75) * shakeAmp * factor;
          sy = Math.cos(shakeTime * 63) * shakeAmp * factor;
        }
        ctx.translate(width / 2 + sx, height / 2 + sy);
        if (kamera.zoom !== 1) ctx.scale(kamera.zoom, kamera.zoom);
        if (kamera.sudut !== 0) ctx.rotate((-kamera.sudut * Math.PI) / 180);
        ctx.translate(-width / 2 - kamera.x, -height / 2 - kamera.y);

        const sorted = objek.slice().sort(function (a, b) { return (a.lapisan || 0) - (b.lapisan || 0); });
        for (let i = 0; i < sorted.length; i++) drawObjek(ctx, sorted[i]);

        ctx.restore();
        return panggung;
      },
      langkah: function (dt, fnOverride) {
        const clampedDt = typeof dt === "number" && dt > 0 ? Math.min(0.05, dt) : 0.016;
        const fn = typeof fnOverride === "function" ? fnOverride : userUpdateFn;
        if (fn) fn(clampedDt);
        if (typeof ev.animasiTick === "function") ev.animasiTick(clampedDt);

        for (let i = objek.length - 1; i >= 0; i--) {
          const o = objek[i];
          if (o._sisa_hidup > 0) {
            o.perbarui_fisika(clampedDt);
            o._sisa_hidup -= clampedDt;
            if (o._umur_awal > 0) {
              o.opasitas = Math.max(0, o._sisa_hidup / o._umur_awal);
            }
            if (o._sisa_hidup <= 0) objek.splice(i, 1);
          }
        }

        if (followTarget) {
          const targetCamX = followTarget.x - width / 2;
          const targetCamY = followTarget.y - height / 2;
          kamera.x += (targetCamX - kamera.x) * followSmooth;
          kamera.y += (targetCamY - kamera.y) * followSmooth;
        }
        if (shakeTime > 0) {
          shakeTime = Math.max(0, shakeTime - clampedDt);
        }

        panggung.gambar_sekali();
        return panggung;
      },
      jalan: function (fnUpdate) {
        if (typeof fnUpdate === "function") userUpdateFn = fnUpdate;
        running = true;
        paused = false;
        if (typeof ev.setKanvasDriving === "function") ev.setKanvasDriving(true);
        if (typeof g.requestAnimationFrame !== "function") {
          panggung.gambar_sekali();
          return panggung;
        }
        lastTs = null;
        const tick = function (ts) {
          if (!running) return;
          if (!paused) {
            const dt = lastTs === null ? 0.016 : Math.min(0.05, Math.max(0.001, (ts - lastTs) / 1000));
            lastTs = ts;
            panggung.langkah(dt);
          } else {
            lastTs = ts;
          }
          if (running) rafId = g.requestAnimationFrame(tick);
        };
        rafId = g.requestAnimationFrame(tick);
        return panggung;
      },
      jeda: function () { paused = true; return panggung; },
      lanjutkan: function () { paused = false; return panggung; },
      berhenti: function () {
        running = false;
        if (typeof ev.setKanvasDriving === "function") ev.setKanvasDriving(false);
        if (rafId !== null && typeof g.cancelAnimationFrame === "function") {
          g.cancelAnimationFrame(rafId);
        }
        rafId = null;
        return panggung;
      },
    };
    return panggung;
  }

  const kanvasMod = {
    [HOST]: true,
    buat: buatPanggung,
    persegi: function (o) { return makeObjek2D("persegi", o); },
    kotak_bulat: function (o) { return makeObjek2D("kotak_bulat", o); },
    lingkaran: function (o) { return makeObjek2D("lingkaran", o); },
    bintang: function (o) { return makeObjek2D("bintang", o); },
    poligon: function (o) { return makeObjek2D("poligon", o); },
    garis: function (o) { return makeObjek2D("garis", o); },
    teks: function (o) { return makeObjek2D("teks", o); },
    gambar: function (o) { return makeObjek2D("gambar", o); },
    grup: function (o) { return makeObjek2D("grup", o); },
    partikel: function (o) { return makeObjek2D("partikel", o); },
  };

  ev.registerMod("kanvas", kanvasMod);
})(typeof globalThis !== "undefined" ? globalThis : window);
