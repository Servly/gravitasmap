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
  var gen = 0, dead = false, famSig = "", ord = null, inv = null;   // (Live: how often the volume has grown, the family chips drawn, the screen order of the rows)
  function fresh() { return { mode: "runs", noise: false, off: {}, find: "", hitsOnly: false, sel: -1, line: -1, open: {}, finding: false, end: false, rev: false, names: false, fnames: false, nz: "", live: false }; }

  function init() {
    ["room", "roomBack", "roomClose", "rmName", "rmSub", "rmBadges", "rmMode", "rmNoise", "rmFind", "rmHits", "rmCount", "rmFams", "mini", "rows", "rowsSp", "detail"].forEach(function (id) { el[id] = $(id); });
    el.roomClose.addEventListener("click", function () { R.close(); }); el.roomBack.addEventListener("click", function () { R.close(); });
    el.rmMode.addEventListener("click", function (e) { var b = e.target.closest("button"); if (!b || !V) return; st.mode = b.dataset.m; markMode(); rebuild(false); if (st.sel >= 0 && !followsEnd()) scrollToRow(st.sel); });
    el.rmNoise.addEventListener("click", function () { if (!V) return; st.noise = !st.noise; st.nz = "mine"; rebuild(false); if (st.sel >= 0 && !followsEnd()) scrollToRow(st.sel); });
    el.rmHits.addEventListener("click", function () { if (!V) return; st.hitsOnly = !st.hitsOnly; st.rev = st.live || st.hitsOnly; loud(true); rebuild(true); });
    // (how many more lines have the text of the find box only as a field name: a click shows them too)
    el.rmFn = document.createElement("button"); el.rmFn.type = "button"; el.rmFn.className = "chip2b"; el.rmFn.hidden = true; el.rmFind.insertAdjacentElement("afterend", el.rmFn);
    el.rmFn.addEventListener("click", function () { if (!V) return; st.fnames = !st.fnames; loud(true); rebuild(true); });
    var ft = 0; el.rmFind.addEventListener("input", function () { clearTimeout(ft); ft = setTimeout(function () { if (V) setFind(U.low(el.rmFind.value.trim())); }, 220); });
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
      var b = e.target.closest("[data-line]"); if (b) { goLine(+b.dataset.line); return; }   // (never data-go: app.js takes that name as a page to open)
      if (e.target.closest("[data-full]")) { var f = txt[st.line]; if (f) f.bad = false; showLine(st.line); }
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
    V.ki = Object.create(null); V.fams = []; V.kFam = new Uint8Array(kt.length); V.kNoise = new Uint8Array(kt.length);
    for (i = 0; i < kt.length; i++) {
      var nm = kt[i], f = window.GVL ? GVL.fam(nm) : "other"; V.ki[nm] = i;
      if (fi[f] == null) { fi[f] = V.fams.length; V.fams.push(f); }
      V.kFam[i] = fi[f]; V.kNoise[i] = D.isNoiseName(nm) ? 1 : 0;
    }
  }
  // the time of a line on this PC's clock, and its tip (the game's UTC, and how far into the file it is)
  function clk(l) { return V.t0 ? U.hms(V.t0 + V.t[l]) : U.clock(V.t[l]); }
  function clkTip(l) { return (V.t0 ? U.when(V.t0 + V.t[l]) + " " : "") + T("jl.time.into", { t: U.clock(V.t[l]) }); }
  function tm(l) { return '<span class="tm" title="' + U.esc(clkTip(l)) + '">' + clk(l) + '</span>'; }
  function kname(l) { return V.kt[V.kind[l]] || ""; }
  function famOf(l) { return V.fams[V.kFam[V.kind[l]]]; }
  function idx() { var i = D.byName[V.name]; return i == null ? -1 : i; }

  /* open one volume. opts.q = the question (the lines it found are marked), opts.line = a line to select, opts.mode, opts.hitsOnly */
  R.open = function (i, opts) {
    if (!el.room) init();
    opts = opts || {}; var name = D.names[i], tok = ++token, pv = opts.keepView ? st : null; if (!name) return;
    st = fresh(); st.mode = opts.mode || "runs"; if (pv) { st.mode = pv.mode; st.noise = pv.noise; st.off = pv.off; } qSaved = opts.q || null; onClose = opts.onClose || null; hitSet = null; findSet = null; V = null; err = "";
    st.rev = st.live = !!(D.live && D.live.wants && D.live.wants(i)); ord = null; inv = null;   // (Live is on and this is the newest Journal: the newest line is shown first)
    txt = {}; txtN = 0; asked = {}; queue = []; busy = false; vis = {};
    el.rmFind.value = ""; markMode(); el.rmName.textContent = name; el.rmSub.textContent = T("jl.room.opening"); el.rmBadges.innerHTML = ""; el.rmFams.innerHTML = ""; el.rmHits.hidden = true; el.rmFn.hidden = true; el.rmCount.textContent = "";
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
    var keep = { q: qSaved, onClose: onClose }; st = fresh(); st.rev = st.live = !!(D.live && D.live.wants && D.live.wants(i)); ord = null; inv = null; txt = {}; txtN = 0; asked = {}; queue = []; busy = false; hitSet = null; findSet = null;
    el.rowsSp.innerHTML = '<div class="kind-empty">' + U.esc(T("jl.room.opening")) + '</div>'; qSaved = keep.q;
    load(name, true, tok, performance.now(), i, {});
  }
  function subText(i) {
    var dt = new Date((V.t0 || D.t0[i] || 0) * 1000), dur = V.n ? Math.round(V.t[V.n - 1] / 60) : 0;
    el.rmSub.title = U.when(dt / 1000);
    return U.date(dt) + " · " + U.hhmm(dt) + " (" + T("jl.time.note") + ") · " + U.dur(dur) + " · " + T("jl.room.lines", { n: U.n(V.n) }) + " · " + U.bytes(V.size);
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
  // Two marks per line: HIT (what the game wrote has the words) and NAME (only a field name has them). A question that found lines by field names only, or a
  // book opened from that list, marks those too (st.names); the find box does the same on its own (st.fnames) and says how many it left out.
  // A mark set knows how many lines it was asked for (upTo): when the Journal grows only the new lines are asked, so it costs next to nothing.
  var HIT = 1, NAME = 2, RETRY = [300, 700, 1500, 3000], fm = null;   // fm: the marks of what is in the find box
  function marks(q, done) { var tz = D.zone(q.words); if (tz) q.tz = tz; return { q: q, done: done, a: new Uint8Array(V.n), upTo: 0, hits: 0, names: 0, busy: false, more: false, tm: 0, fails: 0, off: false }; }
  function counts(m) { var i, h = 0, n = 0; for (i = 0; i < m.a.length; i++) if (m.a[i] === HIT) h++; else if (m.a[i] === NAME) n++; m.hits = h; m.names = n; }
  function isIn(m, l, names) { var x = m.a[l]; return x === HIT || names && x === NAME; }
  // the marks from line `upTo` on; m.done(changed) when they are in. The game or another program may hold the file for a moment: it is asked again a few times, and
  // nothing is said about the answer until then. m.done(false, true): it could not be read at all
  function match(m) {
    if (m.busy) { m.more = true; return; }
    m.busy = true; m.more = false; clearTimeout(m.tm); var tok = token, from = Math.max(0, m.upTo - 1);   // (the last line may have been half written)
    var again = function (ms) { clearTimeout(m.tm); m.tm = setTimeout(function () { if (tok === token && V && !m.off) match(m); }, ms); };
    var failed = function () { if (tok !== token || !V || m.off) return; var ms = RETRY[m.fails++]; if (ms) again(ms); else { m.fails = 0; m.done(false, true); } };
    D.invoke("jlib_vmatch", { name: V.name, q: m.q, from: from }).then(function (r) {
      m.busy = false; if (tok !== token || !V || m.off) return;
      if (r && r.ok) {
        m.fails = 0; var a = new Uint8Array(V.n), l, was = m.upTo, changed = !was; a.set(m.a.subarray(0, Math.min(from, m.a.length)));
        r.hits.forEach(function (h) { if (h < V.n) a[h] = HIT; }); r.names.forEach(function (h) { if (h < V.n) a[h] = NAME; });
        for (l = from; !changed && l < a.length; l++) changed = a[l] !== (m.a[l] || 0);
        m.a = a; m.upTo = Math.min(r.n, V.n); counts(m); if (m.upTo > was && m.upTo < V.n) m.more = true;   // (the room has more lines than were looked at)
        m.done(changed);
      } else { failed(); return; }
      if (m.more) { m.more = false; again(300); }
    }).catch(function () { m.busy = false; failed(); });
  }
  function hitsOf(names) { var m = hitSet, i; for (i = m.a.length - 1; i >= 0; i--) if (isIn(m, i, names)) return i; return -1; }   // (the newest one)
  function askHits(tok, opts) {
    var firstTime = true, m = marks(qSaved, function (changed) {
      if (!firstTime) { if (changed) remark(); return; }
      firstTime = false; hitSet = m; if (!m.hits && m.names) st.names = true;
      st.hitsOnly = !!(opts && opts.hitsOnly) && hitsOf(st.names) >= 0; st.rev = st.live || st.hitsOnly; loud(true);   // (the found lines alone are the list of the page going on: the newest first, with Live off too)
      rebuild(false);
      var l = opts && opts.line != null ? opts.line : hitsOf(st.names);
      if (l >= 0) goLine(l); else if (ra.length) select(firstRow(), ra[firstRow()]);
    });
    st.names = !!(opts && opts.byName); match(m);
  }
  // a line that was asked for is never hidden as noise: with only the found lines on, or a text in the find box, the noise events are shown when one of them is
  // found, and hidden again afterwards. The reader's own click on the noise button stands until the next thing asked (`anew`).
  function loud(anew) {
    if (anew && st.nz === "mine" && !st.noise) st.nz = "";
    var need = function (m, names) { for (var l = 0; l < m.a.length; l++) if (V.kNoise[V.kind[l]] && isIn(m, l, names)) return true; return false; };
    var on = !!(st.hitsOnly && hitSet && need(hitSet, st.names) || long(st.find) && findSet && need(findSet, st.fnames));
    if (on && !st.noise && !st.nz) { st.noise = true; st.nz = "auto"; } else if (!on && st.nz === "auto") { st.noise = false; st.nz = ""; }
  }
  // the marks changed while the Journal grew: the reader's place stays, the rows are painted again
  function remark() {
    if (hitSet && !hitSet.hits && hitSet.names) st.names = true;
    if (findSet && !findSet.hits && findSet.names) st.fnames = true;
    var bottom = atBottom(), held = !bottom && ra.length ? anchor() : null;
    loud(false); rebuild(false); if (bottom && followsEnd()) R.toBottom(); else if (held) hold(held);
  }
  function long(s) { return s.length > 1 || !!s && D.typed(s).words.length > 0; }   // (two letters, or one sign of a script whose signs are words)
  function relight() { if (st.line >= 0) { showLine.at = -1; showLine(st.line); } }   // (the open line lights what is in the find box too)
  function setFind(s) {
    noFind(); st.find = s;
    if (!long(s)) { st.finding = false; loud(true); rebuild(true); relight(); return; }
    st.finding = true; el.rmCount.textContent = T("jl.room.searching");
    var firstTime = true, m = fm = marks({ words: D.findWords(s), shown: D.shownFor([s]) }, function (changed, bad) {
      if (bad) { if (firstTime) { st.finding = false; st.bad = true; rebuild(false); } return; }   // (all lines are shown, with a word that the box was not answered; the next line of the game asks again)
      if (!firstTime) { if (changed) remark(); return; }
      firstTime = false; st.finding = st.bad = false; findSet = m; if (!m.hits && m.names) st.fnames = true;
      loud(true); rebuild(true); relight();
    });
    match(m);
  }
  // the find box is empty, or has another text: what was asked for it is not waited for any more
  function noFind() { if (fm) { fm.off = true; clearTimeout(fm.tm); fm = null; } st.find = ""; st.fnames = st.finding = st.bad = false; findSet = null; }

  /* ---------- the rows: filter, then fold (runs, episodes) ---------- */
  function rebuild(resetScroll, sig) {
    if (sig == null) sig = sigSel();
    var t0 = performance.now(), n = V.n, kd = V.kind, ts = V.t, l, k, noiseN = 0, fi = [], finding = long(st.find) && findSet, hs = st.hitsOnly && hitSet, keepEnd = !!(st.end && D.live && D.live.active());
    for (l = 0; l < n; l++) {
      k = kd[l];
      if (V.kNoise[k]) { if (!st.noise) { noiseN++; continue; } }
      if (st.off[V.fams[V.kFam[k]]]) continue;
      if (hs && !isIn(hitSet, l, st.names)) continue;
      if (finding && !isIn(findSet, l, st.fnames)) continue;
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
            var cnt = Object.create(null), ord = [];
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
    if (hitSet) {
      var hc = hitSet.hits + (st.names ? hitSet.names : 0); el.rmHits.hidden = !hc && !st.hitsOnly;
      el.rmHits.textContent = T(st.hitsOnly ? "jl.room.hits.only" : "jl.room.hits.show", { n: U.n(hc) }); el.rmHits.classList.toggle("on", st.hitsOnly);
    }
    var fn = finding && findSet.names > 0; el.rmFn.hidden = !fn;
    if (fn) { el.rmFn.textContent = T("jl.room.fn", { n: U.n(findSet.names) }); el.rmFn.title = T("tip.jl.room.fn"); el.rmFn.classList.toggle("on", st.fnames); }
    el.rmCount.textContent = st.finding ? T("jl.room.searching") : st.bad ? T("jl.q.err") : T("jl.room.count", { rows: U.n(ra.length), lines: U.n(c), total: U.n(n) });
    el.rmCount.title = T("tip.jl.room.count", { ms: U.ms(foldMs), vis: Math.ceil(el.rows.clientHeight / ROW) }) + (noiseN ? " " + T("tip.jl.room.count.noise", { n: U.n(noiseN) }) : "");
    if (resetScroll) el.rows.scrollTop = 0;
    if (keepEnd) el.rows.scrollTop = st.rev ? 0 : el.rows.scrollHeight;   // (Live and the reader at the end, or at the top when the newest line is shown first: that place stays in view)
    first = -1;
    if (!ra.length) { pool.forEach(function (x) { x.remove(); }); pool = []; el.rowsSp.innerHTML = '<div class="kind-empty">' + U.esc(T(st.finding ? "jl.room.searching" : "jl.room.none")) + '</div>'; }
    else { var ke = el.rowsSp.querySelector(".kind-empty"); if (ke) { el.rowsSp.innerHTML = ""; pool = []; } paint(true); }
    drawMini();
    st.sel = st.line >= 0 ? rowOfLine(st.line) : -1; if (st.sel >= 0 && ra.length) paint(true);
    // the detail pane is made again only when what it shows changed (the row of its line folds other lines now, a link has a target)
    if (st.line >= 0 && sigSel() !== sig) { var ds = el.detail.scrollTop; showLine(st.line); el.detail.scrollTop = ds; }
  }

  /* ---------- line texts (read on demand) ---------- */
  function put(l, text, size, made) {
    if (txtN > TXT_CAP) { var keep = txt[st.line]; txt = {}; txtN = 0; if (keep) { txt[st.line] = keep; txtN = 1; } }
    if (txt[l] === undefined) txtN++;
    txt[l] = { raw: text, size: size, j: undefined, made: made || "" };   // (made: the name GRAVITAS worked out for a Thargoid kill)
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
      r.rows.forEach(function (x) { put(x[0], x[1], x[2], x[3]); delete asked[x[0]]; });
      batch.forEach(function (l) { delete asked[l]; });
      paint(true); if (st.line >= 0 && txt[st.line] && !showLine.done) showLine(st.line);
      pump();
    }).catch(function () { busy = false; batch.forEach(function (l) { delete asked[l]; }); });
  }
  // a line too long for the rows is read whole when it is the one that is looked at. When that fails the pane says so and has a button
  function loadFull(l) {
    var e = txt[l]; if (!V || l < 0 || !e || e.asked) return; e.asked = true; var tok = token, no = function () { if (tok !== token || !V) return; e.asked = false; e.bad = true; if (st.line === l) showLine(l); };
    D.invoke("jlib_line", { name: V.name, n: l }).then(function (r) {
      if (tok !== token || !V) return;
      if (r && r.ok) { txt[l] = { raw: r.text, size: r.text.length, j: undefined, full: true, made: txt[l] && txt[l].made || "" }; if (st.line === l) showLine(l); } else no();
    }).catch(no);
  }

  /* ---------- the virtual list: a handful of rows, moved and refilled as you scroll ---------- */
  function rowHtml(r) {
    var a = ra[r], nm = kname(a), t = rt[r], e = txt[a], j, ev = nm || T("jl.room.noevent"), sm = "";
    if (t === 2) {
      var p = rs[r].split("|"), cls = p[1] ? p[0] : "F", sum = rs[r].slice(rs[r].indexOf("|") + 1);
      return '<span class="cv">›</span>' + U.svg(EPICON[p[0]]) + tm(a) + '<span class="ev">' + U.esc(T("jl.ep." + p[0])) + ' · ' + U.dur(Math.max(1, Math.round((V.t[rb[r]] - V.t[a]) / 60))) + '</span><span class="sm">' + U.esc(sum) + '</span><span class="xn">' + T("jl.room.lines", { n: U.n(rn[r]) }) + '</span>';
    }
    if (e) {
      j = parsed(e);
      if (j) sm = U.say(j); else if (e.raw == null) sm = T("jl.room.large", { size: U.bytes(e.size) }); else sm = e.raw.slice(0, 160);
    }
    if (rt[r] === 1 || rt[r] === 3 && rn[r] > 1) sm = (sm ? sm + "  " : "") + T("jl.room.until", { t: clk(rb[r]) });
    return tm(a) + U.svg(nm) + '<span class="ev">' + U.esc(ev) + '</span>' + (e && e.made ? D.madeChip(nm, e.made) : "") + '<span class="sm">' + U.esc(sm) + '</span>' + (rn[r] > 1 ? '<span class="xn">×' + U.n(rn[r]) + '</span>' : "");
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
      d2.className = "rw" + (t === 2 ? " ep" + (st.open[a] ? " open" : "") : t === 3 ? " ch" : "") + (r === st.sel ? " sel" : "") + (hitSet && a < hitSet.a.length && isIn(hitSet, a, st.names) ? " hit" : "");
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
  // the place of the first number that is not below `x` in a list that goes up
  function firstIn(list, x) { var lo = 0, hi = list.length; while (lo < hi) { var m = (lo + hi) >> 1; if (list[m] < x) lo = m + 1; else hi = m; } return lo; }
  function goLine(l) {
    var r = rowOfLine(l);
    if (r < 0 && (st.hitsOnly || st.find || Object.keys(st.off).some(function (x) { return st.off[x]; }) || !st.noise)) { st.hitsOnly = false; st.rev = st.live; noFind(); el.rmFind.value = ""; st.off = {}; st.noise = true; rebuild(false); r = rowOfLine(l); }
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
        if (Array.isArray(v)) { v.slice(0, 6).forEach(function (x, q) { if (x && typeof x === "object") h += tree(x, dep + 1) + '<div style="height:3px"></div>'; else h += '<div class="kv" style="padding-left:' + (dep + 1) * 12 + 'px"><i>' + q + '</i><span>' + U.esc(x) + '</span></div>'; });
          if (v.length > 6) h += '<div class="kv" style="padding-left:' + (dep + 1) * 12 + 'px"><i>\u2026</i><span>+' + U.n(v.length - 6) + '</span></div>'; }   // (all of it stands in the line above)
        else h += tree(v, dep + 1);
      } else h += '<div class="kv" style="padding-left:' + dep * 12 + 'px"><i>' + U.esc(k) + '</i><span>' + U.esc(v) + '</span></div>';
    });
    return h;
  }
  // the line as the game wrote it, all of it, with what was asked for lit up. A typed day or time is this PC's, so the game's own clock at the start is not lit for it
  function rawHtml(e) {
    var q = qSaved || {}, find = long(st.find) ? D.findWords(st.find) : [], ws = (q.words || []).concat(find), m = D.say.marks(D.say.lights({ words: ws, fields: q.fields, systems: q.systems, stations: q.stations }));
    var cut = ws.some(D.isClock) && !ws.some(D.isUtc) ? /^\s*\{\s*"timestamp"\s*:\s*"[^"]*"/.exec(e.raw) : null, a = cut ? cut[0].length : 0;
    return '<div class="sec">' + U.esc(T("jl.room.asgame")) + '</div><pre class="rawl" tabindex="0">' + U.esc(e.raw.slice(0, a)) + D.say.lit(e.raw.slice(a), m) + '</pre>';
  }
  function showLine(l) {
    var was = el.detail.querySelector(".rawl"), top = was && showLine.at === l ? was.scrollTop : -1; showLine.at = l;
    paintLine(l); var p = el.detail.querySelector(".rawl"), ms = p ? p.querySelectorAll("mark") : [], i, mk = null, said = {}; if (!p) return;
    // (every word that was asked for should be on the screen at once: the box starts at the first one that the part seen without scrolling does not have)
    for (i = 0; i < ms.length && !mk; i++) { var w = U.low(ms[i].textContent); if (ms[i].offsetTop < p.clientHeight - 20) said[w] = 1; else if (!said[w]) mk = ms[i]; else if (i > 400) break; }
    if (top >= 0) p.scrollTop = top; else if (mk) p.scrollTop = mk.offsetTop - p.clientHeight / 3;
  }
  function paintLine(l) {
    showLine.done = false;
    if (!V || l == null || l < 0) { el.detail.innerHTML = '<div class="kind-empty">' + U.esc(T("jl.room.pick")) + '</div>'; return; }
    var nm = kname(l), e = txt[l], r = st.sel, h = "", j = e ? parsed(e) : null;
    h += '<h3>' + U.svg(nm) + U.esc(nm || T("jl.room.noevent")) + '</h3><div class="meta">' + U.esc(T("jl.room.lineof", { l: U.n(l + 1), n: U.n(V.n) })) + (V.t0 ? " · " + U.esc(U.when(V.t0 + V.t[l])) : "") + " " + U.esc(T("jl.time.into", { t: U.clock(V.t[l]) })) + '</div>';
    if (!e) { need([l]); h += '<div class="kind-empty">' + U.esc(T("jl.room.loading")) + '</div>'; el.detail.innerHTML = h; return; }
    showLine.done = true;
    if (j) { var say = U.say(j); if (say) h += '<div class="say" title="' + U.esc(T("tip.jl.room.say")) + '">' + U.esc(say) + '</div>'; }
    if (e.raw != null) h += rawHtml(e);
    else if (!e.bad) { loadFull(l); h += '<div class="kind-empty">' + U.esc(T("jl.room.loading")) + '</div>'; }
    else h += '<div class="why"><b>' + U.esc(T("jl.room.large", { size: U.bytes(e.size) })) + '</b>' + U.esc(T("jl.room.large.hint")) + '<br><button class="btn ghost sm" data-full="1" title="' + U.esc(T("tip.jl.room.large.load")) + '">' + U.esc(T("jl.room.large.load")) + '</button></div>';
    if (e.made) h += '<div class="made">' + D.madeChip(nm, e.made) + '<span>' + U.esc(T("tip.jl.made.kill")) + '</span></div>';
    if (r >= 0 && rn[r] > 1) {
      h += '<div class="sec">' + U.esc(T("jl.room.folds", { n: U.n(rn[r]) })) + '</div><div class="fold">';
      // (the lines that are left with every filter, from the first to the last one of the row: those are what the row counted)
      for (var x = firstIn(vl, ra[r]), end = Math.min(x + 40, x + rn[r]); x < end; x++) { var q = vl[x]; h += '<button data-line="' + q + '" title="' + U.esc(clkTip(q)) + '">' + clk(q) + ' · ' + U.esc(kname(q)) + '</button>'; }
      h += '</div>';
    }
    var lk = links(l); if (lk.length) { h += '<div class="sec">' + U.esc(T("jl.room.linked")) + '</div><div class="lk">'; lk.forEach(function (x) { h += '<button class="btn ghost sm" data-line="' + x[1] + '">' + U.esc(T(x[0])) + '</button>'; }); h += '</div>'; }
    if (D.PATCH_EVENTS.indexOf(nm) >= 0) {
      var vi = idx(), later = vi >= 0 && D.verAtLeast(D.vers[D.ver[vi]], D.PATCH_VERSION);
      h += '<div class="why real"><b>' + U.esc(T(later ? "jl.patch.since" : "jl.patch.changed", { v: D.PATCH_VERSION })) + ' <span class="jtag real">' + U.esc(T("jl.tag.notes")) + '</span></b>' + U.esc(T("jl.patch." + nm)) + '</div>';
    }
    if (j) h += '<div class="sec">' + U.esc(T("jl.room.fields")) + '</div>' + tree(j, 0);
    else if (e.raw != null) h += '<div class="why"><b>' + U.esc(T("jl.room.notjson")) + '</b>' + U.esc(T("jl.room.notjson.hint")) + '</div>';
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
    if (!V || !st) return; st.live = !!flag; flag = flag || st.hitsOnly; if (!!st.rev === !!flag) return;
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
    gen++; kindTables(); famCounts(); rebuild(false, sig); headLive();
    if (held) hold(held);   // (the newest line is shown first and the reader is lower down: what they read does not move)
    if (st.line >= 0 && lostSel) { var ds = el.detail.scrollTop; showLine(st.line); el.detail.scrollTop = ds; }
    if (wasBottom) R.toBottom();
    if (n > oldN) { if (hitSet) match(hitSet); if (fm) match(fm); }   // (the new lines are looked at too)
    return { added: Math.max(0, (vl ? vl.length : 0) - before), bottom: wasBottom };
  };
  /* ---------- the strip: the whole volume in one picture ---------- */
  function drawMini() {
    if (!V || !el.mini) return;
    var cv = el.mini, dpr = window.devicePixelRatio || 1, W = cv.clientWidth, H = 40; if (!W) return;
    if (cv.width !== Math.round(W * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
    var x = cv.getContext("2d"); x.setTransform(dpr, 0, 0, dpr, 0, 0); x.clearRect(0, 0, W, H);
    var B = Math.max(20, Math.min(160, Math.floor(W / 4))), cnt = new Uint16Array(B), hit = new Uint16Array(B), tot = V.t[V.n - 1] || 1, i, mx = 1;
    for (i = 0; i < vl.length; i++) { var b = Math.min(B - 1, Math.floor(V.t[vl[i]] / tot * B)); cnt[b]++; if (hitSet && vl[i] < hitSet.a.length && isIn(hitSet, vl[i], st.names)) hit[b]++; }
    for (i = 0; i < B; i++) if (cnt[i] > mx) mx = cnt[i];
    var bw = W / B; x.fillStyle = "rgba(255,106,213,.55)";
    for (i = 0; i < B; i++) { var hh = Math.sqrt(cnt[i] / mx) * (H - 8); x.fillRect(i * bw, H - 2 - hh, Math.max(1, bw - 1), hh); }
    if (hitSet) { x.fillStyle = "#6ae8ff"; for (i = 0; i < B; i++) if (hit[i]) x.fillRect(i * bw, 0, Math.max(2, bw - 1), 5); }
    var f = Math.floor(el.rows.scrollTop / ROW), e = Math.min(ra.length - 1, f + Math.ceil(el.rows.clientHeight / ROW));
    if (ra.length) { var ta = V.t[ra[rowAt(Math.max(0, Math.min(ra.length - 1, f)))]], tb = V.t[ra[rowAt(Math.max(0, e))]], xa = Math.min(ta, tb) / tot * W, xb = Math.max(ta, tb) / tot * W; x.strokeStyle = "rgba(255,255,255,.9)"; x.lineWidth = 1.5; x.strokeRect(xa + .5, 1.5, Math.max(4, xb - xa), H - 3); }
  }
})();
