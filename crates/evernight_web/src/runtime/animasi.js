(function (g) {
  if (!g.__ev) return;
  const ev = g.__ev;
  const HOST = ev.HOST;

  const kurva = {
    [HOST]: true,
    linear: function (t) { return t; },
    masuk_kuadrat: function (t) { return t * t; },
    keluar_kuadrat: function (t) { return t * (2 - t); },
    masuk_keluar_kuadrat: function (t) { return t < 0.5 ? 2 * t * t : -1 + (4 - 2 * t) * t; },
    masuk_kubik: function (t) { return t * t * t; },
    keluar_kubik: function (t) { const u = t - 1; return u * u * u + 1; },
    masuk_keluar_kubik: function (t) {
      return t < 0.5 ? 4 * t * t * t : (t - 1) * (2 * t - 2) * (2 * t - 2) + 1;
    },
    masuk_sinus: function (t) { return 1 - Math.cos((t * Math.PI) / 2); },
    keluar_sinus: function (t) { return Math.sin((t * Math.PI) / 2); },
    masuk_keluar_sinus: function (t) { return -(Math.cos(Math.PI * t) - 1) / 2; },
    elastik: function (t) {
      if (t === 0 || t === 1) return t;
      const c4 = (2 * Math.PI) / 3;
      return Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * c4) + 1;
    },
    pantul: function (t) {
      const n1 = 7.5625;
      const d1 = 2.75;
      if (t < 1 / d1) return n1 * t * t;
      if (t < 2 / d1) { const u = t - 1.5 / d1; return n1 * u * u + 0.75; }
      if (t < 2.5 / d1) { const u = t - 2.25 / d1; return n1 * u * u + 0.9375; }
      const u = t - 2.625 / d1;
      return n1 * u * u + 0.984375;
    },
  };

  function resolveEase(k) {
    if (typeof k === "function") return k;
    if (typeof k === "string" && Object.prototype.hasOwnProperty.call(kurva, k)) return kurva[k];
    return kurva.linear;
  }

  function syncDomStyleIfElement(target) {
    if (!target || !target[HOST] || !target.asli || !target.asli.style) return;
    const x = target._tx || 0;
    const y = target._ty || 0;
    const sudut = target._tsudut || 0;
    const sx = target._tsx !== undefined ? target._tsx : 1;
    const sy = target._tsy !== undefined ? target._tsy : 1;
    target.asli.style.transform =
      "translate(" + x + "px, " + y + "px) rotate(" + sudut + "deg) scale(" + sx + ", " + sy + ")";
    if (target._topasitas !== undefined) {
      target.asli.style.opacity = String(target._topasitas);
    }
  }

  function readProp(target, prop) {
    if (target && target[HOST] && target.asli) {
      if (prop === "x") return target._tx !== undefined ? target._tx : 0;
      if (prop === "y") return target._ty !== undefined ? target._ty : 0;
      if (prop === "sudut") return target._tsudut !== undefined ? target._tsudut : 0;
      if (prop === "skala_x") return target._tsx !== undefined ? target._tsx : 1;
      if (prop === "skala_y") return target._tsy !== undefined ? target._tsy : 1;
      if (prop === "opasitas") return target._topasitas !== undefined ? target._topasitas : 1;
    }
    const v = target[prop];
    return typeof v === "number" ? v : 0;
  }

  function writeProp(target, prop, val) {
    if (target && target[HOST] && target.asli) {
      if (prop === "x") target._tx = val;
      else if (prop === "y") target._ty = val;
      else if (prop === "sudut") target._tsudut = val;
      else if (prop === "skala_x") target._tsx = val;
      else if (prop === "skala_y") target._tsy = val;
      else if (prop === "opasitas") target._topasitas = val;
      else target[prop] = val;
      syncDomStyleIfElement(target);
      return;
    }
    target[prop] = val;
  }

  const activeItems = [];
  let rafId = null;
  let lastTs = null;
  let kanvasLoopDriving = false;

  function scheduleLoop() {
    if (kanvasLoopDriving || rafId !== null || typeof g.requestAnimationFrame !== "function") return;
    lastTs = null;
    const frame = function (ts) {
      rafId = null;
      if (kanvasLoopDriving) return;
      const dt = lastTs === null ? 0.016 : Math.min(0.05, Math.max(0, (ts - lastTs) / 1000));
      lastTs = ts;
      tickAll(dt);
      if (activeItems.length > 0 && !kanvasLoopDriving) {
        rafId = g.requestAnimationFrame(frame);
      }
    };
    rafId = g.requestAnimationFrame(frame);
  }

  function createTween(target, akhir, durasiDetik, opsi) {
    const o = opsi && typeof opsi === "object" ? opsi : {};
    const ease = resolveEase(o.kurva);
    const delay = typeof o.tunda === "number" ? Math.max(0, o.tunda) : 0;
    const dur = typeof durasiDetik === "number" && durasiDetik > 0 ? durasiDetik : 0.0001;
    const repeat = o.ulang === "selamanya" || o.ulang === -1
      ? Infinity
      : (typeof o.ulang === "number" ? Math.max(0, Math.trunc(o.ulang)) : 0);
    const yoyo = !!o.bolak_balik;
    const onUpdate = typeof o.saat_ubah === "function" ? o.saat_ubah : null;
    const onDone = typeof o.saat_selesai === "function" ? o.saat_selesai : null;

    const props = akhir && typeof akhir === "object" ? Object.keys(akhir) : [];
    let starts = null;
    let delayLeft = delay;
    let elapsed = 0;
    let cycle = 0;
    let paused = false;
    let stopped = false;

    const ctrl = {
      [HOST]: true,
      selesai: false,
      progres: 0,
      berhenti: function () {
        stopped = true;
        ctrl.selesai = true;
        return ctrl;
      },
      jeda: function () {
        paused = true;
        return ctrl;
      },
      lanjutkan: function () {
        paused = false;
        scheduleLoop();
        return ctrl;
      },
      langkah: function (dt) {
        if (stopped || ctrl.selesai || paused) return ctrl.selesai;
        let rem = typeof dt === "number" && dt > 0 ? dt : 0;
        if (delayLeft > 0) {
          if (rem <= delayLeft) { delayLeft -= rem; return false; }
          rem -= delayLeft;
          delayLeft = 0;
        }
        if (starts === null) {
          starts = {};
          for (let i = 0; i < props.length; i++) starts[props[i]] = readProp(target, props[i]);
        }
        elapsed += rem;
        while (elapsed >= dur) {
          if (cycle < repeat) {
            elapsed -= dur;
            cycle += 1;
          } else {
            elapsed = dur;
            break;
          }
        }
        const rawT = Math.min(1, elapsed / dur);
        const dirT = yoyo && (cycle % 2 === 1) ? 1 - rawT : rawT;
        const eT = ease(dirT);
        ctrl.progres = rawT;

        for (let i = 0; i < props.length; i++) {
          const p = props[i];
          const s = starts[p];
          const gVal = akhir[p];
          if (typeof gVal === "number") {
            writeProp(target, p, s + (gVal - s) * eT);
          }
        }
        if (onUpdate) onUpdate(ctrl.progres, target);

        if (elapsed >= dur && cycle >= repeat) {
          ctrl.selesai = true;
          if (onDone) onDone(target);
          return true;
        }
        return false;
      },
    };

    if (!o._manualOnly) {
      activeItems.push(ctrl);
      scheduleLoop();
    }
    return ctrl;
  }

  function createSpring(target, akhir, opsi) {
    const o = opsi && typeof opsi === "object" ? opsi : {};
    const stiffness = typeof o.kekakuan === "number" ? o.kekakuan : 170;
    const damping = typeof o.redaman === "number" ? o.redaman : 20;
    const mass = typeof o.massa === "number" && o.massa > 0 ? o.massa : 1;
    const threshold = typeof o.ambang === "number" ? o.ambang : 0.01;
    const onUpdate = typeof o.saat_ubah === "function" ? o.saat_ubah : null;
    const onDone = typeof o.saat_selesai === "function" ? o.saat_selesai : null;

    const props = akhir && typeof akhir === "object" ? Object.keys(akhir) : [];
    const vel = {};
    for (let i = 0; i < props.length; i++) vel[props[i]] = 0;

    let paused = false;
    let stopped = false;

    const ctrl = {
      [HOST]: true,
      selesai: false,
      berhenti: function () { stopped = true; ctrl.selesai = true; return ctrl; },
      jeda: function () { paused = true; return ctrl; },
      lanjutkan: function () { paused = false; scheduleLoop(); return ctrl; },
      langkah: function (dt) {
        if (stopped || ctrl.selesai || paused) return ctrl.selesai;
        const stepDt = Math.min(0.033, Math.max(0.0001, typeof dt === "number" ? dt : 0.016));
        let allSettled = true;
        for (let i = 0; i < props.length; i++) {
          const p = props[i];
          const goal = akhir[p];
          if (typeof goal !== "number") continue;
          const cur = readProp(target, p);
          const force = stiffness * (goal - cur) - damping * vel[p];
          const accel = force / mass;
          vel[p] += accel * stepDt;
          const next = cur + vel[p] * stepDt;
          if (Math.abs(goal - next) > threshold || Math.abs(vel[p]) > threshold) {
            allSettled = false;
            writeProp(target, p, next);
          } else {
            vel[p] = 0;
            writeProp(target, p, goal);
          }
        }
        if (onUpdate) onUpdate(ctrl.selesai ? 1 : 0, target);
        if (allSettled) {
          ctrl.selesai = true;
          if (onDone) onDone(target);
          return true;
        }
        return false;
      },
    };

    if (!o._manualOnly) {
      activeItems.push(ctrl);
      scheduleLoop();
    }
    return ctrl;
  }

  function createUrutan() {
    const items = [];
    const raw = Array.prototype.slice.call(arguments);
    for (let i = 0; i < raw.length; i++) {
      if (Array.isArray(raw[i])) items.push.apply(items, raw[i]);
      else items.push(raw[i]);
    }
    // Hapus item yang terlanjur aktif sendiri bila pengguna mengkonstruksi via `animasi.tween(...)` langsung
    for (let i = 0; i < items.length; i++) {
      const idx = activeItems.indexOf(items[i]);
      if (idx !== -1) activeItems.splice(idx, 1);
    }
    let curIdx = 0;
    let curAnim = null;
    let paused = false;
    let stopped = false;

    const ctrl = {
      [HOST]: true,
      selesai: false,
      berhenti: function () {
        stopped = true;
        ctrl.selesai = true;
        if (curAnim && typeof curAnim.berhenti === "function") curAnim.berhenti();
        return ctrl;
      },
      jeda: function () { paused = true; return ctrl; },
      lanjutkan: function () { paused = false; scheduleLoop(); return ctrl; },
      langkah: function (dt) {
        if (stopped || ctrl.selesai || paused) return ctrl.selesai;
        while (curIdx < items.length) {
          if (!curAnim) {
            const entry = items[curIdx];
            curAnim = typeof entry === "function" ? entry() : entry;
            const aIdx = activeItems.indexOf(curAnim);
            if (aIdx !== -1) activeItems.splice(aIdx, 1);
          }
          if (!curAnim || typeof curAnim.langkah !== "function") {
            curIdx += 1;
            curAnim = null;
            continue;
          }
          const done = curAnim.langkah(dt);
          if (done) {
            curIdx += 1;
            curAnim = null;
            dt = 0;
          } else {
            return false;
          }
        }
        ctrl.selesai = true;
        return true;
      },
    };
    activeItems.push(ctrl);
    scheduleLoop();
    return ctrl;
  }

  function createParalel() {
    const items = [];
    const raw = Array.prototype.slice.call(arguments);
    for (let i = 0; i < raw.length; i++) {
      if (Array.isArray(raw[i])) items.push.apply(items, raw[i]);
      else items.push(raw[i]);
    }
    for (let i = 0; i < items.length; i++) {
      const idx = activeItems.indexOf(items[i]);
      if (idx !== -1) activeItems.splice(idx, 1);
    }
    const resolved = items.map(function (it) {
      const anim = typeof it === "function" ? it() : it;
      const idx = activeItems.indexOf(anim);
      if (idx !== -1) activeItems.splice(idx, 1);
      return anim;
    });
    let paused = false;
    let stopped = false;

    const ctrl = {
      [HOST]: true,
      selesai: false,
      berhenti: function () {
        stopped = true;
        ctrl.selesai = true;
        for (let i = 0; i < resolved.length; i++) {
          if (resolved[i] && typeof resolved[i].berhenti === "function") resolved[i].berhenti();
        }
        return ctrl;
      },
      jeda: function () { paused = true; return ctrl; },
      lanjutkan: function () { paused = false; scheduleLoop(); return ctrl; },
      langkah: function (dt) {
        if (stopped || ctrl.selesai || paused) return ctrl.selesai;
        let allDone = true;
        for (let i = 0; i < resolved.length; i++) {
          const anim = resolved[i];
          if (anim && !anim.selesai && typeof anim.langkah === "function") {
            if (!anim.langkah(dt)) allDone = false;
          }
        }
        if (allDone) ctrl.selesai = true;
        return ctrl.selesai;
      },
    };
    activeItems.push(ctrl);
    scheduleLoop();
    return ctrl;
  }

  function tickAll(dt) {
    for (let i = activeItems.length - 1; i >= 0; i--) {
      const item = activeItems[i];
      if (!item || item.selesai || item.langkah(dt)) {
        activeItems.splice(i, 1);
      }
    }
  }

  const animasiMod = {
    [HOST]: true,
    kurva: kurva,
    tween: createTween,
    pegas: createSpring,
    urutan: createUrutan,
    paralel: createParalel,
    langkah_semua: function (dt) {
      tickAll(typeof dt === "number" ? dt : 0.016);
      return activeItems.length;
    },
    aktif: function () { return activeItems.length; },
  };

  ev.animasiTick = tickAll;
  ev.setKanvasDriving = function (flag) { kanvasLoopDriving = !!flag; };
  ev.registerMod("animasi", animasiMod);
})(typeof globalThis !== "undefined" ? globalThis : window);
