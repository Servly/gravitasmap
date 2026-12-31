"use strict";
// GRAVITAS Detailed Logbook, the figures of Powerplay merits, on the page while the question is about them (jl-pages.js): how many Powerplay merits an operation, a session, a day, a system or a Powerplay week brought. The number first, then the list.
// Rust (jlib/merits.rs) knows the merit lines and what each is worth: the game's own totals decide, a line it wrote twice counts once. This page only groups them, so a
// change of the grouping asks nothing. While the page is on the screen it asks about once a second what is new and gets only that; while it is not, it asks nothing.
// What the Journals do not say is said here: an operation without a total since, a rise without a line, a number that is not sure (the sign ≈: a line that could be
// another, or the newest lines no total has confirmed yet), and that the beginning of a Powerplay week is an assumption (WEEK).
// Rust sends numbers that move when older Journals come in or go (commanders, systems, sessions): what the player has chosen is kept by its name.
(function () {
  var D = window.JLD, U = D.U, T = D.T, P = D.page, M = D.merits = {};
  // Powerplay weeks: Thursday 07:00 UTC, the hour Frontier's weekly tick is known by. No Journal line says it, so the page calls it an assumption. (1 Jan 1970 was a Thursday)
  var WEEK = 604800, TICK = 7 * 3600;
  var EVERY = 1000, BUSY = 300, VIEWS = ["op", "ses", "day", "sys", "cyc", "line"];
  var el = {}, on = false, timer = 0, asking = false, stamp = 0, R = {}, L = [], O = [], S = [], F = [], N = [], G = [], C = [], view = "op", who = -1, whoId = null, seenId = null, only = null, tb = null, day0 = 0, err = "";

  function $(x) { return document.getElementById(x); }
  function txt(n, v) { if (n.textContent !== v) n.textContent = v; }
  function vis(n, x) { if (n.hidden === x) n.hidden = !x; }
  function tip(n, v) { if (n.title !== v) n.title = v; }
  function b(c, id) { return '<div class="stat" id="jm' + id + '"><b></b><span></span><small></small></div>'; }
  function build() {
    if (el.box) return; el.box = $("jlMerits");
    el.box.innerHTML = '<div class="dl-stats jm-stats">' + ["Op", "Ses", "Day", "Cyc", "All"].map(function (x) { return b("", x); }).join("") +
      '<div class="jm-more"><button type="button" class="btn ghost sm" id="jmOpen" aria-expanded="false" aria-controls="jmPart"></button><label class="jp-l" id="jmWhoL" hidden><span></span><select class="sel" id="jmWho"></select></label><small id="jmN" aria-live="polite"></small></div></div>' +
      '<div id="jmPart" hidden><section class="card jp-bar"><div class="jp-row jm-row"><div class="jseg" id="jmBy" role="radiogroup"></div>' +
      '<button type="button" class="chip2b on" id="jmOnly" hidden></button></div><p class="note jp-note" id="jmNote"></p></section><div id="jmList"></div></div>';
    ["Op", "Ses", "Day", "Cyc", "All", "By", "WhoL", "Who", "Only", "N", "Note", "List", "Open", "Part"].forEach(function (k) { el[k] = $("jm" + k); });
    el.By.innerHTML = VIEWS.map(function (v) { return '<button type="button" class="segb" role="radio" data-by="' + v + '"></button>'; }).join("");
    el.By.addEventListener("click", function (e) { var x = e.target.closest("[data-by]"); if (x) go(x.dataset.by, null); });
    el.By.addEventListener("keydown", function (e) {
      var d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (!d) return; e.preventDefault();
      var v = VIEWS[(VIEWS.indexOf(view) + d + VIEWS.length) % VIEWS.length]; go(v, null); el.By.querySelector('[data-by="' + v + '"]').focus();
    });
    el.Only.addEventListener("click", function () { go(only ? only.by : "op", null); });
    el.Who.addEventListener("change", function () { var c = C[+el.Who.value]; if (c) whoId = c.id; only = null; fill(); });
    // (the numbers stand over the list of lines; how they are made up is one click away, so the lines are on the screen too)
    el.Open.addEventListener("click", function () { vis(el.Part, el.Part.hidden); texts(); if (!el.Part.hidden) tb.fit(); D.history.fit(); });
    texts(); table();
  }
  function texts() {
    if (!el.box) return;
    [].forEach.call(el.By.children, function (x) { txt(x, T("jm.by." + x.dataset.by)); tip(x, T("tip.jm.by." + x.dataset.by)); });
    txt(el.Open, T(el.Part.hidden ? "jm.open" : "jm.shut")); tip(el.Open, T("tip.jm.open")); el.Open.setAttribute("aria-expanded", el.Part.hidden ? "false" : "true"); el.Open.classList.toggle("on", !el.Part.hidden);
    el.By.setAttribute("aria-label", T("jm.by")); txt(el.WhoL.firstChild, T("jm.who")); tip(el.Who, T("tip.jm.who")); tip(el.Only, T("tip.jm.only"));
  }

  /* ---------- the numbers ---------- */
  function mine(x) { return who < 0 || x === who; }
  function worth(l) { return l[3] - l[4]; }
  function week(t) { return Math.floor((t - TICK) / WEEK); }
  function day(t) { var d = new Date(t * 1000); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() / 1000; }
  function num(n, unsure) { return (unsure ? "≈ " : "") + U.n(n); }
  function hm(t) { return U.hhmm(new Date(t * 1000)); }
  function span(s) { return s < 90 ? T("jm.sec", { n: Math.max(0, s) }) : U.dur(s / 60); }
  function dt(t) { return U.date(new Date(t * 1000)); }
  // (why a number is not sure, bits of Rust: 1 merits taken back that could be another line's, 2 the newest lines, no total since. 4 is said at the line itself)
  function why(x) { var a = []; if (x & 2) a.push(T("jm.n.open")); if (x & 1) a.push(T("jm.n.unsure")); return a.join(" "); }
  function add(r, l, i) { r.n += worth(l); r.c++; r.why |= l[11] & 3; if (r.first < 0) r.first = i; }
  function row(key, t) { return { k: key, t: t, n: 0, c: 0, why: 0, first: -1, ops: 0 }; }

  // the rows of a grouping, newest first
  function group(by) {
    var m = new Map(), out = [], i, l, r, k;
    if (by === "line") { for (i = L.length - 1; i >= 0; i--) { l = L[i]; if (mine(l[9]) && (!only || only.has(l))) out.push({ k: l[0] + ":" + l[1], t: l[2], n: worth(l), l: l, why: l[11] & 3, sys: N[l[6]] || "", i: i }); } return out; }
    if (by === "op") O.forEach(function (o, j) { if (mine(o[9])) { r = row("o" + o[0] + ":" + o[1], o[2]); r.o = o; r.j = j; r.sys = N[o[7]] || ""; m.set(j, r); } });
    if (by === "ses") S.forEach(function (s, j) { if (mine(s[3])) { r = row("s" + s[0], s[1]); r.s = s; m.set(j, r); } });
    for (i = 0; i < L.length; i++) {
      l = L[i]; if (!mine(l[9])) continue; k = by === "op" ? l[7] : by === "ses" ? l[8] : by === "day" ? day(l[2]) : by === "sys" ? l[6] : week(l[2]);
      r = m.get(k); if (!r) { if (by === "op" || by === "ses") continue; r = row(by + k, by === "day" ? k : by === "cyc" ? k * WEEK + TICK : l[2]); if (by === "sys") r.sys = N[k] || ""; m.set(k, r); }
      if (by === "sys") r.t = l[2]; add(r, l, i);
    }
    if (by === "ses" || by === "day" || by === "cyc") O.forEach(function (o) { if (!mine(o[9])) return; r = m.get(by === "ses" ? o[8] : by === "day" ? day(o[2]) : week(o[2])); if (r) r.ops++; });
    m.forEach(function (x) { out.push(x); }); out.sort(function (a, c) { return c.t - a.t; }); return out;
  }
  // an operation without a line inside: 0 only when the game's total says so
  function known(r) { return r.c > 0 || r.o[5] === 1; }
  function opNum(r) { return known(r) ? num(r.n, r.why) : r.o[5] === 3 ? "-" : "?"; }
  // the merits that came next after an operation, all of that moment (lines at most 10 seconds apart), before another one begins
  function later(r) {
    var o = r.o, nx = O[r.j + 1], i = o[6] - 1, n = 0, w = 0, t = 0, at = 0, l; if (i < 0) return "";
    for (; i < L.length; i++) {
      l = L[i]; if (l[8] !== o[8] || l[9] !== o[9] || l[7] >= 0 || nx && (l[0] > nx[0] || l[0] === nx[0] && l[1] > nx[1])) break;
      if (!worth(l)) continue; if (!at) t = l[2]; else if (l[2] - at > 10) break; at = l[2]; n += worth(l); w |= l[11] & 3;
    }
    return at ? T("jm.n.later", { s: span(t - o[3]), n: num(n, w) }) : "";
  }
  function note(r) {
    var o = r.o, a = [], x; if (!o[4]) a.push(T("jm.n.run"));
    if (o[5] === 2) a.push(T(r.c ? "jm.n.more" : "jm.n.rose")); else if (!known(r)) { x = o[5] === 3 ? "jm.n.nopow" : o[5] === 4 ? "jm.n.never" : o[4] ? "jm.n.wait" : ""; if (x) a.push(T(x)); }
    if (o[4] === 3) a.push(T("jm.n.closed")); x = o[4] ? later(r) : ""; if (x) a.push(x); return a.join(" ");
  }
  function lineNote(l) { var a = []; if (l[4]) a.push(T(l[4] !== l[3] ? "jm.n.part" : l[11] & 4 ? "jm.n.taken" : "jm.n.twice", { n: U.n(worth(l)), m: U.n(l[3]) })); return a.concat(why(l[11]) || []).join(" "); }

  /* ---------- the list ---------- */
  function cols() {
    var when = { id: "t", label: "jm.col.when", tip: "tip.jm.col.when", cls: "jh-time", desc: true, w: function (w) { return w < 620 ? "92px" : "172px"; }, val: function (r) { return r.t; }, html: function (r) { return '<i class="jh-d">' + U.esc(dt(r.t)) + '</i><i class="jh-t">' + (view === "line" ? U.hms(r.t) : hm(r.t)) + "</i>"; } };
    var n = { id: "n", num: true, label: "jm.col.merits", tip: "tip.jm.col.merits", cls: "jm-n", w: function (w) { return w < 620 ? "78px" : "110px"; }, val: function (r) { return r.o && !known(r) ? null : r.n; }, html: function (r) { return r.o && !known(r) ? "<i>" + opNum(r) + "</i>" : r.n ? "<b>" + U.esc(num(r.n, r.why)) + "</b>" : num(0, r.why); } };
    var sys = { id: "sys", label: "jm.col.sys", tip: "tip.jm.col.sys", w: "minmax(0,1.2fr)", val: function (r) { return r.sys || null; }, html: function (r) { return r.sys ? "<b>" + U.esc(r.sys) + "</b>" : U.esc(T("jm.nosys")); } };
    var c = { id: "c", num: true, min: 700, label: "jm.col.lines", tip: "tip.jm.col.lines", w: "110px", val: function (r) { return r.c; }, html: function (r) { return U.n(r.c); } };
    var ops = { id: "ops", num: true, min: 820, label: "jm.col.ops", tip: "tip.jm.col.ops", w: "110px", val: function (r) { return r.ops; }, html: function (r) { return U.n(r.ops); } };
    var gap = { id: "x", w: "minmax(0,1fr)", html: function () { return ""; } };
    var len = function (a, e) { return { id: "len", num: true, min: 560, label: "jm.col.long", tip: "tip.jm.col.long", w: "96px", val: function (r) { return a(r) ? a(r) - r.t : null; }, html: function (r) { return a(r) ? U.esc(span(a(r) - r.t)) : e; } }; };
    if (view === "op") return [when, sys, len(function (r) { return r.o[3]; }, ""), n, { id: "note", cls: "jm-t", min: 760, label: "jm.col.note", tip: "tip.jm.col.note", w: "minmax(0,1.6fr)", html: function (r) { return U.esc(note(r)); } }];
    if (view === "ses") return [when, len(function (r) { return r.s[2]; }, ""), n, c, ops, gap];
    if (view === "day") return [{ id: "t", desc: true, label: "jm.col.day", tip: "tip.jm.col.day", w: "minmax(110px,190px)", val: when.val, html: function (r) { return "<b>" + U.esc(dt(r.t)) + "</b>"; } }, n, c, ops, gap];
    if (view === "cyc") return [{ id: "t", desc: true, label: "jm.col.week", tip: "tip.jm.col.week", w: "minmax(150px,300px)", val: when.val, html: function (r) { return "<b>" + U.esc(dt(r.t)) + "</b> - " + U.esc(dt(r.t + WEEK)); } }, n, c, ops, gap];
    if (view === "sys") return [sys, n, c, { id: "t", desc: true, min: 520, label: "jm.col.last", tip: "tip.jm.col.last", cls: "jh-time", w: "172px", val: when.val, html: when.html }];
    return [when, sys, n, { id: "tot", num: true, min: 640, label: "jm.col.total", tip: "tip.jm.col.total", w: "120px", val: function (r) { return r.l[5]; }, html: function (r) { return U.n(r.l[5]); } },
      { id: "note", cls: "jm-t", min: 820, label: "jm.col.note", tip: "tip.jm.col.note", w: "minmax(0,1.2fr)", html: function (r) { return U.esc(lineNote(r.l)); } }];
  }
  function table() {
    if (tb) tb.drop();
    tb = window.JLTABLE.make(el.List, { row: 36, fit: false, cols: cols(), key: function (r) { return r.k; }, open: open, empty: empty, rowTip: rowTip, colour: function (r) { return r.n > 0 ? "var(--cyan)" : ""; }, rowCls: function (r) { return r.n > 0 ? "" : "jm-0"; } });
    tb.sortBy("t", true);
    [].forEach.call(el.By.children, function (x) { var y = x.dataset.by === view; x.classList.toggle("on", y); x.setAttribute("aria-checked", y ? "true" : "false"); x.tabIndex = y ? 0 : -1; });
  }
  function rowTip(r) {
    var a = [view === "day" || view === "cyc" ? dt(r.t) : U.when(r.t)]; if (r.o && note(r)) a.push(note(r)); if (r.l && lineNote(r.l)) a.push(lineNote(r.l)); else if (r.why) a.push(why(r.why));
    a.push(T(r.o || r.l || !r.c ? "tip.jm.row.line" : "tip.jm.row.list")); return a.join("\n");
  }
  function open(r) {
    var at = r.l ? r.l : r.o ? r.o : null;
    if (!at && !r.c) at = r.s ? [r.s[0], 0] : null;
    if (at) { P.openLine(F[at[0]], at[1], { onClose: function () { if (on) tb.focus(); } }); return; }
    var by = view, l = r.first >= 0 ? L[r.first] : null; if (!l) return; var k = by === "sys" ? r.sys : by === "ses" ? F[r.s[0]] : by === "day" ? r.t : week(l[2]);
    go("line", { by: by, name: by === "sys" ? r.sys || T("jm.nosys") : by === "ses" ? dt(r.t) + ", " + hm(r.t) : by === "cyc" ? dt(r.t) + " - " + dt(r.t + WEEK) : dt(r.t),
      has: function (x) { return (by === "sys" ? N[x[6]] || "" : by === "ses" ? F[S[x[8]][0]] : by === "day" ? day(x[2]) : week(x[2])) === k; } });
    tb.focus();
  }
  function go(v, f) { if (v === view && !f && !only) return; view = v; only = f; table(); fill(); }

  /* ---------- what is on the page ---------- */
  function card(e, n, name, small, t, w) { txt(e.children[0], n); txt(e.children[1], name); txt(e.children[2], small); tip(e, [small, t, why(w)].filter(Boolean).join("\n")); }
  // the commander: the one the player chose, else the one who played last
  function whose() {
    var i, k = -1; if (whoId !== null) for (i = 0; i < C.length; i++) if (C[i].id === whoId) k = i;
    who = k >= 0 ? k : R.last != null && C[R.last] ? R.last : -1; var id = C[who] ? C[who].id : null; if (id !== seenId) { if (seenId !== null && only) { only = null; } seenId = id; }
  }
  function fill() {
    if (!el.box) return; day0 = day(Date.now() / 1000); whose();
    var i, l, oi = -1, si = -1, w = C[who], wk = week(Date.now() / 1000), z = new Date(day0 * 1000), day1 = new Date(z.getFullYear(), z.getMonth(), z.getDate() + 1).getTime() / 1000, op = null, ses = row("", 0), dy = row("", 0), cy = row("", 0), o, s, rows;
    for (i = O.length - 1; i >= 0 && oi < 0; i--) if (mine(O[i][9])) oi = i; for (i = S.length - 1; i >= 0 && si < 0; i--) if (mine(S[i][3])) si = i;
    o = O[oi]; s = S[si]; if (o) { op = row("", o[2]); op.o = o; op.j = oi; }
    // (every line is looked at: they stand in the order of the Journals, and two games or a clock set back make that another order than the time's)
    for (i = 0; i < L.length; i++) { l = L[i]; if (!mine(l[9])) continue; if (op && l[7] === oi) add(op, l, i); if (l[8] === si) add(ses, l, i); if (l[2] >= day0 && l[2] < day1) add(dy, l, i); if (week(l[2]) === wk) add(cy, l, i); }
    if (o) card(el.Op, opNum(op), T(o[4] ? "jm.op" : "jm.op.now"), dt(o[2]) + ", " + hm(o[2]) + (N[o[7]] ? ", " + N[o[7]] : ""), [T("tip.jm.op"), note(op)].filter(Boolean).join("\n"), op.why);
    else card(el.Op, "-", T("jm.op"), R.run ? "" : T("jm.op.none"), T("tip.jm.op"), 0);
    card(el.Ses, s ? num(ses.n, ses.why) : "-", T(s && !s[2] ? "jm.ses" : "jm.ses.last"), s ? dt(s[1]) + ", " + hm(s[1]) + (s[2] ? " - " + hm(s[2]) : "") : "", T("tip.jm.ses"), ses.why);
    card(el.Day, num(dy.n, dy.why), T("jm.day"), dt(day0), T("tip.jm.day"), dy.why);
    card(el.Cyc, num(cy.n, cy.why), T("jm.cyc"), T("jm.cyc.from", { d: dt(wk * WEEK + TICK), h: hm(wk * WEEK + TICK) }), T("tip.jm.cyc", { h: hm(wk * WEEK + TICK) }), cy.why);
    card(el.All, w && w.t ? num(w.total, w.open > 0) : "-", T("jm.all"), w && w.pow ? T("jm.all.of", { p: N[w.pow] || "", r: U.n(w.rank) }) : w ? T("jm.all.no") : "", T("tip.jm.all"), w && w.open > 0 ? 2 : 0);
    vis(el.WhoL, C.length > 1); if (C.length > 1) { var h = C.map(function (c, k) { return '<option value="' + k + '">' + U.esc(c.name || "?") + "</option>"; }).join(""); if (el.Who._h !== h) { el.Who._h = h; el.Who.innerHTML = h; } el.Who.value = String(who); }
    rows = L.length || O.length ? group(view) : [];
    // (the lines of this system or session are no longer in the library: back to the list it was chosen from)
    if (only && !rows.length && stamp && !R.run && !R.scanning) { view = only.by; only = null; table(); rows = group(view); }
    vis(el.Only, !!only); if (only) txt(el.Only, T("jm.only", { x: only.name }));
    tb.rows(rows); state();
  }
  function state() {
    if (!el.box) return; var busy = R.run ? T("jh.reading", { a: U.n(R.read), b: U.n(R.of) }) : R.scanning && R.todo > 3 ? T("jh.reading", { a: U.n(R.done || 0), b: U.n(R.todo) }) : "", w = C[who], a = [], g = 0, f = null;
    txt(el.N, err ? T("jl.empty.err") : busy);
    if (view === "op") a.push(T("jm.note.op")); if (view === "cyc") a.push(T("jm.note.cyc", { h: hm(week(Date.now() / 1000) * WEEK + TICK) })); if (view === "line") a.push(T("jm.note.line"));
    if (view === "ses" || view === "day" || view === "sys") a.push(T("jm.note.list"));
    a.push(T("jm.note.sign"));
    G.forEach(function (x) { if (!mine(x[2])) return; if (x[1] > 0) g += x[1]; else f = x; }); if (g && !busy) a.push(T("jm.note.gap", { n: U.n(g) })); if (f && !busy) a.push(T("jm.note.fall", { d: dt(f[0]), n: U.n(-f[1]) }));
    if (w && w.from && w.base > 0 && !busy) a.push(T("jm.note.base", { d: dt(w.from), n: U.n(w.base) }));
    if (R.days) a.push(T("jh.days", { d: T("jl.range." + R.days) })); txt(el.Note, a.join(" ")); if (tb) tb.empty();
  }
  function empty() {
    if (!stamp || R.run || R.scanning) return U.esc(T("jh.wait")); var k = view === "op" && L.length ? "jm.none.op" : "jm.none"; return "<b>" + U.esc(T(k)) + "</b><p>" + U.esc(T(k + ".d")) + "</p>";
  }

  /* ---------- what is new ---------- */
  function look() {
    if (!on || asking) return; asking = true; clearTimeout(timer);
    D.invoke("jlib_merits_look", { a: { stamp: stamp } }).then(function (r) {
      asking = false; if (!r || r.enabled === false) return plan(EVERY); if (!r.ok) throw r.error; err = ""; var was = R; R = r; if (r.last === undefined) R.last = was.last;
      if (r.lines) { take(r); fill(); } else if (day(Date.now() / 1000) !== day0) fill(); else state();
      plan(r.run || r.scanning ? BUSY : EVERY); if (r.files !== D.n && !r.scanning && r.files && Date.now() - (M._p || 0) > 3000) { M._p = Date.now(); D.pull(); }
    }).catch(function (e) { asking = false; err = String(e && e.message || e); state(); plan(3000); });
  }
  function plan(ms) { clearTimeout(timer); timer = on ? setTimeout(look, ms) : 0; }
  function take(r) {
    function put(a, from, more) { a.length = from; for (var i = 0; i < more.length; i++) a.push(more[i]); }
    put(L, r.from[0], r.lines); put(O, r.from[1], r.ops); put(S, r.from[2], r.ses); put(F, r.from[3], r.names.files); put(N, r.from[4], r.names.names); G = r.gaps; C = r.who; stamp = r.stamp;
  }

  M.debug = function () { return { R: R, L: L, O: O, S: S, N: N, F: F, C: C, G: G, view: view, who: who, tb: tb, on: on, group: group, week: week }; };
  P.add({ id: "merits", box: "jlMerits", words: "jl.fig.words.merits", en: "merits", kinds: ["PowerplayMerits"],
    show: function () { build(); on = true; tb.fit(); state(); look(); },
    hide: function () { on = false; clearTimeout(timer); timer = 0; },
    relang: function () { if (!el.box) return; texts(); el.Who._h = null; table(); fill(); }
  });
})();
