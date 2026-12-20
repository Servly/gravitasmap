"use strict";
// WAYPOINTS' 3D map (app 0.9.85): the page map's other view. The same body, places, trail, guide and YOU as the flat map (wpmap.js), seen as a ball
// from a camera that circles the view's centre: zoomed in it is a tilted local map with a horizon, zoomed out it is the whole body as a globe.
// Plain canvas 2D with a perspective projection (no WebGL, no shaders, nothing is loaded: GRAVITAS has no terrain pictures, the ground is a smooth ball).
// The scale at the centre is the flat map's (metres a pixel), so switching between 2D and 3D keeps what you were looking at.
// wpmap.js owns all state and every touch; this file only turns it into a picture and answers "where on the ball is this pixel" and "which place is here".
// Drawn only when something changed, like the flat map. If this file is missing or throws, the flat map goes on alone (wpmap.js checks).
(function () {

  var RAD = Math.PI / 180, PI2 = Math.PI * 2, TANH = Math.tan(22.5 * RAD);
  var PITCH_MAX = 80 * RAD;
  var STEPS = [.0001, .0002, .0005, .001, .002, .005, .01, .02, .05, .1, .2, .5, 1, 2, 5, 10, 15, 30, 45, 90];

  function dot(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
  function cross(a, b) { return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]; }
  function comb(a, x, b, y) { return [a[0] * x + b[0] * y, a[1] * x + b[1] * y, a[2] * x + b[2] * y]; }
  function len(a) { return Math.hypot(a[0], a[1], a[2]); }
  function unit(a) { var l = len(a) || 1; return [a[0] / l, a[1] / l, a[2] / l]; }
  function clamp(x, lo, hi) { return Math.max(lo, Math.min(hi, x)); }
  function wrap180(a) { var r = ((a % 360) + 360) % 360; return r > 180 ? r - 360 : r; }

  function create(k) {
    // k.S(): the state of this moment { W, H, R, lat, lon (the centre), mpx (metres a pixel at the centre), yaw (rad: the bearing that is up on the screen),
    // pitch (rad, 0 = straight down), mode }. Everything else comes with the call.
    var cm = null;

    // ---- the camera ----
    function camera(S) {
      var la = S.lat * RAD, lo = S.lon * RAD, R = S.R;
      var u = [Math.cos(la) * Math.cos(lo), Math.cos(la) * Math.sin(lo), Math.sin(la)];
      var e = [-Math.sin(lo), Math.cos(lo), 0], n = [-Math.sin(la) * Math.cos(lo), -Math.sin(la) * Math.sin(lo), Math.cos(la)];
      var fh = comb(n, Math.cos(S.yaw), e, Math.sin(S.yaw));
      var f = (S.H / 2) / TANH, D = S.mpx * f, cp = Math.cos(S.pitch), sp = Math.sin(S.pitch);
      var C = [u[0] * (R + D * cp) - fh[0] * D * sp, u[1] * (R + D * cp) - fh[1] * D * sp, u[2] * (R + D * cp) - fh[2] * D * sp];
      var F = comb(u, -cp, fh, sp), U = comb(u, sp, fh, cp), Rt = cross(F, U);
      return { W: S.W, H: S.H, R: R, f: f, D: D, C: C, F: F, U: U, Rt: Rt, n: n, near: Math.max(D * 0.01, 0.05), dC: len(C), lat: S.lat, lon: S.lon, mpx: S.mpx };
    }
    function prepare() { cm = camera(k.S()); return cm; }
    function ground(la, lo, h) { var p = la * RAD, l = lo * RAD, r = cm.R + (h || 0), c = Math.cos(p); return [r * c * Math.cos(l), r * c * Math.sin(l), r * Math.sin(p)]; }
    // a point in the camera's own axes: x right, y up, z away
    function toCam(P) { var d = [P[0] - cm.C[0], P[1] - cm.C[1], P[2] - cm.C[2]]; return [dot(d, cm.Rt), dot(d, cm.U), dot(d, cm.F)]; }
    function toScr(q) { return [cm.W / 2 + q[0] * cm.f / q[2], cm.H / 2 - q[1] * cm.f / q[2], q[2]]; }
    // can the camera see the ground under this point (not round the back of the ball)?
    function seen(P) { return dot(P, cm.C) > len(P) * cm.R * (1 + 1e-9); }
    function proj(P) { var q = toCam(P); return q[2] > cm.near ? toScr(q) : null; }
    // the point of the ball under a pixel (hit false: the pixel looks past the ball, the point is the nearest one on its edge)
    function pick(c, px, py) {
      var d = unit(comb(comb(c.F, 1, c.Rt, (px - c.W / 2) / c.f), 1, c.U, -(py - c.H / 2) / c.f));
      var b = dot(c.C, d), cc = dot(c.C, c.C) - c.R * c.R, disc = b * b - cc, P, hit = disc >= 0, t;
      if (hit) { t = -b - Math.sqrt(disc); if (t <= 0) return null; P = [c.C[0] + d[0] * t, c.C[1] + d[1] * t, c.C[2] + d[2] * t]; }
      else { t = -b; if (t <= 0) return null; P = unit([c.C[0] + d[0] * t, c.C[1] + d[1] * t, c.C[2] + d[2] * t]); P = [P[0] * c.R, P[1] * c.R, P[2] * c.R]; }
      return { lat: Math.asin(clamp(P[2] / c.R, -1, 1)) / RAD, lon: Math.atan2(P[1], P[0]) / RAD, hit: hit };
    }

    // ---- what wpmap.js asks ----
    // (h: metres above the ground, optional; the answer has the depth in metres as its third number: the Guardian site's solids use both)
    function scr(la, lo, h) { if (!seen(ground(la, lo, 0))) return null; var p = proj(ground(la, lo, h || 0)); return p ? [p[0], p[1], p[2]] : null; }
    function geo(px, py) { var p = pick(cm, px, py); return p && p.hit ? [p.lat, p.lon] : null; }
    // a drag keeps the camera it began with: the ground under a pixel as that camera saw it
    function snap() { return camera(k.S()); }
    function groundAt(c, px, py) { var p = pick(c, px, py); return p && p.hit ? [p.lat, p.lon] : null; }
    function pinH(z) { return 22 * z / cm.f; }
    function hit(px, py, places) {
      var best = null, bd = 14 * 14;
      for (var i = 0; i < places.length; i++) {
        var P = ground(places[i].lat, places[i].lon, 0); if (!seen(P)) continue;
        var b = proj(P); if (!b) continue;
        var t = proj(comb(P, 1, unit(P), pinH(b[2]))) || b;
        var d = Math.min(Math.pow(t[0] - px, 2) + Math.pow(t[1] - py, 2), Math.pow(b[0] - px, 2) + Math.pow(b[1] - py, 2));
        if (d < bd) { bd = d; best = places[i]; }
      }
      return best;
    }

    // ---- drawing ----
    // a line of points of the ball: only the parts the camera sees, cut where they come behind it
    function strokeLine(g, pts, h) {
      var prev = null, prevSeen = false;
      for (var i = 0; i < pts.length; i++) {
        var P = ground(pts[i][0], pts[i][1], h || 0), ok = seen(P), q = toCam(P);
        if (prev && ok && prevSeen && (prev[2] > cm.near || q[2] > cm.near)) {
          var a = prev, b = q, t;
          if (a[2] <= cm.near) { t = (cm.near - a[2]) / (b[2] - a[2]); a = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, cm.near]; }
          else if (b[2] <= cm.near) { t = (cm.near - a[2]) / (b[2] - a[2]); b = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, cm.near]; }
          var pa = toScr(a), pb = toScr(b); g.moveTo(pa[0], pa[1]); g.lineTo(pb[0], pb[1]);
        }
        prev = q; prevSeen = ok;
      }
    }
    // the ball: the part the camera sees as one polygon (its far edge is the horizon)
    function limb(g) {
      var Ch = unit(cm.C), a = unit(cross(Ch, Math.abs(Ch[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0])), b = cross(Ch, a), k2 = cm.R * cm.R / (cm.dC * cm.dC);
      var rho = cm.R * Math.sqrt(Math.max(0, 1 - k2)), O = [cm.C[0] * k2, cm.C[1] * k2, cm.C[2] * k2], poly = [], N = 360, i, j;
      for (i = 0; i < N; i++) { var th = i / N * PI2; poly.push(toCam(comb(O, 1, comb(a, Math.cos(th), b, Math.sin(th)), rho))); }
      var out = [];   // cut at the near plane (Sutherland and Hodgman, one plane)
      for (j = 0; j < poly.length; j++) {
        var p0 = poly[j], p1 = poly[(j + 1) % poly.length], in0 = p0[2] > cm.near, in1 = p1[2] > cm.near;
        if (in0) out.push(p0);
        if (in0 !== in1) { var t = (cm.near - p0[2]) / (p1[2] - p0[2]); out.push([p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t, cm.near]); }
      }
      if (out.length < 3) return;
      var sp = out.map(toScr), top = 1e9, bot = -1e9;
      sp.forEach(function (p) { top = Math.min(top, p[1]); bot = Math.max(bot, p[1]); });
      top = clamp(top, -cm.H, cm.H * 2); bot = clamp(bot, -cm.H, cm.H * 2);
      var gr = g.createLinearGradient(0, top, 0, Math.max(top + 1, bot)); gr.addColorStop(0, "#1b2347"); gr.addColorStop(0.4, "#11182f"); gr.addColorStop(1, "#0b1022");
      g.beginPath(); sp.forEach(function (p, n) { if (n) g.lineTo(p[0], p[1]); else g.moveTo(p[0], p[1]); }); g.closePath();
      g.fillStyle = gr; g.fill();
      g.strokeStyle = "rgba(120,110,220,.10)"; g.lineWidth = 7; g.stroke();   // (a faint glow of air round the edge)
      g.strokeStyle = "rgba(150,135,225,.55)"; g.lineWidth = 1.5; g.stroke();
    }
    // the lines of latitude and longitude over what the camera sees; returns the step in degrees
    function graticule(g, mpx) {
      var la = [], lo = [], i, j, lon0 = cm.lon;
      for (i = 0; i <= 8; i++) for (j = 0; j <= 8; j++) { var p = pick(cm, cm.W * i / 8, cm.H * j / 8); if (p) { la.push(p.lat); lo.push(wrap180(p.lon - lon0)); } }
      if (!la.length) return null;
      var latMin = Math.min.apply(null, la), latMax = Math.max.apply(null, la), loMin = Math.min.apply(null, lo), loMax = Math.max.apply(null, lo);
      if (latMax > 80 || latMin < -80 || loMax - loMin > 250) { loMin = -180; loMax = 180; lon0 = 0; }
      var pad = (latMax - latMin) * 0.05; latMin = Math.max(-90, latMin - pad); latMax = Math.min(90, latMax + pad);
      var want = 64 * mpx / (cm.R * RAD), st = 90, si = STEPS.length - 1;
      for (i = 0; i < STEPS.length; i++) if (STEPS[i] >= want) { st = STEPS[i]; si = i; break; }
      while (si < STEPS.length - 1 && ((latMax - latMin) + (loMax - loMin)) / STEPS[si] > 90) si++;
      st = STEPS[si];
      var lats = [], lons = [], v, segs = 24;
      for (v = Math.ceil(latMin / st) * st; v <= latMax && lats.length < 120; v += st) if (Math.abs(v) < 89.99) lats.push(v);
      for (v = Math.ceil((loMin + lon0) / st) * st; v <= loMax + lon0 && lons.length < 120; v += st) lons.push(v);
      g.lineWidth = 1; g.strokeStyle = "rgba(150,130,210,.17)"; g.beginPath();
      lats.forEach(function (l) { var pts = []; for (var s = 0; s <= segs; s++) pts.push([l, loMin + lon0 + (loMax - loMin) * s / segs]); strokeLine(g, pts, 0); });
      lons.forEach(function (l) { var pts = []; for (var s = 0; s <= segs; s++) pts.push([latMin + (latMax - latMin) * s / segs, l]); strokeLine(g, pts, 0); });
      g.stroke();
      g.strokeStyle = "rgba(160,140,230,.36)"; g.beginPath();   // the equator and the meridian of 0 a little stronger
      var eq = [], mer = [], s2; for (s2 = 0; s2 <= 72; s2++) eq.push([0, -180 + 5 * s2]); for (s2 = 0; s2 <= 36; s2++) mer.push([-90 + 5 * s2, 0]);
      strokeLine(g, eq, 0); strokeLine(g, mer, 0); g.stroke();
      return st;
    }

    // the whole picture. o: { me:[lat,lon]|null, hd (deg), alt (m), trail:[[lat,lon]], places, guided, selId, hoverId, pend, grid, showTrail, ring, step (m), mode,
    //   COL, font(px,w), pill(text,x,y,col,align), noteOf(p), aimText(d,b), fmtM(m), tr(key,vars), nice(v), dest(R,lat,lon,brg,dist), gcPoint(la1,lo1,la2,lo2,f), distance(...), bearing(...) }
    function draw(g, o) {
      var COL = o.COL, W = cm.W, H = cm.H, me = o.me, gp = o.guided, i, j;
      limb(g);
      var st = o.grid ? graticule(g, cm.mpx) : null;
      if (o.layer) o.layer(g, scr, "under", { f: cm.f });   // (the Guardian site: wpsite.js, through the same projection; { f }: the camera's focal length in pixels, it tells the drawer this is 3D)
      if (o.showTrail && me && o.trail.length > 1) {
        var n = o.trail.length, bands = 5; g.lineCap = "round"; g.strokeStyle = COL.acc; g.lineWidth = 2.2;
        for (i = 0; i < bands; i++) { g.globalAlpha = 0.2 + 0.8 * (i + 1) / bands; g.beginPath(); strokeLine(g, o.trail.slice(Math.floor(n * i / bands), Math.min(n, Math.floor(n * (i + 1) / bands) + 1)), 0); g.stroke(); }
        g.globalAlpha = 1;
      }
      if (me && gp && gp.on) {
        var pts = []; for (i = 0; i <= 64; i++) { var pp = o.gcPoint(me[0], me[1], gp.lat, gp.lon, i / 64); if (pp) pts.push(pp); }
        g.setLineDash([7, 6]); g.strokeStyle = COL.cy; g.lineWidth = 2; g.beginPath(); strokeLine(g, pts, 0); g.stroke(); g.setLineDash([]);
      }
      // the places: pins of the same height on the screen, the far ones first
      var list = [], gid = gp ? gp.id : null;
      for (i = 0; i < o.places.length; i++) {
        var p = o.places[i], P = ground(p.lat, p.lon, 0); if (!seen(P)) continue;
        var b = proj(P); if (!b || b[0] < -40 || b[0] > W + 40 || b[1] < -80 || b[1] > H + 40) continue;
        list.push({ p: p, b: b, t: proj(comb(P, 1, unit(P), pinH(b[2]))) || b });
      }
      list.sort(function (x, y) { return y.b[2] - x.b[2]; });
      var r = W * H > 2e6 && list.length > 2000 ? 2 : (list.length > 800 ? 2.5 : 4);
      var pinOf = function (e, col, rr, a) {
        g.globalAlpha = a; g.strokeStyle = col; g.lineWidth = 1.5; g.beginPath(); g.moveTo(e.b[0], e.b[1]); g.lineTo(e.t[0], e.t[1]); g.stroke();
        g.fillStyle = col; g.beginPath(); g.arc(e.t[0], e.t[1], rr, 0, PI2); g.fill();
        g.globalAlpha = a * 0.5; g.beginPath(); g.arc(e.b[0], e.b[1], Math.max(1.5, rr * 0.6), 0, PI2); g.fill(); g.globalAlpha = 1;
      };
      var special = [];
      for (j = 0; j < list.length; j++) {
        var e = list[j];
        if (e.p.id === gid || e.p.id === o.selId || e.p.id === o.hoverId) { special.push(e); continue; }
        pinOf(e, e.p.on ? COL.cy : "rgba(140,130,170,.9)", r, e.p.on ? (list.length > 800 ? .75 : .95) : .7);
      }
      special.forEach(function (e) {
        var col = e.p.id === gid ? COL.cy : "#ffffff";
        pinOf(e, e.p.on ? COL.cy : "#8c82aa", r + 1.5, 1);
        g.strokeStyle = col; g.lineWidth = 2; g.beginPath(); g.arc(e.t[0], e.t[1], r + 5, 0, PI2); g.stroke();
      });
      special.forEach(function (e) {
        var txt = o.noteOf(e.p);
        if (me && e.p.id === gid) txt += "   " + o.aimText(o.distance(cm.R, me[0], me[1], e.p.lat, e.p.lon), o.bearing(me[0], me[1], e.p.lat, e.p.lon));
        if (e.t[0] < 0 || e.t[0] > W || e.t[1] < 0 || e.t[1] > H) return;
        o.pill(txt, e.t[0] + 12, e.t[1] - 14, e.p.id === gid ? COL.cy : COL.text, "l");
      });
      // the guided place out of the picture: an arrow at the edge towards it
      if (me && gp && gp.on) {
        var gt = null, gP = ground(gp.lat, gp.lon, 0), gb = seen(gP) ? proj(gP) : null;
        if (gb) gt = proj(comb(gP, 1, unit(gP), pinH(gb[2]))) || gb;
        if (!gt || gt[0] < 0 || gt[0] > W || gt[1] < 0 || gt[1] > H) {
          var mP = ground(me[0], me[1], 0), m0 = proj(mP) || [W / 2, H / 2], dx, dy;
          if (gb) { dx = gb[0] - m0[0]; dy = gb[1] - m0[1]; } else { var dv = [gP[0] - mP[0], gP[1] - mP[1], gP[2] - mP[2]]; dx = dot(dv, cm.Rt); dy = -dot(dv, cm.U); }
          var ln = Math.hypot(dx, dy) || 1; dx /= ln; dy /= ln;
          var tx = dx > 0 ? (W - 44 - m0[0]) / dx : dx < 0 ? (26 - m0[0]) / dx : 1e9, ty = dy > 0 ? (H - 56 - m0[1]) / dy : dy < 0 ? (52 - m0[1]) / dy : 1e9, tt = Math.max(0, Math.min(tx, ty)), ex = m0[0] + dx * tt, ey = m0[1] + dy * tt;
          g.save(); g.translate(ex, ey); g.rotate(Math.atan2(dx, -dy)); g.beginPath(); g.moveTo(0, -11); g.lineTo(9, 7); g.lineTo(-9, 7); g.closePath(); g.fillStyle = COL.cy; g.strokeStyle = "rgba(0,0,0,.6)"; g.lineWidth = 2; g.stroke(); g.fill(); g.restore();
          var txt2 = o.noteOf(gp) + "   " + o.aimText(o.distance(cm.R, me[0], me[1], gp.lat, gp.lon), o.bearing(me[0], me[1], gp.lat, gp.lon)); o.font(12);
          var w2 = g.measureText(txt2).width + 14; o.pill(txt2, ex - dx * (w2 / 2 + 20), ey - dy * 22, COL.cy, "c");
        }
      }
      if (o.layer) o.layer(g, scr, "over", { f: cm.f });   // (the name of the thing under the pointer, the legend)
      // YOU: a stem down to the ground when you are above it, the arrow at the top turned by where the nose points
      if (me) {
        var P0 = ground(me[0], me[1], 0), b0 = seen(P0) ? proj(P0) : null;
        if (b0) {
          if (o.ring && o.step > 0 && o.step / cm.mpx > 3) {
            var rp = []; for (i = 0; i <= 48; i++) rp.push(o.dest(cm.R, me[0], me[1], i * 7.5, o.step));
            g.strokeStyle = COL.acc; g.globalAlpha = .55; g.setLineDash([3, 4]); g.lineWidth = 1.5; g.beginPath(); strokeLine(g, rp, 0); g.stroke(); g.setLineDash([]); g.globalAlpha = 1;
          }
          var alt = o.alt > 3 ? o.alt : 0, up = unit(P0), hh = Math.min(alt, cm.D * 0.35), Pt = comb(P0, 1, up, hh), bt = proj(Pt) || b0;
          if (hh > 0) {
            g.strokeStyle = COL.acc; g.globalAlpha = .6; g.lineWidth = 1.5; if (alt > hh) g.setLineDash([4, 4]); g.beginPath(); g.moveTo(b0[0], b0[1]); g.lineTo(bt[0], bt[1]); g.stroke(); g.setLineDash([]);
            g.fillStyle = COL.acc; g.globalAlpha = .45; g.beginPath(); g.arc(b0[0], b0[1], 3, 0, PI2); g.fill(); g.globalAlpha = 1;
          }
          var la = me[0] * RAD, lo = me[1] * RAD, hd = (o.hd || 0) * RAD;
          var e0 = [-Math.sin(lo), Math.cos(lo), 0], n0 = [-Math.sin(la) * Math.cos(lo), -Math.sin(la) * Math.sin(lo), Math.cos(la)];
          var fw = comb(n0, Math.cos(hd), e0, Math.sin(hd)), rt = comb(e0, Math.cos(hd), n0, -Math.sin(hd)), m = bt[2] / cm.f * 1.25;
          var v = function (fo, ri) { return proj(comb(comb(Pt, 1, fw, fo * m), 1, rt, ri * m)); };
          var tri = [v(12, 0), v(-9, 8), v(-4.5, 0), v(-9, -8)];
          if (tri.every(Boolean)) {
            g.beginPath(); tri.forEach(function (q, n) { if (n) g.lineTo(q[0], q[1]); else g.moveTo(q[0], q[1]); }); g.closePath();
            g.fillStyle = COL.acc; g.strokeStyle = "rgba(0,0,0,.65)"; g.lineWidth = 2; g.lineJoin = "round"; g.stroke(); g.fill();
          }
          g.fillStyle = COL.acc; g.beginPath(); g.arc(bt[0], bt[1], 2.5, 0, PI2); g.fill();   // (a dot at the middle of the arrow: seen from the side the arrow is a sliver)
          if (alt > 0) o.pill(o.tr("wp.alt") + " " + o.fmtM(alt), bt[0] + 16, bt[1] + 18, COL.dim, "l");
        }
      }
      if (o.pend) {
        var pq = scr(o.pend.lat, o.pend.lon);
        if (pq) { g.strokeStyle = "#fff"; g.lineWidth = 2; g.setLineDash([4, 3]); g.beginPath(); g.arc(pq[0], pq[1], 10, 0, PI2); g.stroke(); g.setLineDash([]); g.fillStyle = "#fff"; g.beginPath(); g.arc(pq[0], pq[1], 3, 0, PI2); g.fill(); }
      }
      // the scale at the centre of the picture, and the way north goes
      var bar = o.nice(130 * cm.mpx), bw = bar / cm.mpx;
      g.strokeStyle = "rgba(233,221,255,.85)"; g.lineWidth = 2; g.beginPath(); g.moveTo(14, H - 16); g.lineTo(14 + bw, H - 16); g.moveTo(14, H - 22); g.lineTo(14, H - 10); g.moveTo(14 + bw, H - 22); g.lineTo(14 + bw, H - 10); g.stroke();
      o.font(12); g.fillStyle = COL.text; g.textAlign = "left"; g.textBaseline = "bottom";
      g.fillText(o.fmtM(bar) + (st ? "     " + o.tr("wm.grid.l", { s: o.mode === "local" ? o.fmtM(st * RAD * cm.R) : st + "°" }) : ""), 14, H - 26);
      var na = Math.atan2(dot(cm.n, cm.Rt), dot(cm.n, cm.U));
      g.save(); g.translate(W - 28, 30); g.rotate(na); g.fillStyle = "rgba(233,221,255,.9)"; g.beginPath(); g.moveTo(0, -14); g.lineTo(6, 4); g.lineTo(0, 0); g.lineTo(-6, 4); g.closePath(); g.fill(); g.restore();
      g.fillStyle = COL.text; g.textAlign = "center"; g.textBaseline = "middle"; o.font(11, 700); g.fillText("N", W - 28 + Math.sin(na) * 25, 30 - Math.cos(na) * 25); g.textAlign = "left";
    }

    return { prepare: prepare, scr: scr, geo: geo, snap: snap, groundAt: groundAt, hit: hit, draw: draw };
  }

  window.GVWpMap3D = { create: create, PITCH_MAX: PITCH_MAX };
})();
