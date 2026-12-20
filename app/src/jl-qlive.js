"use strict";
// GRAVITAS Detailed Logbook (the Journal library), part 6: Live on the library page.
// While Live is on (the switch is jl-live.js's, the button of this page is its second one) a question on the screen covers the library up to the last second:
// every Journal but the newest is read once, as always (the question is sent with `skip`), and the newest one, the only one the game still writes, is followed
// here: about once a second Rust is asked what the Journal gained since the last answer (jlib_ask_tail: only the new bytes are read, the answer carries the
// new hits, the words and kinds they sat in, and where it ended). What it brings is added to the answer of the whole-library read, so the numbers, the list of
// volumes, the calendar and the little pictures are the ones of the whole library plus the newest Journal as it is now.
// Nothing is asked while the page is hidden, while no question is on the screen, or while an earlier answer is still on its way. The game's files are only read.
(function () {
  var D = window.JLD, L = D.live, Q = D.qlive = {};
  var BLK = 64, SPARK = 24, TOP = 40, WORDS_CAP = 3000;   // (a hit's place is kept in blocks of 64 bytes, the little picture has 24 places, as in Rust)
  var T = null, timer = 0, busy = false;

  function host() { return D.qhost; }
  function newest() { return D.n ? D.names[D.n - 1] : ""; }
  // the volume a question leaves out of its whole-library read: the newest Journal while Live is on (none otherwise)
  Q.skip = function () { return L && L.on() ? newest() : ""; };

  // a question was started (jl-ui.js made `sc`): the newest Journal's part of it starts empty and the first look is asked at once
  Q.attach = function (sc) {
    clearTimeout(timer); timer = 0; busy = false; T = null; sc.tail = null;
    var name = sc.q && sc.q.skip && sc.q.skip[0];
    if (!name || !L || !L.on()) return;
    T = { sc: sc, tok: sc.token, name: name, from: 0, ln: 0, n: 0, kinds: {}, forms: {}, tell: [], snap: [], blk: {}, size: 0, hit: null, ruled: false, capped: false, fails: 0 };
    sc.tail = T; schedule(0);
  };
  // the page shows again, or Live was switched on: catch up at once
  Q.resume = function () { if (T && L.on()) schedule(60); };
  function schedule(ms) { clearTimeout(timer); timer = setTimeout(tick, ms); }
  function mine() { var h = host(), sc = h && h.sc(); return !!(T && sc && sc === T.sc && sc.token === T.tok && !sc.stopped && L.on()); }   // (a question the reader stopped stays as it was)

  function tick() {
    timer = 0;
    if (!T || busy || !mine()) return;   // (another question, none, or Live off: this part is over)
    var h = host(); if (!h.shown()) return;   // (Q.resume starts it again when the page shows)
    if (newest() !== T.name) { h.rerun(); return; }   // (the game started a new Journal: the one followed is whole now, the question is asked again with the new one left out)
    var t = T; busy = true;
    D.invoke("jlib_ask_tail", { q: t.sc.q, name: t.name, from: t.from, ln: t.ln, tell: t.tell.length, snap: t.snap.length }).then(function (r) {
      busy = false; if (T !== t || !mine()) return;
      if (!r || !r.ok) { if (++t.fails < 5) schedule(3000); return; }   // (five answers in a row that are errors: this part rests, what was found stays)
      t.fails = 0;
      if (r.ruled) { t.ruled = true; schedule(5000); return; }   // (the version or the time of the question leaves this Journal out)
      if (r.reset) { forget(t); publish(t); schedule(0); return; }   // (the file is not the one that was read: its part starts again)
      var changed = add(t, r);
      if (changed) publish(t);
      schedule(Math.max(1000, Math.min(10000, (r.ms || 0) * 20)));   // (a long Journal is read less often when one look costs much)
    }).catch(function () { busy = false; if (T === t && ++t.fails < 5 && mine()) schedule(3000); });
  }

  // what an answer adds to the Journal's part; true when something on the screen changes
  function add(t, r) {
    t.size = r.size || t.size; t.from = r.from; t.ln = r.ln; t.capped = !!r.capped;
    if (!r.n) return false;
    t.n += r.n;
    (r.kinds || []).forEach(function (k) { t.kinds[k[0]] = (t.kinds[k[0]] || 0) + k[1]; });
    (r.forms || []).forEach(function (f) {
      var e = t.forms[f[0]];
      if (e) { e.c += f[2]; if (!hasUp(e.d) && hasUp(f[1])) e.d = f[1]; } else if (Object.keys(t.forms).length < WORDS_CAP) t.forms[f[0]] = { d: f[1], c: f[2] };
    });
    (r.tell || []).forEach(function (x) { t.tell.push(x); }); (r.snap || []).forEach(function (x) { t.snap.push(x); });
    (r.blk || []).forEach(function (b) { t.blk[b[0]] = (t.blk[b[0]] || 0) + b[1]; });
    return true;
  }
  function forget(t) { t.from = 0; t.ln = 0; t.n = 0; t.kinds = {}; t.forms = {}; t.tell = []; t.snap = []; t.blk = {}; t.size = 0; }
  function hasUp(s) { return s !== s.toLowerCase(); }

  // the little picture of the volume (where in the file the hits are): 24 places, the most the tallest
  function spark(t) {
    var b = [], i, sz = Math.max(1, t.size), top = 1;
    for (i = 0; i < SPARK; i++) b.push(0);
    Object.keys(t.blk).forEach(function (k) { var x = Math.min(SPARK - 1, Math.floor(+k * BLK * SPARK / sz)); b[x] += t.blk[k]; });
    b.forEach(function (v) { if (v > top) top = v; });
    return b.map(function (v) { return Math.floor(v * 255 / top); });
  }

  // the part is put into the answer the page keeps (SC): the entry of the volume, the calendar's numbers, the totals, then the page is told
  function publish(t) {
    var h = host(), sc = t.sc, qv = h.qv(), d2 = h.DY(), i = D.byName[t.name], sn;
    if (t.n > 0) {
      sn = t.tell.slice(0, 3); t.snap.forEach(function (x) { if (sn.length < 3) sn.push(x); });   // (the telling lines first, a snapshot only fills a free place)
      if (!t.hit) { t.hit = { name: t.name, n: 0, sn: [] }; sc.hits.push(t.hit); }
      t.hit.n = t.n; t.hit.sn = sn; sc.sp[t.name] = spark(t);
    } else if (t.hit) { var at = sc.hits.indexOf(t.hit); if (at >= 0) sc.hits.splice(at, 1); delete sc.sp[t.name]; t.hit = null; }   // (the file was replaced and has no hit now: no card for it)
    if (i != null && qv && qv.active) { var was = qv.hitsFile[i]; qv.hitsDay[d2.of[i]] += t.n - was; qv.hitsFile[i] = t.n; }
    sc.ver++; Q.fold(sc); h.redraw();
  }

  // totals and the lists of words and kinds: what the whole-library read said (sc.base, kept by take) plus the Journal's part
  Q.fold = function (sc) {
    var t = sc.tail, b = sc.base || { l: 0, f: [], k: [] }; if (!t) return;
    sc.lines = b.l + t.n;
    if (sc.counts) { sc.forms = b.f; sc.kinds = b.k; return; }   // (a question the directory answers by its counts has no lists of words and kinds: the newest Journal's part must not make a partial one)
    sc.forms = top(b.f, Object.keys(t.forms).map(function (k) { return [t.forms[k].d, t.forms[k].c]; }), true);
    sc.kinds = top(b.k, Object.keys(t.kinds).map(function (k) { return [k, t.kinds[k]]; }), false);
  };
  // two lists of [name, count] added up, the most used first, as Rust does it. Words: names that differ only in case are one, the spelling with a capital wins.
  // Kinds are exact names.
  function top(a, b, words) {
    var m = {};
    a.concat(b).forEach(function (x) { var k = words ? x[0].toLowerCase() : x[0], e = m[k]; if (e) { e.c += x[1]; if (words && !hasUp(e.d) && hasUp(x[0])) e.d = x[0]; } else m[k] = { d: x[0], c: x[1] }; });
    return Object.keys(m).map(function (k) { return [m[k].d, m[k].c]; }).sort(function (p, q) { return q[1] - p[1] || (p[0] < q[0] ? -1 : 1); }).slice(0, TOP);
  }
  Q.files = function (sc) { return sc && sc.tail && sc.tail.n > 0 ? 1 : 0; };   // (the Journal is one more volume in the count of volumes found)

  // Live was switched on or off: a question on the screen is asked again, with the newest Journal left out of it or not
  if (L && L.sub) L.sub(function (on) {
    var h = host(); if (!h) return;
    if (!on) { clearTimeout(timer); timer = 0; }
    if (h.hasQuery()) h.rerun();
  });
})();
