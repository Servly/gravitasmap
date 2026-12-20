"use strict";
// WAYPOINTS' Guardian site layer for the page's Map tab (app 0.9.87), 2D and 3D. A PURE DRAWER: no timers, no listeners, no state, no globals but
// GVWpSite. wpmap.js asks Rust for the site (`wp_site`: the buildings, the things, the obelisks and the puddles as latitudes and longitudes, the same for
// everybody) and for the parked ship (`wp_live`, "ship"), and calls draw() with a projection `scr(lat, lon) -> [x, y] | null`: the flat map's own, or the
// 3D camera's. The in-game window draws the same site in Rust (hud/pieces_wp.rs g_site): same colours, same fade by range (waypoints/site.rs `layer`).
(function () {
  var RAD = Math.PI / 180, PI2 = Math.PI * 2;
  // colour and shape by kind (site.rs KINDS): 0 triangle, 1 diamond, 2 square, 3 circle, 4 bar, 5 hexagon, 6 ring, 7 triangle outline, 8 star, 9 small circle
  var ITEMS = [["#5ae1eb", 0], ["#3a9bff", 1], ["#3cbe78", 2], ["#bfe1f0", 3], ["#7378f0", 4], ["#be64c8", 5], ["#ff8c32", 3], ["#3ce646", 7], ["#ffd700", 6], ["#ffe27a", 8], ["#6ff0d0", 5], ["#ffb84d", 9]];
  var SHIP_COL = "#ffb84d", OBELISK = "#5a82b8", PUDDLE = "#8a93a3";
  // the ship from above in metres (right, forward), nose first: a hull about 26 m long and the canopy (the same as the window's)
  var HULL = [[0, 13], [3, 8], [4, 2], [13, -6], [13, -9], [5, -9], [4, -12], [-4, -12], [-5, -9], [-13, -9], [-13, -6], [-4, 2], [-3, 8]];
  var CANOPY = [[0, 7.5], [1.8, 5], [1.8, 2], [-1.8, 2], [-1.8, 5]];

  // 0 at `hi` metres of range or more, 1 at `lo` or less, smooth between (waypoints/site.rs fade)
  function fade(range, hi, lo) { var t = Math.max(0, Math.min(1, (hi - range) / (hi - lo))); return t * t * (3 - 2 * t); }
  function levels(o) {
    var range = o.mpx * Math.min(o.W, o.H) / 2;
    return { ab: fade(range, 1800, 1200), ai: fade(range, 900, 500), ao: fade(range, 450, 300), range: range };
  }
  // the glyph size follows the zoom a little (a crowd of them is never a blob), and comes in small while its group fades in
  function unit(o, a) { var z = Math.max(0.8, Math.min(1.3, 1 - 0.15 * Math.log2(Math.max(o.mpx, 0.01) / 0.5))); return z * (0.5 + 0.5 * a); }

  function glyph(g, kind, x, y, s, alpha) {
    var it = ITEMS[kind] || ["#ffffff", 3], col = it[0], sh = it[1];
    g.save(); g.translate(x, y); g.scale(s, s); g.globalAlpha = alpha; g.fillStyle = col; g.strokeStyle = col; g.lineWidth = 1.4 / s; g.lineJoin = "round";
    var poly = function (pts, fill) { g.beginPath(); pts.forEach(function (p, i) { if (i) g.lineTo(p[0], p[1]); else g.moveTo(p[0], p[1]); }); g.closePath(); if (fill) g.fill(); else g.stroke(); };
    var ngon = function (r, n, fill) { var pts = []; for (var i = 0; i < n; i++) pts.push([r * Math.cos(i * PI2 / n), r * Math.sin(i * PI2 / n)]); poly(pts, fill); };
    if (sh === 0) poly([[0, -6.5], [5.5, 4.5], [-5.5, 4.5]], true);
    else if (sh === 1) poly([[0, -6.5], [4.5, 0], [0, 6.5], [-4.5, 0]], true);
    else if (sh === 2) poly([[-4, -4], [4, -4], [4, 4], [-4, 4]], true);
    else if (sh === 3) ngon(4.2, 12, true);
    else if (sh === 4) poly([[-3, -5.5], [3, -5.5], [3, 5.5], [-3, 5.5]], true);
    else if (sh === 5) ngon(4.8, 6, true);
    else if (sh === 6) ngon(3.4, 12, false);
    else if (sh === 7) poly([[0, -6], [5.5, 4.5], [-5.5, 4.5]], false);
    else if (sh === 8) { var st = []; for (var i = 0; i < 10; i++) { var a = -Math.PI / 2 + i * Math.PI / 5, r = i % 2 ? 3 : 7; st.push([r * Math.cos(a), r * Math.sin(a)]); } poly(st, true); }
    else ngon(2.8, 8, true);
    g.restore();
  }

  // the outlines: a building is a closed line with a faint fill, a round or oval yard a dashed one, a plain yard a faint grey one
  function parts(g, scr, o, a) {
    var W = o.W, H = o.H;
    g.lineJoin = "round"; g.lineCap = "round";
    o.site.parts.forEach(function (p) {
      var pts = [], inside = false, k;
      for (k = 0; k < p[1].length; k++) { var q = scr(p[1][k][0], p[1][k][1]); pts.push(q); if (q && q[0] > -20 && q[0] < W + 20 && q[1] > -20 && q[1] < H + 20) inside = true; }
      if (!inside) return;
      g.beginPath(); var pen = false;
      for (k = 0; k < pts.length; k++) { if (!pts[k]) { pen = false; continue; } if (pen) g.lineTo(pts[k][0], pts[k][1]); else g.moveTo(pts[k][0], pts[k][1]); pen = true; }
      var whole = pts.every(function (q) { return !!q; });
      if (whole) g.closePath();
      if (p[0] === 0) { if (whole) { g.fillStyle = "rgba(255,184,77,.10)"; g.globalAlpha = a; g.fill(); } g.strokeStyle = "#ffb84d"; g.lineWidth = 1.5; g.setLineDash([]); g.globalAlpha = .85 * a; }
      else if (p[0] === 1) { g.strokeStyle = "#ffb84d"; g.lineWidth = 1.2; g.setLineDash([6, 5]); g.globalAlpha = .45 * a; }
      else { g.strokeStyle = PUDDLE; g.lineWidth = 1.2; g.setLineDash([]); g.globalAlpha = .5 * a; }
      g.stroke(); g.setLineDash([]);
    });
    g.globalAlpha = 1;
  }

  function small(g, scr, o, a) {
    var W = o.W, H = o.H, s = unit(o, a);
    g.globalAlpha = a; g.lineWidth = 1.2; g.strokeStyle = PUDDLE;
    o.site.puddles.forEach(function (p) { var q = scr(p[0], p[1]); if (!q || q[0] < -6 || q[0] > W + 6 || q[1] < -6 || q[1] > H + 6) return; g.beginPath(); g.arc(q[0], q[1], 2.6 * s, 0, PI2); g.stroke(); });
    g.fillStyle = OBELISK;
    o.site.obelisks.forEach(function (p) { var q = scr(p[0], p[1]); if (!q || q[0] < -6 || q[0] > W + 6 || q[1] < -6 || q[1] > H + 6) return; g.beginPath(); g.moveTo(q[0], q[1] - 2.8 * s); g.lineTo(q[0] + 2.4 * s, q[1] + 2 * s); g.lineTo(q[0] - 2.4 * s, q[1] + 2 * s); g.closePath(); g.fill(); });
    g.globalAlpha = 1;
  }

  function things(g, scr, o, a) {
    var W = o.W, H = o.H, s = unit(o, a);
    o.site.items.forEach(function (it, i) {
      var q = scr(it[1], it[2]); if (!q || q[0] < -10 || q[0] > W + 10 || q[1] < -10 || q[1] > H + 10) return;
      var hot = o.hover && o.hover.i === i;
      if (hot) { g.strokeStyle = "#ffffff"; g.lineWidth = 2; g.globalAlpha = .9; g.beginPath(); g.arc(q[0], q[1], 11 * s, 0, PI2); g.stroke(); g.globalAlpha = 1; }
      glyph(g, it[0], q[0], q[1], hot ? s * 1.25 : s, a);
    });
  }

  // the parked ship: where it stands, the nose turned by where it points (dim, nose north, while that is not known)
  function ship(g, scr, o) {
    var sh = o.ship; if (!sh || typeof sh[0] !== "number" || typeof sh[1] !== "number") return;
    var q0 = scr(sh[0], sh[1]); if (!q0) return;
    var known = typeof sh[2] === "number", q1 = scr.apply(null, o.dest(o.R, sh[0], sh[1], known ? sh[2] : 0, 10)); if (!q1) return;
    var ang = Math.atan2(q1[0] - q0[0], -(q1[1] - q0[1])), px = Math.max(1 / Math.max(o.mpx, 1e-6), 14 / 26), sn = Math.sin(ang), cs = Math.cos(ang);
    var map = function (p) { return [q0[0] + (p[0] * cs + p[1] * sn) * px, q0[1] + (p[0] * sn - p[1] * cs) * px]; };
    var hull = function (pts, col, a, fill) { g.beginPath(); pts.forEach(function (p, i) { var m = map(p); if (i) g.lineTo(m[0], m[1]); else g.moveTo(m[0], m[1]); }); g.closePath(); g.globalAlpha = a; if (fill) { g.fillStyle = col; g.fill(); } g.strokeStyle = "rgba(0,0,0,.65)"; g.lineWidth = 1.5; g.lineJoin = "round"; g.stroke(); };
    hull(HULL, known ? SHIP_COL : "#8f6a2e", 1, true);
    hull(CANOPY, "#bfe9ff", known ? .9 : .5, true);
    g.globalAlpha = 1;
    if (o.me) { var d = o.distance(o.R, o.me[0], o.me[1], sh[0], sh[1]); o.pill(o.tr("wm.site.ship") + "  " + o.fmtM(d), q0[0] + 14 + 13 * px, q0[1] - 12, SHIP_COL, "l"); }
  }

  // the legend: the kinds that are on the map (a corner, a row each, the colour and the shape the dot has)
  function legend(g, o, lv) {
    if (o.H < 380 || o.W < 560 || lv.ai < 0.5 || !o.site.items.length) return;   // a phone-wide card would be half legend
    var seen = {}, rows = [];
    o.site.items.forEach(function (it) { if (!seen[it[0]]) { seen[it[0]] = 1; rows.push(it[0]); } });
    rows.sort(function (a, b) { return a - b; });
    var rh = 18, w = 168, h = rows.length * rh + 12 + (lv.ao > 0.5 ? rh : 0), x = o.W - w - 12, y = o.H - h - 12;
    g.save(); g.globalAlpha = .82; g.fillStyle = "rgba(8,10,22,.78)"; g.strokeStyle = "rgba(255,184,77,.35)"; g.lineWidth = 1;
    g.beginPath(); g.rect(x, y, w, h); g.fill(); g.stroke(); g.globalAlpha = 1;
    o.font(11, 600); g.textAlign = "left"; g.textBaseline = "middle";
    rows.forEach(function (k, i) { var cy = y + 6 + rh / 2 + i * rh; glyph(g, k, x + 14, cy, 0.85, 1); g.fillStyle = o.COL.text; g.fillText(String(o.tr("wm.site.t." + o.site.kinds[k])), x + 30, cy); });
    if (lv.ao > 0.5) { var cy2 = y + 6 + rh / 2 + rows.length * rh; g.fillStyle = OBELISK; g.beginPath(); g.moveTo(x + 14, cy2 - 4); g.lineTo(x + 18, cy2 + 3); g.lineTo(x + 10, cy2 + 3); g.closePath(); g.fill(); g.fillStyle = o.COL.text; g.fillText(String(o.tr("wm.site.obelisk")), x + 30, cy2); }
    g.restore();
  }

  // ---------------------------------------------------------------------------------------------------------------------------------------
  // THE 3D MAP (the page's 3D tab, `cam` = { f } is given): the same site as solids. scr(lat, lon, h) -> [x, y, depth] puts a point h metres above the
  // ground on the screen. EVERY HEIGHT AND SIZE BELOW IS A DRAWING CONVENTION (a building 8 m, a tower 8 m, a casket 1 m ...), NOT A MEASUREMENT: the
  // site data holds places on the ground only. The shapes are small, so each one is drawn in a flat frame at its place: the screen steps for a metre
  // east, a metre north and a metre up (taken from scr), and a point is base + e * east + n * north + h * up.
  var BUILD_H = 8;                                           // a building's drawn height in metres
  var LX = -0.45, LY = 0.6, LZ = 0.66, LL = Math.sqrt(LX * LX + LY * LY + LZ * LZ);   // towards the light: north west and up
  // the drawn height of each kind (site.rs KINDS order), a size floor in pixels and the footprint radius for the shadow
  var HT = [8, 4.2, 1, 2.3, 4.6, 1.5, 1.8, 6, 0.3, 2.6, 1.6, 1.35], FR = [1.6, 1.3, 1.0, 0.9, 0.6, 1.0, 0.9, 1.5, 0, 0.5, 0.7, 0.4];

  function rgb(hex) { var n = parseInt(hex.slice(1), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; }
  function lit(c, k) { return "rgb(" + Math.min(255, Math.round(c[0] * k)) + "," + Math.min(255, Math.round(c[1] * k)) + "," + Math.min(255, Math.round(c[2] * k)) + ")"; }
  function ngon(n, r) { var p = [], i; for (i = 0; i < n; i++) p.push([r * Math.cos(i * PI2 / n), r * Math.sin(i * PI2 / n)]); return p; }   // counter-clockwise from above
  function rect(w, d) { return [[w, -d], [w, d], [-w, d], [-w, -d]]; }
  function area(q) { var s = 0, i, j; for (i = 0; i < q.length; i++) { j = (i + 1) % q.length; s += q[i][0] * q[j][1] - q[j][0] * q[i][1]; } return s / 2; }
  // a face looks at us when its corners go counter-clockwise from outside, which on a screen with y down is a NEGATIVE area
  function facing(q) { return area(q) < 0; }
  function poly2(g, q) { g.beginPath(); q.forEach(function (p, i) { if (i) g.lineTo(p[0], p[1]); else g.moveTo(p[0], p[1]); }); g.closePath(); }
  function brightness(nx, ny, nz) { var l = Math.sqrt(nx * nx + ny * ny + nz * nz) || 1; return 0.4 + 0.6 * Math.max(0, (nx * LX + ny * LY + nz * LZ) / (l * LL)); }

  // the flat frame at a place: the screen position of its foot and the pixel steps of a metre east, north and up
  function frame(scr, R, la, lo) {
    var E = 6, b = scr(la, lo, 0); if (!b) return null;
    var c = Math.max(0.05, Math.cos(la * RAD)), kk = E / (R * RAD), pe = scr(la, lo + kk / c, 0), pn = scr(la + kk, lo, 0), pu = scr(la, lo, E);
    if (!pe || !pn || !pu) return null;
    var F = { b: b, ex: [(pe[0] - b[0]) / E, (pe[1] - b[1]) / E], ey: [(pn[0] - b[0]) / E, (pn[1] - b[1]) / E], eu: [(pu[0] - b[0]) / E, (pu[1] - b[1]) / E] };
    F.s = (Math.hypot(F.ex[0], F.ex[1]) + Math.hypot(F.ey[0], F.ey[1]) + Math.hypot(F.eu[0], F.eu[1])) / 3;   // pixels a metre is here
    return F;
  }
  function at(F, e, n, h) { return [F.b[0] + e * F.ex[0] + n * F.ey[0] + h * F.eu[0], F.b[1] + e * F.ex[1] + n * F.ey[1] + h * F.eu[1]]; }

  // a solid: the base polygon (counter-clockwise, metres) from height h0 at scale t0 up to height h1 at scale t1 (t1 0: a point, a pyramid). k: size factor.
  // opt.wire: the edges only. The faces that look away are not drawn (the solids are convex), the walls are lit by where they face.
  function solid(g, F, poly, h0, t0, h1, t1, col, a, k, opt) {
    var n = poly.length, i, j, c = rgb(col), A3 = [], B3 = [], A = [], B = [];
    for (i = 0; i < n; i++) {
      A3.push([poly[i][0] * t0 * k, poly[i][1] * t0 * k, h0 * k]); B3.push([poly[i][0] * t1 * k, poly[i][1] * t1 * k, h1 * k]);
      A.push(at(F, A3[i][0], A3[i][1], A3[i][2])); B.push(at(F, B3[i][0], B3[i][1], B3[i][2]));
    }
    g.lineJoin = "round"; g.globalAlpha = a;
    if (opt && opt.wire) {
      g.strokeStyle = col; g.lineWidth = 1.4; g.beginPath();
      for (i = 0; i < n; i++) { j = (i + 1) % n; g.moveTo(A[i][0], A[i][1]); g.lineTo(A[j][0], A[j][1]); g.moveTo(A[i][0], A[i][1]); g.lineTo(B[i][0], B[i][1]); if (t1 > 0.001) { g.moveTo(B[i][0], B[i][1]); g.lineTo(B[j][0], B[j][1]); } }
      g.stroke(); g.globalAlpha = 1; return;
    }
    for (i = 0; i < n; i++) {
      j = (i + 1) % n; var q = [A[i], A[j], B[j], B[i]]; if (!facing(q)) continue;
      var q3 = [A3[i], A3[j], B3[j], B3[i]], nx = 0, ny = 0, nz = 0, m, p0, p1;
      for (m = 0; m < 4; m++) { p0 = q3[m]; p1 = q3[(m + 1) % 4]; nx += (p0[1] - p1[1]) * (p0[2] + p1[2]); ny += (p0[2] - p1[2]) * (p0[0] + p1[0]); nz += (p0[0] - p1[0]) * (p0[1] + p1[1]); }
      g.fillStyle = lit(c, brightness(nx, ny, nz) * (opt && opt.hot ? 1.3 : 1)); poly2(g, q); g.fill();
      g.strokeStyle = "rgba(255,255,255,.22)"; g.lineWidth = 0.8; g.stroke();
    }
    if (t1 > 0.001 && facing(B)) { g.fillStyle = lit(c, brightness(0, 0, 1) * (opt && opt.hot ? 1.3 : 1.08)); poly2(g, B); g.fill(); g.strokeStyle = "rgba(255,255,255,.35)"; g.lineWidth = 0.9; g.stroke(); }
    g.globalAlpha = 1;
  }

  function ground(g, F, poly, k, stroke, fill, w, off) {
    var e0 = off ? off[0] : 0, n0 = off ? off[1] : 0;
    poly2(g, poly.map(function (p) { return at(F, e0 + p[0] * k, n0 + p[1] * k, 0); }));
    if (fill) { g.fillStyle = fill; g.fill(); } if (stroke) { g.strokeStyle = stroke; g.lineWidth = w || 1.4; g.stroke(); }
  }
  function ball(g, F, r, h, col, a) {
    var c = at(F, 0, 0, h), pr = r * F.s, cc = rgb(col), gr = g.createRadialGradient(c[0] - pr * 0.35, c[1] - pr * 0.35, pr * 0.1, c[0], c[1], pr);
    gr.addColorStop(0, lit(cc, 1.45)); gr.addColorStop(1, lit(cc, 0.5));
    g.globalAlpha = a; g.fillStyle = gr; g.beginPath(); g.arc(c[0], c[1], Math.max(1, pr), 0, PI2); g.fill(); g.globalAlpha = 1;
  }
  function pole(g, F, h, col, a) { var b = at(F, 0, 0, 0), t = at(F, 0, 0, h); g.globalAlpha = a; g.strokeStyle = col; g.lineWidth = 1.3; g.beginPath(); g.moveTo(b[0], b[1]); g.lineTo(t[0], t[1]); g.stroke(); g.globalAlpha = 1; }

  // one thing (kind: site.rs KINDS) at its frame, k: size factor, hot: under the pointer
  function thing3(g, F, kind, k, a, hot) {
    var col = (ITEMS[kind] || ["#ffffff"])[0], op = { hot: hot }, c = function (poly, h0, t0, h1, t1, o2) { solid(g, F, poly, h0, t0, h1, t1, col, a, k, o2 || op); };
    if (FR[kind] > 0) { var so = Math.min(HT[kind] * 0.3, 2.4) * k; g.globalAlpha = a * 0.5; ground(g, F, ngon(12, FR[kind] * 1.1), k, null, "rgba(0,0,0,.45)", 0, [so * 0.7, -so * 0.7]); g.globalAlpha = 1; }
    if (hot) { g.globalAlpha = 0.95; ground(g, F, ngon(24, (FR[kind] + 1.6) * 1.0), k, "#ffffff", null, 2); g.globalAlpha = 1; }
    switch (kind) {
      case 0: c(rect(1.5, 1.5), 0, 1, 8, 0.3); break;
      case 1: c(rect(1.3, 1.3), 0.2, 0, 2.0, 1); c(rect(1.3, 1.3), 2.0, 1, 4.2, 0); break;
      case 2: c(rect(0.9, 0.55), 0, 1, 1.0, 1); break;
      case 3: c(rect(0.85, 0.2), 0, 1, 2.3, 1); break;
      case 4: c(ngon(8, 0.5), 0, 1, 4.6, 0.85); break;
      case 5: c(ngon(8, 0.9), 0, 1, 1.5, 0.75); break;
      case 6: ball(g, F, 0.9 * k, 0.9 * k, col, a); break;
      case 7: c(rect(1.5, 1.5), 0, 1, 6, 0.1, { wire: true }); break;
      case 8: g.globalAlpha = a; ground(g, F, ngon(20, 1.8), k, col, null, 2); g.globalAlpha = 1; break;
      case 9: g.globalAlpha = a; ground(g, F, ngon(16, 1.2), k, col, null, 1.6); g.globalAlpha = 1; pole(g, F, 1.8 * k, col, a); c(rect(0.4, 0.4), 1.8, 0, 2.2, 1); c(rect(0.4, 0.4), 2.2, 1, 2.6, 0); break;
      case 10: g.globalAlpha = a; ground(g, F, ngon(6, 1.3), k, col, null, 1.6); g.globalAlpha = 1; pole(g, F, 1.4 * k, col, a); c(ngon(6, 0.7), 1.4, 1, 1.6, 1); break;
      default: pole(g, F, 0.9 * k, col, a); ball(g, F, 0.35 * k, 1.0 * k, col, a);
    }
  }

  // a building: the outline stood up 8 m. Every corner needs a place on the screen, else it stays the flat outline (false)
  function building3(g, scr, o, pts, a) {
    var n = pts.length, i, j, G = [], T = [], P = [];
    if (n > 2 && pts[0][0] === pts[n - 1][0] && pts[0][1] === pts[n - 1][1]) n--;
    if (n < 3) return false;
    var la0 = pts[0][0], lo0 = pts[0][1], mx = o.R * RAD, c0 = Math.max(0.05, Math.cos(la0 * RAD));
    for (i = 0; i < n; i++) {
      var gq = scr(pts[i][0], pts[i][1], 0), tq = scr(pts[i][0], pts[i][1], BUILD_H); if (!gq || !tq) return false;
      G.push(gq); T.push(tq); P.push([(pts[i][1] - lo0) * c0 * mx, (pts[i][0] - la0) * mx]);
    }
    if (area(P) < 0) { G.reverse(); T.reverse(); P.reverse(); }             // counter-clockwise on the ground
    var sx = BUILD_H * 0.9, sy = -BUILD_H * 0.9, sh = [];                    // the shadow lies the other way from the light
    for (i = 0; i < n; i++) { var sq = scr(la0 + (P[i][1] + sy) / mx, lo0 + (P[i][0] + sx) / (mx * c0), 0); if (!sq) { sh = null; break; } sh.push(sq); }
    g.lineJoin = "round"; g.globalAlpha = 0.3 * a; if (sh) { g.fillStyle = "#000"; poly2(g, sh); g.fill(); }
    var walls = [];
    for (i = 0; i < n; i++) {
      j = (i + 1) % n; var q = [G[i], G[j], T[j], T[i]]; if (!facing(q)) continue;
      var dx = P[j][0] - P[i][0], dy = P[j][1] - P[i][1], l = Math.hypot(dx, dy) || 1;
      walls.push({ q: q, z: (G[i][2] + G[j][2]) / 2, k: brightness(dy / l, -dx / l, 0) });
    }
    walls.sort(function (u, v) { return v.z - u.z; });
    var c = rgb("#ffb84d");
    walls.forEach(function (w) { g.globalAlpha = 0.82 * a; g.fillStyle = lit(c, w.k * 0.95); poly2(g, w.q); g.fill(); g.globalAlpha = 0.5 * a; g.strokeStyle = "#ffe2ad"; g.lineWidth = 0.8; g.stroke(); });
    if (facing(T)) { g.globalAlpha = 0.2 * a; g.fillStyle = "#ffb84d"; poly2(g, T); g.fill(); }
    g.globalAlpha = 0.95 * a; g.strokeStyle = "#ffd68a"; g.lineWidth = 1.5; poly2(g, T); g.stroke();
    g.globalAlpha = 1; return true;
  }

  // everything on the ground and standing on it, the far ones first
  function under3(g, scr, o, lv) {
    var W = o.W, H = o.H, R = o.R, list = [];
    if (lv.ab > 0.01) {
      parts(g, scr, o, lv.ab);                                                 // the flat outlines and yards stay: they are the foot of every wall
      o.site.parts.forEach(function (p) {
        if (p[0] !== 0 || !p[1].length) return;
        var zmax = -1, ins = false;
        p[1].forEach(function (c) { var q = scr(c[0], c[1], 0); if (q) { if (q[2] > zmax) zmax = q[2]; if (q[0] > -30 && q[0] < W + 30 && q[1] > -30 && q[1] < H + 30) ins = true; } });
        if (ins) list.push({ z: zmax, f: function () { building3(g, scr, o, p[1], lv.ab); } });
      });
    }
    if (lv.ao > 0.01) {
      g.globalAlpha = lv.ao; g.strokeStyle = PUDDLE; g.lineWidth = 1.2;
      o.site.puddles.forEach(function (p) { var F = frame(scr, R, p[0], p[1]); if (!F || F.b[0] < -10 || F.b[0] > W + 10 || F.b[1] < -10 || F.b[1] > H + 10) return; ground(g, F, ngon(12, 0.9), Math.max(1, 3 / (F.s * 0.9)), PUDDLE, null, 1.2); });
      g.globalAlpha = 1;
      o.site.obelisks.forEach(function (p) {
        var F = frame(scr, R, p[0], p[1]); if (!F || F.b[0] < -10 || F.b[0] > W + 10 || F.b[1] < -10 || F.b[1] > H + 10) return;
        var k = Math.min(5, Math.max(1, 8 / (2.2 * F.s)));
        list.push({ z: F.b[2], f: function () { solid(g, F, rect(0.35, 0.35), 0, 1, 2.2, 0, OBELISK, lv.ao, k, null); } });
      });
    }
    if (lv.ai > 0.01) {
      o.site.items.forEach(function (it, i) {
        var F = frame(scr, R, it[1], it[2]); if (!F || F.b[0] < -30 || F.b[0] > W + 30 || F.b[1] < -60 || F.b[1] > H + 30) return;
        var k = Math.min(5, Math.max(1, 10 / (Math.max(HT[it[0]], 2.4) * F.s))), hot = !!(o.hover && o.hover.i === i);
        list.push({ z: F.b[2], f: function () { thing3(g, F, it[0], hot ? k * 1.2 : k, lv.ai, hot); } });
      });
    }
    list.sort(function (u, v) { return v.z - u.z; });
    list.forEach(function (e) { e.f(); });
  }

  // the parked ship: a low delta hull on three legs with a canopy, standing on the ground, its nose where it points (dim, nose north, while that is unknown)
  function ship3(g, scr, o) {
    var sh = o.ship; if (!sh || typeof sh[0] !== "number" || typeof sh[1] !== "number") return;
    var F = frame(scr, o.R, sh[0], sh[1]); if (!F) return;
    var known = typeof sh[2] === "number", hd = (known ? sh[2] : 0) * RAD, sn = Math.sin(hd), cs = Math.cos(hd);
    var k = Math.min(8, Math.max(1, 18 / (26 * F.s)));
    var turn = function (p) { return [p[0] * cs + p[1] * sn, -p[0] * sn + p[1] * cs]; };   // (right, forward) to (east, north)
    var hull = HULL.map(turn); if (area(hull) < 0) hull.reverse();
    var can = CANOPY.map(turn); if (area(can) < 0) can.reverse();
    var col = known ? SHIP_COL : "#8f6a2e", so = 3.2 * k;
    g.lineJoin = "round";
    g.globalAlpha = 0.45; poly2(g, hull.map(function (p) { return at(F, (p[0] + so * 0.7) * k, (p[1] - so * 0.7) * k, 0); })); g.fillStyle = "rgba(0,0,0,.6)"; g.fill(); g.globalAlpha = 1;
    [[0, 8], [-9, -7], [9, -7]].forEach(function (l) {     // the legs: a strut down to the ground and a foot
      var e = turn(l), b = at(F, e[0] * k, e[1] * k, 0), t = at(F, e[0] * k, e[1] * k, 1.4 * k);
      g.strokeStyle = "#2b2418"; g.lineWidth = Math.max(1.2, 0.35 * k * F.s); g.beginPath(); g.moveTo(b[0], b[1]); g.lineTo(t[0], t[1]); g.stroke();
      g.fillStyle = "#2b2418"; g.beginPath(); g.arc(b[0], b[1], Math.max(1.4, 0.8 * k * F.s), 0, PI2); g.fill();
    });
    solid(g, F, hull, 1.4, 1, 3.4, 1, col, 1, k, null);
    solid(g, F, can, 3.4, 1, 4.4, 0.7, "#bfe9ff", known ? 0.95 : 0.55, k, null);
    if (o.me) { var d = o.distance(o.R, o.me[0], o.me[1], sh[0], sh[1]), tp = at(F, 0, 0, 5 * k); o.pill(o.tr("wm.site.ship") + "  " + o.fmtM(d), tp[0] + 16, tp[1] - 8, SHIP_COL, "l"); }
  }

  // the name's place over a thing in 3D: above its top
  function top3(scr, la, lo, kind) { var b = scr(la, lo, 0), t = scr(la, lo, HT[kind] || 2); if (!b || !t) return b; var d = b[1] - t[1]; if (d < 12) return [t[0], b[1] - 12]; return t; }

  // phase "under": the ground (outlines, small things, things). phase "over": the ship, the hovered thing's name, the legend.
  // cam: given by the 3D map ({ f }): the same things as solids
  function draw(g, scr, o, phase, cam) {
    if (!o || !o.site) return;
    var lv = levels(o), three = !!(cam && cam.f);
    if (phase === "under") {
      if (three) {
        g.save();
        try { under3(g, scr, o, lv); g.restore(); return; }
        catch (x) { g.restore(); if (window.console) console.error("site solids", x); }   // (a failure here draws the flat picture instead)
      }
      if (lv.ab > 0.01) parts(g, scr, o, lv.ab);
      if (lv.ao > 0.01) small(g, scr, o, lv.ao);
      if (lv.ai > 0.01) things(g, scr, o, lv.ai);
    } else {
      var done = false;
      if (three) { g.save(); try { ship3(g, scr, o); done = true; } catch (x) { if (window.console) console.error("site ship", x); } g.restore(); }
      if (!done) ship(g, scr, o);
      if (o.hover && lv.ai > 0.01) {
        var q = three ? top3(scr, o.hover.lat, o.hover.lon, o.hover.kind) : scr(o.hover.lat, o.hover.lon);
        if (q) { var t = String(o.tr("wm.site.t." + o.site.kinds[o.hover.kind])).toUpperCase(); if (o.me) t += "  " + o.fmtM(o.distance(o.R, o.me[0], o.me[1], o.hover.lat, o.hover.lon)); o.pill(t, q[0] + 14, q[1] - 16, "#ffffff", "l"); }
      }
      legend(g, o, lv);
    }
  }

  // the thing under a pointer (within 11 px), when things are drawn: {i, kind, lat, lon}, or null
  // three: in the 3D map a thing is a line from its foot up to its top, so the whole body is to be pointed at
  function hit(scr, o, px, py, three) {
    if (!o || !o.site || levels(o).ai < 0.3) return null;
    var best = null, bd = 11 * 11;
    o.site.items.forEach(function (it, i) {
      var q = scr(it[1], it[2], 0); if (!q) return;
      var dx = q[0] - px, dy = q[1] - py, d = dx * dx + dy * dy;
      if (three) {
        var t = top3(scr, it[1], it[2], it[0]);
        if (t) { var vx = t[0] - q[0], vy = t[1] - q[1], l2 = vx * vx + vy * vy, u = l2 > 0 ? Math.max(0, Math.min(1, ((px - q[0]) * vx + (py - q[1]) * vy) / l2)) : 0, ex = q[0] + vx * u - px, ey = q[1] + vy * u - py; d = ex * ex + ey * ey; }
      }
      if (d < bd) { bd = d; best = { i: i, kind: it[0], lat: it[1], lon: it[2] }; }
    });
    return best;
  }

  // metres from `me` to the middle of the site and half its reach: how big the picture must be to hold most of it (Fit Places uses it)
  function reachFrom(o, distance, R, me) {
    if (!o || !o.centre || !me) return 0;
    var d = distance(R, me[0], me[1], o.centre[0], o.centre[1]);
    return d < 3000 ? Math.min(1500, d + o.reach * 0.5) : 0;
  }

  window.GVWpSite = { draw: draw, hit: hit, reachFrom: reachFrom, levels: levels };
})();
