"use strict";
// GRAVITAS Detailed Logbook, what a question adds up to, around the list of its lines (jl-history.js):
//   the chips under the box (the words, field names and events the found lines have, one click makes the question narrower),
//   the Journals panel (which Journals have the lines, how many and where in them, newest first or the most found first; without a question every Journal),
//   and an empty answer: what was searched, what was NOT searched (each with one click that searches it) and names that are nearly what was typed.
// Nothing is built again as a whole: every piece has a key and only the pieces that changed are touched (patch), so what follows the newest Journal does not blink
// and a button under the mouse stays the same button. The numbers are the list's (D.history.A), this file only shows them.
(function () {
  var D = window.JLD, U = D.U, T = D.T, F = D.find = {};
  var H = null, L = D.history, SIG = "", FSIG = "", TOK = -1, sort = "new", shown = 40, near = null, nearFor = "", pics = {}, picFor = "", picBusy = false;   // pics: the little pictures that are here, by Journal
  var STEP = 40;

  /* ---------- a list whose pieces are kept ---------- */
  function make(html) { var t = document.createElement("template"); t.innerHTML = html; return t.content.firstElementChild; }
  // items: { k: key, h: the piece as HTML (without its kids), kids: the pieces inside it, done: called with the element }
  function patch(box, items) {
    var old = Object.create(null), c = box.firstChild, nx, at, k;
    for (; c; c = nx) { nx = c.nextSibling; if (c._k == null) c.remove(); else old[c._k] = c; }
    items.forEach(function (it) { it.e = old[it.k] || null; delete old[it.k]; });
    for (k in old) old[k].remove();
    at = box.firstChild;
    items.forEach(function (it) {
      var e = it.e;
      if (!e) { e = make(it.h); e._k = it.k; e._h = it.h; box.insertBefore(e, at); }
      else {
        if (e === at) at = at.nextSibling; else box.insertBefore(e, at);
        if (e._h !== it.h) same(e, make(it.h), !!it.kids), e._h = it.h;
      }
      if (it.kids) patch(e, it.kids);
      if (it.done) it.done(e);
    });
  }
  // the same piece with new content: every element that is still there stays, only texts and attributes that differ are touched (a click that has begun on a
  // button still counts, a picture is not drawn again). `hasKids`: what is inside is patched by the caller
  function same(e, n, hasKids) {
    var i, a, x = e.childNodes, y = n.childNodes, alike = x.length === y.length;
    for (i = e.attributes.length - 1; i >= 0; i--) { a = e.attributes[i].name; if (!n.hasAttribute(a)) e.removeAttribute(a); }
    for (i = 0; i < n.attributes.length; i++) { a = n.attributes[i]; if (e.getAttribute(a.name) !== a.value) e.setAttribute(a.name, a.value); }
    if (hasKids) return;
    for (i = 0; alike && i < x.length; i++) alike = x[i].nodeName === y[i].nodeName;
    if (!alike) { e.innerHTML = n.innerHTML; return; }
    for (i = 0; i < x.length; i++) if (x[i].nodeType === 1) same(x[i], y[i]); else if (x[i].data !== y[i].data) x[i].data = y[i].data;
  }

  /* ---------- texts ---------- */
  // words that stand in no line of the game: the name of a Thargoid worked out from the reward, or what GRAVITAS's own row says. Always shown as such.
  D.madeChip = function (kind, text) {
    if (!text) return "";
    var kill = kind === "FactionKillBond";
    return '<i class="mk" title="' + U.esc(T(kill ? "tip.jl.made.kill" : "tip.jl.made.row")) + '">' + U.esc(T(kill ? "jl.made.kill" : "jl.made.row", { n: text })) + '</i>';
  };
  function btn(cls, attrs, tip, text) { return '<button type="button" class="' + cls + '" ' + attrs + ' title="' + U.esc(tip) + '">' + text + '</button>'; }
  function chips(k, label, items, attr, tipKey, icon) {
    if (!items.length) return null;
    return { k: k, h: '<div class="fs-row"></div>', kids: [{ k: "lb", h: '<span class="lb">' + U.esc(label) + '</span>' }].concat(items.map(function (x) {
      return { k: attr + x[0], h: btn("fchip", 'data-' + attr + '="' + U.esc(x[0]) + '"', T(tipKey), (icon ? U.svg(x[0]) : "") + U.esc(x[0]) + ' <b>' + U.n(x[1]) + '</b>') };
    })) };
  }
  // where in the file the found lines are
  function spark(c, b) {
    if (!c || !b || !b.length || c._b === b.join()) return; c._b = b.join();
    var x = c.getContext("2d"), mx = 1, q; x.clearRect(0, 0, 200, 40); for (q = 0; q < b.length; q++) if (b[q] > mx) mx = b[q];
    x.fillStyle = "rgba(255,255,255,.07)"; x.fillRect(0, 36, 200, 2); x.fillStyle = H.pal()[0];
    for (q = 0; q < b.length; q++) if (b[q]) { var hh = 6 + 30 * Math.sqrt(b[q] / mx); x.fillRect(q * 8.33 + 1, 38 - hh, 6, hh); }
  }

  /* ---------- one Journal ---------- */
  // x: { i: its place in the directory, name, n: found lines }, sp: where in it they are
  function book(x, sp) {
    var dt = D.dateOf(x.i);
    return { k: "b" + x.name, h: '<div class="book">' + btn("bk", 'data-f="' + x.i + '"', T(L.A.any ? "tip.jl.res" : "tip.jl.card"), '<span class="d" title="' + U.esc(U.when(D.t0[x.i])) + '">' + U.esc(U.date(dt)) + '<small>' + U.hhmm(dt) + ' · ' + U.esc(D.verName(D.ver[x.i])) + '</small></span><span class="nm">' + U.esc(x.name) + '</span><canvas width="200" height="40"></canvas><span class="c">' + U.n(x.n) + '</span>') + '</div>',
      done: function (e) { spark(e.querySelector("canvas"), sp); } };
  }
  // the Journals on their shelves (a shelf is a month)
  function books(list, max) {
    var out = [], last = -1, sh = {};
    list.forEach(function (x) { var k = D.yr[x.i] * 12 + D.mo[x.i], s = sh[k] || (sh[k] = { v: 0, l: 0 }); s.v++; s.l += x.n; });
    list.slice(0, max).forEach(function (x) {
      var key = D.yr[x.i] * 12 + D.mo[x.i], s = sh[key];
      if (sort !== "hits" && key !== last) { last = key; out.push({ k: "s" + key, h: '<div class="shelf"><b>' + U.esc(U.monL[D.mo[x.i]] + " " + D.yr[x.i]) + '</b><span>' + U.esc(T(s.v === 1 ? "jl.n.vol" : "jl.n.vols", { n: U.n(s.v) }) + " · " + T("jl.room.lines", { n: U.n(s.l) })) + '</span></div>' }); }
      out.push(book(x, pics[x.name]));
    });
    return { k: "books", h: '<div class="books"></div>', kids: out };
  }
  function rows() {
    var out = [], i, n; for (i = D.n - 1; i >= 0; i--) { n = L.of(D.names[i]); if (n > 0) out.push({ i: i, name: D.names[i], n: n }); }
    return sort === "hits" ? out.sort(function (a, b) { return b.n - a.n || b.i - a.i; }) : out;
  }
  // where in the Journals on the screen the found lines are: asked for those alone
  function pictures(list) {
    var A = L.A, id = L.last().id, key = A.tok + ":" + A.ver + ":" + sort + ":" + shown; if (!A.text || picFor === key || picBusy) return; picFor = key; picBusy = true;
    D.invoke("jlib_hist_files", { a: { id: id, since: A.seen, pics: list.slice(0, shown).map(function (x) { return x.name; }) } }).then(function (r) {
      picBusy = false; if (!r || !r.pics || id !== L.last().id) { picFor = ""; return; }
      for (var k in r.pics) pics[k] = L.A.names ? r.pics[k][0].map(function (x, i) { return Math.max(x, r.pics[k][1][i]); }) : r.pics[k][0]; SIG = ""; F.render();
    }).catch(function () { picBusy = false; });
  }

  /* ---------- an empty answer: what was searched, what was not ---------- */
  function none() {
    var A = L.A, dir = H.dir(), q = A.q, words = A.eff.words, R = L.last(), out = R.out || {}, items = [], n = Math.max(0, (R.files || 0) - (out.ver || 0) - (out.time || 0)), ks = A.eff.kinds.length || L.fam() ? 1 : 0;
    var row = function (k, text, act, label, tip) { items.push({ k: k, h: '<div class="nx"><span>' + U.esc(text) + '</span>' + (act ? btn("btn ghost sm", 'data-act="' + act + '"', T(tip), U.esc(T(label, { n: U.n(R.hidden || 0) }))) : "") + '</div>' }); };
    items.push({ k: "h", h: '<b>' + U.esc(T(words.length && D.page.list().some(D.page.on) ? "jl.fl.res.none" : "jl.res.none")) + '</b>' });
    // (found, but left out by a switch of the list: that comes first, it is one click away)
    if (R.hidden) row("quiet", T("jh.none.quiet", { n: U.n(R.hidden) }), "quiet", "jh.act.quiet", "tip.jh.act.quiet");
    if (L.fam()) row("fam", T("jh.none.fam"), "fam", "jh.act.fam", "tip.jh.act.fam");
    if (D.n) row("seen", T(words.length ? "jl.none.seen" : "jl.none.seen.kinds", { n: U.n(n), a: U.date(D.dateOf(0)), b: U.date(new Date(D.t1[D.n - 1] * 1000)) }));
    if (words.length + ks + (q.fields.length ? 1 : 0) + (q.systems.length ? 1 : 0) + (q.stations.length ? 1 : 0) > 1) row("all", T("jl.none.all"));
    var by = near && near.length ? near : [];
    if (by.length) items.push({ k: "near", h: '<div class="fs-row"></div>', kids: [{ k: "lb", h: '<span class="lb">' + U.esc(T("jl.none.near")) + '</span>' }].concat(by.map(function (s, i) { return { k: "n" + s.t + s.v, h: btn("fchip", 'data-near="' + i + '"', T("tip.jl.none.near"), U.esc(s.v) + ' <em>' + U.esc(T("jl.ty." + s.t)) + '</em>') }; })) });
    items.push({ k: "not", h: '<span class="lb">' + U.esc(T("jl.none.not")) + '</span>' });
    if (dir.older > 0) row("older", T(dir.older === 1 ? "jl.none.older1" : "jl.none.older", { n: U.n(dir.older), r: T("jl.range." + (dir.days || "all")) }), "all", "jl.none.older.b", "tip.jl.none.older");
    if (out.ver > 0) row("ver", T("jl.none.ver", { n: U.n(out.ver), v: (q.vers || []).join(", ") }), "ver", "jl.none.ver.b", "tip.jl.none.ver");
    if (out.time > 0) row("day", T("jl.none.day", { n: U.n(out.time) }), "day", "jl.none.day.b", "tip.jl.none.day");
    row("fold", T("jl.none.fold"), "fold", "jl.lib.folders", "tip.jl.lib.folders");
    return { k: "none", h: '<div class="jempty none"></div>', kids: items };
  }
  function askNear() {
    var A = L.A, tx = A.eff.words.join(" "), key = A.js; if (!tx || nearFor === key) return; nearFor = key; near = null;
    D.invoke("jlib_near", { text: tx }).then(function (r) { if (nearFor === key && Array.isArray(r) && r.length) { near = r; SIG = ""; F.render(); } }).catch(function () {});
  }

  /* ---------- the whole answer ---------- */
  // nothing found, and nothing is being read any more
  F.empty = function () { var A = L.A, R = L.last(); return !!(A.q && R.id && !A.run && !A.stopped && !A.err && !A.lines && !(R.scanning && R.todo > 3) && !L.debug().wait); };
  F.reset = function () { SIG = FSIG = ""; if (H) H.el().querySelectorAll("canvas").forEach(function (c) { c._b = ""; }); };   // (the language or the colours changed)
  // the chips under the box
  F.facets = function () {
    var A = L.A, box = H.chips(), q = A.q, sig = [A.tok, A.ver, A.any ? 1 : 0, A.names ? 1 : 0, L.quiet() ? 1 : 0].join(":"); if (sig === FSIG) return; FSIG = sig;
    var items = [], words = A.eff.words, chosen = Object.create(null);
    if (A.any) {
      q.kinds.forEach(function (k) { chosen[k] = 1; });
      if (A.auto) items.push({ k: "only", h: '<p class="fs-only">' + U.esc(T("jl.names.only")) + '</p>' });
      if (words.length) {
        items.push(chips("words", T("jl.find.words"), A.forms.filter(function (f) { return words.length !== 1 || f[0].toLowerCase() !== words[0].toLowerCase(); }).slice(0, 8), "w", "tip.jl.fc.word", false));
        items.push(chips("fields", T("jl.find.fields"), A.fields.filter(function (f) { return q.fields.indexOf(f[0]) < 0; }).slice(0, 8), "fn", "tip.jl.fc.field", false));
      }
      var ks = (A.auto ? A.nkinds : A.kinds).filter(function (k) { return !chosen[k[0]] && !(L.quiet() && L.isQuiet(k[0])); });
      if (ks.length > 1) items.push(chips("kinds", T("jl.find.kinds"), ks.slice(0, 8), "k", "tip.jl.fc.kind", true));
    }
    // (the groups share one line, so the answer is on the screen. What does not fit is behind the button at its end, nothing is left out)
    var groups = items.filter(function (x) { return x && x.kids; }); items = items.filter(function (x) { return x && !x.kids; });
    if (groups.length) items.push({ k: "line", h: '<div class="fs-line' + (OPEN ? " all" : "") + '"></div>', kids: groups }, { k: "fold", h: btn("try fs-more", 'data-fold="1" aria-expanded="' + OPEN + '"', T("tip.jl.fc.open"), U.esc(T("jl.fc.open")) + '<i aria-hidden="true">' + (OPEN ? "\u25b4" : "\u25be") + '</i>') });
    patch(box, items); box.hidden = !items.length; F.fit();
  };
  var OPEN = false;
  // the button is only there when something does not fit (its place stays, so nothing moves)
  F.fit = function () {
    var box = H && H.chips(), line = box && box.querySelector(".fs-line"), b = box && box.querySelector(".fs-more"); if (!b || !box.offsetParent) return;
    b.style.visibility = OPEN || [].some.call(line.children, function (g) { return g.offsetTop > line.firstChild.offsetTop + 4 || g.scrollHeight > g.clientHeight + 6; }) ? "" : "hidden";
  };
  // the panel: an empty answer, or the Journals when they are asked for. True: there is nothing to list
  F.render = function () {
    if (!H) return false; var A = L.A, box = H.el(), no = F.empty(), on = no || H.open(); F.facets();
    if (A.tok !== TOK) { TOK = A.tok; shown = STEP; pics = {}; picFor = ""; near = null; nearFor = ""; }
    if (box.hidden === on) box.hidden = !on; if (!on) { SIG = ""; return no; }
    var R = L.last(), sig = no ? ["none", A.js, R.hidden, JSON.stringify(R.out), H.dir().older, near ? near.length : 0, D.n].join(":") : [A.tok, A.ver, A.run ? 1 : 0, A.names ? 1 : 0, L.quiet() ? 1 : 0, sort, shown, D.nv, D.totLines].join(":");
    if (sig === SIG) return no; SIG = sig;   // (nothing of what the panel shows has changed)
    if (no) { askNear(); patch(box, [none()]); return true; }
    var list = rows(), items = [], sum = 0; list.forEach(function (x) { sum += x.n; });
    var seg = function (id) { return '<button type="button" class="segb' + (sort === id ? " on" : "") + '" data-s="' + id + '" title="' + U.esc(T("tip.jl.sort." + id)) + '">' + U.esc(T(A.any || id === "new" ? "jl.sort." + id : "jl.sort.lines")) + '</button>'; };
    items.push({ k: "head", h: '<div class="bh"><h3>' + U.esc(T(A.run || A.stopped ? "jl.res.h.sofar" : "jl.res.h", { l: U.n(sum), f: U.n(list.length) })) + '</h3><div class="jseg sm" id="jlResSort">' + seg("new") + seg("hits") + '</div></div>' });
    if (list.length) items.push(books(list, shown)); else items.push({ k: "wait", h: '<div class="jempty">' + U.esc(T(A.err ? "jl.q.err" : "jl.res.wait")) + '</div>' });
    if (list.length > shown) items.push({ k: "more", h: btn("btn ghost jmore", 'data-rmore="1"', T("tip.jl.more"), U.esc(T("jl.res.more", { n: U.n(list.length - shown) }))) });
    patch(box, items); pictures(list); return false;
  };

  F.start = function (host) {
    H = host;
    var click = function (e) {
      var b = e.target.closest("button"); if (!b) return; var d = b.dataset;
      if (d.w != null) H.addChip("word", d.w);
      else if (d.fn != null) H.addChip("field", d.fn);
      else if (d.k != null) H.addChip("kind", d.k);
      else if (d.s) { sort = d.s; F.render(); }
      else if (d.rmore) { shown += STEP; F.render(); }
      else if (d.near != null) { var s = near && near[+d.near]; if (s) H.replaceWord(s); }
      else if (d.fold) { OPEN = !OPEN; FSIG = ""; F.facets(); L.fit(); }
      else if (d.act) H.act(d.act);
      else if (d.f != null) H.openRoom(+d.f);   // (a Journal opens at its newest found line)
    };
    H.el().addEventListener("click", click); H.chips().addEventListener("click", click); addEventListener("resize", F.fit);
  };
})();
