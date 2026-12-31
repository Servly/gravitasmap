"use strict";
// GRAVITAS Detailed Logbook (the Journal library), part 4: the ONE page. One search box, and under it every line of every Journal, newest first.
// This file has the box (typed words, chips, suggestions, the game version), the start and loading cards, how far back, the folders, the calendar and the comparison of
// two versions (panels behind buttons over the list), and who may ask when. The list and the answer of a question are jl-history.js's, what an answer adds up to is
// jl-find.js's, the blocks of figures (merits) are jl-pages.js's.
// Rust keeps the directory (one small record per Journal file) and answers the questions. Nothing is read until the player presses "Read all my Journal files" (after
// that the tab reads by itself when it is opened), nothing runs while it is hidden, and a while after it was left Rust lets go of what it held.
// The box asks as you type (about 0.2 s after the last key, from two letters on). The game's Journal files (and the folders the player adds) are only read.
(function () {
  var D = window.JLD, U = D.U, T = D.T, CAL = window.JLCAL, ROOM = window.JLROOM, LIST = D.history, JL = window.JL = {};
  var $ = function (id) { return document.getElementById("jl" + id.charAt(0).toUpperCase() + id.slice(1)); }, REDUCED = matchMedia("(prefers-reduced-motion: reduce)").matches;
  var IDLE_AFTER = 120000, PULL_BUSY = 1000, PULL_CALM = 5000, PULL_LIVE = 1000;   // (PULL_LIVE: while the reading room's Live is on or the calendar is open, the counts follow the newest Journal within a second)
  var el = {}, H = null, cur = "", tabOn = false, booted = false, inited = false, timer = 0, idleT = 0, pulling = false, pendingLib = null, hadData = false, firstShow = true, STILL = false;   // STILL: a refresh of what is already shown (the newest Journal grew): nothing slides or pops in again, it would look like a blink
  var DIR = { rev: 0, scanning: false, done: 0, total: 0, noFolder: false, bytes: 0, ms: 0, read: 0, err: "", got: false, enabled: null, folders: [], days: 0, older: 0 };
  var RANGES = [7, 30, 90, 182, 365, 0], RESET = false;   // how far back the library reads, in days (0: everything). RESET: another time was chosen, the page is made again as new once the look is over
  var PAL = [], LV = { k: "lib" }, VER = -1, chips = [], QV = { active: false }, sugg = [], dirSugg = [], sIdx = -1, sSeq = 0, sT = 0, SEL = null, shown = 24, curLens = "all", PA = -1, PB = -1;
  var FILL = false, FILLD = false, FILLED = false, FILLAT = 0, CARDAT = 0, FILLT = 0, FILLS = 0, ASKED = false, LSIG = "", TOT = 0;   // FILL: the first read of the library is going on (a card in the middle of the page, nothing else drawn). FILLD: it is over and the card says so for a moment. FILLED: it has happened once. ASKED: the player asked for a look (Check for new files, a folder added or taken away). LSIG: the last finished look the side note knows. TOT: the side note's hide timer
  var HOLD_MIN = 700, CARD_MIN = 1200, CARD_AFTER = 400, BIGLOOK = 10;   // the card says "all read" for at least 0.7 s and shows for at least 1.2 s in all (a read that takes 0.2 s must not flash a card in and out); a tab that opens by itself shows the card only when the read takes longer than 0.4 s (and asks every 0.12 s at first, to know); a look that reads this many files or more is worth a side note even when nobody asked
  var CALON = false, CALDUE = true, VOLS = false, CMP = false, DREW = false;   // the panels over the list: calendar (CALDUE: it has to be drawn anew when it opens), Journals, comparison. DREW: the page has been drawn with the library it has
  var LEFT = [], ONE = "";   // what of the typed text is not looked for, and a single letter or digit that waits for Enter (D.typed)
  function split(tx) { var w = D.typed(tx, chips.length > 0 || VER > 0); LEFT = w.left; ONE = w.one; return w.words; }
  function unsplit() { LEFT = []; ONE = ""; }
  var LW = [], LT = 0, MINPT = 3000;   // LW: the words typed in the box that the library is looking for right now (no chip yet)
  var COST = { open: 0, sugg: 0, rtt: 0 };

  /* ---------- starting, showing, hiding ---------- */
  JL.start = function (h) {
    H = h; D.start(h);
    ["q", "qChips", "qClear", "sugg", "tryRow", "qStat", "qLine", "qBar", "qBarWrap", "qStop", "crumbs", "years", "viewSw", "lens", "legend", "below", "cost", "tip", "scroll", "cv", "spacer", "rib", "arch", "patch", "cmp", "missing", "chips2", "hist", "bCal", "bVols", "bCmp", "body", "empty", "load", "loadH", "loadN", "loadBar", "loadSub", "toast", "toastT", "toastB",
      "stVol", "stVolIn", "stLines", "stLinesIn", "stSize", "stSizeIn", "stSpan", "stSpanT", "stSpanIn", "start", "startBtn", "folders", "folders2", "find", "lib", "libT", "libFolders", "libAgain", "libClose", "libPanel", "range", "range2", "range3", "suggMore"].forEach(function (id) { el[id] = $(id); });
    if (!el.q) return;
    booted = true; LIST.start({ changed: listChanged, moved: listMoved, text: function (ws) { asText(ws); runQuery(); } }); texts();
    Array.prototype.forEach.call(document.querySelectorAll('.tabs[data-scope="logbook"] .tab'), function (b) { b.addEventListener("click", function () { JL.tab(b.dataset.tab); }); });
    document.addEventListener("visibilitychange", function () { check(); });
  };
  // the page the app shows now (app.js go())
  JL.view = function (v) { cur = v; check(); };
  // the tab of the Logbook page (the app's tab buttons call this through their own click)
  JL.tab = function (which) { tabOn = which === "detail"; check(); };
  function shownNow() { return booted && cur === "logbook" && tabOn && !document.hidden; }
  D.shown = shownNow;   // (the Live mode of the reading room asks nothing while this is false)
  // the list and the figures ask only while this page is on the screen with a library that has been read
  function listState() {
    var on = shownNow() && !!D.n && DREW && !FILL && DIR.enabled !== false; if (on) LIST.show(); else LIST.hide();
    if (D.page) D.page.state(shownNow() && !FILL, { got: DIR.got, enabled: DIR.enabled, n: DREW ? D.n : 0, scanning: DIR.scanning, days: DIR.days, older: DIR.older, err: DIR.err, noFolder: DIR.noFolder });
  }
  function check() {
    if (!booted) return;
    if (shownNow()) {
      clearTimeout(idleT); idleT = 0;
      if (!inited) boot();
      if (pendingLib) { var r = pendingLib; pendingLib = null; applyLib(r); }
      if (FILL && FILLD) fillEnd();
      if (CALON && CALDUE && DREW) calDraw(true);   // (left for a while with the calendar open: it had let go of its picture)
      listState(); pull(false);
      if (ROOM.isOpen() && D.live) D.live.sync();   // (the page shows again: a Live room catches up at once)
    } else {
      clearTimeout(timer); timer = 0; toastOff(true); listState();
      if (ROOM.isOpen() && !(cur === "logbook" && tabOn)) ROOM.close(true);
      if (inited && !idleT) idleT = setTimeout(function () { idleT = 0; if (!shownNow()) idle(); }, IDLE_AFTER);
    }
  }
  // left for a while: Rust lets go of the opened volumes and the last answer (the directory stays, it is small)
  function idle() {
    if (ROOM.isOpen()) ROOM.close(true);
    D.invoke("jlib_idle", {}).catch(function () {});
    if (CALUP) { CAL.release && CAL.release(); CALDUE = true; }
  }
  function boot() {
    inited = true; PAL = U.pal(); wire(); if (hadData) dataChanged(false);
    addEventListener("gv-theme", function () { PAL = U.pal(); if (D.n) { D.find.reset(); if (CALON) { legend(); renderBelow(); } D.find.render(); } });   // (a new theme: the colours of the legend and the cards are read again)
  }

  /* ---------- the panels over the list ---------- */
  // the calendar is made when it is opened for the first time (a canvas that is not shown has no size, and most questions need none)
  var CALUP = false;
  function calUp() {
    if (CALUP) return; CALUP = true;
    CAL.init({ canvas: el.cv, scroll: el.scroll, spacer: el.spacer, rib: el.rib, on: {
      onHover: tip, onRib: ribTip, onFrame: function () { updateCost(); },
      onVer: function (v) { if (v === 0) return; VER = VER === v ? -1 : v; CAL.setVer(VER); runQuery(); },
      onZoom: zoom,
      onPick: function (h) {
        if (h.lab === "year") go({ k: "year", Y: h.v });
        else if (h.lab === "month") go({ k: "month", Y: LV.Y, M: h.v });
        else if (h.lab === "week") selectDays(h.days, T("jl.week"));
        else if (h.d != null) selectDays([h.d]);
        else if (h.f != null) { CAL.setSel({ f: h.f }); openRoom(h.f); }
      } } });
  }
  function calDraw(soft) {
    if (!CALON || !D.n) { CALDUE = true; return; } calUp(); CALDUE = false;
    if (!soft || (LV.k === "lib" && D.yMax === D.yMin)) LV = D.yMax > D.yMin ? { k: "lib" } : { k: "year", Y: D.yMax };
    CAL.setData(LV, !!soft); CAL.setVer(VER); stats(!soft); crumbs(); legend(); lensBar(); remapQuery(); renderBelow(); updateCost();
  }
  function panel(which) {
    if (which === "cal") { CALON = !CALON; vis(el.arch, CALON); if (CALON) { if (CALDUE) calDraw(false); else { remapQuery(); renderBelow(); stats(false); } } else el.tip.hidden = true; }
    else if (which === "vols") { VOLS = !VOLS; D.find.render(); }
    else { CMP = !CMP; vis(el.cmp, CMP); if (CMP) renderPatches(); }
    panels(); again(); LIST.fit();
  }
  function panels() { [[el.bCal, CALON], [el.bVols, VOLS], [el.bCmp, CMP]].forEach(function (x) { x[0].classList.toggle("on", x[1]); x[0].setAttribute("aria-expanded", x[1] ? "true" : "false"); }); }

  /* ---------- the directory: asked from Rust while the page is shown ---------- */
  var FAST = 0;   // after the player asked for a look (a folder added or removed, "Check for new files") the next few answers come quickly, so the change is on screen at once
  function pull(force) {
    if (pulling || !shownNow()) return; pulling = true; var t0 = performance.now(); if (force) FAST = 4;
    D.invoke("jlib_dir", { rev: DIR.rev, force: !!force, live: liveNow() }).then(function (r) {
      pulling = false; COST.rtt = performance.now() - t0; DIR.err = "";
      if (!r) return;
      var first = !DIR.got, fresh = !D.n;   // (fresh: nothing of the library was on the page before this answer)
      DIR.scanning = !!r.scanning; DIR.done = r.done || 0; DIR.total = r.total || 0; DIR.noFolder = !!r.no_folder; DIR.ms = r.ms || 0; DIR.read = r.read || 0; DIR.got = true;
      DIR.enabled = r.enabled !== false; if (r.folders) { DIR.folders = r.folders; foldRows(); }
      DIR.days = r.days || 0; DIR.older = r.older || 0; rangeRows();
      if (DIR.enabled && !FILL && !FILLED && fresh && DIR.scanning) fillBegin(false);   // (a tab that opens by itself on a library that is not read yet)
      if (r.lib) { if (r.figs) D.figs = r.figs; DIR.rev = r.rev; DIR.bytes = r.bytes || 0; if (shownNow()) applyLib(r); else pendingLib = r; }
      fillTick(); progress(); lookNote(first); if (DIR.enabled) again();   // (not started: nothing changes by itself, so nothing is asked again)
      if (RESET && !DIR.scanning && !FILL && DIR.enabled && shownNow()) { RESET = false; dataChanged(false); }
    }).catch(function (e) { pulling = false; DIR.err = String(e && e.message || e); fillStop(); progress(); again(); });
  }
  function liveNow() { return !!(D.live && D.live.on && D.live.on()); }
  function again() {
    clearTimeout(timer); if (!shownNow()) return;
    var ms = PULL_CALM;
    if (FAST > 0) { FAST--; ms = 500; }   // (the quick pace after the player asked for a look, so the change is on screen at once)
    else if (FILL) ms = performance.now() - FILLAT < 800 ? 120 : 500;   // (quick at first: a read that takes 0.2 s must be seen as over before the card would show)
    else if (ASKED && DIR.scanning) ms = 500;
    else if (DIR.scanning && DIR.total - DIR.done > 3) ms = PULL_BUSY;   // (not for a look that finds one file grown)
    else if (DIR.scanning) ms = 700;   // (this question started a look at the folders: what it finds, a new Journal for one, is in the next answer, so that one is not left for later)
    else if (liveNow() || CALON) ms = Math.max(PULL_LIVE, COST.rtt * 20);   // (a big library is a big answer: never more than a twentieth of the time)
    timer = setTimeout(function () { pull(false); }, ms);
  }
  function applyLib(r) {
    var had = hadData; D.apply(r.lib); hadData = D.n > 0;
    if (FILL) return;   // (the first read: the page is drawn once, when it is over)
    dataChanged(had);
  }
  function dataChanged(soft) {
    if (!D.n) { DREW = false; progress(); listState(); return; }
    if (VER >= 0 && !D.vers[VER]) VER = -1;
    STILL = !!soft; DREW = true; progress();
    try { libText(); examples(); renderChips(); calDraw(soft); } finally { STILL = false; }
    if (!soft || !LIST.A.q) runQuery(!soft); else LIST.dir();
    listState(); if (CMP) renderPatches();
  }
  // what the area under the tabs shows: the start card, the loading card (the first read), the library, or one line of text. Only this function hides and shows them.
  function progress() {
    var off = DIR.got && DIR.enabled === false;
    vis(el.start, off); listState();
    if (off) { vis(el.body, false); vis(el.lib, false); vis(el.load, false); vis(el.empty, false); return; }
    var card = FILL && performance.now() >= CARDAT, none = !D.n && !FILL && (DIR.got || !!DIR.err);   // (before the first answer nothing is said: it may be the start card, not a missing folder)
    if (FILL && !card && !FILLS) FILLS = setTimeout(function () { FILLS = 0; progress(); }, Math.max(20, CARDAT - performance.now() + 5));
    vis(el.load, card); vis(el.body, !!D.n && !FILL); vis(el.lib, !!D.n && !FILL); vis(el.empty, none);
    vis(el.range3, none && DIR.days > 0 && !DIR.err && !DIR.noFolder);   // (nothing inside the chosen time: the choice is right there)
    if (card) loadCard();
    if (none) txt(el.empty, DIR.err ? T("jl.empty.err") : DIR.noFolder ? T("jl.empty.nofolder") : DIR.days > 0 ? T("jl.range.none") : T("jl.empty.none"));
  }

  /* ---------- how far back: the last week, month, ... or everything ---------- */
  function rangeRows() {
    var label = function (d) { return T("jl.range." + (d || "all")); };
    [el.range, el.range2, el.range3].forEach(function (box) {
      if (!box) return;
      if (!box.firstChild) {
        box.innerHTML = '<span>' + U.esc(T("jl.range.h")) + '</span><div class="rs" role="radiogroup" aria-label="' + U.esc(T("jl.range.h")) + '">' + RANGES.map(function (d) {
          return '<button type="button" role="radio" data-days="' + d + '" title="' + U.esc(T(d ? "tip.jl.range" : "tip.jl.range.all")) + '">' + U.esc(label(d)) + '</button>';
        }).join("") + '</div><small></small>';
      }
      var bs = box.querySelectorAll("button");
      for (var i = 0; i < bs.length; i++) { var on = +bs[i].dataset.days === DIR.days ? "true" : "false"; if (bs[i].getAttribute("aria-checked") !== on) bs[i].setAttribute("aria-checked", on); }
      txt(box.querySelector("small"), DIR.enabled && DIR.older > 0 ? T(DIR.older === 1 ? "jl.range.older1" : "jl.range.older", { n: U.n(DIR.older) }) : "");
    });
    if (D.n && el.libT) libText();
    if (el.startBtn) txt(el.startBtn, T(DIR.days ? "jl.start.btn.range" : "jl.start.btn"));
  }
  // another time was chosen: the next look reads or lets go of Journals, and the page starts over from the whole picture (a year or a day that was
  // open may not be in it any more)
  function setRange(days) {
    if (days === DIR.days) return;
    D.invoke("jlib_range", { days: days }).then(function () {
      DIR.days = days; rangeRows();
      if (!DIR.enabled) return;
      QV = { active: false }; SEL = null; YSIG = ""; CALDUE = true; LV = { k: "lib" };
      RESET = true; ASKED = true; if (!D.n) FILLED = false; pull(true);
    }).catch(function () {});
  }
  function rangeWire(box) { if (box) box.addEventListener("click", function (e) { var b = e.target.closest("button[data-days]"); if (b) setRange(+b.dataset.days); }); }

  /* ---------- the first read: one card, then the library ---------- */
  // A page that is built piece by piece while 400 files come in jumps about and leaves the player guessing whether it is done. So the first read shows ONE card in
  // the middle (how many files, how much was read, and at the end "all read"), nothing else is drawn, and the library appears once.
  function fillBegin(pressed) { FILL = true; FILLD = false; FILLED = false; FILLAT = performance.now(); CARDAT = FILLAT + (pressed ? 0 : CARD_AFTER); }
  function fillStop() { clearTimeout(FILLT); clearTimeout(FILLS); FILLT = FILLS = 0; FILL = FILLD = false; }
  function fillTick() {   // after every answer: is the first read over?
    if (!FILL || FILLD || DIR.scanning) return;
    FILLD = true; FILLED = true;
    if (!D.n || performance.now() < CARDAT) { fillEnd(); return; }   // (nothing found, or the read was so quick that no card was shown yet: straight to the result)
    FILLT = setTimeout(fillEnd, Math.max(HOLD_MIN, CARDAT + CARD_MIN - performance.now()));   // (the card says "all read" for a moment, so nobody has to wonder)
  }
  function fillEnd() {
    clearTimeout(FILLT); clearTimeout(FILLS); FILLT = FILLS = 0; if (!FILL) return;
    if (!shownNow()) { FILLD = true; return; }   // (the tab was left meanwhile: it ends when the tab is shown again, the canvas has no size now)
    FILL = FILLD = false; LSIG = DIR.ms + ":" + DIR.total;
    progress();
    if (!D.n) return;
    dataChanged(false);
    el.body.classList.add("jl-pop"); setTimeout(function () { el.body.classList.remove("jl-pop"); }, 600);
  }
  function txt(n, v) { if (n.textContent !== v) n.textContent = v; }
  function vis(n, on) { if (n.hidden === on) n.hidden = !on; }   // (written only when it changes: the same value written again is still a change the browser has to look at)
  function loadCard() {
    var st = FILLD ? "done" : DIR.total > 0 ? "read" : "look";
    if (el.load.dataset.s !== st) el.load.dataset.s = st;
    txt(el.loadH, T(st === "done" ? "jl.load.done" : "jl.load.h"));
    txt(el.loadN, st === "look" ? "" : T("jl.load.n", st === "done" ? { a: U.n(D.n), b: U.n(D.n) } : { a: U.n(DIR.done), b: U.n(DIR.total) }));
    txt(el.loadSub, st === "look" ? T("jl.load.look") : st === "read" ? T("jl.load.sub", { mb: U.bytes(DIR.read) }) : T("jl.load.dn", { l: U.n(D.totLines), s: U.bytes(D.totBytes) }));
    el.loadBar.style.width = st === "read" ? Math.round(DIR.done / Math.max(1, DIR.total) * 100) + "%" : "";
  }

  /* ---------- the side note ---------- */
  // It speaks only about a look the player asked for (Check for new files, a folder added or taken away) or a big one. The look that runs every few seconds
  // and finds the newest Journal a little longer says nothing at all, and the note never moves anything on the page (it floats at the side).
  function lookNote(first) {
    var sig = DIR.ms + ":" + DIR.total, mine = ASKED, big = DIR.total >= BIGLOOK;
    if (FILL || first) { LSIG = sig; return; }
    if (DIR.scanning) {
      if (DIR.total > 0 && (mine || big)) toastOn("read", T("jl.toast.reading", { a: U.n(DIR.done), b: U.n(DIR.total) }), Math.round(DIR.done / DIR.total * 100));
      else if (mine) toastOn("check", T("jl.toast.check"));
      return;
    }
    if (sig === LSIG) return;
    LSIG = sig; ASKED = false;
    if (DIR.total > 0 && (mine || big)) toastDone(T("jl.toast.read", { n: U.n(DIR.total) }));
    else if (mine) toastDone(T("jl.toast.none"));
    else toastOff(false);
  }
  function toastOn(m, text, pct) {
    clearTimeout(TOT); TOT = 0; var t = el.toast;
    if (t.hidden || t.classList.contains("out")) { t.classList.remove("out"); t.hidden = false; }
    if (t.dataset.m !== m) t.dataset.m = m;
    txt(el.toastT, text); el.toastB.style.width = pct == null ? "" : pct + "%";
  }
  function toastDone(text) { toastOn("ok", text); TOT = setTimeout(function () { toastOff(false); }, 4500); }
  function toastOff(now) {
    clearTimeout(TOT); TOT = 0; var t = el.toast; if (!t || t.hidden) return;
    if (now || REDUCED) { t.hidden = true; t.classList.remove("out"); return; }
    t.classList.add("out"); TOT = setTimeout(function () { t.hidden = true; t.classList.remove("out"); TOT = 0; }, 320);
  }

  /* ---------- the numbers on top ---------- */
  function countUp(node, to, fmt, ms) {
    var tok = node._cu = (node._cu || 0) + 1;   // (a newer number cancels the older count-up: the directory arrives in parts, an old count must not end on the old value)
    if (REDUCED || !to) { node.textContent = fmt(to); return; }
    var t0 = performance.now(); (function step(now) { if (node._cu !== tok) return; var p = Math.min(1, (now - t0) / ms), e = 1 - Math.pow(1 - p, 3); node.textContent = fmt(to * e); if (p < 1) requestAnimationFrame(step); })(t0);
  }
  function stats(anim) {
    var y0 = D.yMin, y1 = D.yMax, years = y1 - y0 + 1, a = D.dateOf(0), b = D.dateOf(D.n - 1), months = Math.max(1, Math.round((b - a) / 2629800000)), put = anim && firstShow ? countUp : function (n, v, f) { n._cu = (n._cu || 0) + 1; n.textContent = f(v); };
    firstShow = false;
    put(el.stVol, D.n, U.n, 900); put(el.stLines, D.totLines, U.n, 1100); put(el.stSize, D.totBytes, U.bytes, 1000);
    if (years > 1) { el.stSpanT.textContent = T("jl.st.years"); put(el.stSpan, years, function (x) { return Math.round(x) + ""; }, 800); } else { el.stSpanT.textContent = T("jl.st.months", { n: months }); put(el.stSpan, months, function (x) { return Math.round(x) + ""; }, 800); }
    txt(el.stVol.nextElementSibling, T("jl.st.vols", { n: D.n })); txt(el.stLines.nextElementSibling, T("jl.st.lines", { n: D.totLines }));
    el.stVolIn.textContent = T("jl.st.dirmem", { b: U.bytes(DIR.bytes) });
    el.stLinesIn.textContent = T("jl.st.lines.in");
    el.stSizeIn.textContent = T("jl.st.size.in");
    el.stSpanIn.textContent = U.mon[a.getMonth()] + " " + a.getFullYear() + " " + T("jl.to") + " " + U.mon[b.getMonth()] + " " + b.getFullYear();
    [el.stVolIn, el.stLinesIn, el.stSizeIn, el.stSpanIn].forEach(function (n) { n.title = n.textContent; });   // (a long text in a small card is cut: the tip has all of it)
  }

  function libText() { var nf = DIR.folders.filter(function (f) { return f.ok; }).length; txt(el.libT, T(nf > 1 ? "jl.lib.tn" : "jl.lib.t1", { n: U.n(D.n), f: nf }) + (DIR.days > 0 ? " · " + T("jl.range.h") + ": " + T("jl.range." + DIR.days) : "")); }   // (a time that leaves Journals out is always said)
  function libOpen(x) { el.libPanel.hidden = !x; el.libFolders.classList.toggle("on", x); el.libFolders.setAttribute("aria-expanded", x ? "true" : "false"); }

  /* ---------- the lens and the legend ---------- */
  function lensBar() {
    el.lens.innerHTML = '<span class="lb">' + U.esc(T("jl.lens")) + '</span>' + D.LENS.map(function (l) { return '<button class="lensb' + (l.id === curLens ? " on" : "") + '" data-l="' + l.id + '" title="' + U.esc(T("tip.jl.lens")) + '">' + U.esc(T("jl.lens." + l.id)) + '</button>'; }).join("");
  }
  function legend() {
    PAL = U.pal();
    el.legend.innerHTML = D.PLAY.slice(0, 7).map(function (p, i) { return '<span><i style="background:' + PAL[i] + '"></i>' + U.esc(T("jl.play." + p.id)) + '</span>'; }).join("") + '<span class="ramp">' + U.esc(T("jl.legend.few")) + ' <u></u> ' + U.esc(T("jl.legend.many")) + ' · ' + U.esc(T("jl.legend.zoom")) + '</span>';
  }

  /* ---------- breadcrumbs and the layout switch ---------- */
  function crumbs() {
    var h = "", mode = CAL.mode();
    if (mode === "vol") h = '<button class="cur">' + U.esc(T("jl.crumb.lib")) + '</button><i>›</i><button class="cur">' + U.esc(T("jl.crumb.vols")) + '</button>';
    else {
      h = '<button data-c="lib" class="' + (LV.k === "lib" ? "cur" : "") + '">' + U.esc(T("jl.crumb.lib")) + '</button>';
      if (LV.k !== "lib") h += '<i>›</i><button data-c="year" class="' + (LV.k === "year" ? "cur" : "") + '">' + LV.Y + '</button>';
      if (LV.k === "month") h += '<i>›</i><button class="cur">' + U.esc(U.monL[LV.M]) + '</button>';
    }
    el.crumbs.innerHTML = h; years();
  }
  // Every year of the library as a button, so any year is one click away from any level (the Library level lists the years only as small labels in the calendar,
  // and with one year the "Library" crumb used to lose the year with nothing to click). Rebuilt only when what it shows changes.
  var YSIG = "";
  function years() {
    var d2 = DY(); if (!D.n || !d2) { el.years.innerHTML = ""; YSIG = ""; return; }
    var nY = d2.nY, cur = CAL.mode() === "cal" && LV.k !== "lib" ? LV.Y : -1, ti = [], yi, d, sig = cur + "|";
    for (yi = 0; yi < nY; yi++) {
      var v = 0, l = 0; for (d = d2.yStart[yi]; d < d2.yStart[yi + 1]; d++) { v += d2.count[d]; l += d2.lines[d]; }
      sig += v > 0 ? "1" : "0";   // (the shape of the strip: which year is open and which years have Journals; the numbers only go into the tips)
      ti.push(v > 0 ? D.yMin + yi + " · " + T(v === 1 ? "jl.n.vol" : "jl.n.vols", { n: U.n(v) }) + " · " + T("jl.room.lines", { n: U.n(l) }) + ". " + T("tip.jl.year") : D.yMin + yi + " · " + T("tip.jl.year.none"));
    }
    if (sig === YSIG) {   // the newest Journal grew: only the tips change, the buttons stay (a tip that is open must not vanish)
      var bs = el.years.querySelectorAll(".yb"); for (yi = 0; yi < bs.length; yi++) if (bs[yi].title !== ti[yi]) bs[yi].title = ti[yi];
      return;
    }
    YSIG = sig;
    var h = '<span class="lb">' + U.esc(T("jl.years")) + '</span>';
    for (yi = 0; yi < nY; yi++) {
      var Y = D.yMin + yi;
      h += '<button class="yb' + (Y === cur ? " on" : "") + '" data-y="' + Y + '"' + (sig.charAt(sig.indexOf("|") + 1 + yi) === "1" ? "" : " disabled") + (Y === cur ? ' aria-pressed="true"' : "") + ' title="' + U.esc(ti[yi]) + '">' + Y + '</button>';
    }
    el.years.innerHTML = h;
  }
  function go(spec) { LV = spec; CAL.goto(spec); crumbs(); }
  function DY() { return CAL.DY; }
  function zoom(dir, hv) {
    var D2 = DY(), Y = LV.Y, M = LV.M;
    if (dir > 0) {
      if (LV.k === "lib") { var yy = hv && hv.d != null ? D2.y[hv.d] : hv && hv.lab === "year" ? hv.v : D.yMax; go({ k: "year", Y: yy }); }
      else if (LV.k === "year") { var mm = hv && hv.d != null ? D2.mo[hv.d] : hv && hv.lab === "month" ? hv.v : lastMonth(Y); go({ k: "month", Y: Y, M: mm }); }
    } else { if (LV.k === "month") go({ k: "year", Y: Y }); else if (LV.k === "year" && D.yMax > D.yMin) go({ k: "lib" }); }
  }
  function lastMonth(Y) { var D2 = DY(), yi = Y - D.yMin; return D2.mo[D2.yStart[yi + 1] - 1]; }
  function dateStr(d) { var d2 = DY(); return U.wdn[d2.wd[d]] + " " + d2.dom[d] + " " + U.mon[d2.mo[d]] + " " + d2.y[d]; }

  /* ---------- ask: chips, suggestions, examples ---------- */
  var CHIPCLS = { kind: "k", system: "s", station: "t", word: "w", field: "f", day: "v" };
  function chipIcon(c) {
    return c.t === "kind" ? U.svg(c.v) : c.t === "system" ? '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3.2"/><path d="M12 3v3M12 18v3M3 12h3M18 12h3"/></svg>' : c.t === "station" ? '<svg viewBox="0 0 24 24"><rect x="5" y="5" width="14" height="14" rx="3"/><path d="M9.5 12h5"/></svg>' : c.t === "day" ? '<svg viewBox="0 0 24 24"><rect x="4" y="5" width="16" height="15" rx="3"/><path d="M4 10h16M9 3v4M15 3v4"/></svg>' : c.t === "field" ? '<svg viewBox="0 0 24 24"><path d="M9 4c-3 0-1 6-4 8 3 2 1 8 4 8M15 4c3 0 1 6 4 8-3 2-1 8-4 8"/></svg>' : '<svg viewBox="0 0 24 24"><path d="M5 7h14M5 12h14M5 17h9"/></svg>';
  }
  function renderChips() {
    var h = "";
    chips.forEach(function (c, i) { h += '<span class="qc ' + CHIPCLS[c.t] + '"' + (STILL ? ' style="animation:none"' : "") + ' title="' + U.esc(T("tip.jl.chip." + c.t)) + '">' + chipIcon(c) + U.esc(c.t === "system" ? T("jl.chip.in", { v: c.v }) : c.t === "station" ? T("jl.chip.at", { v: c.v }) : c.t === "word" ? "“" + c.v + "”" : c.t === "field" ? T("jl.chip.field", { v: c.v }) : c.v) + '<button class="x" data-x="' + i + '" title="' + U.esc(T("tip.jl.chip.x")) + '">×</button></span>'; });
    if (VER > 0) h += '<span class="qc v"' + (STILL ? ' style="animation:none"' : "") + ' title="' + U.esc(T("tip.jl.chip.v")) + '">' + U.esc(T("jl.chip.game", { v: D.verName(VER) })) + '<button class="x" data-x="v" title="' + U.esc(T("tip.jl.chip.vx")) + '">×</button></span>';
    if (el.qChips._h !== h) { el.qChips._h = h; el.qChips.innerHTML = h; } el.qClear.hidden = !h && !LW.length;
  }
  var TYLAB = { kind: "jl.ty.kind", version: "jl.ty.version", system: "jl.ty.system", station: "jl.ty.station", word: "jl.ty.word", field: "jl.ty.field" };
  function showSugg(list, keep) {
    sugg = list; sIdx = list.length ? 0 : -1;
    if (!list.length) { hideSugg(); return; }
    if (keep) list.forEach(function (s, i) { if (s.t + "|" + s.v === keep) sIdx = i; });
    el.sugg.innerHTML = list.map(function (s, i) {
      var ic = s.t === "version" ? '<svg viewBox="0 0 24 24"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/></svg>' : chipIcon({ t: s.t, v: s.v });
      var more = s.n != null ? T(s.n === 1 ? "jl.sugg.vol" : "jl.sugg.vols", { n: U.n(s.n) }) : s.l != null ? T("jl.room.lines", { n: U.n(s.l) }) : "";
      return '<li role="option" data-i="' + i + '" class="' + (i === sIdx ? "on" : "") + '">' + ic + '<span>' + U.esc(s.v) + (more ? ' <em>· ' + U.esc(more) + '</em>' : "") + '</span><span class="ty">' + U.esc(T(TYLAB[s.t])) + '</span></li>';
    }).join("");
    el.sugg.hidden = false; el.tryRow.hidden = true; suggFit();
  }
  // one row of suggestions, so the list below stays where it is. What does not fit is behind a button that says how many there are
  function suggFit() {
    if (el.sugg.hidden) return; var li = el.sugg.children, n = 0, i; if (!SUGGALL && sIdx < 1) el.sugg.scrollTop = 0; for (i = 0; i < li.length; i++) if (li[i].offsetTop > li[0].offsetTop + 4) n++;
    el.suggMore.style.visibility = n && !SUGGALL ? "" : "hidden"; txt(el.suggMore, T("jl.sugg.more", { n: n || 1 }));
  }
  var SUGGALL = false;
  function suggAll(x) { SUGGALL = x; el.sugg.classList.toggle("all", x); suggFit(); }
  function hideSugg() { suggAll(false); el.sugg.hidden = true; el.tryRow.hidden = false; sIdx = -1; }
  function liveWords(tx) { return D.typed(tx, true).words; }
  // what the box offers: the typed text first (Enter keeps it as a chip), then the names the directory knows (systems, stations, events, versions). The words and the
  // field names it was found in are the chips under the box (jl-find.js facets). It is one row in the place of the examples, so it never lies over the list
  function buildSugg(tx) {
    var words = liveWords(tx); return (words.length ? [{ t: "word", v: words.join(" "), live: true }] : []).concat(dirSugg);
  }
  function refreshSugg() {
    var tx = el.q.value.trim(); if (el.sugg.hidden || !tx || el.sugg.matches(":hover")) return;
    var cur = sugg[sIdx]; showSugg(buildSugg(tx), cur ? cur.t + "|" + cur.v : "");
  }
  function pick(s) {
    LEFT = s.live ? D.typed(el.q.value.trim(), true).left : []; ONE = "";
    if (s.t === "version") { var vi = D.vers.indexOf(s.v); if (vi > 0) { VER = vi; if (CALUP) CAL.setVer(VER); } }
    else if (s.live) liveWords(el.q.value.trim()).forEach(function (w) { if (!chips.some(function (c) { return c.t === "word" && c.v === w; })) chips.push({ t: "word", v: w }); });
    else { if (s.t === "field") keepWords(s.v); if (!chips.some(function (c) { return c.t === s.t && c.v === s.v; })) chips.push({ t: s.t, v: s.v }); }
    el.q.value = ""; LW = []; clearTimeout(LT); hideSugg(); renderChips(); runQuery(); el.q.focus();
  }
  // a field name takes the place of the typed words it is made of, the other words stay in the question
  function keepWords(v) {
    LW.forEach(function (w) { if (v.toLowerCase().indexOf(w.toLowerCase()) < 0 && !chips.some(function (c) { return c.t === "word" && c.v === w; })) chips.push({ t: "word", v: w }); });
    chips = chips.filter(function (c) { return c.t !== "word" || v.toLowerCase().indexOf(c.v.toLowerCase()) < 0; });
  }
  function examples() {
    var want = ["Bounty", "Docked", "FSDJump", "Scan", "MarketSell"], ex = want.filter(function (k) { return D.KI[k] != null; }).slice(0, 4);
    // (the figures come with their word in the box, like everything else on this page)
    var h = U.esc(T("jl.try")) + " " + D.page.list().map(function (id) { return '<button class="try fig" data-fig="' + id + '" title="' + U.esc(T("tip.jl.fig." + id)) + '">' + U.esc(T("jl.fig." + id)) + '</button>'; }).join("") + ex.map(function (k) { return '<button class="try" data-k="' + k + '" title="' + U.esc(T("tip.jl.try")) + '">' + U.esc(k) + '</button>'; }).join("");
    if (el.tryRow._h !== h) { el.tryRow._h = h; el.tryRow.innerHTML = h; }
  }

  /* ---------- the question ---------- */
  // what the box asks: the chips, the words typed right now, the game version
  function qJson() {
    var q = { kinds: [], systems: [], stations: [], words: [], fields: [], vers: [] };
    chips.forEach(function (c) { if (c.t === "day") { q.from = c.from; q.to = c.to; } else (c.t === "kind" ? q.kinds : c.t === "system" ? q.systems : c.t === "station" ? q.stations : c.t === "field" ? q.fields : q.words).push(c.v); });
    LW.forEach(function (w) { if (q.words.indexOf(w) < 0) q.words.push(w); });
    if (VER > 0 && D.vers[VER]) q.vers.push(D.vers[VER]);
    asText(q.words.filter(function (w) { return LIT[w]; })); if (Object.keys(LIT).length) q.lit = Object.keys(LIT);   // (a word that has left the question is forgotten)
    return q;
  }
  // the name of a block of figures that is meant as text: the player pressed "Search for ... as Text" over the list, or took the word from the ones that were found
  var LIT = {};
  function asText(ws) { LIT = {}; ws.forEach(function (w) { LIT[w] = 1; }); }
  function hasQuery() { return chips.length > 0 || LW.length > 0 || VER > 0; }
  function blankQV() {
    var n = D.n, d2 = DY();
    return { active: true, hitsFile: new Uint32Array(n), hitsDay: new Uint32Array(d2.n), pendFile: new Uint8Array(n), pendDay: new Uint16Array(d2.n) };
  }
  // the calendar shows where the found lines are: made from the answer's numbers, only while it is open
  function remapQuery() {
    if (!CALON || !CALUP) return; var A = LIST.A, d2 = DY(), i, n; if (!d2) return;
    if (!A.any) { if (QV.active) { QV = { active: false }; CAL.setQuery(null, false); } return; }
    QV = blankQV();
    for (i = 0; i < D.n; i++) { n = LIST.of(D.names[i]); if (n) { QV.hitsFile[i] = n; QV.hitsDay[d2.of[i]] += n; } else if (A.run && A.text && !LIST.read(D.names[i])) { QV.pendFile[i] = 1; QV.pendDay[d2.of[i]]++; } }
    CAL.setQuery(QV, false);
  }
  // the question of the box goes to the list, and to the figures it is about. The list knows when it is the same one again
  function runQuery(anew) {
    var q = qJson(); renderChips(); if (!D.n || !DREW) return;
    D.page.ask(q.words, q.kinds); LIST.ask(q, anew === true); listState();
  }
  // the list has another answer, or more of it
  var SAW = -1;
  function listChanged(A) {
    qStatus(); var no = D.find.render(); vis(el.hist, !no); if (el.missing) { var m = LIST.missing(); vis(el.missing, !!m); txt(el.missing, m); }
    if (SAW !== A.tok + A.ver / 1e6 + (A.run ? 0 : .5)) { SAW = A.tok + A.ver / 1e6 + (A.run ? 0 : .5); remapQuery(); if (CALON) renderBelow(); refreshSugg(); updateCost(); }
  }
  // Rust knows more lines than the page's directory: the open calendar follows (the closed one waits for the next look)
  function listMoved(r) { if (CALON && r.rev !== DIR.rev) { if (el.stLines && r.lines) el.stLines.textContent = U.n(r.lines); } }
  // the line under the box: what was found, what is still being read, what was not looked for
  function qStatus() {
    var A = LIST.A, R = LIST.last(), W = A.q ? A.q.words : [], more = (LEFT.length ? " " + T("jl.q.left", { w: "<b>" + U.esc(LEFT.join(" ")) + "</b>" }) : "") + (ONE ? " " + T("jl.q.one", { w: "<b>" + U.esc(ONE) + "</b>" }) : "") + (W.some(D.isClock) ? " <small>" + U.esc(T("jl.q.clock")) + "</small>" : ""); if (!A.any && !more) { vis(el.qStat, false); return; }
    var B = function (x) { return "<b>" + U.n(x) + "</b>"; }, n = 0, busy = A.text && A.run, what = "", cost = ""; A.per.forEach(function (p, k) { if (LIST.of(k)) n++; });
    if (A.any && A.text && !busy && !A.sums && !A.stopped && !A.err && el.qLine._h) return;   // (all is read, the number of Journals is on its way: no number that is not the last one)
    vis(el.qStat, true); vis(el.qBarWrap, busy); vis(el.qStop, busy || A.stopped); txt(el.qStop, T(A.stopped ? "jl.ask.go" : "jl.ask.stop")); el.qStop.title = T(A.stopped ? "tip.jl.ask.go" : "tip.jl.ask.stop"); el.qStop.classList.toggle("warn", !A.stopped); el.qStop.classList.toggle("ghost", A.stopped);
    if (busy) el.qBar.style.width = Math.round((R.read || 0) / Math.max(1, R.of) * 100) + "%";
    if (A.any) {
      if (A.err) what = T("jl.q.err");
      else if (A.stopped) what = T("jl.q.stopped", { a: B(R.read || 0), b: B(R.of || 0), l: B(A.lines) });
      else if (busy) { what = T("jl.q.looking", { c: B(R.of), a: B(R.read) }); cost = T("jl.q.sofar", { l: U.n(A.lines), f: U.n(n), b: U.bytes(R.bytes || 0) }); }
      else if (R.id) { what = T("jl.q.found", { l: B(A.lines), f: B(n) }); cost = A.text ? "" : T("jl.q.counts1"); }
      if (cost) cost = " <small" + (busy ? "" : " class=\"how\"") + ">" + cost + "</small>";   // (.how: only how it was counted, a small window leaves it out)
    }
    var h = what + more + cost; if (el.qLine._h !== h) { el.qLine._h = h; el.qLine.innerHTML = h; }
  }

  /* ---------- below the calendar: highlights, the cards of a day ---------- */
  function renderBelow() {
    if (!D.n || !CALON) return;
    if (SEL && SEL.days) dayView(); else highlights();
  }
  function topKinds(i, max) {
    var L = D.LENS.filter(function (x) { return x.id === curLens; })[0], fl = L && L.kinds ? D.kindsOf(L.kinds) : null, arr = [], a, kk;
    for (a = D.kOff[i]; a < D.kOff[i + 1]; a++) { kk = D.kK[a]; if (D.kHead[kk] || D.kNoise[kk]) continue; if (fl && !fl[kk]) continue; arr.push([kk, D.kC[a]]); }
    arr.sort(function (x, y) { return y[1] - x[1]; }); return arr.slice(0, max);
  }
  function card(i, idx) {
    var dt = D.dateOf(i), tk = topKinds(i, 5);
    return '<button class="vc" data-f="' + i + '" style="--pc:' + PAL[D.prof[i]] + ';--i:' + Math.min(idx, 20) + (STILL ? ";animation:none" : "") + '" title="' + U.esc(T("tip.jl.card")) + '">' +
      '<div class="t1"><span>' + U.hhmm(dt) + ' · ' + U.dur(D.dur[i]) + '</span><em>' + U.esc(D.verName(D.ver[i])) + '</em></div>' +
      '<div class="t2">' + U.esc(T("jl.card.mostly", { p: D.playName(D.prof[i]), l: U.n(D.lines[i]), s: U.bytes(D.sz[i]) })) + '</div>' +
      '<div class="kb">' + tk.map(function (x) { return '<span title="' + U.esc(D.kinds[x[0]]) + '">' + U.svg(D.kinds[x[0]]) + '<b>' + U.n(x[1]) + '</b></span>'; }).join("") + '</div>' +
      '<span class="nm">' + U.esc(D.names[i]) + '</span></button>';
  }
  function dayView() {
    var d2 = DY(), days = SEL.days, files = [], lines = 0;
    days.forEach(function (d) { for (var q = 0; q < d2.count[d]; q++) files.push(d2.first[d] + q); lines += d2.lines[d]; });
    var title = SEL.title || (days.length === 1 ? dateStr(days[0]) : T("jl.days", { n: days.length }));
    var h = '<div class="bh"><h3>' + U.esc(title) + '</h3><small>' + U.esc(T("jl.day.sum", { v: U.n(files.length), l: U.n(lines) })) + '</small>' + (files.length ? '<button class="btn ghost sm" data-only="1" title="' + U.esc(T("tip.jl.day.only")) + '">' + U.esc(T("jl.day.only")) + '</button>' : "") + '</div><div class="vcs">';
    files.slice(0, shown).forEach(function (f, i) { h += card(f, i); }); h += '</div>';
    if (files.length > shown) h += '<button class="btn ghost jmore" data-more="1" title="' + U.esc(T("tip.jl.more")) + '">' + U.esc(T("jl.more", { a: Math.min(24, files.length - shown), b: U.n(files.length - shown) })) + '</button>';
    if (!files.length) h = '<div class="jempty">' + U.esc(T("jl.day.none")) + '</div>';
    put(h);
  }
  function put(h) { if (el.below._h !== h) { el.below._h = h; el.below.innerHTML = h; } }
  // the days that are open, as a part of the question: from the first second of the first one to the last of the last (this PC's days)
  function onlyDays() {
    var d2 = DY(), ds = SEL && SEL.days; if (!ds || !ds.length) return; var a = ds[0], b = a; ds.forEach(function (d) { if (d < a) a = d; if (d > b) b = d; });
    chips = chips.filter(function (c) { return c.t !== "day"; });
    chips.push({ t: "day", v: a === b ? dateStr(a) : dateStr(a) + " - " + dateStr(b), from: new Date(d2.y[a], d2.mo[a], d2.dom[a]).getTime() / 1000, to: new Date(d2.y[b], d2.mo[b], d2.dom[b] + 1).getTime() / 1000 - 1 });
    runQuery(); intoView(el.q);
  }
  function highlights() {
    var d2 = DY(), bd = 0, bl = 0, longest = 0, i, d;
    for (d = 1; d < d2.n; d++) if (d2.count[d] > d2.count[bd]) bd = d;
    for (i = 1; i < D.n; i++) { if (D.lines[i] > D.lines[bl]) bl = i; if (D.dur[i] > D.dur[longest]) longest = i; }
    var newest = D.n - 1, dt = function (f) { return U.date(D.dateOf(f)); };
    put('<div class="bh"><h3>' + U.esc(T("jl.hl.h")) + '</h3><small>' + U.esc(T("jl.hl.sub")) + '</small></div><div class="hls">' +
      '<button class="hl" data-d="' + bd + '" title="' + U.esc(T("tip.jl.hl.day")) + '"><small>' + U.esc(T("jl.hl.busy")) + '</small><b>' + U.esc(T("jl.n.vols", { n: U.n(d2.count[bd]) })) + '</b><span>' + dateStr(bd) + ' · ' + U.esc(T("jl.room.lines", { n: U.n(d2.lines[bd]) })) + '</span></button>' +
      '<button class="hl" data-f="' + bl + '" title="' + U.esc(T("tip.jl.hl.vol")) + '"><small>' + U.esc(T("jl.hl.big")) + '</small><b>' + U.esc(T("jl.room.lines", { n: U.n(D.lines[bl]) })) + '</b><span>' + dt(bl) + ' · ' + U.bytes(D.sz[bl]) + '</span></button>' +
      '<button class="hl" data-f="' + longest + '" title="' + U.esc(T("tip.jl.hl.vol")) + '"><small>' + U.esc(T("jl.hl.long")) + '</small><b>' + U.dur(D.dur[longest]) + '</b><span>' + dt(longest) + ' · ' + U.esc(T("jl.hl.mostly", { p: D.playName(D.prof[longest]) })) + '</span></button>' +
      '<button class="hl" data-f="' + newest + '" title="' + U.esc(T("tip.jl.hl.vol")) + '"><small>' + U.esc(T("jl.hl.new")) + '</small><b>' + U.esc(D.verName(D.ver[newest])) + '</b><span>' + dt(newest) + ' · ' + U.esc(T("jl.room.lines", { n: U.n(D.lines[newest]) })) + '</span></button></div>');
  }
  // an element to the middle of the page. Only the view scrolls (scrollIntoView moves the frame of the window too: the title bar went up by some pixels)
  function intoView(e) {
    var v = e.closest(".view"), r = e.getBoundingClientRect(), w = v.getBoundingClientRect();
    v.scrollBy({ top: r.top - w.top - Math.max(20, (w.height - r.height) / 2), behavior: REDUCED ? "auto" : "smooth" });
  }
  // what the list of found lines (jl-find.js) reaches of this file
  function act(a) {
    if (a === "all") setRange(0);
    else if (a === "ver") { noVer(); runQuery(); }
    else if (a === "day") { chips = chips.filter(function (c) { return c.t !== "day"; }); runQuery(); }
    else if (a === "quiet") LIST.set("quiet", false);
    else if (a === "fam") LIST.set("fam", "");
    else if (a === "fold") { libOpen(true); foldRows(); intoView(el.libPanel); }
  }
  function noVer() { VER = -1; if (CALUP) CAL.setVer(-1); }
  // a near name taken from an empty answer: it stands in the place of the typed word it is near
  function replaceWord(s) {
    var gone = String(s.w).split(" "), left = (LIST.A.q ? LIST.A.q.words : []).filter(function (w) { return gone.indexOf(w.toLowerCase()) < 0; });
    chips = chips.filter(function (c) { return c.t !== "word"; }).concat(left.map(function (w) { return { t: "word", v: w }; }));
    LW = []; unsplit(); el.q.value = ""; clearTimeout(LT); hideSugg();
    if (!chips.some(function (c) { return c.t === s.t && c.v === s.v; })) chips.push({ t: s.t, v: s.v });
    runQuery();
  }

  /* ---------- the tooltips of the shelves ---------- */
  function tip(info, cx, cy) {
    var t = el.tip; if (!info) { t.hidden = true; return; }
    var d2 = DY(), h = "";
    if (info.d != null) {
      var d = info.d, hits = QV.active ? QV.hitsDay[d] : 0;
      h = '<b>' + U.esc(dateStr(d)) + '</b><span>' + U.esc(T(d2.count[d] === 1 ? "jl.n.vol" : "jl.n.vols", { n: d2.count[d] })) + ' · ' + U.esc(T("jl.room.lines", { n: U.n(d2.lines[d]) })) + ' · ' + U.bytes(d2.sz[d]) + '</span><span>' + U.esc(T("jl.tip.mostly")) + ' <em>' + U.esc(D.playName(d2.play[d])) + '</em></span>' +
        (QV.active ? '<span>' + (hits ? '<em>' + U.esc(T("jl.tip.found", { n: U.n(hits) })) + '</em>' : QV.pendDay[d] ? U.esc(T("jl.tip.pending")) : U.esc(T("jl.tip.nothing"))) + '</span>' : "") + '<div class="fine">' + U.esc(T("jl.tip.click.day")) + '</div>';
    } else if (info.f != null) {
      var f = info.f, dt = D.dateOf(f);
      h = '<b>' + U.esc(U.date(dt)) + ' · ' + U.hhmm(dt) + '</b><span>' + U.dur(D.dur[f]) + ' · ' + U.esc(T("jl.room.lines", { n: U.n(D.lines[f]) })) + ' · ' + U.bytes(D.sz[f]) + '</span><span>' + U.esc(T("jl.room.game")) + ' <em>' + U.esc(D.verName(D.ver[f])) + '</em> · ' + U.esc(T("jl.tip.mostly").toLowerCase()) + ' <em>' + U.esc(D.playName(D.prof[f])) + '</em></span>' +
        (QV.active && QV.hitsFile[f] ? '<span><em>' + U.esc(T("jl.tip.found", { n: U.n(QV.hitsFile[f]) })) + '</em></span>' : "") + '<div class="fine">' + U.esc(T("jl.tip.click.vol")) + '</div>';
    } else if (info.lab) {
      h = '<b>' + U.esc(info.lab === "year" ? T("jl.tip.year", { y: info.v }) : info.lab === "month" ? U.monL[info.v] : T("jl.week")) + '</b><div class="fine">' + U.esc(T(info.lab === "week" ? "jl.tip.click.week" : "jl.tip.click.open")) + '</div>';
    }
    t.innerHTML = h; t.hidden = false;
    var box = t.parentNode.getBoundingClientRect(), x = cx - box.left + 16, y = cy - box.top + 14; if (x + 300 > box.width) x = cx - box.left - t.offsetWidth - 14; t.style.left = Math.max(4, x) + "px"; t.style.top = y + "px";
  }
  function ribTip(v, cx, cy) {
    var t = el.tip; if (v < 0) { t.hidden = true; return; }
    var s = CAL.ribInfo(v); if (!s) { t.hidden = true; return; }
    var a = D.dateOf(s.a), b = D.dateOf(s.b);
    var h = '<b>' + U.esc(T("jl.rib.game", { v: D.verName(v) })) + '</b><span>' + U.esc(T("jl.n.vols", { n: U.n(s.files) })) + ' · ' + U.esc(T("jl.room.lines", { n: U.n(s.lines) })) + '</span><span>' + U.esc(U.date(a)) + ' ' + U.esc(T("jl.to")) + ' ' + U.esc(U.date(b)) + '</span>';
    h += '<div class="fine">' + U.esc(T(v === 0 ? "jl.rib.unknown" : VER === v ? "jl.rib.click.off" : "jl.rib.click.on")) + '</div>';
    t.innerHTML = h; t.hidden = false; var box = t.parentNode.getBoundingClientRect(); t.style.left = Math.max(4, Math.min(box.width - 310, cx - box.left + 10)) + "px"; t.style.top = (cy - box.top + 16) + "px";
  }

  /* ---------- what changed (the patch tab): from the directory's counts, no volume is opened ---------- */
  function renderPatches() {
    var R = D.rates(), vs = [], v, k, P = el.patch;
    for (v = 0; v < D.vers.length; v++) if (R.files[v] && R.lines[v] > 0) vs.push(v);   // (a version with no line yet, an empty new Journal, has nothing to compare)
    if (vs.length < 2) { P.innerHTML = '<div class="jempty">' + U.esc(T("jl.pt.one")) + '</div>'; return; }
    if (PA < 0 || PB < 0 || vs.indexOf(PA) < 0 || vs.indexOf(PB) < 0 || PA === PB) { var last = D.verOrder.filter(function (x) { return vs.indexOf(x) >= 0; }); PB = last[last.length - 1]; PA = last[last.length - 2]; }
    var rows = [], mx = 0.0001, K = D.K, few = R.lines[PA] < MINPT || R.lines[PB] < MINPT;   // (a version with only a few lines in your Journals says nothing about what the game writes: no "new" or "gone" from that)
    for (k = 0; k < K && !few; k++) {
      if (D.kHead[k] || D.kNoise[k]) continue;
      var a = R.sums[PA * K + k] / R.lines[PA] * 1000, b = R.sums[PB * K + k] / R.lines[PB] * 1000; if (a < 0.02 && b < 0.02) continue;
      rows.push({ k: k, a: a, b: b, ch: a < 0.02 ? 99 : b < 0.02 ? -99 : (b - a) / a }); mx = Math.max(mx, a, b);
    }
    rows.sort(function (x, y) { var sx = x.ch === 99 ? 1e6 + x.b : Math.abs(x.b - x.a), sy = y.ch === 99 ? 1e6 + y.b : Math.abs(y.b - y.a); return sy - sx; });   // (events the newer version has and the older has not come first)
    var opts = function (sel) { return vs.map(function (x) { return '<option value="' + x + '"' + (x === sel ? " selected" : "") + '>' + U.esc(D.verName(x)) + '</option>'; }).join(""); };
    var h = '<div class="pt-head"><b>' + U.esc(T("jl.pt.compare")) + '</b><select class="sel" id="jlPtA" title="' + U.esc(T("tip.jl.pt.a")) + '">' + opts(PA) + '</select><span class="arrow">→</span><select class="sel" id="jlPtB" title="' + U.esc(T("tip.jl.pt.b")) + '">' + opts(PB) + '</select><span style="color:var(--faint);font-size:12px">' + U.esc(T("jl.pt.note")) + '</span></div>';
    h += '<div class="pt-grid"><div class="card pt-card"><h3>' + U.esc(T("jl.pt.more.h")) + '</h3><p>' + U.esc(T("jl.pt.more.p")) + '</p>';
    rows.slice(0, 16).forEach(function (r) {
      var cls = r.ch === 99 ? "nw" : r.ch === -99 ? "dn" : r.ch > 0 ? "up" : "dn", txt = r.ch === 99 ? T("jl.pt.new") : r.ch === -99 ? T("jl.pt.gone") : (r.ch > 0 ? "+" : "") + Math.round(r.ch * 100) + "%";
      h += '<div class="pr">' + U.svg(D.kinds[r.k]) + '<span>' + U.esc(D.kinds[r.k]) + '</span><span class="bars"><i class="a" style="width:' + (r.a / mx * 100).toFixed(1) + '%"></i><i class="b" style="width:' + (r.b / mx * 100).toFixed(1) + '%"></i></span><span class="dl2 ' + cls + '"' + (r.ch === 99 ? ' title="' + U.esc(T("tip.jl.pt.new")) + '"' : r.ch === -99 ? ' title="' + U.esc(T("tip.jl.pt.gone")) + '"' : "") + '>' + U.esc(txt) + '</span></div>';
    });
    if (!rows.length) h += '<div class="jempty">' + U.esc(few ? T("jl.pt.few", { n: U.n(MINPT) }) : T("jl.pt.nodiff")) + '</div>';
    h += '</div><div>';
    if (D.verAtLeast(D.vers[PB], D.PATCH_VERSION) && !D.verAtLeast(D.vers[PA], D.PATCH_VERSION)) {
      h += '<div class="card pt-card"><h3>' + U.esc(T("jl.pt.notes.h")) + ' <span class="jtag real">' + U.esc(T("jl.tag.notes")) + '</span></h3><p>' + U.esc(T("jl.pt.notes.p", { v: D.PATCH_VERSION })) + '</p>';
      D.PATCH_EVENTS.forEach(function (ev) { h += '<div class="jnote"><b>' + U.svg(ev) + U.esc(ev) + '</b>' + U.esc(T("jl.patch." + ev)) + (D.KI[ev] != null ? '<br><button class="btn ghost sm" data-ev="' + ev + '" title="' + U.esc(T("tip.jl.pt.show")) + '">' + U.esc(T("jl.pt.show")) + '</button>' : "") + '</div>'; });
      h += '</div>';
    } else h += '<div class="card pt-card"><h3>' + U.esc(T("jl.pt.nonotes.h")) + '</h3><p>' + U.esc(T("jl.pt.nonotes.p", { v: D.PATCH_VERSION })) + '</p></div>';
    h += '</div></div>';
    P.innerHTML = h;
  }

  /* ---------- the cost line: real numbers, measured here ---------- */
  var costT = 0;
  function updateCost() {
    if (!CALON || !shownNow()) return;
    var now = performance.now(); if (now - costT < 250) { clearTimeout(updateCost.t); updateCost.t = setTimeout(updateCost, 280); return; } costT = now;
    var st = CAL.stats, heap = performance.memory ? performance.memory.usedJSHeapSize : 0, ci = D.cacheInfo || { n: 0, bytes: 0 };
    var items = [
      ["dir", U.bytes(DIR.bytes) + " + " + U.bytes(D.jsBytes || 0)],
      ["dirbuilt", U.ms(DIR.ms) + " ms · " + U.ms(D.ms || 0) + " ms"],
      ["frame", st.draws ? U.ms(st.avg) + " ms" : "–", { m: U.ms(st.max) }],
      ["recolor", st.recolor ? U.ms(st.recolor) + " ms" : "–"],
      ["open", COST.open ? U.ms(COST.open) + " ms" : "–"],
      ["vols", ci.n + " · " + U.bytes(ci.bytes) + " / 32 MB"]
    ];
    var R = LIST.last(); if (LIST.A.text && !LIST.A.run && R.of) items.push(["last", U.ms(R.ms) + " ms · " + U.bytes(R.bytes), { v: U.n(R.of), r: U.n((R.out || {}).ver + (R.out || {}).time) }]);
    if (COST.sugg) items.push(["sugg", U.ms(COST.sugg) + " ms"]);
    if (heap) items.push(["heap", U.bytes(heap)]);
    el.cost.innerHTML = items.map(function (x) { return '<span title="' + U.esc(T("tip.jl.cost." + x[0], x[2])) + '">' + U.esc(T("jl.cost." + x[0])) + ' <b>' + U.esc(x[1]) + '</b></span>'; }).join("");
  }

  /* ---------- the start card, the folders, closing the library ---------- */
  var FOLDIC = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3.5 7.5a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/></svg>';
  function extras() { return DIR.folders.filter(function (f) { return !f.game; }).map(function (f) { return f.path; }); }
  function foldInit(box) {
    box.innerHTML = '<div class="fh">' + U.esc(T("jl.fold.h")) + '</div><div class="rows"></div><div class="add"><input class="txt" type="text" autocomplete="off" spellcheck="false" placeholder="' + U.esc(T("jl.fold.ph")) + '" title="' + U.esc(T("tip.jl.fold.in")) + '">' +
      '<button class="btn ghost sm" data-add="1" title="' + U.esc(T("tip.jl.fold.add")) + '">' + U.esc(T("jl.fold.add")) + '</button><button class="btn ghost sm" data-pick="1" title="' + U.esc(T("tip.jl.fold.pick")) + '">' + U.esc(T("jl.fold.pick")) + '</button></div><div class="msg" hidden></div>';
    box.dataset.sig = "";
  }
  function foldRows() {
    var h = DIR.folders.map(function (f, i) {
      var st = !f.ok ? T("jl.fold.gone") : DIR.enabled && f.files > 0 ? T("jl.fold.files", { n: U.n(f.files) }) : DIR.enabled && DIR.got && !DIR.scanning ? T("jl.fold.nofiles") : T("jl.fold.ok");
      return '<div class="fr' + (f.ok ? "" : " bad") + '">' + FOLDIC + '<span class="pth" title="' + U.esc(f.path) + '">' + U.esc(f.path || "…") + '</span><span class="st">' + U.esc(T(f.game ? "jl.fold.game" : "jl.fold.extra") + " · " + st) + '</span>' +
        (f.game ? "" : '<button class="x" data-rm="' + i + '" title="' + U.esc(T("tip.jl.fold.rm")) + '">×</button>') + '</div>';
    }).join("");
    [el.folders, el.folders2].forEach(function (box) {
      if (!box) return; if (!box.firstChild) foldInit(box);
      if (box.dataset.sig !== h) { box.dataset.sig = h; box.querySelector(".rows").innerHTML = h; }
    });
  }
  function foldMsg(t) { [el.folders, el.folders2].forEach(function (box) { var m = box && box.querySelector(".msg"); if (m) { m.textContent = t; m.hidden = !t; } }); }
  function setFolders(list, done) {
    return D.invoke("jlib_folders_set", { list: list }).then(function (r) {
      if (r && r.folders) { DIR.folders = r.folders; foldRows(); }
      var rej = r && r.rejected || []; foldMsg(rej.length ? T("jl.fold.bad", { p: rej[0] }) : "");
      if (done) done(rej);
      if (DIR.enabled) { ASKED = true; if (!D.n) FILLED = false; pull(true); }
    }).catch(function () { foldMsg(T("jl.fold.err")); });
  }
  function foldWire(box) {
    box.addEventListener("click", function (e) {
      var b = e.target.closest("button"); if (!b) return;
      if (b.dataset.rm) setFolders(extras().filter(function (x, k) { return k !== +b.dataset.rm - 1; }));
      else if (b.dataset.add) { var inp = box.querySelector("input"), v = inp.value.trim(); if (v) setFolders(extras().concat([v]), function (rej) { if (!rej.length) inp.value = ""; }); }
      else if (b.dataset.pick) D.invoke("jlib_pick_folder", {}).then(function (p) { if (p) setFolders(extras().concat([p])); }).catch(function () {});
    });
    box.addEventListener("keydown", function (e) { if (e.key === "Enter" && e.target.tagName === "INPUT") { e.preventDefault(); box.querySelector("[data-add]").click(); } });
  }
  // "Read all my Journal files": from now on the library is built (and the tab does it by itself next time)
  function startLib() {
    el.startBtn.disabled = true;
    D.invoke("jlib_start", {}).then(function (r) {
      DIR.enabled = true; DIR.got = true; DIR.scanning = true; DIR.done = DIR.total = 0; if (r && r.folders) DIR.folders = r.folders; foldRows();
      fillBegin(true); progress(); pull(true);   // (the card is there at once, the first answer fills in the numbers)
    }).catch(function (e) { DIR.err = String(e && e.message || e); fillStop(); progress(); }).then(function () { el.startBtn.disabled = false; });
  }
  // "Close the library": the page forgets the directory too, nothing is read until the button is pressed again (only GRAVITAS's own copy goes, the game's files are only read)
  function closeLib() {
    if (ROOM.isOpen()) ROOM.close(true);
    D.invoke("jlib_close", {}).then(function (r) {
      clearTimeout(timer); timer = 0; clearTimeout(LT); fillStop(); FILLED = false; ASKED = false; LSIG = ""; YSIG = ""; toastOff(true); chips = []; LW = []; unsplit(); noVer(); QV = { active: false }; DREW = false; LIST.hide(); LIST.clear(); SEL = null; el.q.value = ""; hideSugg();
      if (CALUP) { CAL.setQuery(null); CAL.release && CAL.release(); } CALDUE = true; CALON = VOLS = CMP = false; vis(el.arch, false); vis(el.cmp, false); panels(); D.page.ask([], []); D.reset(); hadData = false; firstShow = true; pendingLib = null;
      DIR.rev = 0; DIR.enabled = false; DIR.scanning = false; DIR.done = DIR.total = 0; DIR.bytes = 0; if (r && r.folders) DIR.folders = r.folders;
      el.body.hidden = true; el.find.hidden = true; libOpen(false); RESET = false; DIR.older = 0; renderChips(); qStatus(); foldRows(); rangeRows(); progress(); updateCost();
    }).catch(function () {});
  }
  // a word or an event taken from the list of what was found: it joins the question as a chip, the typed text goes
  function addChip(t, v) {
    if (!chips.some(function (c) { return c.t === t && c.v === v; })) chips.push({ t: t, v: v });
    if (t === "word") LIT[v] = 1; if (t === "field") keepWords(v);
    if (t === "word" || t === "field") { el.q.value = ""; LW = []; unsplit(); clearTimeout(LT); hideSugg(); }
    renderChips(); runQuery();
  }

  /* ---------- wiring ---------- */
  function openRoom(i, o) {
    o = LIST.roomOpts(o || {});
    D.onRoomOpen = function (ms) { COST.open = ms; updateCost(); };
    ROOM.open(i, o);
  }
  function selectDays(days, title) { SEL = { days: days, title: title }; shown = 24; CAL.setSel({ days: days }); renderBelow(); }
  function texts() {
    if (!el.q) return;
    rangeRows();
    el.q.placeholder = T("jl.ask.ph"); el.q.setAttribute("aria-label", T("jl.ask.ph"));
    Array.prototype.forEach.call(document.querySelectorAll("#v-logbook [data-i18n-aria], #jlRoom [data-i18n-aria]"), function (e) { e.setAttribute("aria-label", T(e.dataset.i18nAria)); });
    Array.prototype.forEach.call(document.querySelectorAll("#jlRoom [data-i18n-ph]"), function (e) { e.placeholder = T(e.dataset.i18nPh); });
  }
  var wired = false;
  function wire() {
    if (wired) return; wired = true;
    D.find.start({ el: function () { return el.find; }, chips: function () { return el.chips2; }, open: function () { return VOLS; }, dir: function () { return DIR; }, pal: function () { return PAL; }, addChip: addChip, act: act, replaceWord: replaceWord, openRoom: function (i) { openRoom(i); } });
    el.bCal.addEventListener("click", function () { panel("cal"); }); el.bVols.addEventListener("click", function () { panel("vols"); }); el.bCmp.addEventListener("click", function () { panel("cmp"); });
    el.startBtn.addEventListener("click", startLib);
    el.libFolders.addEventListener("click", function () { libOpen(el.libPanel.hidden); foldRows(); LIST.fit(); });
    el.libAgain.addEventListener("click", function () { ASKED = true; if (!D.n) FILLED = false; pull(true); });
    el.libClose.addEventListener("click", closeLib);
    [el.range, el.range2, el.range3].forEach(rangeWire);
    [el.folders, el.folders2].forEach(foldWire);
    el.viewSw.addEventListener("click", function (e) { var b = e.target.closest("button"); if (!b) return; el.viewSw.querySelectorAll(".segb").forEach(function (x) { x.classList.toggle("on", x === b); }); SEL = null; CAL.setMode(b.dataset.v); crumbs(); renderBelow(); });
    el.years.addEventListener("click", function (e) {
      var b = e.target.closest("button[data-y]"); if (!b || b.disabled) return; var Y = +b.dataset.y;
      if (CAL.mode() !== "cal") { el.viewSw.querySelectorAll(".segb").forEach(function (x) { x.classList.toggle("on", x.dataset.v === "cal"); }); SEL = null; CAL.setMode("cal"); renderBelow(); }   // (from the volumes layout: back to the calendar, on that year)
      if (LV.k === "year" && LV.Y === Y) { crumbs(); return; }
      go({ k: "year", Y: Y });
    });
    el.crumbs.addEventListener("click", function (e) { var b = e.target.closest("button[data-c]"); if (!b || b.classList.contains("cur")) return; go(b.dataset.c === "lib" ? { k: "lib" } : { k: "year", Y: LV.Y }); });
    el.lens.addEventListener("click", function (e) { var b = e.target.closest(".lensb"); if (!b) return; el.lens.querySelectorAll(".lensb").forEach(function (x) { x.classList.toggle("on", x === b); }); curLens = b.dataset.l; CAL.setLens(curLens); if (SEL) renderBelow(); });
    el.qChips.addEventListener("click", function (e) {
      var b = e.target.closest(".x"); if (!b) return; var x = b.dataset.x;
      if (x === "v") noVer(); else chips.splice(+x, 1);
      LW = split(el.q.value);
      renderChips(); runQuery();
    });
    el.qClear.addEventListener("click", function () { chips = []; LW = []; el.q.value = ""; hideSugg(); unsplit(); noVer(); runQuery(); el.q.focus(); });
    el.qStop.addEventListener("click", function () { if (LIST.A.stopped) LIST.go(); else LIST.stop(); });
    el.tryRow.addEventListener("click", function (e) { var b = e.target.closest(".try"); if (!b) return; clearTimeout(LT); hideSugg(); unsplit(); noVer();
      if (b.dataset.fig) { chips = []; asText([]); el.q.value = T("jl.fig.word." + b.dataset.fig); LW = D.typed(el.q.value).words; } else { chips = [{ t: "kind", v: b.dataset.k }]; LW = []; el.q.value = ""; }
      runQuery(); });
    el.q.addEventListener("input", function () {
      var tx = el.q.value.trim(); clearTimeout(sT); clearTimeout(LT); if (SUGGALL) suggAll(false);
      if (!tx) { hideSugg(); dirSugg = []; unsplit(); if (LW.length) { LW = []; runQuery(); } else qStatus(); return; }
      var my = ++sSeq;
      sT = setTimeout(function () {
        var t0 = performance.now();
        D.invoke("jlib_suggest", { text: tx, max: 9 }).then(function (r) {
          if (my !== sSeq) return; COST.sugg = performance.now() - t0;
          dirSugg = Array.isArray(r) ? r.slice() : []; showSugg(buildSugg(tx)); updateCost();
        }).catch(function () { if (my === sSeq) { dirSugg = []; showSugg(buildSugg(tx)); } });
      }, 90);
      // the library looks as you type: about 0.2 s after the last key, from two letters on (a new question stops the one that is running)
      LT = setTimeout(function () {
        var w = split(tx);
        if (w.join("\u0001") !== LW.join("\u0001")) { LW = w; runQuery(); } else qStatus();
      }, 200);
    });
    el.q.addEventListener("keydown", function (e) {
      if (e.key === "ArrowDown" && el.sugg.hidden) { LIST.focus(); e.preventDefault(); return; }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { if (!sugg.length || el.sugg.hidden) return; sIdx = (sIdx + (e.key === "ArrowDown" ? 1 : -1) + sugg.length) % sugg.length; el.sugg.querySelectorAll("li").forEach(function (li, i) { li.classList.toggle("on", i === sIdx); if (i === sIdx) li.scrollIntoView({ block: "nearest", inline: "nearest" }); }); e.preventDefault(); }
      else if (e.key === "Enter") { if (sugg[sIdx]) { pick(sugg[sIdx]); e.preventDefault(); } else if (liveWords(el.q.value.trim()).length) { pick({ t: "word", live: true, v: el.q.value.trim() }); e.preventDefault(); } }
      else if (e.key === "Escape") { hideSugg(); e.stopPropagation(); }
      else if (e.key === "Backspace" && !el.q.value) { if (chips.length) chips.pop(); else if (VER >= 0) noVer(); else return; runQuery(); }
    });
    el.sugg.addEventListener("mousedown", function (e) { var li = e.target.closest("li"); if (li) { e.preventDefault(); pick(sugg[+li.dataset.i]); } });
    el.suggMore.addEventListener("mousedown", function (e) { e.preventDefault(); suggAll(true); });   // (the box keeps the keyboard)
    addEventListener("resize", suggFit);
    el.q.addEventListener("blur", function () { setTimeout(hideSugg, 120); });
    document.addEventListener("keydown", function (e) {
      if (!shownNow() || ROOM.isOpen()) return;
      if (e.key === "/" && !/^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement.tagName)) { el.q.focus(); e.preventDefault(); }
      else if (e.key === "Escape" && CALON && LV.k !== "lib" && CAL.mode() === "cal") zoom(-1);
    });
    el.below.addEventListener("click", function (e) {
      var f = e.target.closest("[data-f]"); if (f) { var i = +f.dataset.f; CAL.setSel({ f: i }); openRoom(i); return; }
      var d = e.target.closest("[data-d]"); if (d) { var dd = +d.dataset.d, D2 = DY(); LV = { k: "month", Y: D2.y[dd], M: D2.mo[dd] }; if (CAL.mode() === "cal") { CAL.goto(LV); crumbs(); } selectDays([dd]); return; }
      if (e.target.closest("[data-only]")) { onlyDays(); return; }
      if (e.target.closest("[data-more]")) { shown += 24; renderBelow(); return; }
    });
    el.patch.addEventListener("change", function (e) { if (e.target.id === "jlPtA") { PA = +e.target.value; renderPatches(); } else if (e.target.id === "jlPtB") { PB = +e.target.value; renderPatches(); } });
    el.patch.addEventListener("click", function (e) {
      var b = e.target.closest("[data-ev]"); if (!b) return;
      chips = [{ t: "kind", v: b.dataset.ev }]; LW = []; unsplit(); el.q.value = ""; VER = PB > 0 ? PB : -1; if (CALUP) CAL.setVer(VER); runQuery();
      intoView(el.q);
    });
  }

  // the language changed: every text made in this file is made again
  JL.relang = function () {
    if (!booted) return; U.setLoc(); texts(); if (D.page) D.page.relang(); [el.folders, el.folders2].forEach(function (b) { if (b) foldInit(b); }); foldRows();
    [el.range, el.range2, el.range3].forEach(function (b) { if (b) b.textContent = ""; }); rangeRows(); LIST.relang();
    if (!inited || !D.n || FILL) { progress(); return; }
    D.find.reset(); YSIG = ""; libText(); examples(); renderChips(); qStatus(); D.find.render(); el.missing.textContent = LIST.missing();
    if (CALON) { stats(false); crumbs(); legend(); lensBar(); renderBelow(); updateCost(); CAL.touch(); CAL.drawRib(); } else CALDUE = true;
    if (CMP) renderPatches();
    ROOM.relang();
  };
  if (D.live && D.live.sub) D.live.sub(function () { if (shownNow() && DIR.enabled) { clearTimeout(timer); timer = setTimeout(function () { pull(false); }, 60); } });   // (the room's Live was switched: the pace of the next look changes at once)
  D.pull = function () { if (DIR.enabled) pull(false); };   // (the list has heard of a Journal the directory here does not have yet)
  JL.debug = function () { return { D: D, A: LIST.A, QV: QV, chips: chips, DIR: DIR, CAL: CAL }; };
})();
