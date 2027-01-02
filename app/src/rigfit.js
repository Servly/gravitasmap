"use strict";
// MINING: how many rigs fit in a drawn area, and where (feedback row 22, Jan 2027). Pure arithmetic: no page, no timer, no call. wprigs.js asks it, the tests too.
// Two rigs stand at least `d` metres apart and every rig stands inside the line. It looks in two ways: an even pattern laid over the area in many directions, and
// points that push each other away until they all have their distance. The second finds what no pattern has: in an area for 3 to 8 rigs they mostly stand at the edge.
// An answer is only given when it was checked: every distance, every place inside. "most" is a count that cannot be passed, so n === most is proven, else "found".
(function () {
  var MOST = 60;
  function rnd(seed) { var s = seed >>> 0; return function () { s = (s + 0x6D2B79F5) >>> 0; var t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }   // (the same area always gives the same answers)
  function inside(P, x, y) { for (var i = 0, j = P.length - 1, c = false; i < P.length; j = i++) { var a = P[i], b = P[j]; if ((a[1] > y) !== (b[1] > y) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]) c = !c; } return c; }
  function onEdge(P, x, y) {   // the nearest point of the line, and how far
    var best = [0, 0, Infinity];
    for (var i = 0, j = P.length - 1; i < P.length; j = i++) {
      var ax = P[j][0], ay = P[j][1], dx = P[i][0] - ax, dy = P[i][1] - ay, l = dx * dx + dy * dy, t = l ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / l)) : 0, q = ax + dx * t, w = ay + dy * t, e = (q - x) * (q - x) + (w - y) * (w - y);
      if (e < best[2]) best = [q, w, e];
    }
    best[2] = Math.sqrt(best[2]); return best;
  }
  function area(P) { for (var i = 0, j = P.length - 1, s = 0; i < P.length; j = i++) s += P[j][0] * P[i][1] - P[i][0] * P[j][1]; return Math.abs(s) / 2; }
  function hull(P) {
    var a = P.slice().sort(function (p, q) { return p[0] - q[0] || p[1] - q[1]; }), o = function (p, q, r) { return (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]); };
    function half(v) { var h = []; v.forEach(function (p) { while (h.length > 1 && o(h[h.length - 2], h[h.length - 1], p) <= 0) h.pop(); h.push(p); }); h.pop(); return h; }
    return half(a).concat(half(a.reverse()));
  }
  function gap(v) { var m = Infinity; for (var i = 0; i < v.length; i++) for (var j = i + 1; j < v.length; j++) m = Math.min(m, Math.hypot(v[i][0] - v[j][0], v[i][1] - v[j][1])); return m; }
  /** More than this can never stand in it (Groemer's bound, on the hull). */
  function bound(P, d) { var H = hull(P), l = 0; for (var i = 0, j = H.length - 1; i < H.length; j = i++) l += Math.hypot(H[i][0] - H[j][0], H[i][1] - H[j][1]); return Math.floor(2 * area(H) / (Math.sqrt(3) * d * d) + l / (2 * d) + 1 + 1e-9); }
  /** The shortest way from rig to rig (the first is the one nearest to `from`, when it is known). */
  function tour(v, from) {
    var best = null, bl = Infinity;
    v.forEach(function (s, k) {
      if (v.length > 14 && !from && k % Math.ceil(v.length / 4)) return;   // (many rigs: a few beginnings are enough)
      if (from) { var near = v.reduce(function (a, b) { return Math.hypot(a[0] - from[0], a[1] - from[1]) <= Math.hypot(b[0] - from[0], b[1] - from[1]) ? a : b; }); if (near !== s) return; }
      var left = v.slice(), r = [left.splice(k, 1)[0]];
      while (left.length) { var l = r[r.length - 1], b = 0; left.forEach(function (p, i) { if (Math.hypot(p[0] - l[0], p[1] - l[1]) < Math.hypot(left[b][0] - l[0], left[b][1] - l[1])) b = i; }); r.push(left.splice(b, 1)[0]); }
      var D = function (a, b) { return a && b ? Math.hypot(a[0] - b[0], a[1] - b[1]) : 0; }, go = r.length <= MOST, rounds = 0;
      while (go && rounds++ < 30) { go = false; for (var i = 1; i < r.length - 1; i++) for (var j = i + 1; j < r.length; j++) if (D(r[i - 1], r[j]) + D(r[i], r[j + 1]) < D(r[i - 1], r[i]) + D(r[j], r[j + 1]) - 1e-6) { r = r.slice(0, i).concat(r.slice(i, j + 1).reverse(), r.slice(j + 1)); go = true; } }
      var len = 0; for (var q = 1; q < r.length; q++) len += D(r[q - 1], r[q]);
      if (len < bl) { bl = len; best = r; }
    });
    return { pts: best || [], len: isFinite(bl) ? bl : 0 };
  }

  /** P: the area's corners in metres [[x, y] ...]. o: { d, want (answers, 5), ms (time it may take, 700), from: [x, y] or null, need: stop as soon as this many were found }.
   *  { n, most, sets: [{ pts: in driving order, gap: the smallest distance, len: the way }] } */
  function fit(P, o) {
    var d = o.d, want = o.want || 5, t0 = Date.now(), ms = o.ms || 700, R = rnd(Math.round(area(P)) + P.length * 131), best = [], n = 0, need = o.need || Infinity;
    if (P.length < 3 || !(d > 0)) return { n: 0, most: 0, sets: [] };
    var x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity; P.forEach(function (p) { x0 = Math.min(x0, p[0]); x1 = Math.max(x1, p[0]); y0 = Math.min(y0, p[1]); y1 = Math.max(y1, p[1]); });
    var most = bound(P, d), full = area(P) / (d * d * .866) > MOST, late = function (f) { return Date.now() - t0 > ms * f; };
    function spot() { for (var i = 0; i < 400; i++) { var x = x0 + R() * (x1 - x0), y = y0 + R() * (y1 - y0); if (inside(P, x, y)) return [x, y]; } return P[Math.floor(R() * P.length)].slice(); }
    function keep(v) {
      if (v.length < n || v.length === 0) return;
      if (v.length > 1 && gap(v) < d - 1e-6) return;
      if (v.some(function (p) { return !inside(P, p[0], p[1]) && onEdge(P, p[0], p[1])[2] > .01; })) return;
      if (v.length > n) { n = v.length; best = []; }
      // another one only when it is really another one: some rig stands a good step elsewhere
      var same = best.some(function (b) { var left = b.slice(); return v.every(function (p) { var k = -1, m = d * .22; left.forEach(function (q, i) { var e = Math.hypot(p[0] - q[0], p[1] - q[1]); if (e < m) { m = e; k = i; } }); if (k < 0) return false; left.splice(k, 1); return true; }); });
      if (!same && best.length < 40) best.push(v.map(function (p) { return p.slice(); }));
    }
    // 1. an even pattern in every direction
    var step = full ? 15 : 5, parts = full ? 3 : 6, cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, far = Math.hypot(x1 - x0, y1 - y0) / 2 + d, k = d * 1.0000001, rows = Math.ceil(far / (k * .8660254)), cols = Math.ceil(far / k) + 1;
    if (rows * cols > 40000) return { n: 0, most: most, sets: [], big: true };
    for (var a = 0; a < 60 && n < need && !late(.35); a += step) for (var u = 0; u < parts; u++) for (var w = 0; w < parts; w++) {
      var c = Math.cos(a * Math.PI / 180), s = Math.sin(a * Math.PI / 180), v = [];
      for (var i = -rows; i <= rows; i++) for (var j = -cols; j <= cols; j++) { var X = (j + (i & 1) / 2 + u / parts) * k, Y = (i + w / parts) * k * .8660254, x = cx + X * c - Y * s, y = cy + X * s + Y * c; if (inside(P, x, y)) v.push([x, y]); }
      keep(v);
    }
    // 2. they push each other away: one more than was found, until it does not work any more, then the others of the same number
    function push(m, seed) {
      var v = seed ? seed.map(function (p) { return p.slice(); }) : []; while (v.length < m) v.push(spot());
      var k = d * 1.002, worst = 0;
      for (var it = 0; it < 260; it++) {
        worst = 0;
        for (var i = 0; i < m; i++) for (var j = i + 1; j < m; j++) {
          var dx = v[j][0] - v[i][0], dy = v[j][1] - v[i][1], l = Math.hypot(dx, dy); if (l >= k) continue;
          if (l < 1e-6) { dx = R() - .5; dy = R() - .5; l = Math.hypot(dx, dy); }
          var f = (k - l) / l * .5; worst = Math.max(worst, k - l); v[i][0] -= dx * f; v[i][1] -= dy * f; v[j][0] += dx * f; v[j][1] += dy * f;
        }
        for (i = 0; i < m; i++) if (!inside(P, v[i][0], v[i][1])) { var e = onEdge(P, v[i][0], v[i][1]); v[i][0] = e[0]; v[i][1] = e[1]; }
        if (worst < d * .0005 && gap(v) >= d) return v;
      }
      return gap(v) >= d ? v : null;
    }
    if (!n) keep([spot()]);
    if (!full) {
      var fails = 0;
      while (n < most && n < need && n < MOST && !late(.75) && fails < 400) { var r = push(n + 1, R() < .5 && best.length ? best[Math.floor(R() * best.length)] : null); if (r) { keep(r); fails = 0; } else fails++; }
      for (i = 0; i < 300 && best.length < 24 && need === Infinity && !late(1); i++) { r = push(n, null); if (r) keep(r); }
    }
    var sets = best.map(function (v) { var t = tour(v, o.from || null); return { pts: t.pts, gap: v.length > 1 ? gap(v) : 0, len: t.len }; });
    // the shortest way first, then the ones that differ most from those already chosen
    sets.sort(function (p, q) { return p.len - q.len; });
    var out = sets.splice(0, 1), diff = function (p, q) { return p.pts.reduce(function (s, a) { return s + q.pts.reduce(function (m, b) { return Math.min(m, Math.hypot(a[0] - b[0], a[1] - b[1])); }, Infinity); }, 0); };
    while (sets.length && out.length < want) { var bi = 0, bv = -1; sets.forEach(function (x, i) { var m = Math.min.apply(null, out.map(function (y) { return diff(x, y); })); if (m > bv) { bv = m; bi = i; } }); out.push(sets.splice(bi, 1)[0]); }
    return { n: n, most: most, sets: out };
  }

  /** How far apart can `n` rigs stand in this area at the most? Found by trying, in small steps, so that a page stays awake: call next() until it answers { gap, then } (null: not yet).
   *  gap: metres, the largest distance that was found (not a proof), then: { n, d } how many stand at the next whole metre. g0: a distance at which n of them stand already. */
  function room(P, n, g0) {
    var lo = g0, hi = g0 * 2.6, k = 0; while (hi > lo + 1 && bound(P, hi) < n) hi = Math.max(lo + 1, hi - g0 * .02);
    return function () {
      if (k++ > 13 || hi - lo < .15) { var d = Math.floor(lo + .1) + 1, r = fit(P, { d: d, want: 1, ms: 120 }); return { gap: lo, then: { n: Math.min(r.n, n), d: d } }; }
      var m = (lo + hi) / 2, t = fit(P, { d: m, want: 1, ms: 120, need: n }); if (t.n >= n) lo = Math.max(m, t.sets.reduce(function (a, s) { return Math.max(a, s.gap); }, 0)); else hi = m; if (hi < lo) hi = lo; return null;
    };
  }

  /** the ground round `c` [lat, lon] as a flat sheet in metres (an area is at most a few kilometres), and back */
  function sheet(c, R) { var q = Math.PI / 180 * R, k = Math.cos(c[0] * Math.PI / 180) || 1e-9; return { to: function (p) { return [(((p[1] - c[1] + 540) % 360) - 180) * q * k, (p[0] - c[0]) * q]; }, back: function (p) { return [c[0] + p[1] / q, ((c[1] + p[0] / (q * k) + 540) % 360) - 180]; } }; }
  /** the same for an area on a body: pts [[lat, lon] ...], R metres. The sets hold `at`: [[lat, lon] ...] too */
  function onBody(pts, R, o) {
    var s = sheet(pts[0], R), r = fit(pts.map(s.to), Object.assign({}, o, { from: o.from ? s.to(o.from) : null }));
    r.sets.forEach(function (x) { x.at = x.pts.map(s.back); }); return r;
  }
  var api = { fit: fit, room: room, onBody: onBody, bound: bound, area: area, inside: inside, gap: gap, sheet: sheet };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else window.GVRigFit = api;
})();
