"use strict";
// GRAVITAS Detailed Logbook, the CREDITS on the page while the question is about them (jl-pages.js): the balance, what came in and went out on every day and by kind, the lines
// themselves, and what the game did not write. Rust (jlib/fig_money.rs) reads the lines and adds them up, on this PC's clock. This file shows it.
// Days, kinds and the row "not written by the game" together are always the change of the balance. Money moved to the carrier or back stands in a column of its own: it is no
// expense. What is not known is not guessed: for money without a line only what else stands in the Journal of that time is said.
// While the block is shown it asks once a second what is new and gets the days only when something is. The rows of the list are asked for when they are seen.
(function () {
  var D = window.JLD, U = D.U, T = D.T, S = D.say, P = D.page, X = D.credits = {};
  var EVERY = 1000, BUSY = 300, PAGE = 100, REST = 255, VIEWS = ["day", "kind", "line", "rest"], BACK = [30, 90, 0];
  var el = {}, on = false, timer = 0, asking = false, stamp = 0, R = {}, A = null, DAYS = [], view = "day", only = {}, tb = null, tz = null, err = "", today = 0;
  var rows = new Map(), total = 0, getting = false, want = null, ask = 0;                       // (the list of lines: what has come of it)
  var had = null, serie = 0, back = 0, pts = [], place = [], hit = -1, CF = null, cl = "";       // (the graph)

  function $(x) { return document.getElementById(x); }
  function txt(n, v) { if (n.textContent !== v) n.textContent = v; }
  function vis(n, x) { if (n.hidden === x) n.hidden = !x; }
  function tip(n, v) { if (n.title !== v) n.title = v; }
  function seg(id, list, f) {   // one of a few: buttons in a row, with the arrow keys
    var e = $(id); e.innerHTML = list.map(function (v) { return '<button type="button" class="segb" role="radio" data-v="' + v + '"></button>'; }).join("");
    e.addEventListener("click", function (x) { x = x.target.closest("[data-v]"); if (x) f(x.dataset.v); });
    e.addEventListener("keydown", function (x) {
      var d = x.key === "ArrowRight" ? 1 : x.key === "ArrowLeft" ? -1 : 0, b = [].slice.call(e.children), i = b.indexOf(document.activeElement); if (!d || i < 0) return; x.preventDefault();
      i = (i + d + b.length) % b.length; f(b[i].dataset.v); b[i].focus();
    });
  }
  function press(e, v) { [].forEach.call(e.children, function (x) { var y = x.dataset.v === String(v); x.classList.toggle("on", y); x.setAttribute("aria-checked", y ? "true" : "false"); x.tabIndex = y ? 0 : -1; }); }
  function build() {
    if (el.box) return; el.box = $("jlCredits");
    el.box.innerHTML = '<div class="dl-stats jm-stats">' + [0, 1, 2, 3, 4].map(function (i) { return '<div class="stat" id="crT' + i + '"><b></b><span></span><small></small></div>'; }).join("") +
      '<div class="jm-more"><button type="button" class="btn ghost sm" id="crOpen" aria-expanded="false" aria-controls="crPart"></button><label class="jp-l" id="crWhoL" hidden><span></span><select class="sel" id="crWho"></select></label><small id="crN" aria-live="polite"></small></div></div>' +
      '<div id="crPart" hidden><section class="card cr-g"><div class="jp-row jm-row"><div class="jseg" id="crG" role="radiogroup"></div><div class="jseg" id="crR" role="radiogroup"></div><span class="cr-at" id="crAt"></span></div>' +
      '<canvas id="crC" tabindex="0" role="img"></canvas></section><section class="card jp-bar"><div class="jp-row jm-row"><div class="jseg" id="crBy" role="radiogroup"></div><button type="button" class="chip2b on" id="crDay" hidden></button><button type="button" class="chip2b on" id="crKind" hidden></button></div>' +
      '<p class="note jp-note" id="crNote"></p></section><div id="crList"></div></div>';
    ["Open", "WhoL", "Who", "N", "Part", "G", "R", "At", "C", "By", "Day", "Kind", "Note", "List"].forEach(function (k) { el[k] = $("cr" + k); });
    seg("crBy", VIEWS, function (v) { go(v, v === "line" && view === "kind" ? only : {}); });
    seg("crG", [0, 1, 2, 3], function (v) { serie = +v; hit = -1; press(el.G, serie); graph(); });
    seg("crR", BACK, function (v) { back = +v; hit = -1; press(el.R, back); graph(); });
    el.Open.addEventListener("click", function () { vis(el.Part, el.Part.hidden); texts(); if (!el.Part.hidden) { fill(); tb.fit(); } D.history.fit(); });
    el.Day.addEventListener("click", function () { go(only.kind == null ? "day" : view, only.kind == null ? {} : { kind: only.kind }); });
    el.Kind.addEventListener("click", function () { go("kind", only.day == null ? {} : { day: only.day }); });
    el.Who.addEventListener("change", function () { var w = R.who[+el.Who.value]; if (!w) return; D.whose = { id: w.id, realm: w.realm, name: w.name }; stamp = 0; only = {}; hit = -1; again(); look(); if (D.stats) D.stats.look(); });
    el.C.addEventListener("pointermove", function (e) { var x = e.clientX - el.C.getBoundingClientRect().left, b = -1, d = 1e9; place.forEach(function (p, i) { if (Math.abs(p[0] - x) < d) { d = Math.abs(p[0] - x); b = i; } }); if (b !== hit) { hit = b; draw(); } });
    el.C.addEventListener("pointerleave", function () { hit = -1; draw(); });
    el.C.addEventListener("keydown", function (e) { var d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (!d || !place.length) return; e.preventDefault(); hit = Math.max(0, Math.min(place.length - 1, hit < 0 ? place.length - 1 : hit + d)); draw(); });
    new ResizeObserver(function () { if (on) draw(); }).observe(el.C); addEventListener("gv-theme", function () { if (on) draw(); });
    press(el.G, serie); press(el.R, back); texts(); table();
  }
  function texts() {
    if (!el.box) return; var o = !el.Part.hidden;
    txt(el.Open, T(o ? "jl.cr.shut" : "jl.cr.open")); tip(el.Open, T("tip.jl.cr.open")); el.Open.setAttribute("aria-expanded", o ? "true" : "false"); el.Open.classList.toggle("on", o);
    [].forEach.call(el.By.children, function (x) { txt(x, T("jl.cr.by." + x.dataset.v)); tip(x, T("tip.jl.cr.by." + x.dataset.v)); });
    [].forEach.call(el.G.children, function (x) { txt(x, T("jl.cr.g." + x.dataset.v)); tip(x, T("tip.jl.cr.g")); }); [].forEach.call(el.R.children, function (x) { txt(x, T("jl.cr.r." + x.dataset.v)); tip(x, T("tip.jl.cr.r")); });
    el.By.setAttribute("aria-label", T("jl.cr.by")); el.G.setAttribute("aria-label", T("jl.cr.g")); el.R.setAttribute("aria-label", T("jl.cr.r")); tip(el.C, T("tip.jl.cr.graph"));
    txt(el.WhoL.firstChild, T("jm.who")); tip(el.Who, T("tip.jl.cr.who")); tip(el.Day, T("tip.jl.cr.only")); tip(el.Kind, T("tip.jl.cr.only"));
  }

  /* ---------- the numbers ---------- */
  function cr(n) { return T("logbook.u.cr", { n: U.n(n) }); }
  function sg(n) { return n ? (n > 0 ? "+" : "−") + U.n(Math.abs(n)) : "0"; }
  function few(n) { if (cl !== U.loc()) { cl = U.loc(); CF = new Intl.NumberFormat(cl, { notation: "compact", maximumFractionDigits: 1 }); } return CF.format(n); }
  function sfew(n) { return (n > 0 ? "+" : "−") + few(Math.abs(n)); }
  function date(d) { return U.date(new Date(1970, 0, 1 + d)); }   // (a day of Rust: its number since 1970, on this PC's clock)
  function now() { var d = new Date(); return Math.round(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / 864e5); }
  function name(k) { return T("jl.cr.k." + (k === REST ? "rest" : A.kinds[k])); }
  function isShare(k) { return k !== REST && A.kinds[k] === "share"; }
  function isBank(k) { return k !== REST && A.kinds[k] === "bank"; }
  function sum(r, k, a, b, c, d) { if (k === REST) r.rest += a + c; else if (isBank(k)) r.move += a + c; else { r.in += a; r.out += c; } r.n += a + c; if (k !== REST) r.c += b + d; }
  function take(r) {
    A = r; DAYS = (r.list || []).map(function (x) {
      var d = { k: x[0], day: x[0], bal: x[1], in: 0, out: 0, move: 0, rest: 0, n: 0, c: 0, by: [] }, i, a = x[2];
      for (i = 0; i < a.length; i += 5) { sum(d, a[i], a[i + 1], a[i + 2], a[i + 3], a[i + 4]); d.by.push(a.slice(i, i + 5)); }
      return d;
    });
  }
  function kinds() {
    var m = new Map(); DAYS.forEach(function (d) { if (only.day != null && d.day !== only.day) return; d.by.forEach(function (a) { var r = m.get(a[0]); if (!r) m.set(a[0], r = { k: "k" + a[0], kind: a[0], in: 0, out: 0, n: 0, c: 0 }); if (a[0] !== REST && !isBank(a[0])) { r.in += a[1]; r.out += a[3]; } r.n += a[1] + a[3]; r.c += a[2] + a[4]; }); });
    return Array.from(m.values());
  }
  function most(d) { return d.by.map(function (a) { return [a[0], a[1] + a[3]]; }).filter(function (a) { return a[1]; }).sort(function (a, b) { return Math.abs(b[1]) - Math.abs(a[1]); }); }
  function stamped(t) { t = new Date(t * 1000); return U.date(t) + ", " + U.hhmm(t); }
  function restText(x) {   // [Journal, line, time, REST, amount, balance, the reading before, hints]
    var h = x[7].map(function (n, i) { return n ? T("jl.cr.h." + i, { n: U.n(n) }) : ""; }).filter(Boolean);
    return [T("jl.cr.rest", { d: stamped(x[6]) }), h.length ? T("jl.cr.meet", { x: h.join(", ") }) : ""];
  }

  /* ---------- the list ---------- */
  function money(id, label, f, o) { var c = { id: id, num: true, label: label, tip: "tip." + label, w: function (w) { return w < 620 ? "94px" : "108px"; }, val: f, html: function (r) { var n = f(r); return n ? '<b class="' + (n > 0 ? "cr-p" : "cr-m") + '">' + sg(n) + "</b>" : '<i class="cr-0">0</i>'; } }; for (var k in o || {}) c[k] = o[k]; return c; }
  function g(k) { return function (r) { return r[k]; }; }
  function cols() {
    // (a row of a day adds up on the screen: the four sums are all there or none of them, and the balance goes first)
    var bal = { id: "bal", num: true, min: 840, label: "jl.cr.c.bal", tip: "tip.jl.cr.c.bal", w: "108px", val: g("bal"), html: function (r) { return U.n(r.bal); } };
    var lines = { id: "c", num: true, min: 700, label: "jl.cr.c.lines", tip: "tip.jl.cr.c.lines", w: "70px", val: g("c"), html: function (r) { return U.n(r.c); } };
    if (view === "day") return [{ id: "t", desc: true, label: "jl.cr.c.day", tip: "tip.jl.cr.c.day", w: "minmax(86px,104px)", val: g("day"), html: function (r) { return "<b>" + U.esc(date(r.day)) + "</b>"; } },
      money("in", "jl.cr.c.in", g("in"), { min: 710 }), money("out", "jl.cr.c.out", g("out"), { min: 710 }), money("move", "jl.cr.c.move", g("move"), { min: 710 }), money("rest", "jl.cr.c.rest", g("rest"), { min: 710, tip: "tip.jl.cr.by.rest" }), money("n", "jl.cr.c.sum", g("n")), bal,
      { id: "top", min: 980, cls: "jm-t", label: "jl.cr.c.top", tip: "tip.jl.cr.c.top", w: "minmax(0,1fr)", html: function (r) { return U.esc(most(r).slice(0, 3).map(function (a) { return name(a[0]) + " " + sfew(a[1]); }).join(", ")); } }];
    if (view === "kind") return [{ id: "k", label: "jl.cr.c.kind", tip: "tip.jl.cr.c.kind", w: "minmax(110px,300px)", val: function (r) { return name(r.kind); }, html: function (r) { return "<b>" + U.esc(name(r.kind)) + "</b>"; } },
      money("in", "jl.cr.c.in", g("in"), { min: 460 }), money("out", "jl.cr.c.out", g("out"), { min: 460 }), money("n", "jl.cr.c.sum", g("n")), lines, { id: "x", min: 700, w: "minmax(0,1fr)", html: function () { return ""; } }];
    return [{ id: "t", time: true, label: "jl.cr.c.when", tip: "tip.jl.cr.c.when", cls: "jh-time", w: function (w) { return w < 620 ? "86px" : "172px"; }, html: function (r) { return '<i class="jh-d">' + U.esc(U.date(new Date(r.t * 1000))) + '</i><i class="jh-t">' + U.hms(r.t) + "</i>"; } },
      money("n", "jl.cr.c.n", g("n")), view === "rest" ? null : { id: "kind", min: 760, label: "jl.cr.c.kind", tip: "tip.jl.cr.c.kind", cls: "jm-t", w: "minmax(0,200px)", html: function (r) { return U.esc(name(r.kind)); } },
      { id: "what", label: "jl.cr.c.what", tip: "tip.jl.cr.c.what", w: "minmax(0,1fr)", html: function (r) { return r.html; } }, { id: "bal", num: true, min: 640, label: "jl.cr.c.bal", tip: "tip.jl.cr.c.bal", w: "108px", html: function (r) { return U.n(r.bal); } }].filter(Boolean);
  }
  function far() { return view === "line" || view === "rest"; }
  function table() {
    if (tb) tb.drop(); rows.clear(); total = 0; ask++; getting = false; want = null;
    tb = window.JLTABLE.make(el.List, { row: 36, fit: false, cols: cols(), key: g("k"), open: open, empty: empty, rowTip: rowTip, colour: function (r) { return r.n > 0 ? "var(--cyan)" : ""; }, source: far() ? { get: function (i) { return rows.get(i); }, need: need } : null });
    if (!far()) tb.sortBy(view === "kind" ? "n" : "t", true); press(el.By, view);
  }
  // the commander he has chosen (both blocks show the same one), null: who entered the game last
  function who() { return D.whose ? [D.whose.id, D.whose.realm] : null; }
  function filter() { return { who: who(), tz: tz, day: only.day == null ? null : only.day, kind: view === "rest" ? REST : only.kind == null ? null : only.kind }; }
  function make(x) {
    var r = { k: x[0] + ":" + x[1] + ":" + x[3] + ":" + x[4], f: x[0], l: x[1], t: x[2], kind: x[3], n: x[4], bal: x[5] }, m;
    if (r.kind === REST || isShare(r.kind)) { m = r.kind === REST ? restText(x) : [T("jl.cr.share", { d: stamped(x[6]) })]; r.html = U.esc(m.filter(Boolean).join(". ")); r.say = m.filter(Boolean).join("\n"); }
    else { m = /"event"\s*:\s*"([^"]*)"/.exec(x[6] || ""); var p = S.say(m ? m[1] : "", x[6], null, x[7]); r.html = S.html(p); r.say = S.text(p); }
    return r;
  }
  function get(a, n, back) {
    var q = filter(), id = ++ask; q.from = a; q.n = n; getting = true;
    D.invoke("jlib_money_rows", { a: q }).then(function (r) { if (id !== ask) return; getting = false; if (r && r.ok) back(r); if (want) { var w = want; want = null; need(w[0], w[1]); } }).catch(function () { if (id === ask) getting = false; });
  }
  function put(r) { r.rows.forEach(function (x, i) { rows.set(r.from + i, make(x)); }); }
  function need(a, n) {
    if (getting) { want = [a, n]; return; } var x, b = a + n; while (a < b && (x = rows.get(a)) && !x.old) a++; if (a >= b) return;
    get(Math.max(0, a - 10), PAGE, function (r) { if (r.total !== total) return fresh(); if (rows.size > 3000) rows.clear(); put(r); tb.redraw(); });
  }
  // the list may be another one now: its first page comes anew. Lines that are new stand above the one that was the first
  function fresh() {
    var top = rows.get(0), had = total;
    get(0, PAGE, function (r) {
      var at = -1, i, n = r.rows.map(make); if (top) for (i = 0; i < n.length; i++) if (n[i].k === top.k) { at = i; break; }
      rows.clear(); total = r.total; n.forEach(function (x, k) { rows.set(k, x); }); if (at < 0 || !had) tb.count(total, 0, true); else { tb.count(total, at); tb.redraw(true); }
    });
  }
  function rowTip(r) {
    if (view === "day") return [date(r.day)].concat(most(r).map(function (a) { return name(a[0]) + ": " + sg(a[1]); }), T("jl.cr.c.bal") + ": " + U.n(r.bal), T("tip.jl.cr.row.day")).join("\n");
    if (view === "kind") return [name(r.kind) + ": " + sg(r.n), T("tip.jl.cr.row.kind")].join("\n");
    return [U.when(r.t), name(r.kind) + ": " + sg(r.n), r.say, T(r.kind === REST || isShare(r.kind) ? "tip.jl.cr.row.rest" : "tip.jl.cr.row.line")].join("\n");
  }
  function open(r) {
    if (view === "day") go("kind", { day: r.day }); else if (view === "kind") go("line", { day: only.day, kind: r.kind }); else { P.openLine(r.f, r.l, { onClose: function () { if (on) tb.focus(); } }); return; }
    tb.focus();
  }
  function go(v, o) { if (v === view && o.day === only.day && o.kind === only.kind) return; view = v; only = o; table(); fill(); }
  function again() { if (far()) { table(); } }

  /* ---------- the graph: one number over time, light and by hand ---------- */
  function graph() {
    if (el.Part.hidden) return; pts = A && A.lines && A.lines[serie] || [];   // (no answer, no such line: an empty graph, never the one before)
    var end = pts.length ? pts[pts.length - 1] : null;
    if (serie === 0 && end && A.open) pts = pts.concat([[Math.max(end[0], A.t), A.now]]);
    if (back && end) { var from = Math.max(end[0], Date.now() / 1000) - back * 86400, i = 0; while (i < pts.length && pts[i][0] < from) i++; pts = pts.slice(Math.max(0, i - 1)); if (i > 0 && pts.length) pts = [[from, pts[0][1]]].concat(pts.slice(1)); }
    draw();
  }
  function unit(n) { return serie < 2 ? cr(n) : serie === 2 ? T("jl.st2.u.mc", { n: U.n(n) }) : U.n(n); }
  function draw() {
    var c = el.C; if (!c || el.Part.hidden) return; var w = c.clientWidth, h = c.clientHeight, q = Math.min(2, window.devicePixelRatio || 1); if (!w || !h) return;
    if (c.width !== Math.round(w * q) || c.height !== Math.round(h * q)) { c.width = Math.round(w * q); c.height = Math.round(h * q); }
    var x = c.getContext("2d"), cs = getComputedStyle(document.documentElement), col = function (n, f) { return (cs.getPropertyValue(n) || "").trim() || f; }, line = col("--cyan", "#6ae8ff"), dim = col("--dim", "#9a93b8"), grid = col("--line", "rgba(255,255,255,.1)");
    x.setTransform(q, 0, 0, q, 0, 0); x.clearRect(0, 0, w, h); x.font = "11px " + (col("--font-ui", "") || "sans-serif"); place = [];
    if (pts.length < 1) { x.fillStyle = dim; x.textAlign = "center"; x.fillText(T("jl.cr.g.none"), w / 2, h / 2); txt(el.At, ""); c.setAttribute("aria-label", T("jl.cr.g.none")); return; }
    var t0 = pts[0][0], t1 = Math.max(pts[pts.length - 1][0], t0 + 1), lo = Infinity, hi = -Infinity; pts.forEach(function (p) { lo = Math.min(lo, p[1]); hi = Math.max(hi, p[1]); });
    var raw = (hi - lo || Math.abs(hi) || 1) / 3, pow = Math.pow(10, Math.floor(Math.log10(raw))), st = [1, 2, 5, 10].map(function (k) { return k * pow; }).filter(function (k) { return k >= raw; })[0]; lo = Math.floor(lo / st) * st; hi = Math.max(lo + st, Math.ceil(hi / st) * st);
    var mark = [], v; for (v = lo; v <= hi + st / 2; v += st) mark.push(v); var L = Math.max.apply(null, mark.map(function (m) { return x.measureText(few(m)).width; })) + 10, B = h - 20, X0 = function (t) { return L + (t - t0) / (t1 - t0) * (w - L - 8); }, Y = function (n) { return B - (n - lo) / (hi - lo) * (B - 8); };
    x.lineWidth = 1; x.textBaseline = "middle"; x.textAlign = "right"; mark.forEach(function (m) { var y = Math.round(Y(m)) + .5; x.strokeStyle = grid; x.beginPath(); x.moveTo(L, y); x.lineTo(w - 8, y); x.stroke(); x.fillStyle = dim; x.fillText(few(m), L - 6, y); });
    x.textBaseline = "alphabetic"; x.textAlign = "left"; x.fillText(U.date(new Date(t0 * 1000)), L, h - 4); x.textAlign = "right"; x.fillText(U.date(new Date(t1 * 1000)), w - 8, h - 4);
    // (the number stays until the game writes another one: steps, no slopes)
    x.beginPath(); pts.forEach(function (p, i) { var a = X0(p[0]), b = Y(p[1]); place.push([a, b, p]); if (i) { x.lineTo(a, place[i - 1][1]); x.lineTo(a, b); } else x.moveTo(a, b); }); x.strokeStyle = line; x.lineWidth = 1.75; x.lineJoin = "round"; x.stroke();
    x.lineTo(place[place.length - 1][0], B); x.lineTo(place[0][0], B); x.closePath(); x.globalAlpha = .1; x.fillStyle = line; x.fill(); x.globalAlpha = 1;
    if (hit >= place.length) hit = -1; var k = hit < 0 ? place.length - 1 : hit, z = place[k];
    if (hit >= 0) { x.strokeStyle = dim; x.lineWidth = 1; x.beginPath(); x.moveTo(Math.round(z[0]) + .5, 8); x.lineTo(Math.round(z[0]) + .5, B); x.stroke(); }
    x.fillStyle = line; x.beginPath(); x.arc(z[0], z[1], 3.5, 0, 7); x.fill();
    var say = U.date(new Date(z[2][0] * 1000)) + ", " + U.hhmm(new Date(z[2][0] * 1000)) + ": " + unit(z[2][1]); txt(el.At, say); c.setAttribute("aria-label", T("jl.cr.g." + serie) + ". " + say);
  }

  /* ---------- what is on the page ---------- */
  function card(i, n, label, small, t) { var e = $("crT" + i); txt(e.children[0], n); txt(e.children[1], T(label)); txt(e.children[2], small); tip(e, [small, t].filter(Boolean).join("\n")); }
  function fill() {
    if (!el.box) return; today = now(); var l = A && A.lines || [[], [], [], []], last = function (i) { return l[i].length ? l[i][l[i].length - 1] : null; }, at = function (p) { return p ? U.date(new Date(p[0] * 1000)) + ", " + U.hhmm(new Date(p[0] * 1000)) : ""; }, has = A && A.last, d = DAYS[0] && DAYS[0].day === today ? DAYS[0] : null, a = last(1), c = last(2), m = last(3);
    card(0, has ? (A.open ? "≈ " : "") + cr(A.now) : "-", "jl.cr.bal", has ? at(A.last) : "", T("tip.jl.cr.bal") + (has && A.open ? "\n" + T("jl.cr.unsure", { n: U.n(A.open) }) : ""));
    card(1, d ? sg(d.n) : has ? "0" : "-", "jl.cr.today", d ? T("jl.cr.inout", { a: few(d.in), b: few(-d.out || 0) }) : has ? T("jl.cr.quiet") : "", T("tip.jl.cr.today") + (d ? "\n" + most(d).map(function (x) { return name(x[0]) + ": " + sg(x[1]); }).join("\n") : ""));
    card(2, a ? cr(a[1]) : "-", "jl.cr.assets", at(a), T("tip.jl.cr.assets")); card(3, c ? U.n(c[1]) : "-", "jl.cr.coins", at(c), T("tip.jl.cr.coins")); card(4, m ? U.n(m[1]) : "-", "jl.cr.merits", at(m), T("tip.jl.cr.merits"));
    var W = R.who || []; if (D.whose && !R.run && !R.scanning && !W.some(function (x) { return x.id === D.whose.id && x.realm === D.whose.realm; })) D.whose = null;   // (he left the library)
    vis(el.WhoL, W.length > 1); if (W.length > 1) { var h = W.map(function (x, k) { return '<option value="' + k + '">' + U.esc(x.realm ? T("jl.cr.realm." + x.realm, { c: x.name }) : x.name || "?") + "</option>"; }).join(""); if (el.Who._h !== h) { el.Who._h = h; el.Who.innerHTML = h; } el.Who.value = String(A && A.at || 0); }
    vis(el.Day, only.day != null); if (only.day != null) txt(el.Day, T("jl.cr.only", { x: date(only.day) })); vis(el.Kind, only.kind != null); if (only.kind != null && A && A.kinds) txt(el.Kind, T("jl.cr.only", { x: name(only.kind) }));
    if (!el.Part.hidden) { if (view === "day") tb.rows(DAYS); else if (view === "kind") tb.rows(kinds()); else fresh(); graph(); }
    state();
  }
  function state() {
    if (!el.box) return; var busy = R.run ? T("jh.reading", { a: U.n(R.read), b: U.n(R.of) }) : R.scanning && R.todo > 3 ? T("jh.reading", { a: U.n(R.done || 0), b: U.n(R.todo) }) : "", a = [T(view === "rest" ? "jl.cr.note.rest" : "jl.cr.note")];
    txt(el.N, err ? T("jl.empty.err") : busy); if (view === "day" || view === "kind") a.push(T("jl.cr.note.rest"));
    if (A && A.first && !busy) a.push(T("jl.cr.note.first", { d: U.date(new Date(A.first[0] * 1000)) })); if (A && A.bad) a.push(T("jl.cr.note.bad", { n: U.n(A.bad) })); if (R.days) a.push(T("jh.days", { d: T("jl.range." + R.days) }));
    txt(el.Note, a.join(" ")); if (tb) tb.empty();
  }
  function empty() {
    if (!stamp || R.run || R.scanning) return U.esc(T("jh.wait")); var k = !A || !A.last ? "jl.cr.none" : view === "rest" ? "jl.cr.none.rest" : "jl.cr.none.line";
    return "<b>" + U.esc(T(k)) + "</b><p>" + U.esc(T(k + ".d")) + "</p>";
  }

  /* ---------- what is new ---------- */
  function look() {
    if (!on || asking) return; asking = true; clearTimeout(timer); var w = D.whose; if (w !== had) { had = w; stamp = 0; }
    D.invoke("jlib_money_look", { a: { stamp: stamp, tz: tz, who: who() } }).then(function (r) {
      asking = false; if (!r || r.enabled === false) return plan(EVERY); if (!r.ok) throw r.error; if (w !== D.whose) return look(); err = ""; var was = R; R = r;
      if (r.who) { stamp = r.stamp; take(r); fill(); } else { R.who = was.who; if (now() !== today) fill(); else state(); }
      plan(r.run || r.scanning ? BUSY : EVERY);
    }).catch(function (e) { asking = false; err = String(e && e.message || e || "?"); state(); plan(3000); });
  }
  function plan(ms) { clearTimeout(timer); timer = on ? setTimeout(look, ms) : 0; }

  X.debug = function () { return { R: R, A: A, DAYS: DAYS, view: view, only: only, rows: rows, total: total, tb: tb, on: on, timer: timer, pts: pts, place: place, kinds: kinds }; };
  P.add({ id: "credits", box: "jlCredits", words: "jl.fig.words.credits", en: "credits",
    show: function () { build(); on = true; tz = D.zone(["00:00"]); tb.fit(); state(); look(); },
    hide: function () { on = false; clearTimeout(timer); timer = 0; },
    relang: function () { if (!el.box) return; texts(); el.Who._h = null; table(); fill(); }
  });
})();
