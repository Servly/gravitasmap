"use strict";
// GRAVITAS Detailed Logbook (the Journal library), part 3: the reading room, one volume open.
// The room holds the cards of ONE volume (kind and second of every line, from Rust) and a small cache of line texts. The text of a line is read from the
// game's file only when its row is on the screen, 120 lines at a time, and only a screenful of rows exists in the page whatever the length of the volume.
// The game's files are only read here: nothing is written, moved or deleted.
(function () {
  var D = window.JLD, U = D.U, T = D.T, R = window.JLROOM = {}, $ = function (id) { return document.getElementById("jl" + id.charAt(0).toUpperCase() + id.slice(1)); };
  var ROW = 32, TXT_CAP = 1500, BATCH = 120;
  var EPGAP = { F: 150, S: 240, M: 300, B: 600 }, CLS = { combat: "F", danger: "F", law: "F", scan: "S", mining: "M", colony: "B" };
  var EPICON = { F: "ShipTargeted", S: "Scan", M: "ProspectedAsteroid", B: "ColonisationConstructionDepot" };
  var el = {}, V = null, st = null, vl = null, ra = [], rb = [], rt = [], rn = [], rs = [], pool = [], first = -1, lastN = 0, PAL = [];
  var hitSet = null, findSet = null, qSaved = null, onClose = null, token = 0, txt = {}, txtN = 0, asked = {}, queue = [], busy = false, vis = {}, openMs = 0, foldMs = 0, err = "";
  var gen = 0, dead = false, famSig = "", rm = { t: 0, busy: false, ms: 200, timer: 0 }, ord = null, inv = null;   // (Live: how often the volume has grown, the family chips drawn, the search checked again, the screen order of the rows)
  function fresh() { return { mode: "runs", noise: false, off: {}, find: "", hitsOnly: false, sel: -1, line: -1, open: {}, raw: false, finding: false, end: false, rev: false }; }

  function init() {
    ["room", "roomBack", "roomClose", "rmName", "rmSub", "rmBadges", "rmMode", "rmNoise", "rmFind", "rmHits", "rmCount", "rmFams", "mini", "rows", "rowsSp", "detail"].forEach(function (id) { el[id] = $(id); });
    el.roomClose.addEventListener("click", function () { R.close(); }); el.roomBack.addEventListener("click", function () { R.close(); });
    el.rmMode.addEventListener("click", function (e) { var b = e.target.closest("button"); if (!b || !V) return; st.mode = b.dataset.m; markMode(); rebuild(false); if (st.sel >= 0 && !followsEnd()) scrollToRow(st.sel); });
    el.rmNoise.addEventListener("click", function () { if (!V) return; st.noise = !st.noise; rebuild(false); if (st.sel >= 0 && !followsEnd()) scrollToRow(st.sel); });
    el.rmHits.addEventListener("click", function () { if (!V) return; st.hitsOnly = !st.hitsOnly; rebuild(true); });
    var ft = 0; el.rmFind.addEventListener("input", function () { clearTimeout(ft); ft = setTimeout(function () { if (V) setFind(el.rmFind.value.trim().toLowerCase()); }, 220); });
    el.rmFams.addEventListener("click", function (e) { var b = e.target.closest(".fm"); if (!b || !V) return; var f = b.dataset.f; st.off[f] = !st.off[f]; rebuild(true); });
    var sch = 0;
    el.rows.addEventListener("scroll", function () { if (!sch) { sch = 1; requestAnimationFrame(function () { sch = 0; if (st && V) st.end = atBottom(); paint(); drawMini(); if (D.live) D.live.scrolled(); }); } });
    el.rows.addEventListener("click", function (e) {
      var d = e.target.closest(".rw"); if (!d || !V) return; var r = +d.dataset.r;
      if (rt[r] === 2) { st.open[ra[r]] = !st.open[ra[r]]; select(r, ra[r]); rebuild(false); return; }
      select(r, ra[r]);
    });
    el.mini.parentNode.addEventListener("click", function (e) {
      if (!V || !ra.length) return; var rc = el.mini.getBoundingClientRect(), x = (e.clientX - rc.left) / rc.width, tt = x * (V.t[V.n - 1] || 1), lo = 0, hi = ra.length - 1;
      while (lo < hi) { var m = (lo + hi) >> 1; if (V.t[ra[m]] < tt) lo = m + 1; else hi = m; } scrollToRow(lo);
    });
    el.detail.addEventListener("click", function (e) {
      var b = e.target.closest("[data-go]"); if (b) { goLine(+b.dataset.go); return; }
      var rw = e.target.closest("[data-raw]"); if (rw) { st.raw = rw.dataset.raw === "1"; showLine(st.line); return; }
      if (e.target.closest("[data-full]")) loadFull(st.line);
      else if (e.target.closest("[data-reload]")) reload();
    });
    el.rowsSp.addEventListener("click", function (e) { if (e.target.closest("[data-reload]")) reload(); });
    document.addEventListener("keydown", function (e) {
      if (el.room.hidden) return;
      if (e.key === "Escape") { R.close(); e.preventDefault(); }
      else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && document.activeElement !== el.rmFind && ra.length) { var r = rowAt(Math.max(0, Math.min(ra.length - 1, (st.sel < 0 ? -1 : disp(st.sel)) + (e.key === "ArrowDown" ? 1 : -1)))); select(r, ra[r]); scrollToRow(r, true); e.preventDefault(); }   // (down is the next row ON THE SCREEN: the earlier line while the newest is shown first)
    });
    window.addEventListener("resize", function () { if (!el.room.hidden) { paint(true); drawMini(); } });
    addEventListener("gv-theme", function () { if (!el.room.hidden) { paint(true); drawMini(); } });
  }
  function markMode() { Array.prototype.forEach.call(el.rmMode.children, function (b) { b.classList.toggle("on", b.dataset.m === st.mode); }); }

  /* ---------- the cards of the volume ---------- */
  function setCards(r) {
    var kt = r.kt || [];
    D.cacheInfo = { n: r.cached || 0, bytes: r.cache_bytes || 0 };
    V = { name: r.name, n: r.n, t0: r.t0, size: r.size, trunc: !!r.trunc, kt: kt, kind: Uint16Array.from(r.k), t: Uint32Array.from(r.t), cacheBytes: r.cache_bytes || 0, cached: r.cached || 0, rustMs: r.ms || 0, ki: {} };
    kindTables();
  }
  // from the list of event names (V.kt): the number of each name, its family, whether it is noise (made again whole when Live brings a new list)
  function kindTables() {
    var kt = V.kt, i, fi = {};
    V.ki = {}; V.fams = []; V.kFam = new Uint8Array(kt.length); V.kNoise = new Uint8Array(kt.length);
    for (i = 0; i < kt.length; i++) {
      var nm = kt[i], f = window.GVL ? GVL.fam(nm) : "other"; V.ki[nm] = i;
      if (fi[f] == null) { fi[f] = V.fams.length; V.fams.push(f); }
      V.kFam[i] = fi[f]; V.kNoise[i] = D.isNoiseName(nm) ? 1 : 0;
    }
  }
  function kname(l) { return V.kt[V.kind[l]] || ""; }
  function famOf(l) { return V.fams[V.kFam[V.kind[l]]]; }
  function idx() { var i = D.byName[V.name]; return i == null ? -1 : i; }

  /* open one volume. opts.q = the question (the lines it found are marked), opts.line = a line to select, opts.mode, opts.hitsOnly */
  R.open = function (i, opts) {
    if (!el.room) init();
    opts = opts || {}; var name = D.names[i], tok = ++token, pv = opts.keepView ? st : null; if (!name) return;
    st = fresh(); st.mode = opts.mode || "runs"; if (pv) { st.mode = pv.mode; st.noise = pv.noise; st.off = pv.off; } qSaved = opts.q || null; onClose = opts.onClose || null; hitSet = null; findSet = null; V = null; err = "";
    st.rev = !!(D.live && D.live.wants && D.live.wants(i)); ord = null; inv = null;   // (Live is on and this is the newest Journal: the newest line is shown first)
    txt = {}; txtN = 0; asked = {}; queue = []; busy = false; vis = {};
    el.rmFind.value = ""; markMode(); el.rmName.textContent = name; el.rmSub.textContent = T("jl.room.opening"); el.rmBadges.innerHTML = ""; el.rmFams.innerHTML = ""; el.rmHits.hidden = true; el.rmCount.textContent = "";
    el.rowsSp.innerHTML = '<div class="kind-empty">' + U.esc(T("jl.room.opening")) + '</div>'; el.detail.innerHTML = ""; pool = []; first = -1; el.rows.scrollTop = 0;
    el.room.hidden = false; el.room.setAttribute("aria-hidden", "false"); void el.room.offsetWidth; el.room.classList.add("on");
    if (!opts.keepView) el.roomClose.focus({ preventScroll: true });
    var t0 = performance.now();
    load(name, false, tok, t0, i, opts);
  };
  function load(name, fresh2, tok, t0, i, opts) {
    D.invoke("jlib_volume", { name: name, fresh: !!fresh2 }).then(function (r) {
      if (tok !== token) return;
      if (!r || !r.ok) { fail(r && r.error, name); return; }
      dead = false; openMs = performance.now() - t0; setCards(r); head(i); famChips();
      el.rowsSp.innerHTML = ""; pool = []; first = -1;
      rebuild(true);
      if (qSaved) askHits(tok, opts);
      else if (opts && opts.line != null) goLine(opts.line);
      else if (ra.length) select(firstRow(), ra[firstRow()]);
      if (D.onRoomOpen) D.onRoomOpen(openMs);
      if (D.live) D.live.opened({ jump: !(qSaved || (opts && opts.line != null)) });
    }).catch(function (e) { if (tok === token) fail(String(e && e.message || e), name); });
  }
  function fail(msg, name) {
    err = msg || ""; dead = true;
    el.rmSub.textContent = "";
    el.rowsSp.innerHTML = '<div class="kind-empty">' + U.esc(T("jl.room.err")) + '<br><small>' + U.esc(err) + '</small><br><button class="btn ghost sm" data-reload="1">' + U.esc(T("jl.room.reload")) + '</button></div>';
  }
  function reload() {
    if (!V && !D.names.length) return; var name = V ? V.name : el.rmName.textContent, i = D.byName[name], tok = ++token;
    if (i == null) { R.close(); return; }
    var keep = { q: qSaved, onClose: onClose }; st = fresh(); st.rev = !!(D.live && D.live.wants && D.live.wants(i)); ord = null; inv = null; txt = {}; txtN = 0; asked = {}; queue = []; busy = false; hitSet = null; findSet = null;
    el.rowsSp.innerHTML = '<div class="kind-empty">' + U.esc(T("jl.room.opening")) + '</div>'; qSaved = keep.q;
    load(name, true, tok, performance.now(), i, {});
  }
  function subText(i) {
    var dt = new Date((V.t0 || D.t0[i] || 0) * 1000), dur = V.n ? Math.round(V.t[V.n - 1] / 60) : 0;
    return U.date(dt) + " · " + U.hhmm(dt) + " UTC · " + U.dur(dur) + " · " + T("jl.room.lines", { n: U.n(V.n) }) + " · " + U.bytes(V.size);
  }
  function memHtml() { return T("jl.room.inmem") + ' <b>' + U.bytes(V.n * 14) + '</b> · ' + T("jl.room.cache", { a: U.bytes(V.cacheBytes), b: "32 MB" }); }
  function head(i) {
    var vi = i >= 0 ? D.ver[i] : 0, pl = i >= 0 ? D.PLAY[D.prof[i]] : null;
    el.rmName.textContent = V.name;
    el.rmSub.textContent = subText(i);
    var b = '<span class="bdg">' + T("jl.room.game") + ' <b>' + U.esc(D.verName(vi)) + '</b></span>';
    if (pl) b += '<span class="bdg">' + T("jl.room.mostly") + ' <b>' + U.esc(D.playName(D.prof[i])) + '</b></span>';
    b += '<span class="bdg" title="' + U.esc(T("tip.jl.room.opened")) + '">' + T("jl.room.openedin") + ' <b>' + U.ms(openMs) + ' ms</b></span>';
    b += '<span class="bdg" data-live="mem" title="' + U.esc(T("tip.jl.room.mem")) + '">' + memHtml() + '</span>';
    if (V.trunc) b += '<span class="bdg warnb" title="' + U.esc(T("tip.jl.room.trunc")) + '">' + T("jl.room.trunc", { n: U.n(V.n) }) + '</span>';
    el.rmBadges.innerHTML = b;
  }
  function famChips() {
    var fc = new Uint32Array(V.fams.length), kfirst = new Int16Array(V.fams.length).fill(-1), l;
    for (l = 0; l < V.n; l++) { var k = V.kind[l], f = V.kFam[k]; fc[f]++; if (kfirst[f] < 0) kfirst[f] = k; }
    var html = "";
    V.fams.forEach(function (f, x) { if (fc[x]) html += '<button class="fm" data-f="' + f + '" title="' + U.esc(T("tip.jl.room.fam", { f: U.famName(f) })) + '">' + U.svg(V.kt[kfirst[x]]) + U.esc(U.famName(f)) + ' <b>' + U.n(fc[x]) + '</b></button>'; });
    el.rmFams.innerHTML = html; famSig = V.fams.filter(function (f, x) { return fc[x]; }).join(",");
  }
  // Live: the numbers on the chips change in place, the chips are made again only when the set of families changes (no blink, a hovered chip keeps its tip)
  function famCounts() {
    var fc = new Uint32Array(V.fams.length), l;
    for (l = 0; l < V.n; l++) fc[V.kFam[V.kind[l]]]++;
    if (V.fams.filter(function (f, x) { return fc[x]; }).join(",") !== famSig) { famChips(); return; }
    Array.prototype.forEach.call(el.rmFams.children, function (b) { var x = V.fams.indexOf(b.dataset.f), c = b.querySelector("b"), tx = x >= 0 ? U.n(fc[x]) : ""; if (c && c.textContent !== tx) c.textContent = tx; });
  }
  R.close = function (now) {
    if (!el.room || el.room.hidden) return;
    token++; el.room.classList.remove("on"); el.room.setAttribute("aria-hidden", "true");
    if (now) el.room.hidden = true; else setTimeout(function () { if (!el.room.classList.contains("on")) el.room.hidden = true; }, 330);
    V = null; txt = {}; txtN = 0; asked = {}; queue = []; vl = null; ra = []; rb = []; rt = []; rn = []; rs = []; ord = null; inv = null; hitSet = null; findSet = null; pool = []; el.rowsSp.innerHTML = ""; el.detail.innerHTML = "";   // (nothing of the volume stays in the page)
    if (D.live) D.live.closed();
    if (onClose) { var f = onClose; onClose = null; f(); }
  };
  R.isOpen = function () { return !!el.room && !el.room.hidden; };
  // the language changed: the texts of an open room are made again
  R.relang = function () { if (!V || !R.isOpen()) return; head(idx()); famChips(); markMode(); rebuild(false); if (st.line >= 0) showLine(st.line); if (D.live) D.live.texts(); };

  /* ---------- what the question found, and the find box (both asked from Rust, which reads the file) ---------- */
  function askHits(tok, opts) {
    D.invoke("jlib_vmatch", { name: V.name, q: qSaved }).then(function (r) {
      if (tok !== token || !V) return;
      if (r && r.ok && r.hits && r.hits.length) {
        hitSet = new Uint8Array(V.n); r.hits.forEach(function (h) { if (h < V.n) hitSet[h] = 1; }); hitSet.count = r.hits.length; st.hitsOnly = !!(opts && opts.hitsOnly);
        el.rmHits.hidden = false; rebuild(false);
        if (opts && opts.line != null) goLine(opts.line); else goLine(r.hits[0]);
      } else if (opts && opts.line != null) goLine(opts.line); else if (ra.length) select(firstRow(), ra[firstRow()]);
    }).catch(function () { if (tok === token && ra.length && st.sel < 0) select(firstRow(), ra[firstRow()]); });
  }
  function setFind(s) {
    var tok = token; st.find = s;
    if (s.length < 2) { findSet = null; st.finding = false; rebuild(true); return; }
    st.finding = true; el.rmCount.textContent = T("jl.room.searching");
    D.invoke("jlib_vmatch", { name: V.name, q: { words: [s] } }).then(function (r) {
      if (tok !== token || !V || st.find !== s) return;
      st.finding = false; findSet = new Uint8Array(V.n);
      if (r && r.ok) r.hits.forEach(function (h) { if (h < V.n) findSet[h] = 1; });
      rebuild(true);
    }).catch(function () { if (tok === token) { st.finding = false; findSet = null; rebuild(true); } });
  }

  /* ---------- the rows: filter, then fold (runs, episodes) ---------- */
  function rebuild(resetScroll) {
    var t0 = performance.now(), n = V.n, kd = V.kind, ts = V.t, l, k, noiseN = 0, fi = [], finding = st.find.length > 1 && findSet, keepEnd = !!(st.end && D.live && D.live.active());
    for (l = 0; l < n; l++) {
      k = kd[l];
      if (V.kNoise[k]) { if (!st.noise) { noiseN++; continue; } }
      if (st.off[V.fams[V.kFam[k]]]) continue;
      if (st.hitsOnly && hitSet && !hitSet[l]) continue;
      if (finding && !findSet[l]) continue;
      fi.push(l);
    }
    vl = Int32Array.from(fi);
    ra = []; rb = []; rt = []; rn = []; rs = [];
    var i, c = vl.length, a, run = [];
    if (st.mode === "raw") { for (i = 0; i < c; i++) { ra.push(vl[i]); rb.push(vl[i]); rt.push(0); rn.push(1); rs.push(""); } }
    else {
      var runs = [], e;
      for (i = 0; i < c;) { a = vl[i]; k = kd[a]; e = i; while (e + 1 < c && kd[vl[e + 1]] === k) e++; runs.push([a, vl[e], e - i + 1]); i = e + 1; }
      if (st.mode === "runs") runs.forEach(function (r) { ra.push(r[0]); rb.push(r[1]); rt.push(r[2] > 1 ? 1 : 0); rn.push(r[2]); rs.push(""); });
      else {
        for (i = 0; i < runs.length;) {
          var cls = CLS[famOf(runs[i][0])];
          if (!cls) { ra.push(runs[i][0]); rb.push(runs[i][1]); rt.push(runs[i][2] > 1 ? 1 : 0); rn.push(runs[i][2]); rs.push(""); i++; continue; }
          var e2 = i, lines = runs[i][2], q;
          while (e2 + 1 < runs.length && CLS[famOf(runs[e2 + 1][0])] === cls && ts[runs[e2 + 1][0]] - ts[runs[e2][1]] <= EPGAP[cls]) { e2++; lines += runs[e2][2]; }
          if (e2 - i + 1 >= 3 || lines >= 6) {
            var cnt = {}, ord = [];
            for (q = i; q <= e2; q++) { var nme = kname(runs[q][0]); if (!cnt[nme]) { cnt[nme] = 0; ord.push(nme); } cnt[nme] += runs[q][2]; }
            ord.sort(function (x, y) { return cnt[y] - cnt[x]; });
            ra.push(runs[i][0]); rb.push(runs[e2][1]); rt.push(2); rn.push(lines);
            rs.push(cls + "|" + ord.slice(0, 3).map(function (x) { return x + " ×" + cnt[x]; }).join(" · "));
            if (st.open[runs[i][0]]) for (q = i; q <= e2; q++) { ra.push(runs[q][0]); rb.push(runs[q][1]); rt.push(3); rn.push(runs[q][2]); rs.push(""); }
            i = e2 + 1;
          } else { for (q = i; q <= e2; q++) { ra.push(runs[q][0]); rb.push(runs[q][1]); rt.push(runs[q][2] > 1 ? 1 : 0); rn.push(runs[q][2]); rs.push(""); } i = e2 + 1; }
        }
      }
    }
    foldMs = performance.now() - t0; order();
    el.rowsSp.style.height = ra.length * ROW + "px";
    Array.prototype.forEach.call(el.rmFams.children, function (b) { b.classList.toggle("off", !!st.off[b.dataset.f]); });
    el.rmNoise.classList.toggle("on", st.noise);
    var nz = 0; for (l = 0; l < n; l++) if (V.kNoise[kd[l]]) nz++;
    el.rmNoise.hidden = !nz; el.rmNoise.textContent = T(st.noise ? "jl.room.noise.shown" : "jl.room.noise.hidden", { n: U.n(nz) });
    el.rmNoise.title = T(st.noise ? "tip.jl.room.noise.hide" : "tip.jl.room.noise.show");
    if (hitSet) { el.rmHits.textContent = T(st.hitsOnly ? "jl.room.hits.only" : "jl.room.hits.show", { n: U.n(hitSet.count) }); el.rmHits.classList.toggle("on", st.hitsOnly); }
    el.rmCount.textContent = T("jl.room.count", { rows: U.n(ra.length), lines: U.n(c), total: U.n(n) });
    el.rmCount.title = T("tip.jl.room.count", { ms: U.ms(foldMs), vis: Math.ceil(el.rows.clientHeight / ROW) }) + (noiseN ? " " + T("tip.jl.room.count.noise", { n: U.n(noiseN) }) : "");
    if (resetScroll) el.rows.scrollTop = 0;
    if (keepEnd) el.rows.scrollTop = st.rev ? 0 : el.rows.scrollHeight;   // (Live and the reader at the end, or at the top when the newest line is shown first: that place stays in view)
    first = -1;
    if (!ra.length) { pool.forEach(function (x) { x.remove(); }); pool = []; el.rowsSp.innerHTML = '<div class="kind-empty">' + U.esc(T(st.finding ? "jl.room.searching" : "jl.room.none")) + '</div>'; }
    else { var ke = el.rowsSp.querySelector(".kind-empty"); if (ke) { el.rowsSp.innerHTML = ""; pool = []; } paint(true); }
    drawMini();
    st.sel = st.line >= 0 ? rowOfLine(st.line) : -1; if (st.sel >= 0 && ra.length) paint(true);
  }

  /* ---------- line texts (read on demand) ---------- */
  function put(l, text, size) {
    if (txtN > TXT_CAP) { var keep = txt[st.line]; txt = {}; txtN = 0; if (keep) { txt[st.line] = keep; txtN = 1; } }
    if (txt[l] === undefined) txtN++;
    txt[l] = { raw: text, size: size, j: undefined };
  }
  function parsed(e) {
    if (e.j === undefined) { try { e.j = e.raw == null ? null : JSON.parse(e.raw); } catch (x) { e.j = null; } }
    return e.j;
  }
  function need(list) {
    var any = false;
    list.forEach(function (l) { if (txt[l] === undefined && !asked[l]) { asked[l] = 1; queue.push(l); any = true; } });
    if (any) pump();
  }
  function pump() {
    if (busy || !V) return;
    // lines that scrolled away before their turn are dropped
    var keep = [], batch = [];
    queue.forEach(function (l) { if (vis[l] || l === st.line) keep.push(l); else delete asked[l]; });
    queue = keep; if (!queue.length) return;
    batch = queue.splice(0, BATCH); busy = true; var tok = token, gn = gen;
    D.invoke("jlib_lines_at", { name: V.name, ns: batch }).then(function (r) {
      busy = false; if (tok !== token || !V) return;
      if (gn !== gen) { batch.forEach(function (l) { delete asked[l]; }); paint(true); return; }   // (the volume grew while this was asked: its last line may have changed, so the answer is not used, the rows ask again)
      if (!r || !r.ok) { batch.forEach(function (l) { delete asked[l]; }); if (r && r.changed) fail(r.error); return; }
      r.rows.forEach(function (x) { put(x[0], x[1], x[2]); delete asked[x[0]]; });
      batch.forEach(function (l) { delete asked[l]; });
      paint(true); if (st.line >= 0 && txt[st.line] && !showLine.done) showLine(st.line);
      pump();
    }).catch(function () { busy = false; batch.forEach(function (l) { delete asked[l]; }); });
  }
  function loadFull(l) {
    if (!V || l < 0) return; var tok = token;
    D.invoke("jlib_line", { name: V.name, n: l }).then(function (r) {
      if (tok !== token || !V) return;
      if (r && r.ok) { txt[l] = { raw: r.text, size: r.text.length, j: undefined, full: true }; if (st.line === l) showLine(l); }
    }).catch(function () {});
  }

  /* ---------- the virtual list: a handful of rows, moved and refilled as you scroll ---------- */
  function rowHtml(r) {
    var a = ra[r], nm = kname(a), t = rt[r], e = txt[a], j, ev = nm || T("jl.room.noevent"), sm = "";
    if (t === 2) {
      var p = rs[r].split("|"), cls = p[1] ? p[0] : "F", sum = rs[r].slice(rs[r].indexOf("|") + 1);
      return '<span class="cv">›</span>' + U.svg(EPICON[p[0]]) + '<span class="tm">' + U.clock(V.t[a]) + '</span><span class="ev">' + U.esc(T("jl.ep." + p[0])) + ' · ' + U.dur(Math.max(1, Math.round((V.t[rb[r]] - V.t[a]) / 60))) + '</span><span class="sm">' + U.esc(sum) + '</span><span class="xn">' + T("jl.room.lines", { n: U.n(rn[r]) }) + '</span>';
    }
    if (e) {
      j = parsed(e);
      if (j) sm = U.say(j); else if (e.raw == null) sm = T("jl.room.large", { size: U.bytes(e.size) }); else sm = e.raw.slice(0, 160);
    }
    if (rt[r] === 1 || rt[r] === 3 && rn[r] > 1) sm = (sm ? sm + "  " : "") + T("jl.room.until", { t: U.clock(V.t[rb[r]]) });
    return '<span class="tm">' + U.clock(V.t[a]) + '</span>' + U.svg(nm) + '<span class="ev">' + U.esc(ev) + '</span><span class="sm">' + U.esc(sm) + '</span>' + (rn[r] > 1 ? '<span class="xn">×' + U.n(rn[r]) + '</span>' : "");
  }
  function paint(force) {
    if (!V || !ra.length) return; PAL = U.pal();
    var top = el.rows.scrollTop, vh = el.rows.clientHeight || 600, f = Math.max(0, Math.floor(top / ROW) - 4), cnt = Math.min(ra.length - f, Math.ceil(vh / ROW) + 8), i;
    if (!force && f === first && cnt === lastN) return;
    first = f; lastN = cnt; vis = {}; var miss = [];
    while (pool.length < cnt) { var d = document.createElement("div"); d.className = "rw"; pool.push(d); el.rowsSp.appendChild(d); }
    for (i = 0; i < pool.length; i++) {
      var d2 = pool[i];
      if (i >= cnt) { d2.hidden = true; continue; }
      var r = rowAt(f + i), a = ra[r], t = rt[r]; d2.hidden = false; d2.dataset.r = r; d2.style.top = (f + i) * ROW + "px";
      if (t !== 2) { vis[a] = 1; if (txt[a] === undefined) miss.push(a); }
      d2.className = "rw" + (t === 2 ? " ep" + (st.open[a] ? " open" : "") : t === 3 ? " ch" : "") + (r === st.sel ? " sel" : "") + (hitSet && hitSet[a] ? " hit" : "");
      d2.style.setProperty("--rc", t === 2 ? "var(--accent)" : PAL[V.kFam[V.kind[a]] % 7]);
      d2.innerHTML = rowHtml(r);
    }
    if (miss.length) need(miss);
  }
  function scrollToRow(r, keep) {
    var top = disp(r) * ROW, vh = el.rows.clientHeight;
    if (keep) { if (top < el.rows.scrollTop) el.rows.scrollTop = top; else if (top + ROW > el.rows.scrollTop + vh) el.rows.scrollTop = top + ROW - vh; }
    else el.rows.scrollTop = Math.max(0, top - vh / 3);
    paint(); drawMini();
  }
  function rowOfLine(l) {
    var lo = 0, hi = ra.length - 1, best = -1; while (lo <= hi) { var m = (lo + hi) >> 1; if (ra[m] <= l) { best = m; lo = m + 1; } else hi = m - 1; }
    if (best < 0) return -1; while (best >= 0 && rt[best] === 3 && rb[best] < l) best--; return best >= 0 && rb[best] >= l ? best : -1;
  }
  // Live shows the newest line first: the rows (ra, rb, rt, rn, rs) stay in the order of the file, only the screen is turned over. ord[place] = the row shown
  // there, inv[row] = its place. An open episode keeps its header above its lines (the lines under it, newest first).
  function disp(r) { return st && st.rev && inv ? inv[r] : r; }
  function rowAt(d) { return st && st.rev && ord ? ord[d] : d; }
  function firstRow() { return st && st.rev ? Math.max(0, ra.length - 1) : 0; }   // (the row a fresh room selects: the one at the top of the screen)
  function order() {
    var n = ra.length, d = 0, i = n - 1, h, c;
    if (!st || !st.rev) { ord = null; inv = null; return; }
    ord = new Int32Array(n); inv = new Int32Array(n);
    while (i >= 0) {
      if (rt[i] === 3) { h = i; while (h > 0 && rt[h] === 3) h--; ord[d++] = h; for (c = i; c > h; c--) ord[d++] = c; i = h - 1; }
      else { ord[d++] = i; i--; }
    }
    for (d = 0; d < n; d++) inv[ord[d]] = d;
  }
  function goLine(l) {
    var r = rowOfLine(l);
    if (r < 0 && (st.hitsOnly || st.find || Object.keys(st.off).some(function (x) { return st.off[x]; }) || !st.noise)) { st.hitsOnly = false; st.find = ""; findSet = null; el.rmFind.value = ""; st.off = {}; st.noise = true; rebuild(false); r = rowOfLine(l); }
    if (r < 0) return; select(r, l); scrollToRow(r);
  }
  function select(r, l) { st.sel = r; st.line = l; first = -1; paint(true); showLine(l); }

  /* ---------- the detail of one line ---------- */
  var LINKS = {
    Bounty: function (L) { return [["jl.link.lock", L.back("ShipTargeted", 80)], ["jl.link.voucher", L.fwd("RedeemVoucher", 4000)]]; },
    RedeemVoucher: function (L) { return [["jl.link.lastbounty", L.back("Bounty", 4000)]]; },
    ShipTargeted: function (L) { return [["jl.link.nextbounty", L.fwd("Bounty", 80)]]; },
    Docked: function (L) { return [["jl.link.undocked", L.fwd("Undocked", 200)]]; },
    Undocked: function (L) { return [["jl.link.docked", L.back("Docked", 200)]]; },
    FSDJump: function (L) { return [["jl.link.jumpbefore", L.back("FSDJump", 4000)], ["jl.link.jumpnext", L.fwd("FSDJump", 4000)]]; }
  };
  function links(l) {
    var nm = kname(l), f = LINKS[nm]; if (!f) return [];
    var L = {
      back: function (name, max) { var kk = V.ki[name]; if (kk == null) return -1; for (var j = l - 1, lim = Math.max(0, l - max); j >= lim; j--) if (V.kind[j] === kk) return j; return -1; },
      fwd: function (name, max) { var kk = V.ki[name]; if (kk == null) return -1; for (var j = l + 1, lim = Math.min(V.n, l + max); j < lim; j++) if (V.kind[j] === kk) return j; return -1; }
    };
    return f(L).filter(function (x) { return x[1] >= 0; });
  }
  function tree(o, dep) {
    var h = "";
    Object.keys(o).forEach(function (k) {
      var v = o[k];
      if (v && typeof v === "object") {
        h += '<div class="kv" style="padding-left:' + dep * 12 + 'px"><i>' + U.esc(k) + '</i><span>' + (Array.isArray(v) ? "[" + v.length + "]" : "") + '</span></div>';
        if (Array.isArray(v)) v.slice(0, 6).forEach(function (x, q) { if (x && typeof x === "object") h += tree(x, dep + 1) + '<div style="height:3px"></div>'; else h += '<div class="kv" style="padding-left:' + (dep + 1) * 12 + 'px"><i>' + q + '</i><span>' + U.esc(x) + '</span></div>'; });
        else h += tree(v, dep + 1);
      } else h += '<div class="kv" style="padding-left:' + dep * 12 + 'px"><i>' + U.esc(k) + '</i><span>' + U.esc(v) + '</span></div>';
    });
    return h;
  }
  function showLine(l) {
    showLine.done = false;
    if (!V || l == null || l < 0) { el.detail.innerHTML = '<div class="kind-empty">' + U.esc(T("jl.room.pick")) + '</div>'; return; }
    var nm = kname(l), e = txt[l], r = st.sel, h = "", j = e ? parsed(e) : null;
    h += '<h3>' + U.svg(nm) + U.esc(nm || T("jl.room.noevent")) + '</h3><div class="meta">' + T("jl.room.lineof", { l: U.n(l + 1), n: U.n(V.n), t: U.clock(V.t[l]) }) + (j && j.timestamp ? " · " + U.esc(j.timestamp) : "") + '</div>';
    if (!e) { need([l]); h += '<div class="kind-empty">' + U.esc(T("jl.room.loading")) + '</div>'; el.detail.innerHTML = h; return; }
    showLine.done = true;
    if (j) { var say = U.say(j); if (say) h += '<div class="say" title="' + U.esc(T("tip.jl.room.say")) + '">' + U.esc(say) + '</div>'; }
    if (r >= 0 && rn[r] > 1) {
      h += '<div class="sec">' + U.esc(T("jl.room.folds", { n: U.n(rn[r]) })) + '</div><div class="fold">';
      var shown = 0, kd = V.kind[l]; for (var q = ra[r]; q <= rb[r] && shown < 40; q++) if ((V.kind[q] === kd || rt[r] === 2) && (st.noise || !V.kNoise[V.kind[q]]) && !st.off[famOf(q)]) { h += '<button data-go="' + q + '">' + U.clock(V.t[q]) + ' · ' + U.esc(kname(q)) + '</button>'; shown++; }
      h += '</div>';
    }
    var lk = links(l); if (lk.length) { h += '<div class="sec">' + U.esc(T("jl.room.linked")) + '</div><div class="lk">'; lk.forEach(function (x) { h += '<button class="btn ghost sm" data-go="' + x[1] + '">' + U.esc(T(x[0])) + '</button>'; }); h += '</div>'; }
    if (D.PATCH_EVENTS.indexOf(nm) >= 0) {
      var vi = idx(), later = vi >= 0 && D.verAtLeast(D.vers[D.ver[vi]], D.PATCH_VERSION);
      h += '<div class="why real"><b>' + U.esc(T(later ? "jl.patch.since" : "jl.patch.changed", { v: D.PATCH_VERSION })) + ' <span class="jtag real">' + U.esc(T("jl.tag.notes")) + '</span></b>' + U.esc(T("jl.patch." + nm)) + '</div>';
    }
    if (j) {
      h += '<div class="sec">' + U.esc(T("jl.room.fields")) + ' <span class="jtag" style="cursor:pointer" data-raw="' + (st.raw ? 0 : 1) + '">' + U.esc(T(st.raw ? "jl.room.showfields" : "jl.room.showraw")) + '</span></div>';
      h += st.raw ? '<pre>' + U.esc(e.raw.length > 100000 ? e.raw.slice(0, 100000) + " …" : e.raw) + '</pre>' : tree(j, 0);
    } else if (e.raw == null) {
      h += '<div class="why"><b>' + U.esc(T("jl.room.large", { size: U.bytes(e.size) })) + '</b>' + U.esc(T("jl.room.large.hint")) + '<br><button class="btn ghost sm" data-full="1">' + U.esc(T("jl.room.large.load")) + '</button></div>';
    } else {
      h += '<div class="why"><b>' + U.esc(T("jl.room.notjson")) + '</b>' + U.esc(T("jl.room.notjson.hint")) + '</div><div class="sec">' + U.esc(T("jl.room.rawline")) + '</div><pre>' + U.esc(e.raw.length > 100000 ? e.raw.slice(0, 100000) + " …" : e.raw) + '</pre>';
    }
    el.detail.innerHTML = h;
  }

  /* ---------- Live: the Journal is still being written (jl-live.js asks Rust every second and hands the answer to R.append) ---------- */
  function followsEnd() { return !!(st && st.end && D.live && D.live.active()); }
  // the live edge: the end of the list, or its top while the newest line is shown first (the names say "bottom" from the time Live only followed the end)
  function atBottom() { return !el.rows || (st && st.rev ? el.rows.scrollTop <= ROW * 1.5 : el.rows.scrollHeight - el.rows.scrollTop - el.rows.clientHeight <= ROW * 1.5); }
  R.atBottom = function () { return !V || atBottom(); };
  R.toBottom = function () { if (!V || !el.rows) return; el.rows.scrollTop = st.rev ? 0 : el.rows.scrollHeight; st.end = true; paint(); drawMini(); };
  // the place the reader looks at (the row at the top of the screen and how far it is scrolled), kept while rows come in above it
  function anchor() { var d = Math.max(0, Math.min(ra.length - 1, Math.floor(el.rows.scrollTop / ROW))); return { line: ra[rowAt(d)], off: el.rows.scrollTop - d * ROW }; }
  function hold(a) { var r = rowOfLine(a.line); if (r >= 0) { el.rows.scrollTop = disp(r) * ROW + a.off; paint(); drawMini(); } }
  // Live turned on or off (or the room moved to another Journal): the list turns over and the reader keeps seeing the same rows
  R.setRev = function (flag) {
    if (!V || !st || !!st.rev === !!flag) return;
    var a = ra.length ? anchor() : null;
    st.rev = !!flag; rebuild(false);
    if (a) hold(a);
  };
  R.reversed = function () { return !!(st && st.rev); };
  // what jl-live.js needs to ask: null when the room cannot follow (closed, in error, a volume cut at the line limit)
  R.liveProbe = function () {
    if (!V || dead || !R.isOpen() || V.trunc) return null;
    var i = idx(); if (i < 0) return null;
    return { name: V.name, tok: token, have: V.n, size: V.size, newest: i === D.n - 1, next: i < D.n - 1 ? D.names[D.n - 1] : "" };
  };
  // the game started a new Journal: the room moves to it and keeps its look (folding, noise, families)
  R.liveSwitch = function (name) { var i = D.byName[name]; if (i == null || !R.isOpen()) return false; R.open(i, { keepView: true, onClose: onClose }); return true; };
  R.liveFail = function (msg) { if (V && !dead) fail(msg || "the file changed"); };
  function sigSel() {
    if (st.sel < 0 || st.line < 0) return "";
    return rn[st.sel] + "|" + rb[st.sel] + "|" + links(st.line).map(function (x) { return x[1]; }).join(",");
  }
  function headLive() {
    var i = idx(), tx = subText(i); if (el.rmSub.textContent !== tx) el.rmSub.textContent = tx;
    var m = el.rmBadges.querySelector('[data-live="mem"]'); if (m) m.innerHTML = memHtml();
    if (V.trunc && !el.rmBadges.querySelector(".warnb")) head(i);
  }
  // `r` = the answer of jlib_volume_since for the cards this room held (tok = the room it was asked for). Returns null (not for this room any more),
  // {same}, {reset}, {error}, or {added, bottom}: the lines that are new to the eye and whether the reader was at the end of the list.
  R.append = function (tok, r) {
    if (tok !== token || !V || dead || !r) return null;
    if (r.reset) return { reset: true };
    if (!r.ok) return { error: String(r.error || "") };
    if (r.same) return { same: true };
    var from = r.from | 0, n = r.n | 0, oldN = V.n, kinds = r.k || [], times = r.t || [], l;
    if (from > oldN || n < oldN || kinds.length !== n - from || times.length !== n - from) return { reset: true };
    var wasBottom = atBottom(), before = vl ? vl.length : 0, sig = sigSel(), held = st.rev && !wasBottom && ra.length ? anchor() : null; st.end = wasBottom;
    // the cards before `from` stay, the new ones follow (typed arrays cannot grow: new ones, one copy)
    var kd = new Uint16Array(n), ts = new Uint32Array(n);
    kd.set(V.kind.subarray(0, from)); ts.set(V.t.subarray(0, from)); kd.set(kinds, from); ts.set(times, from);
    var lostSel = false;
    for (l = from; l < oldN; l++) {   // (the last card may have been half written: its text is read again, unless it parsed, a whole line never changes)
      if (txt[l] !== undefined && parsed(txt[l]) === null) { delete txt[l]; txtN--; if (l === st.line) lostSel = true; }
      delete asked[l];
    }
    V.kind = kd; V.t = ts; V.n = n; V.size = r.size; if (r.t0) V.t0 = r.t0; V.trunc = !!r.trunc; V.kt = r.kt || V.kt;
    V.cacheBytes = r.cache_bytes || 0; V.cached = r.cached || 0; D.cacheInfo = { n: V.cached, bytes: V.cacheBytes };
    gen++; kindTables(); famCounts(); rebuild(false); headLive();
    if (held) hold(held);   // (the newest line is shown first and the reader is lower down: what they read does not move)
    // the detail pane is made again only when what it shows changed (its fold grew, a link has a target now, the line itself was read again)
    if (st.line >= 0 && (lostSel || sigSel() !== sig)) { var ds = el.detail.scrollTop; showLine(st.line); el.detail.scrollTop = ds; }
    if (wasBottom) R.toBottom();
    if (n > oldN && ((hitSet && qSaved) || (st.find.length > 1 && findSet))) reMatch();
    return { added: Math.max(0, (vl ? vl.length : 0) - before), bottom: wasBottom };
  };
  // a question or the find box marks lines by number, and a line that came after was never asked: the marks are made again (Rust reads the file),
  // at most as often as 20 times what the last one cost (never below 1.5 s), so a long Journal does not keep the disk busy
  function reMatch() {
    if (!V || rm.busy) return;
    var hasFind = st.find.length > 1 && !!findSet, hasHits = !!(hitSet && qSaved);
    if (!hasFind && !hasHits) return;
    var now = performance.now(), wait = Math.max(1500, Math.min(10000, rm.ms * 20));
    if (now - rm.t < wait) { if (!rm.timer) { var tk = token; rm.timer = setTimeout(function () { rm.timer = 0; if (tk === token) reMatch(); }, wait - (now - rm.t) + 30); } return; }
    rm.t = now; rm.busy = true; var tok = token, find = st.find;
    var pa = hasHits ? D.invoke("jlib_vmatch", { name: V.name, q: qSaved }) : null, pb = hasFind ? D.invoke("jlib_vmatch", { name: V.name, q: { words: [find] } }) : null;
    Promise.all([pa, pb]).then(function (rs) {
      rm.busy = false; if (tok !== token || !V) return;
      var a = rs[0], b = rs[1], bottom = atBottom();
      if (a && a.ok && a.hits) { hitSet = new Uint8Array(V.n); a.hits.forEach(function (h) { if (h < V.n) hitSet[h] = 1; }); hitSet.count = a.hits.length; }
      if (b && b.ok && b.hits && st.find === find) { findSet = new Uint8Array(V.n); b.hits.forEach(function (h) { if (h < V.n) findSet[h] = 1; }); }
      rm.ms = Math.max((a && a.ms) || 0, (b && b.ms) || 0);
      rebuild(false); if (bottom) R.toBottom();
    }).catch(function () { rm.busy = false; });
  }

  /* ---------- the strip: the whole volume in one picture ---------- */
  function drawMini() {
    if (!V || !el.mini) return;
    var cv = el.mini, dpr = window.devicePixelRatio || 1, W = cv.clientWidth, H = 40; if (!W) return;
    if (cv.width !== Math.round(W * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
    var x = cv.getContext("2d"); x.setTransform(dpr, 0, 0, dpr, 0, 0); x.clearRect(0, 0, W, H);
    var B = Math.max(20, Math.min(160, Math.floor(W / 4))), cnt = new Uint16Array(B), hit = new Uint16Array(B), tot = V.t[V.n - 1] || 1, i, mx = 1;
    for (i = 0; i < vl.length; i++) { var b = Math.min(B - 1, Math.floor(V.t[vl[i]] / tot * B)); cnt[b]++; if (hitSet && hitSet[vl[i]]) hit[b]++; }
    for (i = 0; i < B; i++) if (cnt[i] > mx) mx = cnt[i];
    var bw = W / B; x.fillStyle = "rgba(255,106,213,.55)";
    for (i = 0; i < B; i++) { var hh = Math.sqrt(cnt[i] / mx) * (H - 8); x.fillRect(i * bw, H - 2 - hh, Math.max(1, bw - 1), hh); }
    if (hitSet) { x.fillStyle = "#6ae8ff"; for (i = 0; i < B; i++) if (hit[i]) x.fillRect(i * bw, 0, Math.max(2, bw - 1), 5); }
    var f = Math.floor(el.rows.scrollTop / ROW), e = Math.min(ra.length - 1, f + Math.ceil(el.rows.clientHeight / ROW));
    if (ra.length) { var ta = V.t[ra[rowAt(Math.max(0, Math.min(ra.length - 1, f)))]], tb = V.t[ra[rowAt(Math.max(0, e))]], xa = Math.min(ta, tb) / tot * W, xb = Math.max(ta, tb) / tot * W; x.strokeStyle = "rgba(255,255,255,.9)"; x.lineWidth = 1.5; x.strokeRect(xa + .5, 1.5, Math.max(4, xb - xa), H - 3); }
  }
})();
