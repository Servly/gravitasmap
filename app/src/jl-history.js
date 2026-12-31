"use strict";
// GRAVITAS Detailed Logbook, the LIST: every line of every Journal as one row in plain words, newest first, and the answer to the question in the one search box.
// Rust (jlib/hist.rs) keeps the list and gives the few rows that are seen; this file keeps those few and writes them as sentences (jl-say.js). The question itself
// (typed words, chips, version) is jl-ui.js's, what the found lines add up to is shown by jl-find.js. While the list is on the screen it asks a few times a second
// what is new, so what happens in the game is on top at once; while it is not, it asks nothing.
// Nothing is hidden at first. The quiet lines (the ones the game writes by itself, QUIET) can be left out by a switch that always says how many there are. Lines that
// have the typed text only in the name of a field are counted apart, and shown by themselves when nothing else has it.
(function () {
  var D = window.JLD, U = D.U, T = D.T, S = D.say, H = D.history = {};
  var QUIET = ["Music", "FSSSignalDiscovered", "ShipLocker", "ReservoirReplenished", "Cargo", "Fileheader", "Commander", "Materials", "Rank", "Progress", "Reputation", "SquadronStartup", "EngineerProgress", "Statistics", "Missions",
    "Loadout", "ModuleInfo", "SuitLoadout", "Backpack", "BackpackChange", "NavRoute", "NavRouteClear", "MarketID", "Market", "Outfitting", "Shipyard", "StoredModules", "StoredShips", "ColonisationConstructionDepot", "CarrierLocation",
    "CarrierStats", "FCMaterials", "ScanBaryCentre"];
  // EVERY: how often it asks what is new (one question for the size of one file). ROOM: while the reading room lies over it. PAGE: rows asked for at once, KEEP: rows kept
  var EVERY = 250, ROOM = 1000, PAGE = 90, KEEP = 1500;
  var host = null, el = {}, tb = null, on = false, timer = 0, asking = false, again = false, id = 0, stamp = 0, R = {}, rows = new Map(), want = null, getting = false, redo = false, wait = false, runs = 0, pulled = 0, asked = 0;
  var quiet = false, fam = "", names = false, words = [], marks = null, needles = [], clocks = false, kindsN = 0, PAL = [];
  // the answer as the rest of the page sees it. q = the question, js = it as text, per = Journal -> [lines, quiet ones, lines by a field name only, quiet ones], ver moves with every change
  var NONE = { words: [], kinds: [], blocks: [], calls: [] };
  var A = H.A = blank();
  function blank() { return { q: null, js: "", any: false, text: false, run: false, stopped: false, err: "", lines: 0, nlines: 0, names: false, auto: false, per: new Map(), forms: [], fields: [], kinds: [], nkinds: [], seen: 0, ver: 0, tok: 0, sums: true, eff: NONE }; }   // (eff: the question as the list reads it, jl-pages.js P.read. sums: the numbers per Journal are those of the whole answer)

  function $(x) { return document.getElementById(x); }
  function txt(n, v) { if (n.textContent !== v) n.textContent = v; }
  function vis(n, x) { if (n.hidden === x) n.hidden = !x; }
  H.start = function (h) {
    host = h; el.box = $("jlHist"); el.bar = $("jlListBar");
    el.bar.innerHTML = '<span class="jh-says" id="jhSays" hidden><span></span> <button type="button" class="linkb" id="jhAs"></button></span><label class="jp-l"><span id="jhKindL"></span><select class="sel" id="jhKind"></select></label>' +
      '<span class="jp-l"><button type="button" class="sw" id="jhQuiet" role="switch"></button><span id="jhQuietL"></span><small id="jhHidden"></small></span>' +
      '<button type="button" class="chip2b" id="jhNames" hidden></button><span class="jp-n"><span id="jhN" aria-live="polite"></span><span class="jl-livem" id="jhLive"><i aria-hidden="true"></i><span></span></span></span>';
    ["Says", "As", "KindL", "Kind", "Quiet", "QuietL", "Hidden", "Names", "N", "Live"].forEach(function (k) { el[k] = $("jh" + k); });
    PAL = U.pal();
    tb = window.JLTABLE.make(el.box, {
      row: 36, source: { get: function (i) { return rows.get(i) || null; }, need: need }, open: open, filled: near, empty: function () { return U.esc(T(A.err ? "jl.empty.err" : "jh.wait")); }, rowTip: tip,
      colour: function (r) { var i = D.KI ? D.KI[r.k] : null, p = i != null ? D.kPlay[i] : -1; return PAL[p >= 0 ? p : 7]; },
      cols: [
        { id: "t", time: true, label: "jh.col.time", tip: "tip.jh.col.time", cls: "jh-time", w: function (w) { return w < 620 ? "92px" : "172px"; }, html: function (r) { return '<i class="jh-d">' + U.esc(r.t ? U.date(new Date(r.t * 1000)) : "") + '</i><i class="jh-t">' + D.clockHtml(r.t, words) + "</i>"; } },
        { id: "i", cls: "jh-ic", w: "18px", html: function (r) { return U.svg(r.k); } },
        { id: "s", label: "jh.col.what", tip: "tip.jh.col.what", cls: "jh-s", w: "minmax(0,1fr)", html: function (r) { return S.html(r.p, marks); } },
        { id: "k", min: 820, label: "jh.col.kind", tip: "tip.jh.col.kind", cls: "jh-k", w: "190px", html: function (r) { return S.lit(r.k, marks); } }
      ]
    });
    el.Kind.addEventListener("change", function () { fam = el.Kind.value; ask(); });
    el.Quiet.addEventListener("click", function () { H.set("quiet", !quiet); });
    el.Names.addEventListener("click", function () { H.set("names", !names); });
    el.As.addEventListener("click", function () { host.text(A.eff.text ? [] : A.eff.calls); });
    addEventListener("gv-theme", function () { PAL = U.pal(); if (on) tb.redraw(true); });
    texts();
  };
  // one of the switches (the buttons of an empty answer reach them here)
  H.set = function (k, v) { if (k === "quiet") { quiet = v; kinds(); } else if (k === "names") { names = v; A.auto = false; } else if (k === "fam") { fam = v; el.Kind.value = v; } ask(); };
  H.fam = function () { return fam; };
  H.quiet = function () { return quiet; };
  H.isQuiet = function (k) { return QUIET.indexOf(k) >= 0; };
  function texts() {
    txt(el.KindL, T("jh.kind")); el.Kind.title = T("tip.jh.kind"); txt(el.QuietL, T("jh.quiet")); el.Quiet.title = T("tip.jh.quiet"); el.Quiet.setAttribute("aria-label", T("jh.quiet"));
    txt(el.Live.lastChild, T("jl.room.live")); el.Live.title = T("tip.jh.live"); el.Kind._h = null; kinds(); state();
  }
  // the kinds of the library with their numbers, in the order of their names
  function kinds() {
    if (!D.FAMS || !D.n) return; var sum = {}, i, per = new Float64Array(D.K || 1);
    for (i = 0; i < D.kK.length; i++) per[D.kK[i]] += D.kC[i];
    for (i = 0; i < D.K; i++) if (D.kinds[i]) { var f = D.FAMS[D.kFam[i]]; if (!(quiet && H.isQuiet(D.kinds[i]))) sum[f] = (sum[f] || 0) + per[i]; }
    var h = '<option value="">' + U.esc(T("jh.kind.all")) + "</option>" + Object.keys(sum).map(function (f) { return [U.famName(f), f, sum[f]]; }).sort(function (a, b) { return a[1] === "other" ? 1 : b[1] === "other" ? -1 : a[0].localeCompare(b[0]); })
      .map(function (x) { return '<option value="' + U.esc(x[1]) + '">' + U.esc(x[0]) + " (" + U.n(x[2]) + ")</option>"; }).join("");
    if (el.Kind._h !== h && document.activeElement !== el.Kind) { el.Kind._h = h; el.Kind.innerHTML = h; el.Kind.value = fam; }
  }

  /* ---------- the question ---------- */
  // q: { kinds, systems, stations, fields, vers, words, from, to } of the box. The same one again changes nothing (a chip made from the typed text); `anew` asks it anyway
  H.ask = function (q, anew) {
    var js = JSON.stringify(q); if (!anew && js === A.js && !A.err && !A.stopped) return;
    if (js !== A.js) { names = false; A.auto = false; }
    A.q = q; A.js = js; A.eff = D.page.read(q); words = A.eff.words;
    A.any = ["kinds", "systems", "stations", "fields", "vers", "words"].some(function (k) { return q[k].length > 0; }) || q.from != null;
    marks = S.marks(S.lights({ words: words, fields: q.fields, systems: q.systems, stations: q.stations })); clocks = words.some(D.isClock); needles = S.needles(words.concat(q.fields, q.systems, q.stations));
    ask();
  };
  function ask() { if (!A.q) return; id = 0; asked = performance.now(); A.stopped = false; A.err = ""; runs = 0; A.tok++; if (on) look(); }
  // what Rust is asked: the page's question, what the rows say themselves, and the switches of the list
  function question() {
    kindsN = D.kinds.length; var q = {}, k; for (k in A.q) q[k] = A.q[k]; q.words = words; q.kinds = A.eff.kinds;
    if (fam) { q.kinds = D.kinds.filter(function (x) { return x && window.GVL.fam(x) === fam && (!A.eff.kinds.length || A.eff.kinds.indexOf(x) >= 0); }); if (!q.kinds.length) q.kinds = ["-"]; }
    q.hide = QUIET; q.quiet = quiet; q.names = names;
    if (words.length) { q.fixed = S.fixed(words, D.kinds); var z = D.zone(words); if (z) q.tz = z; }
    return q;
  }

  /* ---------- what is new: asked while the list is shown ---------- */
  function look() {
    if (!on || !A.q) return; if (asking) { again = true; return; }
    asking = true; again = false; clearTimeout(timer); var fresh = !id, my = A.tok, a = fresh ? { q: question(), ships: !S.hasShips() } : { id: id, hold: A.stopped }, top = fresh || wait ? -1 : tb.first(), tr = top >= 0 ? rows.get(top) : null;
    if (tr) a.at = [tr.f, tr.l];
    D.invoke("jlib_hist_look", { a: a }).then(function (r) {
      asking = false; if (!on && r && r.run) halt(r.id); if (again || my !== A.tok) { look(); return; }
      if (!r || r.enabled === false) return plan(ROOM);
      if (r.gone) { id = 0; look(); return; }
      if (!r.ok) { fail(r.error); return; }
      if (r.ships) S.ships(r.ships);
      A.err = ""; take(r, fresh);
    }).catch(function (e) { asking = false; if (my !== A.tok) { look(); return; } fail(e && e.message || e); });
  }
  // the reading is stopped (the page is left, or the player's word). The next look of this list goes on where it stopped, with `hold` only the game is followed
  function halt(i) { D.invoke("jlib_hist_look", { a: { id: i, stop: true } }).catch(function () {}); }
  H.stop = function () { if (!R.run || !id) return; A.stopped = true; halt(id); changed(); look(); };
  H.go = function () { if (!A.stopped) return; A.stopped = false; changed(); look(); };
  function fail(e) { A.err = String(e || "?"); changed(); plan(3000); }
  // (the first looks of a reading come quickly, so the first answers are there at once)
  function plan(ms) { clearTimeout(timer); timer = on ? setTimeout(look, ms) : 0; }
  function take(r, fresh) {
    R = r; id = r.id; A.text = r.text; A.run = !!r.run; A.nlines = r.names; A.names = names; A.lines = r.total;
    if (fresh) { A.per = new Map(); A.seen = 0; A.forms = []; A.fields = []; A.kinds = []; A.nkinds = []; wait = true; }
    // nothing the game wrote has the text, but names of fields do: those lines are the answer
    // (in a big library they are shown before the whole of it is read, and taken back should an older Journal have the text after all)
    if (r.text && !r.total && !r.hidden && r.names && !names && !A.stopped && (!r.run || performance.now() - asked > 600)) { names = A.auto = true; ask(); return; }
    if (A.auto && names && r.total > r.names) { names = A.auto = false; ask(); return; }
    // (the rows of the question before stay on the screen until there is a row of this one, or none at all: nothing blinks while one types)
    if (wait) { if (r.run && !r.total && runs++ < 12) { more(r); changed(); plan(40); return; } wait = false; rows.clear(); redo = false; stamp = r.stamp; tb.count(r.total, 0, true); }
    else step(r);
    if (fresh || r.run) A.sums = false; more(r); if (!r.text) { if (fresh) H.count(); } changed();
    if (r.moved && !fresh) D.page.news();
    plan(r.run ? Math.min(200, 40 + 10 * runs++) : r.scanning && r.todo > 3 ? 250 : window.JLROOM.isOpen() ? ROOM : EVERY);
    if (r.files !== D.n && !r.scanning && Date.now() - pulled > 1000) { pulled = Date.now(); D.pull(); } else host.moved(r);   // (a Journal the page does not know yet)
  }
  function step(r) {
    // (rows that could not be read a second ago: a Journal another program held)
    var bad = redo; if (redo) { redo = false; rows.forEach(function (v) { if (v.l < 0) v.old = true; }); }
    if (r.stamp === stamp) { if (bad) tb.redraw(); return; } stamp = r.stamp;
    if (r.front) { var m = new Map(); rows.forEach(function (v, k) { if (k + r.front >= 0) m.set(k + r.front, v); }); rows = m; }
    // (asked for again: a line that was still being written when it was read; every row when the list is not simply the old one with rows on top. They stay on the
    // screen until the new ones are there, so nothing blinks)
    rows.forEach(function (v, k) { if (k >= r.total) rows.delete(k); else if (v.half || !r.keep) v.old = true; });
    if (r.moved || !r.keep) tb.count(r.total, r.front); else tb.redraw();
  }

  /* ---------- what the found lines add up to: asked when more was found, never faster than it is cheap ---------- */
  var adding = false, addAt = 0, addMs = 0;
  function more(r) {
    if (!r.run && (!r.text || r.seen === A.seen)) A.sums = true;
    if (!r.text || adding || r.seen === A.seen || (r.run || A.sums) && performance.now() - addAt < Math.max(r.run ? 300 : 200, addMs * 10)) return;
    adding = true; var my = id, t0 = performance.now();
    D.invoke("jlib_hist_files", { a: { id: my, since: A.seen } }).then(function (x) {
      adding = false; addAt = performance.now(); addMs = addAt - t0; if (my !== id || !x || !x.ok || x.gone || !x.text) return;
      x.files.forEach(function (f) { A.per.set(f[0], [f[1], f[2], f[3], f[4]]); });
      A.seen = x.seen; A.forms = x.forms; A.fields = x.fields; A.kinds = x.kinds; A.nkinds = x.nkinds; if (!R.run && A.seen === R.seen) A.sums = true; changed(true);
    }).catch(function () { adding = false; addAt = performance.now(); });
  }
  // a question of events and versions alone, or none at all: the directory the page has says how many lines each Journal has
  H.count = function () {
    if (A.text || !A.q || !D.n) return; var i, a, k, f, ks = A.eff.kinds, vs = A.q.vers, sum = {}, pick = new Uint8Array(D.K), hide = new Uint8Array(D.K);
    for (k = 0; k < D.K; k++) { pick[k] = (!ks.length || ks.indexOf(D.kinds[k]) >= 0) && (!fam || window.GVL.fam(D.kinds[k]) === fam) ? 1 : 0; hide[k] = H.isQuiet(D.kinds[k]) ? 1 : 0; }
    A.per = new Map();
    for (i = 0; i < D.n; i++) {
      f = [0, 0, 0, 0]; if (vs.length && vs.indexOf(D.vers[D.ver[i]]) < 0) continue;
      var known = 0; for (a = D.kOff[i]; a < D.kOff[i + 1]; a++) { k = D.kK[a]; known += D.kC[a]; if (pick[k]) { f[hide[k]] += D.kC[a]; sum[k] = (sum[k] || 0) + D.kC[a]; } }
      if (!ks.length && !fam) f[0] += Math.max(0, D.lines[i] - known);   // (lines without an event name)
      if (f[0] + f[1]) A.per.set(D.names[i], f);
    }
    A.kinds = Object.keys(sum).map(function (x) { return [D.kinds[x], sum[x]]; }).sort(function (x, y) { return y[1] - x[1]; }).slice(0, 40); changed(true);
  };
  // found lines of a Journal as the switches stand
  H.of = function (name) { var p = A.per.get(name); return p ? p[0] + (quiet ? 0 : p[1]) + (names ? p[2] + (quiet ? 0 : p[3]) : 0) : 0; };
  H.read = function (name) { return A.per.has(name); };
  function changed(sums) { if (sums) A.ver++; state(); host.changed(A, R); }

  /* ---------- the rows that are seen ---------- */
  function need(from, n) { want = [from, n]; if (!getting) get(); }
  function get() {
    if (!want || !id || !on || wait) return; var a = Math.max(0, want[0] - 12), n = Math.min(200, Math.max(PAGE, want[1] + 24)), my = id, st = stamp; want = null; getting = true;
    D.invoke("jlib_hist_rows", { id: my, from: a, n: n }).then(function (r) {
      getting = false; if (my !== id || wait) { if (want) get(); return; }
      if (r.gone) { id = 0; look(); return; }
      if (r.stamp !== st || st !== stamp) { want = want || [a, n]; if (r.stamp === stamp) { get(); } else look(); return; }   // (the list moved in between: the same rows are asked for again)
      if (rows.size > KEEP) rows.forEach(function (v, k) { if (k < a - 300 || k > a + n + 300) rows.delete(k); });
      r.rows.forEach(function (x, i) { rows.set(a + i, x ? make(r.files[x[0]], x) : { f: "", l: -1, t: 0, k: "", p: [[T("jh.gone"), true]] }); if (!x) redo = true; });
      tb.redraw(); if (want) get();
    }).catch(function () { getting = false; redo = true; });
  }
  function make(f, x) {
    var p = S.say(x[3], x[4], x[6], x[7]), half = false;
    if (needles.length) { var shown = S.text(p) + " " + x[3] + (clocks ? " " + D.stamp(x[2]) : ""); p = p.concat(x[7] ? S.because(x[4], x[8] || [], needles, shown) : S.why(x[4], needles, shown)); }   // (a typed day or time is what the row shows at its left)
    if (x[7] !== 1) { try { JSON.parse(x[4]); } catch (e) { half = true; } } return { f: f, l: x[1], t: x[2], k: x[3], p: p, half: half }; }
  // A sentence that is longer than its place is cut at its end. When a lit word would stand behind the cut, the sentence is cut before that word instead: "Materials: Raw:
  // 4,542 ... · Count: 3". All is measured first and written after, before the rows are painted. The text of the cell and its tip stay the whole sentence.
  function near(els) {
    if (!marks) return; var todo = [];
    els.forEach(function (e) {
      var c = e.querySelector(".jh-s"), ms = c ? c.getElementsByTagName("mark") : []; if (!ms.length || c.scrollWidth <= c.clientWidth) return;
      var w = c.clientWidth, x0 = c.getBoundingClientRect().left, had = {}, a = [], hid = false, i, k, b, all = [];
      for (i = 0; i < ms.length; i++) { b = ms[i].getBoundingClientRect(); k = U.low(ms[i].textContent); all.push([b.left - x0, b.right - x0]); if (had[k]) continue; had[k] = 1; a.push(i); if (b.right - x0 > w - 18) hid = true; }
      if (hid) todo.push([c, e._r, w, a, all]);
    });
    todo.forEach(function (t) { split(t[0], t[1].p, t[2], t[3], t[4]); });
  }
  // ps: the sentence, w: the room for it, pick: which of the lit words have to be seen (one of each), px: where every lit word stands
  function split(c, ps, w, pick, px) {
    var tx = S.text(ps), at = [], m, cuts = [[0, 0]], last = cuts[0], pre = 0; marks.lastIndex = 0;
    ps.forEach(function (p) { marks.lastIndex = 0; while ((m = marks.exec(p[0])) && m[0]) at.push([pre + m.index, pre + m.index + m[0].length]); pre += p[0].length; });
    if (at.length !== px.length) return;
    pick.forEach(function (i) {
      var s = at[i][0], one = px[i][0] / Math.max(1, s), min = i ? at[i - 1][1] : 0, from = Math.max(min, s - 16), sp;
      sp = tx.slice(from, s).search(/\s\S/); from = sp >= 0 ? from + sp : from === min ? min : s;   // (a few words before it, from the beginning of a word)
      var x = from * one, end = px[i][1] - last[2] + 16; if (cuts.length === 1) end = px[i][1] + 16;
      if (end <= Math.max(w * (cuts.length > 1 ? .3 : .35), last[1])) { last[1] = Math.max(last[1], end); return; }
      last = [from, (px[i][1] - x) + 16, x]; cuts.push(last);
    });
    if (cuts.length < 2) return; if (!cuts[0][1]) cuts[0][1] = Math.min(48, w * .15);
    c.classList.add("two"); c.innerHTML = cuts.map(function (q, i) { return '<span style="min-width:' + Math.round(q[1]) + 'px">' + S.html(part(ps, q[0], i + 1 < cuts.length ? cuts[i + 1][0] : tx.length), marks) + "</span>"; }).join("");
  }
  function part(ps, a, b) { var out = [], n = 0; ps.forEach(function (p) { var s = Math.max(a, n) - n, e = Math.min(b, n + p[0].length) - n; if (e > s) out.push([p[0].slice(s, e), p[1]]); n += p[0].length; }); return out; }
  function tip(r) { return r.l < 0 ? "" : S.text(r.p) + "\n" + U.when(r.t) + "\n" + T("tip.jh.row", { n: U.n(r.l + 1), f: r.f }); }
  function open(r) { if (r.l >= 0) D.page.openLine(r.f, r.l, H.roomOpts({ onClose: function () { if (on) tb.focus(); } })); }
  // the question for the reading room: it marks its lines and says why
  H.roomOpts = function (o) {
    if (!A.any || !A.q) return o; var q = { kinds: A.eff.kinds, systems: A.q.systems, stations: A.q.stations, fields: A.q.fields, vers: [], words: words };
    if (!["kinds", "systems", "stations", "fields", "words"].some(function (k) { return q[k].length; })) return o;
    if (words.length) { q.shown = D.shownFor(words); var z = D.zone(words); if (z) q.tz = z; } o.q = q; o.byName = names; return o;
  };

  /* ---------- the texts around the list ---------- */
  function state() {
    if (!el.Quiet) return; var busy = !A.any && R.scanning && R.todo > 3 ? T("jh.reading", { a: U.n(R.done || 0), b: U.n(R.todo) }) : "";
    el.Quiet.setAttribute("aria-checked", quiet ? "true" : "false");
    txt(el.Hidden, quiet ? T("jh.hidden", { n: U.n(R.hidden || 0) }) : "");
    txt(el.N, A.err ? T("jl.empty.err") : id && !wait && !A.any ? T("jh.rows", { n: U.n(R.total || 0) }) + (busy ? " · " + busy : "") : "");   // (what a question found stands under the box, once)
    vis(el.Live, !A.err && !!id);
    // (the name of a block is no text: what the list shows instead is said, and the text is one press away)
    var E = A.eff, says = E.blocks.map(function (b) { return T("jl.fig." + b); }).join(", "), said = E.calls.join(" "); vis(el.Says, !!said);
    if (said) { txt(el.Says.firstChild, E.text ? T("jh.says.text", { w: said }) : E.sure ? T("jh.says", { x: says }) : ""); txt(el.As, E.text ? T("jh.as.lines", { x: says }) : T("jh.as.text", { w: said })); el.As.title = T(E.text ? "tip.jh.as.lines" : "tip.jh.as.text"); }
    vis(el.Names, !!(A.text && R.names)); if (R.names) { txt(el.Names, T(names ? "jh.names.on" : "jh.names", { n: U.n(R.names) })); el.Names.title = T("tip.jh.names"); el.Names.classList.toggle("on", names); el.Names.setAttribute("aria-pressed", names ? "true" : "false"); }
  }
  // what no list can have, in words (jl-ui.js shows it under the box): nothing is left out without being said
  H.missing = function () {
    var m = R.miss || {}, a = []; if (R.cut) a.push(T("jh.cut", { n: U.n(R.cut) }));
    if (m.long) a.push(T("jh.miss.long", { n: U.n(m.long), f: (m["in"] || []).join(", ") })); if (m.half) a.push(T("jh.miss.half", { n: U.n(m.half) }));
    if (m.big) a.push(T("jh.miss.big", { n: U.n(m.big) })); if (m.unread) a.push(T("jh.miss.unread", { n: U.n(m.unread) })); return a.join(" ");
  };
  H.last = function () { return R; };
  H.toTop = function () { tb.top(); };
  H.focus = function () { if (tb.length()) { tb.focus(); tb.select(0); } };

  H.debug = function () { return { R: R, rows: rows, tb: tb, id: id, stamp: stamp, words: words, on: on, A: A, QUIET: QUIET, wait: wait }; };
  // it comes on the screen, or leaves it
  H.show = function () { if (on) { tb.fit(); return; } on = true; kinds(); tb.fit(); if (!asking) look(); };
  H.hide = function () { if (!on) return; on = false; clearTimeout(timer); timer = 0; if (R.run && id) halt(id); };
  H.fit = function () { if (tb) tb.fit(); };
  // the directory of the page is another one: the kinds and their numbers, and a question that did not know an event the game has written for the first time
  H.dir = function () { kinds(); if (!on) return; if (id && kindsN !== D.kinds.length && (words.length || fam)) { ask(); return; } H.count(); };
  H.clear = function () { id = 0; A = H.A = blank(); R = {}; rows.clear(); quiet = false; fam = ""; names = false; words = []; marks = null; needles = []; if (tb) tb.count(0, 0, true); };
  H.relang = function () { S.relang(); if (!el.bar) return; texts(); rows.clear(); tb.relang(); if (words.length) ask(); };
})();
