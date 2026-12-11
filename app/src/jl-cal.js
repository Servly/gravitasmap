"use strict";
// GRAVITAS Detailed Logbook (the Journal library), part 2: the shelves, one canvas drawn on demand.
// No endless loop: a frame is asked for (kick) only while something moves (a layout change, a fade, the growth at the start, a question finding hits).
// Thousands of cells are drawn in about 50 batched fills (colour x strength), never one call per cell.
// Calendar: Library (years x day of year) -> Year (months x days) -> Month (weeks x weekdays). Volumes: every Journal file as one spine on year shelves.
(function () {
  var D = window.JLD, U = D.U, T = D.T, C = window.JLCAL = {}, REDUCED = matchMedia("(prefers-reduced-motion: reduce)").matches;
  var cv, ctx, scr, spacer, rib, rctx, W = 0, VH = 0, DPR = 1, PAL = [], FS = [], TXT = "#9d8cc0", FNT = '12px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif', FNTB = '600 12px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif';
  var S = { mode: "cal", lens: "all", ver: -1, sel: null, hover: null, lay: null, prev: null, vol: null }, Tm = { morph: 0, lens: 0, grow: 0, q: 0 }, qFrom = 0, qTo = 0, Q = null;
  var VD = null, DY = null, iF = null, iT = null, fF = null, fT = null, raf = 0, until = 0, cbs = {}, samples = [], dirty = false;
  C.stats = { draws: 0, avg: 0, max: 0, recolor: 0 };

  function clamp(x, a, b) { return x < a ? a : x > b ? b : x; }
  function ease(p) { return 1 - Math.pow(1 - p, 3); }
  function pr(t0, dur, now) { if (!t0) return 1; var p = (now - t0) / dur; return REDUCED || p >= 1 ? 1 : p < 0 ? 0 : p; }
  function hexRgb(c) { var m = /^#?([0-9a-f]{6})$/i.exec(c); if (m) { var v = parseInt(m[1], 16); return [v >> 16, v >> 8 & 255, v & 255]; } var n = /(\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(c); return n ? [+n[1], +n[2], +n[3]] : [106, 232, 255]; }

  /* ---------- the days: one pass over the directory ---------- */
  function buildDays() {
    var n = D.n, i, nd = 0, pk = -1, of = new Int32Array(n);
    for (i = 0; i < n; i++) { var key = D.yr[i] * 400 + D.doy[i]; if (key !== pk) { nd++; pk = key; } of[i] = nd - 1; }
    var nY = D.yMax - D.yMin + 1, A = { n: nd, of: of, nY: nY, first: new Int32Array(nd), count: new Uint16Array(nd), lines: new Uint32Array(nd), sz: new Float64Array(nd), play: new Uint8Array(nd),
      y: new Uint16Array(nd), mo: new Uint8Array(nd), dom: new Uint8Array(nd), wd: new Uint8Array(nd), doy: new Uint16Array(nd),
      yStart: new Int32Array(nY + 1), atDoy: new Int32Array(nY * 366).fill(-1), atMD: new Int32Array(nY * 372).fill(-1) };
    var ps = new Float64Array(nd * 8), d;
    for (i = 0; i < n; i++) {
      d = of[i];
      if (!A.count[d]) { A.first[d] = i; A.y[d] = D.yr[i]; A.mo[d] = D.mo[i]; A.dom[d] = D.dom[i]; A.wd[d] = D.wd[i]; A.doy[d] = D.doy[i]; }
      A.count[d]++; A.lines[d] += D.lines[i]; A.sz[d] += D.sz[i]; ps[d * 8 + D.prof[i]] += D.lines[i];
    }
    for (d = 0; d < nd; d++) {
      var b = 0, bv = -1, p; for (p = 0; p < 8; p++) if (ps[d * 8 + p] > bv) { bv = ps[d * 8 + p]; b = p; } A.play[d] = b;
      var yi = A.y[d] - D.yMin; A.atDoy[yi * 366 + A.doy[d]] = d; A.atMD[yi * 372 + A.mo[d] * 31 + A.dom[d] - 1] = d; A.yStart[yi + 1] = d + 1;
    }
    for (i = 1; i <= nY; i++) if (A.yStart[i] < A.yStart[i - 1]) A.yStart[i] = A.yStart[i - 1];
    return A;
  }

  /* ---------- the lens: how strong a day or a file is, for the question "how much of THIS kind" ---------- */
  function lensVals(id) {
    var L = D.LENS.filter(function (x) { return x.id === id; })[0] || D.LENS[0], n = D.n, i, k, fv = new Float32Array(n), dv = new Float32Array(DY.n), fl = L.kinds ? D.kindsOf(L.kinds) : null;
    for (i = 0; i < n; i++) { var v = 0; if (!fl) v = D.lines[i]; else for (k = D.kOff[i]; k < D.kOff[i + 1]; k++) if (fl[D.kK[k]]) v += D.kC[k]; fv[i] = v; dv[DY.of[i]] += v; }
    // strength = square root of the share of a typical big day (the 95th percentile), so quiet and busy days both show
    function p95(a) { if (!a.length) return 1; var c = Float32Array.from(a).sort(); return Math.max(1, c[Math.min(c.length - 1, Math.floor(c.length * 0.95))]); }
    var lf = p95(fv), ld = p95(dv); for (i = 0; i < n; i++) fv[i] = Math.min(1, Math.sqrt(fv[i] / lf)); for (i = 0; i < DY.n; i++) dv[i] = Math.min(1, Math.sqrt(dv[i] / ld));
    return { f: fv, d: dv };
  }
  function curI(now) { var p = ease(pr(Tm.lens, 380, now)); return p; }

  /* ---------- layouts ---------- */
  function lib(w) {
    var nY = DY.nY, gut = 48, top = 26, rowH = clamp(Math.floor(320 / nY), 30, 84), cw = (w - gut - 8) / 366, o = { k: "lib", fill: 0, d0: 0, d1: DY.n, h: top + nY * rowH + 8 };
    o.has = function () { return true; };
    o.rect = function (d, r) { r.x = gut + DY.doy[d] * cw; r.y = top + (DY.y[d] - D.yMin) * rowH; r.w = Math.max(0.9, cw - 0.35); r.h = rowH - 9; };
    o.hit = function (x, y) {
      var yi = Math.floor((y - top) / rowH); if (yi < 0 || yi >= nY) return null; if (x < gut) return { lab: "year", v: D.yMin + yi };
      var c = Math.floor((x - gut) / cw); if (c < 0 || c > 365) return null; var d = DY.atDoy[yi * 366 + c]; return d >= 0 ? { d: d } : { empty: true, y: D.yMin + yi, c: c };
    };
    o.back = function (c, a) {
      c.globalAlpha = a; c.font = FNT; c.textBaseline = "middle"; c.fillStyle = TXT; c.textAlign = "right"; c.strokeStyle = "rgba(190,120,255,.16)"; c.lineWidth = 1; c.beginPath();
      for (var yi = 0; yi < nY; yi++) { var y = top + yi * rowH; c.fillText(String(D.yMin + yi), gut - 8, y + rowH / 2 - 4); c.moveTo(gut, y + rowH - 6.5); c.lineTo(w - 8, y + rowH - 6.5); }
      c.stroke(); c.textAlign = "left"; var cum = 0, ml = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
      for (var m = 0; m < 12; m++) { c.fillText(U.mon[m], gut + cum * cw + 2, 12); c.fillStyle = "rgba(190,120,255,.12)"; c.fillRect(gut + cum * cw, 22, 1, nY * rowH + 2); c.fillStyle = TXT; cum += ml[m]; }
      c.globalAlpha = 1;
    };
    o.front = function () { };
    return o;
  }
  function year(w, Y) {
    var gut = 62, top = 26, rowH = 36, cw = (w - gut - 8) / 31, yi = Y - D.yMin, o = { k: "year", Y: Y, fill: 0, d0: DY.yStart[yi], d1: DY.yStart[yi + 1], h: top + 12 * rowH + 8 };
    o.has = function (d) { return DY.y[d] === Y; };
    o.rect = function (d, r) { r.x = gut + (DY.dom[d] - 1) * cw; r.y = top + DY.mo[d] * rowH; r.w = Math.max(1, cw - 2.4); r.h = rowH - 8; };
    o.hit = function (x, y) {
      var mo = Math.floor((y - top) / rowH); if (mo < 0 || mo > 11) return null; if (x < gut) return { lab: "month", v: mo };
      var c = Math.floor((x - gut) / cw); if (c < 0 || c > 30) return null; var d = DY.atMD[yi * 372 + mo * 31 + c]; return d >= 0 ? { d: d } : { empty: true };
    };
    o.back = function (c, a) {
      c.globalAlpha = a; c.font = FNT; c.textBaseline = "middle"; c.fillStyle = TXT; c.textAlign = "right"; c.strokeStyle = "rgba(190,120,255,.16)"; c.lineWidth = 1; c.beginPath();
      for (var m = 0; m < 12; m++) { var y = top + m * rowH; c.fillText(U.mon[m], gut - 10, y + rowH / 2 - 4); c.moveTo(gut, y + rowH - 6.5); c.lineTo(w - 8, y + rowH - 6.5); }
      c.stroke(); c.textAlign = "left"; [1, 5, 10, 15, 20, 25, 30].forEach(function (dd) { c.fillText(String(dd), gut + (dd - 1) * cw + 1, 12); });
      c.globalAlpha = 1;
    };
    o.front = function () { };
    return o;
  }
  function month(w, Y, M) {
    var gut = 56, top = 30, rowH = 86, cw = (w - gut - 8) / 7, yi = Y - D.yMin, off = (new Date(Date.UTC(Y, M, 1)).getUTCDay() + 6) % 7, dim = new Date(Date.UTC(Y, M + 1, 0)).getUTCDate(), weeks = Math.ceil((off + dim) / 7);
    var o = { k: "month", Y: Y, M: M, fill: 1, d0: DY.yStart[yi], d1: DY.yStart[yi + 1], h: top + weeks * rowH + 6, weeks: weeks, off: off, dim: dim };
    o.has = function (d) { return DY.y[d] === Y && DY.mo[d] === M; };
    o.cell = function (dom, r) { var i = dom - 1 + off; r.x = gut + (i % 7) * cw + 2; r.y = top + Math.floor(i / 7) * rowH + 2; r.w = cw - 4; r.h = rowH - 4; };
    o.rect = function (d, r) { o.cell(DY.dom[d], r); };
    o.hit = function (x, y) {
      var row = Math.floor((y - top) / rowH); if (row < 0 || row >= weeks) return null;
      if (x < gut) return { lab: "week", v: row, days: weekDays(Y, M, row, off, dim) };
      var col = Math.floor((x - gut) / cw), dom = row * 7 + col - off + 1; if (col < 0 || col > 6 || dom < 1 || dom > dim) return null; var d = DY.atMD[yi * 372 + M * 31 + dom - 1]; return d >= 0 ? { d: d, dom: dom } : { empty: true, dom: dom };
    };
    var wr = {};
    o.back = function (c, a) {
      c.globalAlpha = a; c.font = FNT; c.textBaseline = "middle"; c.fillStyle = TXT; c.textAlign = "center";
      for (var q = 0; q < 7; q++) c.fillText(U.wdn[q], gut + q * cw + cw / 2, 14);
      c.textAlign = "right"; for (var r = 0; r < weeks; r++) c.fillText(T("jl.wk") + " " + isoWeek(Y, M, r * 7 - off + 1), gut - 8, top + r * rowH + rowH / 2);
      c.strokeStyle = "rgba(190,120,255,.16)"; c.lineWidth = 1; c.beginPath();
      for (var dd = 1; dd <= dim; dd++) { o.cell(dd, wr); c.rect(wr.x + .5, wr.y + .5, wr.w - 1, wr.h - 1); }
      c.stroke(); c.globalAlpha = 1;
    };
    o.front = function (c, a, I) {
      c.globalAlpha = a; c.textBaseline = "top"; c.textAlign = "left";
      for (var dd = 1; dd <= dim; dd++) {
        o.cell(dd, wr); var d = DY.atMD[yi * 372 + M * 31 + dd - 1];
        c.font = FNTB; c.fillStyle = d >= 0 ? "#fff" : TXT; c.fillText(String(dd), wr.x + 7, wr.y + 6);
        if (d < 0) continue;
        c.font = FNT; c.fillStyle = TXT; c.textAlign = "right"; c.fillText(T(DY.count[d] === 1 ? "jl.cell.vol" : "jl.cell.vols", { n: DY.count[d] }), wr.x + wr.w - 7, wr.y + 7); c.textAlign = "left";
        var f0 = DY.first[d], cn = Math.min(DY.count[d], 7), mxl = 1, q;
        for (q = 0; q < DY.count[d]; q++) if (D.lines[f0 + q] > mxl) mxl = D.lines[f0 + q];
        for (q = 0; q < cn; q++) { var ww = (wr.w - 16) * (0.15 + 0.85 * Math.log1p(D.lines[f0 + q]) / Math.log1p(mxl)); c.fillStyle = PAL[D.prof[f0 + q]]; c.globalAlpha = a * 0.9; c.fillRect(wr.x + 8, wr.y + 28 + q * 8, ww, 5); }
        if (DY.count[d] > cn) { c.globalAlpha = a; c.fillStyle = TXT; c.fillText("+" + (DY.count[d] - cn), wr.x + 8, wr.y + 28 + cn * 8 - 2); }
        c.globalAlpha = a;
      }
      c.globalAlpha = 1;
    };
    return o;
  }
  function weekDays(Y, M, row, off, dim) { var out = [], yi = Y - D.yMin; for (var q = 0; q < 7; q++) { var dom = row * 7 + q - off + 1; if (dom >= 1 && dom <= dim) { var d = DY.atMD[yi * 372 + M * 31 + dom - 1]; if (d >= 0) out.push(d); } } return out; }
  function isoWeek(Y, M, dom) { var d = new Date(Date.UTC(Y, M, Math.max(1, dom))), day = (d.getUTCDay() + 6) % 7; d.setUTCDate(d.getUTCDate() - day + 3); var fy = new Date(Date.UTC(d.getUTCFullYear(), 0, 4)); return 1 + Math.round(((d - fy) / 86400000 - 3 + ((fy.getUTCDay() + 6) % 7)) / 7); }
  function vols(w) {
    var n = D.n, gut = 60, sw = n <= 500 ? 10 : n <= 2000 ? 6 : 4, gap = sw >= 6 ? 2 : 1, per = Math.max(1, Math.floor((w - gut - 8) / (sw + gap))), SH = 64, top = 6, i;
    var shelf = new Uint16Array(n), slot = new Uint16Array(n), start = [], yr = [], ns = 0, cnt = 0, py = -1;
    for (i = 0; i < n; i++) { if (D.yr[i] !== py || cnt >= per) { start.push(i); yr.push(D.yr[i] !== py ? D.yr[i] : 0); ns++; cnt = 0; py = D.yr[i]; } shelf[i] = ns - 1; slot[i] = cnt++; }
    start.push(n);
    var o = { k: "vol", sw: sw, gap: gap, gut: gut, SH: SH, top: top, shelf: shelf, slot: slot, start: start, yr: yr, ns: ns, h: top + ns * SH + 8 };
    o.x = function (i) { return gut + slot[i] * (sw + gap); };
    o.hit = function (x, y) {
      var s = Math.floor((y - top) / SH); if (s < 0 || s >= ns) return null; if (x < gut) return null;
      var c = Math.floor((x - gut) / (sw + gap)), i = start[s] + c; return i < start[s + 1] && c >= 0 ? { f: i } : null;
    };
    return o;
  }

  /* ---------- sizing ---------- */
  function size() {
    var w = Math.max(320, scr.clientWidth), lay = S.lay; DPR = Math.min(2, window.devicePixelRatio || 1);
    var h = lay ? lay.h : 300, vh = Math.min(h, 560);
    if (w !== W || vh !== VH || cv.width !== Math.round(w * DPR)) { W = w; VH = vh; cv.width = Math.round(w * DPR); cv.height = Math.round(vh * DPR); cv.style.height = vh + "px"; }
    spacer.style.height = Math.max(0, h - vh) + "px";
  }
  function relayout() {
    if (!DY) return; var w = Math.max(320, scr.clientWidth);
    S.lay = S.mode === "vol" ? (S.vol = vols(w)) : S.levelSpec.k === "lib" ? lib(w) : S.levelSpec.k === "year" ? year(w, S.levelSpec.Y) : month(w, S.levelSpec.Y, S.levelSpec.M);
    S.prev = null; size(); kick(0);
  }

  /* ---------- the loop that exists only while something moves ---------- */
  function kick(ms) {
    if (REDUCED) ms = 0; var now = performance.now(); until = Math.max(until, now + ms);
    if (!raf && !document.hidden) raf = requestAnimationFrame(tick);
  }
  function tick(now) { raf = 0; draw(now); if (now < until) raf = requestAnimationFrame(tick); }
  document.addEventListener("visibilitychange", function () { if (!document.hidden) kick(0); });
  C.kick = kick;

  /* ---------- drawing ---------- */
  var BK = [], HALO = [], I0 = 0;
  for (I0 = 0; I0 < 48; I0++) BK.push([]);
  function colours() {
    PAL = U.pal(); FS = PAL.map(function (c) { var rgb = hexRgb(c); var a = []; for (var l = 0; l < 6; l++) a.push("rgba(" + rgb[0] + "," + rgb[1] + "," + rgb[2] + "," + ((l + 1) / 6 * 0.96).toFixed(3) + ")"); return a; });
    var cs = getComputedStyle(document.documentElement); TXT = (cs.getPropertyValue("--dim") || "#9d8cc0").trim();
  }
  function flush() {
    for (var b = 0; b < 48; b++) { var a = BK[b]; if (!a.length) continue; ctx.fillStyle = FS[(b / 6) | 0][b % 6]; ctx.beginPath(); for (var j = 0; j < a.length; j += 4) ctx.rect(a[j], a[j + 1], a[j + 2], a[j + 3]); ctx.fill(); a.length = 0; }
  }
  function flushHalo() { if (!HALO.length) return; ctx.fillStyle = "rgba(106,232,255,.30)"; ctx.beginPath(); for (var j = 0; j < HALO.length; j += 4) ctx.rect(HALO[j], HALO[j + 1], HALO[j + 2], HALO[j + 3]); ctx.fill(); HALO.length = 0; }
  // how strongly a day or file shows: the version scope and the question dim what does not belong
  function dimDay(d, qf) {
    var f = 1; if (S.ver >= 0 && !VD[d]) f = 0.12;
    if (Q && Q.active) { var g = Q.hitsDay[d] ? 1 : Q.pendDay[d] ? 0.58 : 0.1; f *= 1 - qf * (1 - g); }
    return f;
  }
  function dimFile(i, qf) {
    var f = 1; if (S.ver >= 0 && D.ver[i] !== S.ver) f = 0.12;
    if (Q && Q.active) { var g = Q.hitsFile[i] ? 1 : Q.pendFile[i] ? 0.58 : 0.1; f *= 1 - qf * (1 - g); }
    return f;
  }
  var ra = { x: 0, y: 0, w: 0, h: 0 }, rb = { x: 0, y: 0, w: 0, h: 0 };
  function draw(now) {
    if (!DY || !S.lay) return; var t0 = performance.now();
    ctx.setTransform(DPR, 0, 0, DPR, 0, 0); ctx.clearRect(0, 0, W, VH);
    var qf = qFrom + (qTo - qFrom) * ease(pr(Tm.q, 260, now)); if (S.mode === "vol") drawVol(now, qf); else drawCal(now, qf);
    var dt = performance.now() - t0; samples.push(dt); if (samples.length > 40) samples.shift();
    var st = C.stats, sum = 0, mx = 0; samples.forEach(function (x) { sum += x; if (x > mx) mx = x; }); st.draws++; st.avg = sum / samples.length; st.max = mx;
    if (dirty) { dirty = false; st.recolor = performance.now() - st.t0; }
    if (cbs.onFrame) cbs.onFrame();
  }
  function drawCal(now, qf) {
    var B = S.lay, A = S.prev, m = A ? ease(pr(Tm.morph, 480, now)) : 1, G = ease(pr(Tm.grow, 950, now)), lp = ease(pr(Tm.lens, 380, now)), d, I, a, lv, p;
    if (m >= 1) { A = null; S.prev = null; }
    if (A) A.back(ctx, 1 - m); B.back(ctx, A ? m : 1);
    var d0 = B.d0, d1 = B.d1; if (A) { d0 = Math.min(d0, A.d0); d1 = Math.max(d1, A.d1); }
    var hitOn = Q && Q.active, haloAlpha = 1;
    for (d = d0; d < d1; d++) {
      var inB = B.has(d), inA = A && A.has(d), x, y, w, h, af = 1, fr;
      if (!inA && !inB) continue;
      I = iF[d] + (iT[d] - iF[d]) * lp;
      if (inB) B.rect(d, rb); if (inA) A.rect(d, ra);
      if (inA && inB) { x = ra.x + (rb.x - ra.x) * m; y = ra.y + (rb.y - ra.y) * m; w = ra.w + (rb.w - ra.w) * m; h = ra.h + (rb.h - ra.h) * m; }
      else if (inB) { x = rb.x; y = rb.y; w = rb.w; h = rb.h; af = m; } else { x = ra.x; y = ra.y; w = ra.w; h = ra.h; af = 1 - m; }
      var fb = B.fill ? 1 : (0.22 + 0.78 * I), fa = A ? (A.fill ? 1 : (0.22 + 0.78 * I)) : fb;
      fr = inA && inB ? fa + (fb - fa) * m : inB ? fb : fa;
      if (G < 1) { var g = clamp(G * 1.8 - (x / W) * 0.8, 0, 1); if ((inB ? B.fill : A.fill)) af *= g; else fr *= g; }
      a = (0.16 + 0.84 * I) * dimDay(d, qf) * af; if ((inB ? B.fill : A.fill)) a *= 0.62;
      if (a < 0.02) continue; lv = Math.min(5, (a * 6) | 0); p = DY.play[d];
      var hh = h * fr; BK[p * 6 + lv].push(x, y + h - hh, w, hh);
      if (hitOn && Q.hitsDay[d] && af > 0.5) HALO.push(x - 1.5, y - 1.5, w + 3, h + 3);
    }
    flushHalo(); flush();
    if (!A) B.front(ctx, 1, I);
    else if (m > 0.8) B.front(ctx, (m - 0.8) / 0.2, I);
    // selection and hover outlines
    if (!A) {
      ctx.lineWidth = 1.6; ctx.strokeStyle = "#ff6ad5"; var sel = S.sel; if (sel && sel.days) sel.days.forEach(function (sd) { if (B.has(sd)) { B.rect(sd, rb); ctx.strokeRect(rb.x - 1, rb.y - 1, rb.w + 2, rb.h + 2); } });
      var hv = S.hover; if (hv && hv.d != null && B.has(hv.d)) { B.rect(hv.d, rb); ctx.strokeStyle = "#fff"; ctx.lineWidth = 1.4; ctx.strokeRect(rb.x - 1.5, rb.y - 1.5, rb.w + 3, rb.h + 3); }
    }
  }
  function drawVol(now, qf) {
    var L = S.lay, G = ease(pr(Tm.grow, 1100, now)), lp = ease(pr(Tm.lens, 380, now)), top = scr.scrollTop, s0 = Math.max(0, Math.floor((top - L.top) / L.SH)), s1 = Math.min(L.ns, Math.ceil((top + VH - L.top) / L.SH) + 1), s, i, hitOn = Q && Q.active;
    ctx.translate(0, -top); ctx.font = FNT; ctx.textBaseline = "middle"; ctx.textAlign = "right"; ctx.fillStyle = TXT;
    ctx.strokeStyle = "rgba(190,120,255,.18)"; ctx.lineWidth = 1; ctx.beginPath();
    for (s = s0; s < s1; s++) { var sy = L.top + s * L.SH; ctx.moveTo(L.gut - 2, sy + L.SH - 5.5); ctx.lineTo(W - 8, sy + L.SH - 5.5); if (L.yr[s]) ctx.fillText(String(L.yr[s]), L.gut - 10, sy + L.SH - 18); }
    ctx.stroke();
    var lastV = -1;
    for (s = s0; s < s1; s++) {
      var y0 = L.top + s * L.SH, a0 = L.start[s], a1 = L.start[s + 1];
      for (i = a0; i < a1; i++) {
        var I = fF[i] + (fT[i] - fF[i]) * lp, g = clamp(G * 2.2 - (s / L.ns) * 1.2 - (i - a0) / (a1 - a0 + 1) * 0.3, 0, 1), hh = (L.SH - 14) * (0.2 + 0.8 * I) * g, a = (0.2 + 0.8 * I) * dimFile(i, qf);
        if (a < 0.02) continue; var lv = Math.min(5, (a * 6) | 0), x = L.x(i);
        BK[D.prof[i] * 6 + lv].push(x, y0 + L.SH - 7 - hh, L.sw, hh);
        if (hitOn && Q.hitsFile[i]) HALO.push(x - 1.5, y0 + L.SH - 9 - hh, L.sw + 3, hh + 3);
      }
    }
    flushHalo(); flush();
    // a notch where a new game version starts
    ctx.fillStyle = "#ffcc66"; for (s = s0; s < s1; s++) for (i = L.start[s]; i < L.start[s + 1]; i++) if (i === 0 || D.ver[i] !== D.ver[i - 1]) ctx.fillRect(L.x(i) - 1, L.top + s * L.SH + 2, 2, 8);
    var hv = S.hover; if (hv && hv.f != null) { var hs = L.shelf[hv.f]; if (hs >= s0 && hs < s1) { ctx.strokeStyle = "#fff"; ctx.lineWidth = 1.5; ctx.strokeRect(L.x(hv.f) - 1.5, L.top + hs * L.SH + 3, L.sw + 3, L.SH - 10); } }
    var sl = S.sel; if (sl && sl.f != null) { var ss = L.shelf[sl.f]; if (ss >= s0 && ss < s1) { ctx.strokeStyle = "#ff6ad5"; ctx.lineWidth = 1.8; ctx.strokeRect(L.x(sl.f) - 1.5, L.top + ss * L.SH + 3, L.sw + 3, L.SH - 10); } }
    ctx.translate(0, top);
  }

  /* ---------- the version ribbon ---------- */
  var RS = null, hoverV = -1;
  // the game versions along the time line: a run is files in a row with the same version (the same version can come back later)
  function ribData() {
    var segs = [], i;
    for (i = 0; i < D.n; i++) {
      var s = segs[segs.length - 1];
      if (s && s.v === D.ver[i]) { s.b = i; s.files++; s.lines += D.lines[i]; } else segs.push({ v: D.ver[i], a: i, b: i, files: 1, lines: D.lines[i] });
    }
    var tA = D.n ? D.t0[0] : 0, tB = D.n ? D.t0[D.n - 1] + D.dur[D.n - 1] * 60 : 1;
    segs.forEach(function (s, q) { s.t0 = D.t0[s.a]; s.t1 = q + 1 < segs.length ? D.t0[segs[q + 1].a] : tB; });
    RS = { segs: segs, tA: tA, tB: tB };
  }
  function drawRib() {
    if (!RS || !rib) return; var w = rib.clientWidth, dpr = Math.min(2, window.devicePixelRatio || 1), h = 46; if (!w) return;
    if (rib.width !== Math.round(w * dpr)) { rib.width = Math.round(w * dpr); rib.height = Math.round(h * dpr); }
    var c = rctx; c.setTransform(dpr, 0, 0, dpr, 0, 0); c.clearRect(0, 0, w, h); c.font = FNTB; c.textBaseline = "middle";
    var span = RS.tB - RS.tA || 1, last = RS.segs.length - 1;
    RS.segs.forEach(function (s, q) {
      var x0 = 2 + (s.t0 - RS.tA) / span * (w - 4), x1 = 2 + (s.t1 - RS.tA) / span * (w - 4), ww = Math.max(3, x1 - x0 - 2), on = S.ver === s.v, dim = S.ver >= 0 && !on;
      var rgb = s.v === 0 ? [167, 123, 255] : q === last ? [255, 106, 213] : [106, 232, 255];
      c.globalAlpha = dim ? 0.3 : 1; c.fillStyle = "rgba(" + rgb + "," + (on || hoverV === s.v ? .42 : .2) + ")"; c.strokeStyle = "rgba(" + rgb + "," + (on ? 1 : .6) + ")"; c.lineWidth = on ? 2 : 1;
      c.beginPath(); c.roundRect(x0, 4, ww, 38, 8); c.fill(); c.stroke();
      var lab = D.verName(s.v), tw = c.measureText(lab).width; c.fillStyle = "#fff";
      if (tw + 10 < ww) { c.textAlign = "left"; c.fillText(lab, x0 + 8, 17); c.fillStyle = TXT; c.font = FNT; var ft = T("jl.rib.files", { n: U.n(s.files) }); if (c.measureText(ft).width + 10 < ww) c.fillText(ft, x0 + 8, 33); c.font = FNTB; }
      s.x0 = x0; s.x1 = x0 + ww; c.globalAlpha = 1;
    });
  }
  function ribHit(x) { if (!RS) return -1; for (var i = 0; i < RS.segs.length; i++) if (x >= RS.segs[i].x0 && x <= RS.segs[i].x1) return RS.segs[i].v; return -1; }
  // everything a version covers (all its runs): files, lines, the first and the last file
  C.ribInfo = function (v) { if (!RS) return null; var o = { files: 0, lines: 0, a: -1, b: -1 }; RS.segs.forEach(function (s) { if (s.v !== v) return; o.files += s.files; o.lines += s.lines; if (o.a < 0) o.a = s.a; o.b = s.b; }); return o.files ? o : null; };

  /* ---------- the public side ---------- */
  C.init = function (o) {
    cv = o.canvas; scr = o.scroll; spacer = o.spacer; rib = o.rib; cbs = o.on || {}; ctx = cv.getContext("2d"); rctx = rib.getContext("2d");
    var rt = 0; new ResizeObserver(function () { if (!scr.clientWidth) return; clearTimeout(rt); rt = setTimeout(function () { if (scr.clientWidth) { relayout(); drawRib(); } }, 60); }).observe(scr);   // (a page that is not shown reports 0 wide: nothing is drawn for it)
    scr.addEventListener("scroll", function () { if (S.mode === "vol" || (S.lay && S.lay.h > 560)) kick(0); });
    function pt(e) { var r = cv.getBoundingClientRect(); return { x: e.clientX - r.left, y: e.clientY - r.top + (S.mode === "vol" ? scr.scrollTop : 0) }; }
    cv.addEventListener("pointermove", function (e) {
      if (!S.lay || S.prev) return; var p = pt(e), h = S.lay.hit(p.x, p.y), same = S.hover && h && S.hover.d === h.d && S.hover.f === h.f && S.hover.v === h.v && S.hover.lab === h.lab;
      if (!same) { S.hover = h && (h.d != null || h.f != null || h.lab) ? h : null; cv.style.cursor = S.hover ? "pointer" : "default"; kick(0); }
      if (cbs.onHover) cbs.onHover(S.hover, e.clientX, e.clientY);
    });
    cv.addEventListener("pointerleave", function () { if (S.hover) { S.hover = null; kick(0); } if (cbs.onHover) cbs.onHover(null); });
    cv.addEventListener("click", function (e) { if (S.hover && cbs.onPick) cbs.onPick(S.hover, e); });
    cv.addEventListener("wheel", function (e) { if (!e.ctrlKey || S.mode !== "cal") return; e.preventDefault(); if (cbs.onZoom) cbs.onZoom(e.deltaY < 0 ? 1 : -1, S.hover); }, { passive: false });
    rib.addEventListener("pointermove", function (e) { var r = rib.getBoundingClientRect(), v = ribHit(e.clientX - r.left); if (v !== hoverV) { hoverV = v; drawRib(); } if (cbs.onRib) cbs.onRib(v, e.clientX, e.clientY); });
    rib.addEventListener("pointerleave", function () { hoverV = -1; drawRib(); if (cbs.onRib) cbs.onRib(-1); });
    rib.addEventListener("click", function (e) { var r = rib.getBoundingClientRect(), v = ribHit(e.clientX - r.left); if (v >= 0 && cbs.onVer) cbs.onVer(v); });
    colours();
    addEventListener("gv-theme", function () { colours(); drawRib(); kick(0); });   // (a new theme: the palette is read again)
  };
  // a new directory. soft: the same library grew or changed (no growth animation, the lens and the version scope stay)
  C.setData = function (level, soft) {
    colours(); DY = buildDays(); C.DY = DY; S.hover = null; S.sel = null; samples.length = 0;
    if (!soft) { S.ver = -1; S.lens = "all"; Q = null; qFrom = qTo = 0; }
    var v = lensVals(S.lens); iF = iT = v.d; fF = fT = v.f; S.levelSpec = level; Tm.grow = soft ? 0 : performance.now(); Tm.lens = 0; Tm.morph = 0;
    VD = new Uint8Array(DY.n); if (S.ver >= 0) maskVer();
    ribData(); relayout(); drawRib(); kick(soft ? 0 : 1200);
  };
  C.setMode = function (m) { if (m === S.mode) return; S.mode = m; S.hover = null; S.sel = null; scr.scrollTop = 0; Tm.grow = performance.now(); relayout(); kick(1200); };
  C.goto = function (spec) {
    var old = S.lay; S.levelSpec = spec; var w = Math.max(320, scr.clientWidth);
    S.lay = spec.k === "lib" ? lib(w) : spec.k === "year" ? year(w, spec.Y) : month(w, spec.Y, spec.M);
    S.prev = old && old.k !== "vol" ? old : null; Tm.morph = performance.now(); S.hover = null; scr.scrollTop = 0; size(); kick(520);
  };
  C.setLens = function (id) {
    var t0 = performance.now(), cur = curI(t0), v = lensVals(id), n = D.n, i, k;
    // the strength shown now becomes the start of the move
    var nf = new Float32Array(D.n), nd = new Float32Array(DY.n); for (i = 0; i < D.n; i++) nf[i] = fF[i] + (fT[i] - fF[i]) * cur; for (i = 0; i < DY.n; i++) nd[i] = iF[i] + (iT[i] - iF[i]) * cur;
    fF = nf; iF = nd; fT = v.f; iT = v.d; S.lens = id; Tm.lens = t0; C.stats.t0 = t0; dirty = true; kick(420);
  };
  function maskVer() { VD.fill(0); for (var i = 0; i < D.n; i++) if (D.ver[i] === S.ver) VD[DY.of[i]] = 1; }
  C.setVer = function (v) { S.ver = v; if (DY) { VD = new Uint8Array(DY.n); if (v >= 0) maskVer(); } drawRib(); kick(0); };
  C.setSel = function (s) { S.sel = s; kick(0); };
  C.setQuery = function (q, fade) { Q = q; qFrom = qTo; qTo = q && q.active ? 1 : 0; if (fade === false) qFrom = qTo; Tm.q = performance.now(); kick(300); };
  C.touch = function () { kick(0); };
  C.mode = function () { return S.mode; };
  C.layout = function () { return S.lay; };
  C.drawRib = drawRib;
  C.rectOfDay = function (d, r) { if (S.lay && S.lay.has && S.lay.has(d)) { S.lay.rect(d, r); return true; } return false; };
  C.fitW = function () { return W; };
})();
