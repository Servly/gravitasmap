"use strict";
// GRAVITAS Detailed Logbook, what the blocks Combat, Missions, Flight and Achievements have in common (jl-combat.js, jl-missions.js, jl-flight.js, jl-achieve.js):
// five numbers, a choice of what is listed, and the list. Rust (jlib/fig_log.rs) knows what happened, one row for each thing, grouped by Journal; it gives the Journals
// whose rows are new. While a block is on the screen it asks about once a second, while it is not, it asks nothing, and two minutes later its rows are let go,
// and with the last block what Rust knows of them.
// The numbers and the list follow the rest of the question: "combat sol" shows the fights with Sol in them, a system or a day chosen in the box counts too.
// F.make({ id, block, box, en, kinds, views: [[id, has(r)]], tiles(rows), cols(view), note(view), tip(r), what(r), more(r), colour(r), line(r) })
(function () {
  var D = window.JLD, U = D.U, T = D.T, P = D.page, F = D.figlog = {}, EVERY = 1000, BUSY = 250, KEEP = 120000, live = 0;
  // bits and kinds of a row: fig_log_row.rs
  F.f = { PLAYER: 1, THARGOID: 2, COST: 4, SELF: 8, CRIME: 16, SUBMITTED: 32, SUCCESS: 64, PAY: 128, TAXI: 256, CREW: 512, PILOT: 1024, CALC: 2048, POS: 4096, RETREAT: 8192, SEEN: 16384, HAS_N: 32768, HAS_M: 65536, ON_FOOT: 131072, BOND: 262144 };

  function txt(n, v) { if (n.textContent !== v) n.textContent = v; }
  function vis(n, x) { if (n.hidden === x) n.hidden = !x; }
  function tip(n, v) { if (n.title !== v) n.title = v; }
  /* ---------- how things are written ---------- */
  F.cr = function (n) { return T("logbook.u.cr", { n: U.n(n) }); };
  // (a sum of billions does not fit into a tile: there it is short, the whole number stands in its tip)
  F.short = function (n) { return Math.abs(n) < 1e8 ? U.n(n) : new Intl.NumberFormat(U.loc(), { notation: "compact", maximumFractionDigits: 2 }).format(n); };
  F.dec = function (x, k) { return new Intl.NumberFormat(U.loc(), { minimumFractionDigits: k, maximumFractionDigits: k }).format(x); };
  F.dt = function (t) { return U.date(new Date(t * 1000)); };
  F.hm = function (t) { return U.hhmm(new Date(t * 1000)); };
  // collidedAtSpeedInNoFireZone -> Collided at speed in no fire zone
  F.code = function (v) { var t = String(v).replace(/_/g, " ").replace(/([a-z0-9])([A-Z])/g, "$1 $2").trim().replace(/ [A-Z](?=[a-z])/g, function (m) { return m.toLowerCase(); }); return t.charAt(0).toUpperCase() + t.slice(1); };
  // a ship: what the game calls it, or our word for what it only gives an id
  F.ship = function (s) { return s && s[0] === "@" ? T("jl.fl.ship." + s.slice(1)) : s; };
  // what he was in: his ship and its name, a vehicle, his suit, a taxi, the ship of another commander
  F.own = function (r) {
    if (r.mode === 3) return T("jl.fl.in.taxi"); if (r.mode === 4) return T("jl.fl.in.crew");
    if (r.mode === 2) return T("jl.fl.in.foot") + (r.veh ? ", " + r.veh : ""); if (r.mode === 1 && r.veh) return F.ship(r.veh);
    return r.ship ? F.ship(r.ship) + (r.name ? ", " + r.name : "") : "";
  };
  F.ownTip = function (r) { return F.own(r) ? T("jl.fl.t.in", { x: F.own(r) }) : T("jl.fl.t.noship"); };
  // Does a row have a typed word? The rules are those of the box (jl-data.js D.isClock, D.isUtc, D.alone): a day or a time, also a part of one ("16:", "T16"), is looked for
  // on this PC's clock, as the rows show it, with a Z on the game's. x: the row's texts, each in the quotes it has in the Journal, so "Grey Owl" typed with them is found
  F.fits = function (w) {
    var l = U.low(w), W = w.toUpperCase(), one = D.alone(w) && new RegExp(D.aloneRe(D.anyI(w)), "iu"), utc = D.isUtc(w) && W.slice(0, -1), clock = D.isClock(w) || /^20\d\d$/.test(w);
    return function (x, t) { return (one ? one.test(x) : x.indexOf(l) >= 0) || clock && D.stamp(t).indexOf(W) >= 0 || !!utc && new Date(t * 1000).toISOString().slice(0, 19).indexOf(utc) >= 0; };
  };
  // the body without the name of its system, which stands beside it: Sol 3 a -> 3 a
  F.body = function (p, s) { return s && p.length > s.length + 1 && p.indexOf(s + " ") === 0 ? p.slice(s.length + 1) : p; };
  F.bold = function (s) { return s ? "<b>" + U.esc(s) + "</b>" : ""; };
  // the columns every block has
  F.when = function () { return { id: "t", label: "jm.col.when", tip: "tip.jm.col.when", cls: "jh-time", desc: true, w: function (w) { return w < 620 ? "84px" : "152px"; }, val: function (r) { return r.t; }, html: function (r) { return '<i class="jh-d">' + U.esc(F.dt(r.t)) + '</i><i class="jh-t">' + F.hm(r.t) + "</i>"; } }; };
  F.where = function (min, w) { return { id: "sys", min: min || 0, label: "jl.fl.col.where", tip: "tip.jl.fl.col.where", w: w || "minmax(0,1.2fr)", val: function (r) { return r.sys || null; }, html: function (r) { return F.bold(r.sys) + (r.place && r.place !== r.sys ? (r.sys ? ", " : "") + U.esc(F.ship(F.body(r.place, r.sys))) : ""); } }; };
  F.ships = function (min) { return { id: "ship", min: min, label: "jl.fl.col.ship", tip: "tip.jl.fl.col.ship", w: "minmax(0,.9fr)", val: function (r) { return F.own(r) || null; }, html: function (r) { return U.esc(F.own(r)); } }; };

  F.make = function (o) {
    var el = {}, on = false, asking = false, timer = 0, drop = 0, view = o.views[0][0], seq = 0, gen = 0, G = new Map(), R = {}, all = [], some = [], who = [], whoOf = {}, whoS = "", whoId = null, mine = 0, loose = "", due = 0, tb = null, err = "", dirty = false, cost = 0, filled = 0, ask = null, askKey = "", asked = false;
    var M = {};

    function build() {
      if (el.box) return; el.box = document.getElementById(o.box); el.box.classList.add("fl");
      el.box.innerHTML = '<div class="dl-stats jm-stats">' + "01234".replace(/./g, '<div class="stat"><b></b><span></span><small></small></div>') +
        '<div class="jm-more"><button type="button" class="btn ghost sm" aria-expanded="true"></button><label class="jp-l" hidden><span></span><select class="sel"></select></label><small aria-live="polite"></small></div></div>' +
        '<div class="fl-part"><div class="fl-bar"><div class="jseg" role="radiogroup"></div><span class="fl-n"></span></div><div class="fl-list"></div><p class="note jp-note fl-note"></p></div>';
      var q = function (s) { return el.box.querySelector(s); };
      el.tiles = [].slice.call(el.box.querySelectorAll(".stat")); el.open = q(".jm-more button"); el.whoL = q(".jm-more label"); el.who = q(".jm-more select"); el.busy = q(".jm-more small"); el.part = q(".fl-part"); el.by = q(".jseg"); el.n = q(".fl-n"); el.list = q(".fl-list"); el.note = q(".fl-note");
      el.part.id = o.box + "Part"; el.open.setAttribute("aria-controls", el.part.id);
      el.by.innerHTML = o.views.map(function (v) { return '<button type="button" class="segb" role="radio" data-by="' + v[0] + '"></button>'; }).join("");
      el.by.addEventListener("click", function (e) { var x = e.target.closest("[data-by]"); if (x) go(x.dataset.by); });
      el.by.addEventListener("keydown", function (e) {
        var d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (!d) return; e.preventDefault();
        var i = o.views.findIndex(function (v) { return v[0] === view; }), n = o.views.length; go(o.views[(i + d + n) % n][0]); el.by.querySelector(".on").focus();
      });
      el.open.addEventListener("click", function () { vis(el.part, el.part.hidden); texts(); if (!el.part.hidden) { fill(); tb.fit(); } else state(); D.history.fit(); });
      el.who.addEventListener("change", function () { whoId = el.who.value; sift(); });
      // (a small window: the lines of the answer have to be on the screen too, so there the numbers come first and the list is one click away, as with Merits)
      if (innerWidth <= 620 || innerHeight <= 640) el.part.hidden = true;
      texts(); table();
    }
    function texts() {
      var shut = el.part.hidden; txt(el.open, T(shut ? "jl.fl.open" : "jl.fl.shut")); tip(el.open, T("tip.jl.fl.open")); el.open.setAttribute("aria-expanded", shut ? "false" : "true");
      [].forEach.call(el.by.children, function (x) { txt(x, T("jl.fl." + o.id + ".v." + x.dataset.by)); tip(x, T("tip.jl.fl." + o.id + ".v." + x.dataset.by)); });
      el.by.setAttribute("aria-label", T("jl.fl.by")); txt(el.whoL.firstChild, T("jm.who")); tip(el.who, T("tip.jl.fl.who"));
    }
    function table() {
      if (tb) tb.drop();
      tb = window.JLTABLE.make(el.list, { row: 36, fit: false, cols: o.cols(view), key: function (r) { return r.id; }, open: open, empty: empty, rowTip: rowTip, colour: function (r) { return o.colour(r); } });
      tb.sortBy("t", true);
      [].forEach.call(el.by.children, function (x) { var y = x.dataset.by === view; x.classList.toggle("on", y); x.setAttribute("aria-checked", y ? "true" : "false"); x.tabIndex = y ? 0 : -1; });
    }
    function rowTip(r) { return [o.what(r)].concat(o.tip(r), U.when(r.t), T("tip.jm.row.line")).filter(Boolean).join("\n"); }
    function open(r) { P.openLine(r.fn, r.line, { onClose: function () { if (on) tb.focus(); } }); }
    function go(v) { if (v === view) return; view = v; table(); fill(); }

    /* ---------- the rows ---------- */
    function unpack(fn, key, N, rows) {
      if (o.block === "missions") return rows.map(function (r) { return o.row(r, fn); });
      return rows.map(function (r) {
        return { id: fn + ":" + r[2] + ":" + r[0], fn: fn, k: r[0], mode: r[1], line: r[2], t: r[3], w: N[r[4]], sys: N[r[5]], place: N[r[6]], ship: N[r[7]], name: N[r[8]], veh: N[r[9]], a: N[r[10]], b: N[r[11]], c: N[r[12]], d: N[r[13]], n: r[14], m: r[15], f: r[16] };
      });
    }
    function take(r) {
      if (r.gen !== gen) { G = new Map(); dirty = true; } gen = r.gen; seq = r.seq;
      var g = JSON.parse(r.g); g.forEach(function (x) { if (x[3].length) G.set(x[0], unpack(x[0], x[1], x[2], x[3])); else G.delete(x[0]); }); if (g.length) dirty = true;
      var s = JSON.stringify(r.who || []); if (s !== whoS) { whoS = s; dirty = true; who = (r.who || []).map(function (h) { return { id: h[0], name: h[2] ? T("jl.fl.realm." + h[2], { c: h[1] }) : h[1], raw: h }; }); whoOf = {}; who.forEach(function (h) { h.raw[3].forEach(function (w) { whoOf[w] = h.id; }); }); }
      delete r.g; R = r;
    }
    // every row. The commanders come from Rust (one who has no row in this block too): the one who played last is shown until another is chosen
    function gather() {
      all = []; G.forEach(function (rows) { for (var i = 0; i < rows.length; i++) all.push(rows[i]); });
      dirty = false;
    }
    // what else the question says: words, systems, stations, days and the game version. The kind of line and a field narrow the lines, not the block: the note says so
    function question() {
      var q = D.history.A.q, own = (T("jl.fig.words." + o.id) + "," + T("jl.fig.word." + o.id) + "," + o.en).toLowerCase().split(",").map(function (x) { return x.trim(); }).filter(Boolean); loose = ""; if (!q) return null;
      var w = q.words.filter(function (x) { x = x.toLowerCase(); return !(x.length > 3 && own.some(function (y) { return y.indexOf(x) === 0 || x.indexOf(y) === 0; }) || P.brings(x)); });
      loose = (q.kinds.length ? "k" : "") + (q.fields.length ? "f" : "");
      return w.length || q.systems.length || q.stations.length || q.vers.length || q.from != null ? { w: w, v: q.vers, s: q.systems.map(U.low), st: q.stations.map(U.low), from: q.from, to: q.to, say: w.concat(q.systems, q.stations, q.vers, q.from != null ? [F.dt(q.from) + (q.to - q.from > 90000 ? " - " + F.dt(q.to - 1) : "")] : []) } : null;
    }
    function sift() {
      var id = whoId !== null && who.some(function (x) { return x.id === whoId; }) ? whoId : R.me, q = ask, many = who.length > 1, w = q ? q.w.map(F.fits) : [], ver = {}; mine = 0;
      function of(fn) { var i; if (!fn) return false; if (fn in ver) return ver[fn]; i = D.byName[fn]; return ver[fn] = i != null && q.v.indexOf(D.vers[D.ver[i]]) >= 0; }
      some = all.filter(function (r) {
        if (many && r.w && whoOf[r.w] !== id) return false; mine++; if (!q) return true;
        if (q.v.length && !of(r.fn) && !(r.m && of(r.m.f1))) return false; if (q.from != null && !(r.t >= q.from && r.t < q.to)) return false; if (!q.w.length && !q.s.length && !q.st.length) return true;
        var x = r.tx || (r.tx = U.low('"' + (o.text ? o.text(r) : [o.what(r), r.sys, r.place, F.own(r), r.name, F.ship(r.ship), F.ship(r.veh), r.a, F.ship(r.b), r.c, r.d].concat(o.more ? o.more(r) : []).join("\n")).replace(/\n/g, '"\n"') + '"'));
        return w.every(function (y) { return y(x, r.t); }) && (!q.s.length || q.s.some(function (s) { return x.indexOf(s) >= 0; })) && (!q.st.length || q.st.some(function (s) { return x.indexOf(s) >= 0; }));
      });
      vis(el.whoL, many); if (many) { var h = who.map(function (c) { return '<option value="' + U.esc(c.id) + '">' + U.esc(c.name || "?") + "</option>"; }).join(""); if (el.who._h !== h) { el.who._h = h; el.who.innerHTML = h; } el.who.value = id; }
      due = o.due ? o.due(some) : 0; fill();
    }
    function fill() {
      var t = performance.now(), has = o.views.filter(function (v) { return v[0] === view; })[0][1];
      o.tiles(some, ask).forEach(function (x, i) { var e = el.tiles[i]; txt(e.children[0], x[0]); txt(e.children[1], x[1]); txt(e.children[2], x[2] || ""); tip(e, [x[2], x[3]].filter(Boolean).join("\n")); });
      if (!el.part.hidden) { tb.rows(some.filter(has)); txt(el.n, T("jl.fl.n", { n: U.n(tb.length()) })); }
      state(); filled = performance.now(); cost = filled - t;
    }
    function state() {
      var busy = R.run ? T("jh.reading", { a: U.n(R.read), b: U.n(R.of) }) : R.scanning && R.todo > 3 ? T("jh.reading", { a: U.n(R.done || 0), b: U.n(R.todo) }) : "";
      // what the numbers do not follow, or lack, stands in the note under the list, and beside the numbers when the note is not on the screen (list closed, low window)
      var but = [R.bad ? T("jl.fl.bad", { n: U.n(R.bad) }) : "", loose.indexOf("k") >= 0 ? T("jl.fl.not.kind") : "", loose.indexOf("f") >= 0 ? T("jl.fl.not.field") : ""].filter(Boolean).join(" "), shut = el.part.hidden;
      txt(el.busy, err ? T("jl.empty.err") : busy || [shut && asked && nobody() ? T("jl.fl.none.who", { c: nobody().name }) : "", shut || innerHeight <= 640 ? but : ""].filter(Boolean).join(" "));
      txt(el.note, [but, ask ? T("jl.fl.only", { x: ask.say.join(", ") }) : "", o.note(view, R, some), R.days ? T("jh.days", { d: T("jl.range." + R.days) }) : ""].filter(Boolean).join(" ")); if (tb) tb.empty();
    }
    // the chosen commander when he has no row at all in this block: that is said with his name, never are another one's rows shown in their place
    function nobody() { return who.length > 1 && !mine && who.filter(function (x) { return x.id === el.who.value; })[0]; }
    function empty() {
      if (!asked || R.run || R.scanning) return U.esc(T("jh.wait"));
      var h = nobody();
      return h ? "<b>" + U.esc(T("jl.fl.none")) + "</b><p>" + U.esc(T("jl.fl.none.who", { c: h.name })) + "</p>" : "<b>" + U.esc(T("jl.fl.none")) + "</b><p>" + U.esc(T(ask ? "jl.fl.none.q" : "jl.fl.none.d")) + "</p>";
    }

    /* ---------- what is new ---------- */
    function look() {
      if (!on || asking) return; asking = true; clearTimeout(timer);
      D.invoke("jlib_figlog_look", { a: { block: o.block, since: seq, gen: gen } }).then(function (r) {
        asking = false; if (!r || r.enabled === false) return plan(EVERY); if (!r.ok) throw r.error; err = ""; if (!on) return; take(r); if (!asked && !r.run && !r.more) asked = dirty = true;   // (no row at all is an answer too: the numbers say 0)
        // (while thousands of Journals come in the list is made anew now and then, not for every piece of them)
        var late = performance.now() - filled; if (dirty && (!r.more && !r.run || late > Math.max(400, cost * 12))) { gather(); sift(); } else if (due && Date.now() / 1000 > due) { all.forEach(function (r) { delete r.tx; }); sift(); } else state();   // (due: a mission has just run out)
        plan(r.more ? 0 : r.run || r.scanning ? BUSY : EVERY); if (r.files !== D.n && !r.scanning && r.files && Date.now() - (M.p || 0) > 3000) { M.p = Date.now(); D.pull(); }
      }).catch(function (e) { asking = false; err = String(e && e.message || e); if (on) state(); plan(3000); });
    }
    function plan(ms) { clearTimeout(timer); timer = on ? setTimeout(look, ms) : 0; }
    function free() { G = new Map(); all = []; some = []; seq = gen = 0; asked = false; R = {}; if (tb) tb.rows([]); if (!live) D.invoke("jlib_figlog_look", { a: { block: o.block, stop: true, forget: true } }).catch(function () {}); }

    M.debug = function () { return { all: all, some: some, R: R, G: G, view: view, tb: tb, on: on, cost: cost, ask: ask, go: go, who: who }; };
    F[o.id] = M;
    P.add({ id: o.id, box: o.box, words: "jl.fig.words." + o.id, en: o.en, kinds: o.kinds,
      show: function () { build(); on = true; live++; clearTimeout(drop); tb.fit(); state(); look(); },
      // (a first reading of thousands of Journals waits while no block is on the screen)
      hide: function () { on = false; live--; clearTimeout(timer); timer = 0; drop = setTimeout(free, KEEP); setTimeout(function () { if (!live) D.invoke("jlib_figlog_look", { a: { block: o.block, stop: true } }).catch(function () {}); }, 0); },
      state: function () { var q = question(), k = JSON.stringify([q, loose]); if (k !== askKey) { askKey = k; ask = q; if (asked || all.length) sift(); } },
      relang: function () { if (!el.box) return; all.forEach(function (r) { delete r.tx; }); texts(); whoS = ""; el.who._h = null; who.forEach(function (h) { h.name = h.raw[2] ? T("jl.fl.realm." + h.raw[2], { c: h.raw[1] }) : h.raw[1]; }); table(); sift(); }
    });
    return M;
  };
})();
