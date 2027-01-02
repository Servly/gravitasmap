"use strict";
// WAYPOINTS' rings and shapes on the page's map (feedback row 10, Dec 2026): a ring of a chosen size round a place, the outline of an area (driven or
// clicked), the edge that is being driven now, and the points being clicked. A pure drawer: no state, no timer, no listener. wpmap.js calls it from its
// drawing (2D) and from the 3D picture's own layer hook, with the projection of that moment, so both views use the same lines.
// True to scale: every point is worked out on the ball (as waypoints/ball.rs does), never on the screen. A line is split where it bends on the screen
// until its pieces are straight to half a pixel, only where it can be seen: a 5 km ring is a ring when it is 40 pixels wide and when 50 m of it fill the map.
(function () {

  var RAD = Math.PI / 180, PI2 = Math.PI * 2;
  var MOST_RINGS = 300, MOST_SHAPES = 200, FINE = 0.5, DEEP = 16;

  function vec(la, lo) { var p = la * RAD, l = lo * RAD, c = Math.cos(p); return [c * Math.cos(l), c * Math.sin(l), Math.sin(p)]; }
  function latlon(v) { return [Math.atan2(v[2], Math.hypot(v[0], v[1])) / RAD, Math.atan2(v[1], v[0]) / RAD]; }
  function angle(a, b) { var x = a[1] * b[2] - a[2] * b[1], y = a[2] * b[0] - a[0] * b[2], z = a[0] * b[1] - a[1] * b[0]; return Math.atan2(Math.hypot(x, y, z), a[0] * b[0] + a[1] * b[1] + a[2] * b[2]); }
  /** the ring's point in the direction t (radians, north = 0), `along` radians from the middle */
  function ringAt(la, lo, along) {
    var p = la * RAD, l = lo * RAD, sp = Math.sin(p), cp = Math.cos(p), sl = Math.sin(l), cl = Math.cos(l), sa = Math.sin(along), ca = Math.cos(along);
    return function (t) { var e = Math.sin(t) * sa, n = Math.cos(t) * sa; return latlon([cp * cl * ca - sl * e - sp * cl * n, cp * sl * ca + cl * e - sp * sl * n, sp * ca + cp * n]); };
  }
  /** a side of a shape: the shortest way over the ground from a to b, t = 0 to 1 */
  function sideAt(a, b) {
    var u = vec(a[0], a[1]), v = vec(b[0], b[1]), w = angle(u, v), s = Math.sin(w);
    if (w < 1e-9 || s < 1e-9) return function (t) { return t < 0.5 ? a : b; };
    return function (t) { if (t <= 0) return a; if (t >= 1) return b; var x = Math.sin((1 - t) * w) / s, y = Math.sin(t * w) / s; return latlon([u[0] * x + v[0] * y, u[1] * x + v[1] * y, u[2] * x + v[2] * y]); };
  }

  /** o: { scr(la, lo) -> [x, y] or null, W, H, wrapPx (Whole Body: how many pixels half way round is, a longer step is the map's other side; else 0) } */
  function tracer(g, o) {
    var pen = null, broken = false, keep = false;
    // the part of a piece that is in the picture (with a border): a dashed line 100 km long at 10 cm a pixel would be a million dashes
    function cut(a, b) {
      var x0 = -40, x1 = o.W + 40, y0 = -40, y1 = o.H + 40, dx = b[0] - a[0], dy = b[1] - a[1], lo = 0, hi = 1, k, t;
      var ps = [-dx, dx, -dy, dy], qs = [a[0] - x0, x1 - a[0], a[1] - y0, y1 - a[1]];
      for (k = 0; k < 4; k++) { if (ps[k] === 0) { if (qs[k] < 0) return null; } else { t = qs[k] / ps[k]; if (ps[k] < 0) { if (t > hi) return null; if (t > lo) lo = t; } else { if (t < lo) return null; if (t < hi) hi = t; } } }
      return [lo ? [a[0] + dx * lo, a[1] + dy * lo] : a, hi < 1 ? [a[0] + dx * hi, a[1] + dy * hi] : b];
    }
    function near(q) { return Math.abs(q[0]) < 20000 && Math.abs(q[1]) < 20000; }
    function piece(a, b) {
      if (keep && near(a) && near(b)) { to(a); to(b); return; }   // (a shape that is filled keeps its corners outside the picture)
      var c = cut(a, b); if (!c || c[0] !== a || c[1] !== b) broken = true;
      if (!c) { pen = null; return; }
      to(c[0]); to(c[1]);
    }
    function to(q) { if (!pen || pen[0] !== q[0] || pen[1] !== q[1]) { if (!pen) g.moveTo(q[0], q[1]); else g.lineTo(q[0], q[1]); } pen = q; }
    function up() { pen = null; broken = true; }
    function apart(a, b) { return !a || !b || (o.wrapPx > 0 && Math.abs(a[0] - b[0]) > o.wrapPx); }
    function off(a, b, m, d) { var p = 30 + d; return Math.max(a[0], b[0], m[0]) < -p || Math.min(a[0], b[0], m[0]) > o.W + p || Math.max(a[1], b[1], m[1]) < -p || Math.min(a[1], b[1], m[1]) > o.H + p; }
    function go(f, t0, a, t1, b, deep) {
      if (!a && !b && deep > 3) { up(); return; }
      var tm = (t0 + t1) / 2, q = f(tm), m = o.scr(q[0], q[1]);
      if (apart(a, b) || apart(a, m) || apart(m, b)) {
        // (a part of it is behind the ball, or it goes over the map's edge to the other side: cut there, as close as a pixel)
        if (deep >= DEEP || (!a && !b && !m)) { up(); return; }
        go(f, t0, a, tm, m, deep + 1); go(f, tm, m, t1, b, deep + 1); return;
      }
      var d = Math.hypot(m[0] - (a[0] + b[0]) / 2, m[1] - (a[1] + b[1]) / 2);
      if (d > FINE && deep < DEEP && !off(a, b, m, d * 2)) { go(f, t0, a, tm, m, deep + 1); go(f, tm, m, t1, b, deep + 1); return; }
      piece(a, b);
    }
    return {
      /** draws f from t0 to t1 in n steps into the path that is open; true: nothing of it was cut off */
      curve: function (f, t0, t1, n) {
        pen = null; broken = false; keep = false;
        var p = f(t0), a = o.scr(p[0], p[1]);
        for (var i = 1; i <= n; i++) { var t = t0 + (t1 - t0) * i / n, q = f(t), b = o.scr(q[0], q[1]); go(f, t0 + (t1 - t0) * (i - 1) / n, a, t, b, 0); a = b; }
        return !broken;
      },
      poly: function (pts, closed) {
        pen = null; broken = false; keep = closed;
        var n = closed ? pts.length : pts.length - 1, a = pts.length ? o.scr(pts[0][0], pts[0][1]) : null;
        for (var i = 0; i < n; i++) { var j = (i + 1) % pts.length, b = o.scr(pts[j][0], pts[j][1]); go(sideAt(pts[i], pts[j]), 0, a, 1, b, 0); a = b; }
        return !broken;
      }
    };
  }

  function reachOf(R, w) {   // how far a place's own ring or shape goes from it, metres
    var r = 0;
    if (w.ring_m > 0 && w.ring_m < Math.PI * R) r = w.ring_m;
    if (w.shape && w.shape.pts) { var c = vec(w.lat, w.lon); for (var i = 0; i < w.shape.pts.length; i++) r = Math.max(r, angle(c, vec(w.shape.pts[i][0], w.shape.pts[i][1])) * R); }
    return r;
  }

  /** o: { scr, W, H, wrapPx, mpx (metres a pixel in the middle), R, known (is the body's size known), places, selId, guideId, COL, c: [lat, lon] the middle of the view,
   *       view (metres from the middle that can be in the picture, 0 = not known), edge: { pts, live: [lat, lon] or null } or null, points: [[lat, lon]] or null } */
  function draw(g, o) {
    var tr = tracer(g, o), c = o.c ? vec(o.c[0], o.c[1]) : null, i, w, rings = 0, shapes = 0, list = [];
    for (i = 0; i < o.places.length; i++) {
      w = o.places[i]; if (!w.on || !(w.ring_m > 0 || w.shape)) continue;
      var first = w.id === o.selId ? 2 : w.id === o.guideId ? 1 : 0;
      if (first) list.push([first, w]); else if (list.length < 2000) list.push([0, w]);
    }
    list.sort(function (a, b) { return a[0] - b[0]; });   // (the guided and the picked one last, on top)
    g.save(); g.lineJoin = "round"; g.lineCap = "butt"; g.setLineDash([]);
    list.forEach(function (x) {
      w = x[1];
      var col = x[0] === 2 ? "#ffffff" : o.COL.cy, a = x[0] ? .95 : .5;
      var d = c ? angle(c, vec(w.lat, w.lon)) * o.R : 0;
      if (w.shape && w.shape.pts && w.shape.pts.length > 2 && (x[0] || shapes < MOST_SHAPES)) {
        if (!w._far || w._farOf !== w.shape || w._farR !== o.R) { w._far = reachOf(o.R, { lat: w.lat, lon: w.lon, shape: w.shape }); w._farOf = w.shape; w._farR = o.R; }
        if (!(o.view > 0) || !o.known || d - w._far <= o.view) {
          shapes++; g.beginPath(); var whole = tr.poly(w.shape.pts, true);
          if (whole) { g.fillStyle = col; g.globalAlpha = .07; g.fill(); }
          g.strokeStyle = col; g.globalAlpha = a; g.lineWidth = x[0] ? 1.8 : 1.4; g.stroke();
          if (w.spots && w.spots.pts) rigs(g, o, w.spots, !!x[0]);
        }
      }
      if (w.ring_m > 0 && o.known && w.ring_m < Math.PI * o.R && (x[0] || rings < MOST_RINGS)) {
        var px = w.ring_m / o.mpx;
        if (px < 1.5 || (o.view > 0 && Math.abs(d - w.ring_m) > o.view)) return;
        rings++; g.beginPath(); tr.curve(ringAt(w.lat, w.lon, w.ring_m / o.R), 0, PI2, Math.max(12, Math.min(72, Math.round(px / 3))));
        g.strokeStyle = col; g.globalAlpha = x[0] ? .9 : .45; g.lineWidth = x[0] ? 1.8 : 1.3; g.stroke();
      }
    });
    if (o.edge && o.edge.pts.length) {
      var e = o.edge.live ? o.edge.pts.concat([o.edge.live]) : o.edge.pts;
      g.globalAlpha = 1; g.strokeStyle = o.COL.cy; g.lineWidth = 2.6; g.beginPath(); tr.poly(e, false); g.stroke();
      if (e.length > 2) { g.setLineDash([3, 6]); g.globalAlpha = .55; g.lineWidth = 1.4; g.beginPath(); tr.poly([e[e.length - 1], e[0]], false); g.stroke(); g.setLineDash([]); }   // (how Stop would close it)
      dots(g, o, [e[0]], o.COL.cy, 3.5);
    }
    if (o.points && o.points.length) {
      g.globalAlpha = 1; g.strokeStyle = "#ffffff"; g.lineWidth = 1.8; g.beginPath(); tr.poly(o.points, false); g.stroke();
      if (o.points.length > 2) { g.setLineDash([3, 6]); g.globalAlpha = .6; g.beginPath(); tr.poly([o.points[o.points.length - 1], o.points[0]], false); g.stroke(); g.setLineDash([]); }
      dots(g, o, o.points, "#ffffff", 3.5);
    }
    g.restore();
  }
  /** the pairs of rigs that stand next to each other (no third one in the circle between them): [i, j, metres], worked out once */
  function pairs(s, R) {
    if (s._nb && s._nbR === R) return s._nb;
    var v = s.pts.map(function (p) { return vec(p[0], p[1]); }), n = v.length, D = v.map(function (a) { return v.map(function (b) { return angle(a, b) * R; }); }), l = [], i, j, k;
    for (i = 0; i < n; i++) for (j = i + 1; j < n; j++) { var q = D[i][j] * D[i][j]; for (k = 0; k < n; k++) if (k !== i && k !== j && D[i][k] * D[i][k] + D[j][k] * D[j][k] < q * .999) break; if (k === n) l.push([i, j, D[i][j]]); }
    s._nbR = R; return s._nb = l;
  }
  // where the rigs go (rigfit.js): the way from one to the next, a numbered circle each. Too small to read: dots
  function rigs(g, o, s, big) {
    var q = s.pts.map(function (p) { return o.scr(p[0], p[1]); }), px = s.d / o.mpx, r = Math.min(13, px * .3);
    if (px < 6) return;
    g.strokeStyle = "#7dff9a"; g.globalAlpha = big ? .55 : .3; g.lineWidth = 1.2; g.setLineDash([5, 5]); g.beginPath(); var pen = false; q.forEach(function (p) { if (!p) { pen = false; return; } if (pen) g.lineTo(p[0], p[1]); else g.moveTo(p[0], p[1]); pen = true; }); g.stroke(); g.setLineDash([]);
    g.textAlign = "center"; g.textBaseline = "middle";
    if (big && o.known && s.pts.length <= 60) {        // (the distance to each neighbour, when the line is long enough for the words)
      g.font = "600 11px system-ui,sans-serif";
      pairs(s, o.R).forEach(function (e) {
        var a = q[e[0]], b = q[e[1]]; if (!a || !b) return; var l = Math.hypot(a[0] - b[0], a[1] - b[1]), t = e[2].toFixed(1) + " m", tw = g.measureText(t).width; if (l < tw + 2 * r + 12) return;
        var x = (a[0] + b[0]) / 2, y = (a[1] + b[1]) / 2; if (x < 0 || y < 0 || x > o.W || y > o.H) return;
        if (e[1] - e[0] !== 1) { g.globalAlpha = .25; g.beginPath(); g.moveTo(a[0], a[1]); g.lineTo(b[0], b[1]); g.stroke(); }
        g.globalAlpha = .8; g.fillStyle = "#0b0a18"; g.fillRect(x - tw / 2 - 3, y - 7, tw + 6, 14); g.globalAlpha = 1; g.fillStyle = "#a9f5bd"; g.fillText(t, x, y + .5);
      });
    }
    g.font = "700 12px system-ui,sans-serif";
    q.forEach(function (p, i) {
      if (!p || p[0] < -20 || p[0] > o.W + 20 || p[1] < -20 || p[1] > o.H + 20) return;
      g.globalAlpha = big ? 1 : .7; g.beginPath(); g.arc(p[0], p[1], Math.max(3, r), 0, PI2); g.fillStyle = r < 8 ? "#7dff9a" : "#10251a"; g.fill(); g.strokeStyle = "#7dff9a"; g.lineWidth = 1.8; g.stroke();
      if (r >= 8) { g.fillStyle = "#eafff0"; g.fillText(String(i + 1), p[0], p[1] + .5); }
    });
  }
  function dots(g, o, pts, col, r) {
    g.globalAlpha = 1; g.fillStyle = col;
    pts.forEach(function (p) { var q = o.scr(p[0], p[1]); if (!q || q[0] < -9 || q[0] > o.W + 9 || q[1] < -9 || q[1] > o.H + 9) return; g.beginPath(); g.arc(q[0], q[1], r, 0, PI2); g.fill(); });
  }

  window.GVWpRing = { draw: draw, reachOf: reachOf, ringAt: ringAt, tracer: tracer };
})();
