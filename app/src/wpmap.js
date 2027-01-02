"use strict";
// WAYPOINTS' map (app 0.9.85): the page's "Map" tab. Your places on a map with YOU in it, from the same numbers the in-game compass and map use.
// Two views: Local (flat, top-down round YOU, in metres: the distance and the angle of a dot from YOU are exactly what the compass says) and Whole Body
// (latitude and longitude, for places far away). The position is what the game wrote (Rust reads Status.json, read only), the trail is the positions it
// wrote since you came to this body (kept in memory by Rust, `wp_trail`: readings only). The game writes the position only every 1 to 3 seconds, so between
// two readings the YOU dot moves on by Rust's estimate (Smooth Motion, waypoints/est.rs, switchable); the numbers beside it are always the game's own reading.
// Drawn only when something changed (a new position, a touch, a resize): no loop runs while nothing moves. Rust's side: waypoints/map.rs.
// A second view, 3D (wpmap3d.js: the same things on a ball seen from a camera), shares everything here: the body, the centre, the scale, the places, the trail.
(function () {

  var RAD = Math.PI / 180, FALLBACK_R = 1000000, PI2 = Math.PI * 2, PITCH0 = 52 * RAD;

  // ---- the maths: ports of waypoints/geo.rs ----
  function wrap180(a) { if (!isFinite(a)) return 0; var r = ((a % 360) + 360) % 360; return r > 180 ? r - 360 : r; }
  function distance(R, la1, lo1, la2, lo2) {
    var p1 = la1 * RAD, p2 = la2 * RAD, dp = p2 - p1, dl = (lo2 - lo1) * RAD;
    var a = Math.pow(Math.sin(dp / 2), 2) + Math.cos(p1) * Math.cos(p2) * Math.pow(Math.sin(dl / 2), 2);
    return 2 * R * Math.asin(Math.min(1, Math.sqrt(a)));
  }
  function bearing(la1, lo1, la2, lo2) {
    var p1 = la1 * RAD, p2 = la2 * RAD, dl = (lo2 - lo1) * RAD, y = Math.sin(dl) * Math.cos(p2), x = Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl);
    if (x === 0 && y === 0) return 0;
    var b = ((Math.atan2(y, x) / RAD) % 360 + 360) % 360; return b >= 360 ? 0 : b;
  }
  function dest(R, lat, lon, brg, dist) {
    var p1 = lat * RAD, l1 = lon * RAD, b = brg * RAD, d = dist / R;
    var s2 = Math.sin(p1) * Math.cos(d) + Math.cos(p1) * Math.sin(d) * Math.cos(b), p2 = Math.asin(Math.max(-1, Math.min(1, s2)));
    var l2 = l1 + Math.atan2(Math.sin(b) * Math.sin(d) * Math.cos(p1), Math.cos(d) - Math.sin(p1) * s2);
    return [p2 / RAD, wrap180(l2 / RAD)];
  }
  function vec(la, lo) { var p = la * RAD, l = lo * RAD; return [Math.cos(p) * Math.cos(l), Math.cos(p) * Math.sin(l), Math.sin(p)]; }
  function gcPoint(la1, lo1, la2, lo2, f) {
    var a = vec(la1, lo1), b = vec(la2, lo2), dot = Math.max(-1, Math.min(1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])), w = Math.acos(dot);
    if (w < 1e-12) return [la1, lo1];
    if (w > Math.PI - 1e-6) return null;
    var s = Math.sin(w), k1 = Math.sin((1 - f) * w) / s, k2 = Math.sin(f * w) / s;
    var x = k1 * a[0] + k2 * b[0], y = k1 * a[1] + k2 * b[1], z = k1 * a[2] + k2 * b[2];
    return [Math.atan2(z, Math.hypot(x, y)) / RAD, Math.atan2(y, x) / RAD];
  }
  function clampLat(l) { return Math.max(-89.9999, Math.min(89.9999, l)); }
  // Local: azimuthal equidistant round the centre c, a point is (x east, y down) in metres. Whole Body: latitude and longitude, px per degree.
  function lFwd(R, c, la, lo) { var r = distance(R, c.lat, c.lon, la, lo); if (r < 1e-9) return [0, 0, 0]; var b = bearing(c.lat, c.lon, la, lo) * RAD; return [r * Math.sin(b), -r * Math.cos(b), r]; }
  function lInv(R, c, x, y) { var r = Math.hypot(x, y); if (r > Math.PI * R * 0.999) return null; if (r === 0) return [c.lat, c.lon]; return dest(R, c.lat, c.lon, Math.atan2(x, -y) / RAD, r); }
  function bFwd(b, W, H, la, lo) { return [W / 2 + wrap180(lo - b.lon) * b.ppd, H / 2 - (la - b.lat) * b.ppd]; }
  function bInv(b, W, H, x, y) { var la = b.lat - (y - H / 2) / b.ppd; if (la > 90 || la < -90) return null; return [la, wrap180(b.lon + (x - W / 2) / b.ppd)]; }
  function nice(v) { var e = Math.pow(10, Math.floor(Math.log10(v))), m = v / e; return (m >= 5 ? 5 : m >= 2 ? 2 : 1) * e; }
  function same(a, b) { return String(a || "").trim().toLowerCase() === String(b || "").trim().toLowerCase() && String(a || "").trim() !== ""; }
  function hasPos(w) { return typeof w.lat === "number" && typeof w.lon === "number" && isFinite(w.lat) && isFinite(w.lon); }
  function fmtM(m) { if (!isFinite(m)) return "-"; if (m < 1000) return (m < 10 ? m.toFixed(1) : Math.round(m)) + " m"; var k = m / 1000; return (k < 10 ? k.toFixed(2) : k < 100 ? k.toFixed(1) : Math.round(k)) + " km"; }

  function mount(host, api) {
    var h = api.h, mk = h.mk, tr = api.tr, call = api.call;
    var L = {}, you = null, trail = [], tEpoch = -1, tSeq = 0;
    var key = "", lastLive = "", picked = false, wasOn = false, inside = false, heldRot = 0, cur = [], selId = null, hoverId = null, drag = null, bodiesSig = "", delAt = 0, fittedFor = "";
    var V = { mode: "local", follow: true, c: { lat: 0, lon: 0 }, mpp: 10, b: { lat: 0, lon: 0, ppd: 2 }, grid: true, trail: true, ring: true, dim: 2, yaw: 0, pitch: PITCH0, pitchLocal: PITCH0 };   // (the whole body is looked at from straight above, the tilt is the local view's)
    // (the radius of each body seen with a position: a moment without one must not change the scale of the map; touched: the player has moved the view, it is never fitted by itself again)
    var radii = {}, touched = false, fittedPos = false, M3 = null;
    var edgePts = [], edgeSig = "", tool = null, edit = null, strip = null;   // (the edge being driven as Rust has it; the Add and outline tool, the place editor and the edge strip: wptool.js, wpplace.js, wpedge.js)
    var carry = null;   // (wpdrag.js: a circle that is being moved)
    var sites = {}, hoverSite = null;   // (the Guardian site of each body, asked for once: Rust `wp_site`, null = none; the thing under the pointer)
    var el = {}, W = 0, H = 0, DPR = 1, g = null, cv = null, queued = false, timer = 0, visible = false, busy = false, lastSig = "";
    var COL = { acc: "#ff6ad5", cy: "#6ae8ff", text: "#e9ddff", dim: "#9d8cc0" };

    function readColours() { var s = getComputedStyle(document.documentElement), f = function (k, d) { return (s.getPropertyValue(k) || "").trim() || d; }; COL.acc = f("--accent", COL.acc); COL.cy = f("--cyan", COL.cy); COL.text = f("--text", COL.text); COL.dim = f("--dim", COL.dim); }
    function btn(text, tipKey, cls, fn) { var b = mk("button", "btn " + (cls || ""), text); b.type = "button"; h.tip(b, tipKey); b.onclick = fn; return b; }
    function tab(text, tipKey, fn) { var b = mk("button", "tab", text); b.type = "button"; b.setAttribute("role", "tab"); h.tip(b, tipKey); b.onclick = fn; return b; }
    function sw(label, tipKey, on, fn) {
      var w = mk("label", "wm-sw"), b = mk("button", "sw"); b.type = "button"; b.setAttribute("role", "switch"); b.setAttribute("aria-checked", on ? "true" : "false"); b.setAttribute("aria-label", label); h.tip(b, tipKey);
      b.onclick = function () { var v = b.getAttribute("aria-checked") !== "true"; b.setAttribute("aria-checked", v ? "true" : "false"); fn(v); };
      w.appendChild(b); w.appendChild(mk("span", null, label)); w.title = b.title; return w;
    }

    // ---- what the map shows ----
    function onThis() { return !!(you && same(you.body, key)); }
    function R() { return onThis() && you.R > 0 ? you.R : (radii[key] || FALLBACK_R); }
    function pos() { return onThis() ? [you.lat, you.lon] : null; }
    function north() { return L.orient !== "heading"; }
    function rotLive() { return V.mode === "local" && !north() && onThis() ? -you.hd * RAD : 0; }
    // the map holds still while the pointer is on it, so a dot can be clicked while you are moving
    function holding() { return inside; }
    function ROT() { return holding() ? heldRot : rotLive(); }
    function step() { return typeof L.step === "number" && L.step > 0 ? L.step : 0; }
    function arrivedAt() { return Math.max(step(), 10); }
    function placeById(id) { for (var i = 0; i < cur.length; i++) if (cur[i].id === id) return cur[i]; return null; }
    function guided() { return L.guide != null ? placeById(L.guide) : null; }

    function setYou() {
      you = (typeof L.lat === "number" && typeof L.lon === "number" && L.body) ? { lat: L.lat, lon: L.lon, hd: typeof L.heading === "number" ? L.heading : 0, R: L.radius > 0 ? L.radius : FALLBACK_R, body: L.body, rw: Array.isArray(L.raw) && L.raw.length >= 2 ? L.raw : null } : null;
      if (you && L.radius > 0) radii[String(L.body).trim().toLowerCase()] = L.radius;
    }
    function bodies() {
      var seen = {}, list = [];
      var add = function (n) { var k = String(n || "").trim().toLowerCase(); if (k && !seen[k]) { seen[k] = 1; list.push([k, String(n).trim()]); } };
      if (L.body) add(L.body);
      api.data().forEach(function (w) { if (hasPos(w)) add(w.body); });
      return list;
    }
    function syncBodies() {
      var list = bodies(), sig = list.map(function (b) { return b[0]; }).join("|");
      if (sig !== bodiesSig) {
        bodiesSig = sig; el.body.textContent = "";
        list.forEach(function (b) { var o = mk("option", null, b[1]); o.value = b[0]; el.body.appendChild(o); });
      }
      // the body shown: the one you are on (it changes with you), until the player picks another one
      var liveKey = String(L.body || "").trim().toLowerCase();
      if (liveKey && liveKey !== lastLive) { lastLive = liveKey; picked = false; }   // (a moment without a position is not another body)
      var want = key;
      if (liveKey && !picked) want = liveKey;
      if (!want || !list.some(function (b) { return b[0] === want; })) want = list.length ? list[0][0] : "";
      if (want !== key) setBody(want);
      el.body.value = key;
    }
    function setBody(k) { key = k; selId = null; hoverId = null; if (tool) tool.stop(); if (carry) carry.left(); fittedFor = ""; rebuildCur(); }
    function rebuildCur() { cur = api.data().filter(function (w) { return same(w.body, key) && hasPos(w); });
      // (a body you are not at: a place on it may have kept its size, so the metres of this map are its own)
      if (key && !radii[key]) for (var i = 0; i < cur.length; i++) if (cur[i].body_r_m > 0) { radii[key] = cur[i].body_r_m; break; }
      var tp = tool && tool.place(); if (tp && !cur.some(function (w) { return w.id === tp.id; })) tool.stop();   // (its place was deleted while the outline was clicked)
    }
    function sizeKnown() { return onThis() && L.radius > 0 || radii[key] > 0; }

    // ---- rings, shapes, the edge being driven and the points being clicked (wpring.js, in 2D and in 3D) ----
    function ringDraw(gg, sf, over) {
      if (!window.GVWpRing) return;
      try {
        var flat = !is3() && V.mode === "local", c = V.mode === "local" ? V.c : V.b, me = pos(), E = L.edge && same(L.edge.body, key) && edgePts.length ? L.edge : null, pts = tool && tool.pts();
        if (over && !E && !(pts && pts.length)) return;
        var so = { scr: sf, W: W, H: H, wrapPx: !is3() && V.mode === "body" ? 180 * V.b.ppd : 0, mpx: mpxNow(), R: R(), known: sizeKnown(), places: cur, selId: selId, need: need };
        if (!over && window.GVWpScan) window.GVWpScan.draw(gg, so);
        window.GVWpRing.draw(gg, { scr: sf, W: W, H: H, wrapPx: !is3() && V.mode === "body" ? 180 * V.b.ppd : 0, mpx: mpxNow(), R: R(), known: sizeKnown(), COL: COL, c: [c.lat, c.lon], view: flat ? Math.hypot(W, H) / 2 * V.mpp : 0,
          places: over ? [] : cur, selId: selId, guideId: L.guide, edge: over && E ? { pts: edgePts, live: me && !E.paused && !E.away ? me : null } : null, points: over ? pts : null });
      } catch (x) { if (window.console) console.error("ring layer", x); }
    }
    function layer3(gg, sf, phase, cam) { siteDraw(gg, sf, phase, cam); ringDraw(gg, sf, phase === "over"); }

    // ---- the Guardian site and the parked ship (wpsite.js draws them, in 2D and in 3D) ----
    function siteNow() { return key && sites[key] ? sites[key] : null; }
    // Near a Guardian site (wpsite.js reachFrom: within 3000 m of its middle) a view that nobody has touched zooms by itself, gently, like the in-game map:
    // it goes where a fit would put it, only for a change of 1.5 times or more, in after 1 s and out after 6 s, glides critically damped and never faster than 2 octaves a second.
    // Any touch of the view (drag, wheel, buttons, Follow Me) stops it until Fit Places. Away from a site this does nothing at all.
    var auto = { goal: 0, mpp: 0, since: 0, dir: 0, v: 0, last: 0, raf: 0 };
    function siteNear() { var s = siteNow(), me = pos(); return !!(s && me && window.GVWpSite && window.GVWpSite.reachFrom(s, distance, R(), me) > 0); }
    function autoWant() {   // metres a pixel would have after a fit now (the fit is tried on a copy of the view and put back)
      if (W < 60 || H < 60) return 0;
      var sv = { mode: V.mode, mpp: V.mpp, c: V.c, b: V.b, follow: V.follow }, w;
      fitView(); w = V.mode === "local" ? V.mpp : 0;
      V.mode = sv.mode; V.mpp = sv.mpp; V.c = sv.c; V.b = sv.b; V.follow = sv.follow;
      return w;
    }
    function autoStep() {
      if (touched || V.mode !== "local" || !V.follow || !onThis() || !siteNear()) { auto.goal = 0; auto.since = 0; auto.dir = 0; return; }
      if (!auto.goal || V.mpp !== auto.mpp) { auto.goal = V.mpp; auto.mpp = V.mpp; auto.v = 0; }   // (someone else moved the view: start from there)
      var w = autoWant(); if (!w) return;
      var r = w / auto.goal, dir = r < 1 / 1.5 ? -1 : r > 1.5 ? 1 : 0, now = performance.now();
      if (!dir) { auto.dir = 0; auto.since = 0; }
      else if (dir !== auto.dir) { auto.dir = dir; auto.since = now; }
      else if (now - auto.since >= (dir < 0 ? 1000 : 6000)) { auto.goal = w; auto.dir = 0; auto.since = 0; }
      if (auto.goal !== V.mpp && !auto.raf) { auto.last = 0; auto.raf = requestAnimationFrame(autoGlide); }
    }
    function autoGlide(ts) {
      auto.raf = 0;
      if (touched || V.mode !== "local" || !auto.goal || V.mpp !== auto.mpp) { auto.v = 0; return; }
      var dt = auto.last ? Math.min(0.05, (ts - auto.last) / 1000) : 0, lm = Math.log2(V.mpp), d = Math.log2(auto.goal) - lm, wn = 6;
      auto.last = ts;
      auto.v += (wn * wn * d - 2 * wn * auto.v) * dt; auto.v = Math.max(-2, Math.min(2, auto.v));
      if (Math.abs(d) < 0.003 && Math.abs(auto.v) < 0.02) { V.mpp = auto.goal; auto.mpp = V.mpp; auto.v = 0; need(); return; }
      V.mpp = Math.pow(2, lm + auto.v * dt); auto.mpp = V.mpp; need();
      auto.raf = requestAnimationFrame(autoGlide);
    }
    function siteArgs() {
      return { site: siteNow(), ship: Array.isArray(L.ship) && same(L.ship[3], key) ? L.ship : null, me: pos(), mpx: mpxNow(), W: W, H: H, R: R(), COL: COL, hover: hoverSite,
        font: font, pill: pill, tr: tr, fmtM: fmtM, dest: dest, distance: distance };
    }
    function siteDraw(gg, sf, phase, cam) { if (window.GVWpSite) { try { var a = siteArgs(); if (a.site || a.ship) { if (!a.site) a.site = { parts: [], items: [], obelisks: [], puddles: [], kinds: [] }; window.GVWpSite.draw(gg, sf, a, phase, cam); } } catch (x) { if (window.console) console.error("site layer", x); } } }
    function ensureSite() {
      var k = key; if (!k || k in sites) return;
      sites[k] = null;
      call("wp_site", { body: k }).then(function (r) {
        sites[k] = r && r.items ? r : null;
        if (sites[k] && k === key) { if (!touched && onThis()) { size(); fit(); syncUi(); } need(); }
      }).catch(function () { sites[k] = null; });
    }

    // ---- 3D (wpmap3d.js): the same view, seen from a camera ----
    function is3() { return V.dim === 3 && !!M3; }
    function mpxNow() { return V.mode === "local" ? V.mpp : (R() * RAD) / V.b.ppd; }
    function state3() { var c = V.mode === "local" ? V.c : V.b; return { W: W, H: H, R: R(), lat: c.lat, lon: c.lon, mpx: mpxNow(), yaw: (V.mode === "local" ? -ROT() : 0) + V.yaw, pitch: V.pitch, mode: V.mode }; }
    try { if (window.GVWpMap3D) M3 = window.GVWpMap3D.create({ S: state3 }); } catch (x) { M3 = null; }
    function args3() {
      var me = pos();
      return { me: me, hd: you ? you.hd : 0, alt: you && typeof L.alt === "number" ? L.alt : 0, trail: trail, places: cur, guided: guided(), selId: selId, hoverId: hoverId,
        grid: V.grid, showTrail: V.trail, ring: V.ring, step: step(), mode: V.mode, COL: COL, font: font, pill: pill, noteOf: noteOf, aimText: aimText, fmtM: fmtM, tr: tr, nice: nice,
        layer: layer3,
        dest: dest, gcPoint: gcPoint, distance: function (Rr, a, b, c, d) { return distance(Rr, a, b, c, d); }, bearing: bearing };
    }
    function shift3(dlat, dlon) {
      if (V.mode === "local") V.c = { lat: clampLat(V.c.lat + dlat), lon: wrap180(V.c.lon + dlon) };
      else { V.b.lat = Math.max(-90, Math.min(90, V.b.lat + dlat)); V.b.lon = wrap180(V.b.lon + dlon); }
    }
    function setDim(n) {
      if (n === 3 && !M3) return;
      if (n === 3 && V.dim !== 3 && V.mode === "body" && V.pitch > 0) { V.pitchLocal = V.pitch; V.pitch = 0; }
      V.dim = n; if (n === 3) { M3.prepare(); } syncUi(); need();
    }

    // ---- the view ----
    function scr(la, lo) {
      if (is3()) return M3.scr(la, lo);
      if (V.mode === "body") return bFwd(V.b, W, H, la, lo);
      var f = lFwd(R(), V.c, la, lo); if (f[2] > Math.PI * R() * 0.98) return null;
      var a = ROT(), dx = f[0] / V.mpp, dy = f[1] / V.mpp, ca = Math.cos(a), sa = Math.sin(a);
      return [W / 2 + dx * ca - dy * sa, H / 2 + dx * sa + dy * ca];
    }
    function unrot(px, py) { var a = ROT(), x = px - W / 2, y = py - H / 2, ca = Math.cos(a), sa = Math.sin(a); return [x * ca + y * sa, -x * sa + y * ca]; }
    function geo(px, py) {
      if (is3()) { M3.prepare(); return M3.geo(px, py); }
      if (V.mode === "body") return bInv(V.b, W, H, px, py);
      var u = unrot(px, py); return lInv(R(), V.c, u[0] * V.mpp, u[1] * V.mpp);
    }
    function mppMax() { return Math.PI * R() * 0.5 / (Math.max(60, Math.min(W, H)) / 2); }
    function ppdMin() { return Math.min(W / 360, H / 180); }
    function clampView() {
      V.mpp = Math.max(0.1, Math.min(mppMax(), V.mpp)); V.b.ppd = Math.max(ppdMin() * 0.999, Math.min(3e7 / R() * 40, V.b.ppd)); V.b.lat = Math.max(-90, Math.min(90, V.b.lat)); V.b.lon = wrap180(V.b.lon);
      V.c.lat = clampLat(V.c.lat);
    }
    function followNow() { if (V.follow && onThis() && !holding()) { V.c = { lat: clampLat(you.lat), lon: you.lon }; V.b.lat = you.lat; V.b.lon = you.lon; } }
    function centroid(ps) { var x = 0, y = 0, z = 0; ps.forEach(function (p) { var v = vec(p.lat, p.lon); x += v[0]; y += v[1]; z += v[2]; }); return [Math.atan2(z, Math.hypot(x, y)) / RAD, Math.atan2(y, x) / RAD]; }
    function fit() { fitView(); touched = false; V.yaw = 0; V.pitchLocal = PITCH0; V.pitch = V.mode === "body" ? 0 : PITCH0; }   // (3D: the camera goes back too)
    function fitView() {
      var on = cur.filter(function (p) { return p.on; }), me = pos(), sr = siteNow() && me ? window.GVWpSite.reachFrom(siteNow(), distance, R(), me) : 0;
      if (!onThis() && V.mode === "local") V.mode = "body";
      if (!on.length) { if (me) { V.mode = "local"; V.mpp = sr ? Math.max(0.5, sr * 1.25 / (Math.min(W, H) / 2)) : 1; V.follow = true; } else { V.mode = "body"; V.b = { lat: 0, lon: 0, ppd: ppdMin() }; V.follow = false; } return; }
      var c = me || centroid(on), ds = on.map(function (p) { return distance(R(), c[0], c[1], p.lat, p.lon); }).sort(function (a, b) { return a - b; });
      var med = ds[Math.floor(ds.length / 2)], far = 0; ds.forEach(function (d) { if (d <= Math.max(3 * med, 200)) far = Math.max(far, d); });
      if (window.GVWpRing && sizeKnown() && !sr) on.forEach(function (p) { if (!p.ring_m && !p.shape) return; var d = distance(R(), c[0], c[1], p.lat, p.lon); if (d <= Math.max(3 * med, 200)) far = Math.max(far, d + window.GVWpRing.reachOf(R(), p)); });   // (their rings and shapes whole; not near a Guardian site: its own zoom goes where this fit goes, and a 5 km ring would keep it far out)
      far = Math.max(far, sr);   // (a Guardian site you are near: all of it in the picture)
      if (!onThis() || far > Math.PI * R() * 0.3) { V.mode = "body"; V.b = { lat: me ? me[0] : c[0], lon: me ? me[1] : c[1], ppd: ppdMin() }; if (far <= Math.PI * R() * 0.3 && !me) { V.b.ppd = Math.max(ppdMin(), Math.min(3e7 / R() * 40, 0.5 * Math.min(W, H) / Math.max(0.5, far / (R() * RAD) * 1.3))); } V.follow = false; }
      else { V.mode = "local"; V.mpp = Math.max(0.5, far * 1.25 / (Math.min(W, H) / 2)); V.c = { lat: clampLat(c[0]), lon: c[1] }; V.follow = true; }
    }

    // ---- drawing (only when something changed) ----
    // (GVC.onScreen: a page of the app that was left only fades out and keeps its boxes, offsetParent alone would go on asking Rust ten times a second)
    function shown() { return visible && GVC.onScreen(host) && document.visibilityState === "visible"; }
    function need() { if (queued || !shown()) return; queued = true; requestAnimationFrame(function () { queued = false; draw(); }); }
    function size() {
      var r = el.stage.getBoundingClientRect(); W = Math.max(1, Math.round(r.width)); H = Math.max(1, Math.round(r.height));
      DPR = Math.min(window.devicePixelRatio || 1, Math.max(1, Math.sqrt(9e6 / (W * H))));
      var w = Math.round(W * DPR), hh = Math.round(H * DPR); if (cv.width !== w || cv.height !== hh) { cv.width = w; cv.height = hh; }
    }
    function font(px, w) { g.font = (w || 600) + " " + px + 'px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif'; }
    function rr(x, y, w, hh, r) { g.beginPath(); g.moveTo(x + r, y); g.arcTo(x + w, y, x + w, y + hh, r); g.arcTo(x + w, y + hh, x, y + hh, r); g.arcTo(x, y + hh, x, y, r); g.arcTo(x, y, x + w, y, r); g.closePath(); }
    function pill(text, x, y, col, align) {
      font(12); var w = g.measureText(text).width + 14, hh = 20, px = align === "c" ? x - w / 2 : x; px = Math.max(4, Math.min(W - w - 4, px)); var py = Math.max(4, Math.min(H - hh - 4, y - hh / 2));
      g.fillStyle = "rgba(7,10,20,.84)"; g.strokeStyle = "rgba(160,140,220,.35)"; g.lineWidth = 1; rr(px, py, w, hh, 9); g.fill(); g.stroke();
      g.fillStyle = col || COL.text; g.textBaseline = "middle"; g.textAlign = "left"; g.fillText(text, px + 7, py + hh / 2 + .5);
    }
    function drawGrid() {
      g.lineWidth = 1;
      if (V.mode === "local") {
        var s = nice(80 * V.mpp), a = ROT(), cs = [[0, 0], [W, 0], [0, H], [W, H]].map(function (q) { var u = unrot(q[0], q[1]); return [u[0] * V.mpp, u[1] * V.mpp]; });
        var x0 = Math.min(cs[0][0], cs[1][0], cs[2][0], cs[3][0]), x1 = Math.max(cs[0][0], cs[1][0], cs[2][0], cs[3][0]), y0 = Math.min(cs[0][1], cs[1][1], cs[2][1], cs[3][1]), y1 = Math.max(cs[0][1], cs[1][1], cs[2][1], cs[3][1]);
        var ca = Math.cos(a), sa = Math.sin(a), mp = function (x, y) { var dx = x / V.mpp, dy = y / V.mpp; return [W / 2 + dx * ca - dy * sa, H / 2 + dx * sa + dy * ca]; };
        g.strokeStyle = "rgba(150,130,210,.13)"; g.beginPath();
        for (var x = Math.ceil(x0 / s) * s; x <= x1; x += s) { var p = mp(x, y0), q = mp(x, y1); g.moveTo(p[0], p[1]); g.lineTo(q[0], q[1]); }
        for (var y = Math.ceil(y0 / s) * s; y <= y1; y += s) { var p2 = mp(x0, y), q2 = mp(x1, y); g.moveTo(p2[0], p2[1]); g.lineTo(q2[0], q2[1]); }
        g.stroke(); return s;
      }
      var st_ = [.0005, .001, .002, .005, .01, .02, .05, .1, .2, .5, 1, 2, 5, 10, 15, 30, 45], st = 90; for (var i = 0; i < st_.length; i++) if (st_[i] * V.b.ppd >= 64) { st = st_[i]; break; }
      var lo0 = V.b.lon - W / 2 / V.b.ppd, lo1 = V.b.lon + W / 2 / V.b.ppd, la0 = Math.max(-90, V.b.lat - H / 2 / V.b.ppd), la1 = Math.min(90, V.b.lat + H / 2 / V.b.ppd);
      var top = H / 2 - (90 - V.b.lat) * V.b.ppd, bot = H / 2 - (-90 - V.b.lat) * V.b.ppd;
      g.fillStyle = "rgba(0,0,0,.35)"; if (top > 0) g.fillRect(0, 0, W, top); if (bot < H) g.fillRect(0, bot, W, H - bot);
      g.strokeStyle = "rgba(150,130,210,.13)"; g.beginPath();
      for (var lo = Math.ceil(lo0 / st) * st; lo <= lo1; lo += st) { var xx = W / 2 + (lo - V.b.lon) * V.b.ppd; if (Math.abs(lo % 180) < 1e-9 || Math.abs(lo) < 1e-9) continue; g.moveTo(xx, Math.max(0, top)); g.lineTo(xx, Math.min(H, bot)); }
      for (var la = Math.ceil(la0 / st) * st; la <= la1; la += st) { var yy = H / 2 - (la - V.b.lat) * V.b.ppd; if (Math.abs(la) < 1e-9) continue; g.moveTo(0, yy); g.lineTo(W, yy); }
      g.stroke();
      g.strokeStyle = "rgba(160,140,230,.34)"; g.beginPath();
      var ey = H / 2 + V.b.lat * V.b.ppd; g.moveTo(0, ey); g.lineTo(W, ey);
      [0, 180, -180, 360, -360].forEach(function (Lg) { var xx = W / 2 + (Lg - V.b.lon) * V.b.ppd; if (xx > -2 && xx < W + 2) { g.moveTo(xx, Math.max(0, top)); g.lineTo(xx, Math.min(H, bot)); } });
      g.stroke(); return st;
    }
    function polyline(pts, col, lw, alphaFn) {
      var prev = null;
      for (var i = 0; i < pts.length; i++) {
        var q = scr(pts[i][0], pts[i][1]);
        if (!q || (prev && V.mode === "body" && Math.abs(q[0] - prev[0]) > W / 2)) { prev = q; continue; }
        if (prev) { g.strokeStyle = col; g.globalAlpha = alphaFn ? alphaFn(i / pts.length) : 1; g.lineWidth = lw; g.beginPath(); g.moveTo(prev[0], prev[1]); g.lineTo(q[0], q[1]); g.stroke(); }
        prev = q;
      }
      g.globalAlpha = 1;
    }
    function arrow(x, y, ang, col) {
      var s = 1.25; g.save(); g.translate(x, y); g.rotate(ang); g.beginPath(); g.moveTo(0, -12 * s); g.lineTo(8 * s, 9 * s); g.lineTo(0, 4.5 * s); g.lineTo(-8 * s, 9 * s); g.closePath();
      g.fillStyle = col; g.strokeStyle = "rgba(0,0,0,.65)"; g.lineWidth = 2; g.lineJoin = "round"; g.stroke(); g.fill(); g.restore();
    }
    // (d is along the ground: arrival goes by it, what is read out is the straight way from the height, as the compass shows it)
    function altNow() { return onThis() && L.fly && typeof L.alt === "number" ? L.alt : 0; }
    function far(d) { return window.GVWpStraight ? window.GVWpStraight(R(), d, altNow()) : d; }
    function aimText(d, b) { return d <= arrivedAt() && !(altNow() > Math.max(arrivedAt(), 50)) ? tr("wm.arrived") : tr("wm.dist.line", { d: fmtM(far(d)), b: Math.round(b) }); }
    function noteOf(p) { return p.note && p.note.trim() ? p.note.trim() : tr("wp.nonote"); }
    function edgePointer(me, gp) {
      var a0 = scr(me[0], me[1]), b0 = scr(gp.lat, gp.lon); if (!a0) return;
      if (b0 && b0[0] >= 0 && b0[0] <= W && b0[1] >= 0 && b0[1] <= H) return;
      var br = bearing(me[0], me[1], gp.lat, gp.lon), dx, dy;
      if (b0) { dx = b0[0] - a0[0]; dy = b0[1] - a0[1]; }
      else { var b = br * RAD, ux = Math.sin(b), uy = -Math.cos(b), ca = Math.cos(ROT()), sa = Math.sin(ROT()); dx = ux * ca - uy * sa; dy = ux * sa + uy * ca; }
      var len = Math.hypot(dx, dy) || 1; dx /= len; dy /= len;
      var tx = dx > 0 ? (W - 44 - a0[0]) / dx : dx < 0 ? (26 - a0[0]) / dx : 1e9, ty = dy > 0 ? (H - 56 - a0[1]) / dy : dy < 0 ? (52 - a0[1]) / dy : 1e9, t = Math.max(0, Math.min(tx, ty)), ex = a0[0] + dx * t, ey = a0[1] + dy * t;
      g.save(); g.translate(ex, ey); g.rotate(Math.atan2(dx, -dy)); g.beginPath(); g.moveTo(0, -11); g.lineTo(9, 7); g.lineTo(-9, 7); g.closePath(); g.fillStyle = COL.cy; g.strokeStyle = "rgba(0,0,0,.6)"; g.lineWidth = 2; g.stroke(); g.fill(); g.restore();
      var txt = noteOf(gp) + "   " + aimText(distance(R(), me[0], me[1], gp.lat, gp.lon), br); font(12); var w = g.measureText(txt).width + 14;
      pill(txt, ex - dx * (w / 2 + 20), ey - dy * 22, COL.cy, "c");
    }
    function draw() {
      size(); if (W < 4 || H < 4) return; clampView(); followNow();
      g.setTransform(DPR, 0, 0, DPR, 0, 0); g.clearRect(0, 0, W, H);
      var bg = g.createRadialGradient(W / 2, H / 2, 10, W / 2, H / 2, Math.max(W, H) * .7); bg.addColorStop(0, "#0d1226"); bg.addColorStop(1, "#05070f"); g.fillStyle = bg; g.fillRect(0, 0, W, H);
      if (is3()) {
        try { M3.prepare(); M3.draw(g, args3()); return; }
        catch (x) { if (window.console) console.error("3D map", x); V.dim = 2; syncUi(); g.setTransform(DPR, 0, 0, DPR, 0, 0); g.clearRect(0, 0, W, H); g.fillStyle = bg; g.fillRect(0, 0, W, H); }   // (it fails: the flat map goes on)
      }
      var gridStep = V.grid ? drawGrid() : null, me = pos(), gp = guided(), col = COL.acc;
      siteDraw(g, scr, "under"); ringDraw(g, scr, false);
      if (V.trail && me && trail.length > 1) {
        polyline(trail, col, 2, function (f) { return .15 + .85 * f; });
        g.fillStyle = col; var lastq = null;
        for (var i = 0; i < trail.length; i++) { var q = scr(trail[i][0], trail[i][1]); if (!q) continue; if (lastq && Math.hypot(q[0] - lastq[0], q[1] - lastq[1]) < 7) continue; lastq = q; g.globalAlpha = .25 + .75 * (i / trail.length); g.beginPath(); g.arc(q[0], q[1], 2.2, 0, PI2); g.fill(); }
        g.globalAlpha = 1;
      }
      if (me && gp && gp.on) {
        var pts = []; for (var k = 0; k <= 64; k++) { var pp = gcPoint(me[0], me[1], gp.lat, gp.lon, k / 64); if (pp) pts.push(pp); }
        g.setLineDash([7, 6]); polyline(pts, COL.cy, 2, null); g.setLineDash([]);
      }
      var r = W * H > 2e6 && cur.length > 2000 ? 2 : (cur.length > 800 ? 2.5 : 4);
      for (var j = 0; j < cur.length; j++) {
        var p = cur[j], q2 = scr(p.lat, p.lon); if (!q2 || q2[0] < -10 || q2[0] > W + 10 || q2[1] < -10 || q2[1] > H + 10) continue;
        if (gp && p.id === gp.id || p.id === selId || p.id === hoverId) continue;
        g.fillStyle = p.on ? COL.cy : "rgba(140,130,170,.6)"; g.globalAlpha = p.on ? (cur.length > 800 ? .75 : .95) : .7; g.beginPath(); g.arc(q2[0], q2[1], r, 0, PI2); g.fill();
      }
      g.globalAlpha = 1;
      var gid = gp ? gp.id : null;
      [selId, hoverId, gid].forEach(function (id, n) {
        if (id == null || (n === 1 && id === selId) || (n === 2 && (id === selId || id === hoverId))) return;
        var p3 = placeById(id); if (!p3) return; var q3 = scr(p3.lat, p3.lon); if (!q3) return;
        g.strokeStyle = id === gid ? COL.cy : "#ffffff"; g.lineWidth = 2; g.beginPath(); g.arc(q3[0], q3[1], r + 5, 0, PI2); g.stroke();
        g.fillStyle = p3.on ? COL.cy : "#8c82aa"; g.beginPath(); g.arc(q3[0], q3[1], r + 1.5, 0, PI2); g.fill();
      });
      [gid, selId, hoverId].forEach(function (id, n) {
        if (id == null || (n > 0 && ((n === 1 && id === gid) || (n === 2 && (id === gid || id === selId))))) return;
        var p4 = placeById(id); if (!p4) return; var q4 = scr(p4.lat, p4.lon); if (!q4) return;
        if (id === gid && me && (q4[0] < 0 || q4[0] > W || q4[1] < 0 || q4[1] > H)) return;
        var txt = noteOf(p4);
        if (me && id === gid) txt += "   " + aimText(distance(R(), me[0], me[1], p4.lat, p4.lon), bearing(me[0], me[1], p4.lat, p4.lon));
        pill(txt, q4[0] + 12, q4[1] - 14, id === gid ? COL.cy : COL.text, "l");
      });
      if (me && gp && gp.on) edgePointer(me, gp);
      siteDraw(g, scr, "over"); ringDraw(g, scr, true);
      if (me) {
        var q5 = scr(me[0], me[1]);
        if (q5) {
          if (V.ring && V.mode === "local" && step() / V.mpp > 3) { g.strokeStyle = col; g.globalAlpha = .55; g.setLineDash([3, 4]); g.lineWidth = 1.5; g.beginPath(); g.arc(q5[0], q5[1], step() / V.mpp, 0, PI2); g.stroke(); g.setLineDash([]); g.globalAlpha = 1; }
          arrow(q5[0], q5[1], you.hd * RAD + ROT(), col);
        }
      }
      var mpx = V.mode === "local" ? V.mpp : (R() * RAD) / V.b.ppd, bar = nice(130 * mpx), bw = bar / mpx;
      g.strokeStyle = "rgba(233,221,255,.85)"; g.lineWidth = 2; g.beginPath(); g.moveTo(14, H - 16); g.lineTo(14 + bw, H - 16); g.moveTo(14, H - 22); g.lineTo(14, H - 10); g.moveTo(14 + bw, H - 22); g.lineTo(14 + bw, H - 10); g.stroke();
      font(12); g.fillStyle = COL.text; g.textAlign = "left"; g.textBaseline = "bottom";
      g.fillText(fmtM(bar) + (gridStep ? "     " + tr("wm.grid.l", { s: V.mode === "local" ? fmtM(gridStep) : gridStep + "°" }) : ""), 14, H - 26);
      var na = V.mode === "local" ? ROT() : 0; g.save(); g.translate(W - 28, 30); g.rotate(na); g.fillStyle = "rgba(233,221,255,.9)"; g.beginPath(); g.moveTo(0, -14); g.lineTo(6, 4); g.lineTo(0, 0); g.lineTo(-6, 4); g.closePath(); g.fill(); g.restore();
      g.fillStyle = COL.text; g.textAlign = "center"; g.textBaseline = "middle"; font(11, 700); g.fillText("N", W - 28 + Math.sin(na) * 25, 30 - Math.cos(na) * 25); g.textAlign = "left";
    }

    // ---- the side ----
    function side() {
      var on = onThis(), live = !!you;
      el.ban.hidden = live; el.ban.textContent = tr("wm.wait");
      el.you.textContent = "";
      var l = mk("div", "wm-l" + (live ? " on" : "")); l.appendChild(mk("span", "dot" + (live ? " on" : ""))); l.appendChild(mk("span", null, tr(live ? "wp.live.on" : "wp.live.off"))); el.you.appendChild(l);
      el.you.appendChild(mk("div", "wm-w", live ? you.body : tr("wp.where.none")));
      if (live) {
        var n = mk("div", "wm-n");
        [["wp.lat", (you.rw ? you.rw[0] : you.lat).toFixed(6)], ["wp.lon", (you.rw ? you.rw[1] : you.lon).toFixed(6)], ["wp.heading", Math.round(you.rw && typeof you.rw[2] === "number" ? you.rw[2] : you.hd) + "°"]].forEach(function (x) { var s = mk("span", null, tr(x[0]) + " "); s.appendChild(mk("b", null, x[1])); n.appendChild(s); });
        if (step()) n.appendChild(mk("span", null, tr("wm.step.line", { m: fmtM(step()) })));
        el.you.appendChild(n);
        if (L.smooth && you.rw) el.you.appendChild(mk("div", "wm-n", tr("wm.smooth.line")));
      }
      el.tabLocal.disabled = !on; el.tabLocal.style.opacity = on ? "" : ".45";
      el.note.hidden = on || !live; el.note.textContent = tr("wm.remote");
      var p = selId != null ? placeById(selId) : null;
      if (!p) selId = null;
      el.place.hidden = !p;
      if (p) {
        if (el.placeFor !== p.id) { el.placeFor = p.id; el.pNote.value = p.note || ""; }
        if (edit) edit.show(p);
        el.pLL.textContent = p.lat.toFixed(6) + ", " + p.lon.toFixed(6);
        var me = pos(), t = "";
        if (me) t = aimText(distance(R(), me[0], me[1], p.lat, p.lon), bearing(me[0], me[1], p.lat, p.lon));
        el.pAim.textContent = t;
        var isG = L.guide === p.id;
        el.pGuide.textContent = tr(isG ? "wm.unguide" : "wm.guide"); h.tip(el.pGuide, isG ? "tip.wm.unguide" : "tip.wm.guide");
        el.pGuide.disabled = !me || !p.on; el.pGuide.style.opacity = el.pGuide.disabled ? ".45" : "";
        el.pDel.textContent = tr(delAt && Date.now() - delAt < 3000 ? L.edge && L.edge.id === p.id ? "we.del" : "wm.del2" : "wm.del");
      } else el.placeFor = null;
      el.stack.hidden = !!p;
    }
    function syncUi() {
      el.addBtn.setAttribute("aria-pressed", tool && tool.on() === "add" ? "true" : "false"); el.addBtn.disabled = !key;
      el.tabLocal.classList.toggle("on", V.mode === "local"); el.tabBody.classList.toggle("on", V.mode === "body");
      el.oN.classList.toggle("on", north()); el.oH.classList.toggle("on", !north());
      el.follow.setAttribute("aria-checked", V.follow ? "true" : "false");
      el.oN.disabled = el.oH.disabled = false;
      el.d2.classList.toggle("on", !is3()); el.d3.classList.toggle("on", is3()); el.hint.hidden = !is3();
      el.trailBtn.setAttribute("aria-checked", V.trail ? "true" : "false");
    }

    // ---- reading Rust: fast while the tab shows ----
    function fetchTrail() {
      var t = L.trail; if (!t) return Promise.resolve();
      if (t[0] === tEpoch && t[1] === tSeq) return Promise.resolve();
      return call("wp_trail", { since: t[0] === tEpoch ? tSeq : 0, epoch: tEpoch < 0 ? 0 : tEpoch }).then(function (r) {
        if (!r) return;
        trail = r.reset ? r.pts : trail.concat(r.pts); if (trail.length > 700) trail = trail.slice(trail.length - 700);
        tEpoch = r.epoch; tSeq = r.seq;
      });
    }
    // the line of the edge being driven: asked for only when it has grown
    function fetchEdge() {
      var e = L.edge, s = e ? e.id + "|" + e.n : ""; if (s === edgeSig) return Promise.resolve();
      if (!e) { edgeSig = ""; edgePts = []; return Promise.resolve(); }
      return call("wp_edge", { step: "line", id: null }).then(function (r) { edgeSig = r ? r.id + "|" + r.n : ""; edgePts = r && r.pts ? r.pts : []; });
    }
    function poll() {
      tool.check();
      if (!shown()) return;
      try { autoStep(); } catch (x) { if (window.console) console.error("auto zoom", x); }
      if (busy) return;
      busy = true;
      call("wp_live").then(function (r) {
        L = r || {}; setYou();
        if (typeof L.trail_on === "boolean") V.trail = L.trail_on;   // (the Trail switch is Rust's setting: the in-game map follows it too)
        var sig = [L.rev, L.lat, L.lon, L.heading, L.body, L.guide, L.step, L.orient, L.alt, L.fly, L.trail_on, L.trail && L.trail.join(","), L.ship && L.ship.join(","), L.mode, L.edge && [L.edge.id, L.edge.n, L.edge.paused, L.edge.away].join(",")].join("|");
        if (sig === lastSig) return null;
        lastSig = sig;
        var more = L.rev !== api.rev() ? api.reload() : null;
        return Promise.resolve(more).then(fetchTrail).then(fetchEdge).then(function () { if (strip) strip.update(L.edge, L.mode === false); syncBodies(); rebuildCur(); ensureSite(); wasOn = onThis(); if (fittedFor !== key) { fittedFor = key; fittedPos = onThis(); size(); fit(); } else if (onThis() && !fittedPos && !touched) { fittedPos = true; size(); fit(); } if (!el.typing()) side(); syncUi(); need(); });
      }).then(function () { busy = false; }, function () { busy = false; });
    }
    function start() { if (!timer) timer = setInterval(poll, 100); }
    function stop() { clearInterval(timer); timer = 0; if (tool) tool.stop(); if (carry) carry.left(); }

    // ---- touch ----
    function hitTest(px, py) {
      if (is3()) { M3.prepare(); return M3.hit(px, py, cur); }
      var best = null, bd = 14 * 14; for (var i = 0; i < cur.length; i++) { var q = scr(cur[i].lat, cur[i].lon); if (!q) continue; var dx = q[0] - px, dy = q[1] - py, d = dx * dx + dy * dy; if (d < bd) { bd = d; best = cur[i]; } } return best;
    }
    function mouse(e) { var r = cv.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; }
    function zoom3(m, f) {
      M3.prepare(); var before = !V.follow ? M3.geo(m[0], m[1]) : null;
      if (V.mode === "local") { var nm = Math.max(0.1, Math.min(mppMax(), V.mpp / f)); if (nm === V.mpp) return; V.mpp = nm; }
      else { var np = Math.max(ppdMin(), Math.min(3e7 / R() * 40, V.b.ppd * f)); if (np === V.b.ppd) return; V.b.ppd = np; }
      touched = true;
      if (before) { M3.prepare(); var after = M3.geo(m[0], m[1]); if (after) shift3(before[0] - after[0], wrap180(before[1] - after[1])); }   // (the place under the pointer stays under it)
      need();
    }
    function zoomAt(m, f) {
      if (is3()) { zoom3(m, f); return; }
      touched = true;
      if (V.mode === "local") {
        var nm = Math.max(0.1, Math.min(mppMax(), V.mpp / f)); if (nm === V.mpp) return;
        if (!V.follow) { var u = unrot(m[0], m[1]), mm = [u[0] * V.mpp, u[1] * V.mpp], c2 = lInv(R(), V.c, mm[0] - u[0] * nm, mm[1] - u[1] * nm); if (c2) V.c = { lat: clampLat(c2[0]), lon: c2[1] }; }
        V.mpp = nm;
      } else {
        var np = Math.max(ppdMin(), Math.min(3e7 / R() * 40, V.b.ppd * f)); if (np === V.b.ppd) return;
        if (!V.follow) { var gp = bInv(V.b, W, H, m[0], m[1]); if (gp) { V.b.lon = wrap180(gp[1] - (m[0] - W / 2) / np); V.b.lat = Math.max(-90, Math.min(90, gp[0] + (m[1] - H / 2) / np)); } }
        V.b.ppd = np;
      }
      need();
    }
    function readout(m) {
      var q = geo(m[0], m[1]); if (!q) { el.read.textContent = ""; return; }
      var t = q[0].toFixed(4) + ", " + q[1].toFixed(4), me = pos();
      if (me) t += "   " + tr("wm.dist.line", { d: fmtM(far(distance(R(), me[0], me[1], q[0], q[1]))), b: Math.round(bearing(me[0], me[1], q[0], q[1])) });
      el.read.textContent = t;
    }
    function setF(id, f, v) { return call("wp_update", { id: id, field: f, value: String(v) }); }
    // what the tool made of a click: "add" a new place there (one step in Rust: nothing or all of it), "pts" the outline of a place's area
    function toolClick(kind, q, p, pts) {
      if (kind === "add") {
        var bn = el.body.selectedOptions[0] ? el.body.selectedOptions[0].textContent : "";
        return call("wp_add_place", { place: { body: bn, lat: +q[0].toFixed(6), lon: +q[1].toFixed(6) } }).then(function (w) {
          return api.reload().then(function () { rebuildCur(); selId = w.id; delAt = 0; side(); need(); api.toast(tr("wm.t.added")); el.pNote.focus({ preventScroll: true }); });
        }).catch(function (e) { api.toast((window.GVSecond && GVSecond.said(e)) || tr("wp.t.badnum")); });
      }
      return call("wp_shape", { id: p.id, pts: pts }).then(function () { return api.reload(); }).then(function () { rebuildCur(); side(); need(); var w = placeById(p.id); api.toast(window.GVWpPlace.saved(w)); return true; })
        .catch(function (e) { api.toast(tr(/^(few|flat|big)$/.test(String(e)) ? "wm.e." + e : "we.e.place")); return false; });
    }
    function outline(p) { tool.start("pts", p); el.stage.scrollIntoView({ block: "nearest" }); }   // (a narrow window has the place's card under the map)
    function pick(p) { selId = p.id; delAt = 0; side(); need(); }
    function guide(p) {
      var isG = L.guide === p.id;
      return call("wp_set_guide", { id: isG ? null : p.id }).then(function () { L.guide = isG ? null : p.id; if (!isG) api.toast(tr("wm.t.guided", { note: noteOf(p) })); side(); need(); }).catch(function () { api.toast(tr("wp.t.notbody")); });
    }

    // ---- building ----
    function build() {
      readColours();
      var root = mk("div", "wm-wrap"); host.appendChild(root);
      var bar = mk("div", "wp-bar wm-bar"); root.appendChild(bar);
      el.body = mk("select", "sel"); h.tip(el.body, "tip.wm.body"); el.body.setAttribute("aria-label", tr("wm.body"));
      el.body.onchange = function () { picked = true; setBody(el.body.value); fittedFor = key; fittedPos = onThis(); size(); fit(); side(); syncUi(); need(); };
      bar.appendChild(el.body);
      var td = mk("div", "tabs"); td.setAttribute("role", "tablist"); if (M3) bar.appendChild(td);
      el.d2 = tab(tr("wm.dim2"), "tip.wm.dim2", function () { setDim(2); }); el.d3 = tab(tr("wm.dim3"), "tip.wm.dim3", function () { setDim(3); });
      td.appendChild(el.d2); td.appendChild(el.d3);
      var tv = mk("div", "tabs"); tv.setAttribute("role", "tablist"); bar.appendChild(tv);
      el.tabLocal = tab(tr("wm.v.local"), "tip.wm.v.local", function () { if (!onThis()) return; touched = true; if (is3() && V.mode === "body") V.pitch = V.pitchLocal; V.mode = "local"; V.mpp = Math.max(V.mpp, 0.5); syncUi(); need(); });
      el.tabBody = tab(tr("wm.v.body"), "tip.wm.v.body", function () { touched = true; if (is3() && V.mode === "local") { V.pitchLocal = V.pitch; V.pitch = 0; } V.mode = "body"; if (onThis()) { V.b.lat = you.lat; V.b.lon = you.lon; } V.b.ppd = Math.max(ppdMin(), V.b.ppd); syncUi(); need(); });
      tv.appendChild(el.tabLocal); tv.appendChild(el.tabBody);
      var to = mk("div", "tabs"); to.setAttribute("role", "tablist"); bar.appendChild(to);
      var orient = function (v) { touched = true; L.orient = v ? "heading" : "north"; call("wp_setting", { key: "orient", value: v ? 1 : 0 }).catch(function () {}); syncUi(); need(); };
      el.oN = tab(tr("wp.orient.north"), "tip.wm.o.north", function () { orient(false); }); el.oH = tab(tr("wp.orient.head"), "tip.wm.o.head", function () { orient(true); });
      to.appendChild(el.oN); to.appendChild(el.oH);
      bar.appendChild(btn("−", "tip.wm.zout", "sm wm-z", function () { zoomAt([W / 2, H / 2], 1 / 1.6); })); bar.appendChild(btn("+", "tip.wm.zin", "sm wm-z", function () { zoomAt([W / 2, H / 2], 1.6); }));
      el.follow = sw(tr("wm.follow"), "tip.wm.follow", true, function (v) { touched = true; V.follow = v; if (v) followNow(); need(); }); bar.appendChild(el.follow); el.follow = el.follow.querySelector(".sw");
      bar.appendChild(btn(tr("wm.fit"), "tip.wm.fit", "sm", function () { size(); fit(); syncUi(); need(); }));
      var bar2 = mk("div", "wp-bar wm-bar"); root.appendChild(bar2);
      el.addBtn = btn(tr("wm.add"), "tip.wm.add", "sm go map wm-add", function () { if (tool.on() === "add") tool.stop(); else tool.start("add"); }); bar2.appendChild(el.addBtn);
      bar2.appendChild(sw(tr("wm.grid"), "tip.wm.grid", true, function (v) { V.grid = v; need(); }));
      el.trailSw = sw(tr("wm.trail"), "tip.wm.trail", true, function (v) { V.trail = v; L.trail_on = v; call("wp_setting", { key: "trail", value: v ? 1 : 0 }).catch(function () {}); need(); });
      bar2.appendChild(el.trailSw); el.trailBtn = el.trailSw.querySelector(".sw");
      bar2.appendChild(sw(tr("wm.step"), "tip.wm.step", true, function (v) { V.ring = v; need(); }));
      bar2.appendChild(btn(tr("wm.clear.trail"), "tip.wm.clear.trail", "sm", function () { call("wp_trail_clear").then(function () { trail = []; tEpoch = -1; tSeq = 0; lastSig = ""; poll(); }).catch(function () {}); }));
      var main = mk("div", "wm-main"); root.appendChild(main);
      el.stage = mk("div", "wm-stage"); main.appendChild(el.stage);
      cv = mk("canvas"); cv.tabIndex = 0; cv.setAttribute("aria-label", tr("wm.canvas")); h.tip(cv, "tip.wm.canvas"); el.stage.appendChild(cv); g = cv.getContext("2d");
      el.ban = mk("div", "wm-ban"); el.stage.appendChild(el.ban);
      el.read = mk("div", "wm-read"); el.stage.appendChild(el.read);
      var top = mk("div", "wm-top"); el.stage.appendChild(top);
      tool = window.GVWpTool({ stage: el.stage, tr: tr, h: h, click: toolClick, out: function () { api.toast(tr("wm.out")); }, changed: function () { syncUi(); need(); } }); top.appendChild(tool.root);
      if (window.GVWpEdge) { strip = window.GVWpEdge({ toast: api.toast, nameOf: function (id) { var p = api.data().filter(function (w) { return w.id === id; })[0]; return p ? noteOf(p) : tr("wp.nonote"); }, changed: function () { lastSig = ""; poll(); } }); root.insertBefore(strip.root, main); }
      var sd = mk("div", "wm-side"); main.appendChild(sd);
      el.you = mk("div", "card wm-you"); sd.appendChild(el.you);
      el.note = mk("div", "wm-note"); sd.appendChild(el.note);
      el.stack = mk("div", "wm-stack", tr("wm.none")); sd.appendChild(el.stack);
      el.hint = mk("div", "wm-stack", tr("wm.3d.hint")); el.hint.hidden = true; sd.appendChild(el.hint);
      var pc = mk("div", "card wm-place"); pc.hidden = true; el.place = pc; sd.appendChild(pc);
      el.pNote = mk("input", "txt"); el.pNote.placeholder = tr("wp.ph.note"); el.pNote.setAttribute("aria-label", tr("wp.h.note")); h.tip(el.pNote, "tip.wp.r.note"); pc.appendChild(el.pNote);
      el.pNote.onchange = function () { var p = placeById(selId); if (p) setF(p.id, "note", el.pNote.value).then(function (r) { if (r) p.note = r.note; need(); }).catch(function () {}); };
      el.pNote.addEventListener("keydown", function (e) { if (e.key === "Enter") el.pNote.blur(); e.stopPropagation(); });
      el.pLL = mk("div", "wm-ll"); pc.appendChild(el.pLL); el.pAim = mk("div", "wm-aim"); pc.appendChild(el.pAim);
      var prow = mk("div", "row"); pc.appendChild(prow);
      el.pGuide = btn("", "tip.wm.guide", "sm go map", function () { var p = placeById(selId); if (p) guide(p); }); prow.appendChild(el.pGuide);
      prow.appendChild(btn(tr("wm.show"), "tip.wm.show", "sm", function () { var p = placeById(selId); if (!p) return; touched = true; V.follow = false; if (V.mode === "local" && onThis()) V.c = { lat: clampLat(p.lat), lon: p.lon }; else { V.mode = "body"; V.b.lat = p.lat; V.b.lon = p.lon; } syncUi(); need(); }));
      el.pDel = btn("", "tip.wm.del", "sm wm-del", function () {
        var p = placeById(selId); if (!p) return;
        if (!delAt || Date.now() - delAt > 3000) { delAt = Date.now(); side(); setTimeout(function () { if (delAt && Date.now() - delAt >= 3000) { delAt = 0; side(); } }, 3100); return; }
        delAt = 0; var drove = L.edge && L.edge.id === p.id; call("wp_delete", { id: p.id }).then(function () { api.toast(tr(drove ? "we.t.deleted" : "wp.t.deleted")); selId = null; return api.reload(); }).then(function () { rebuildCur(); side(); need(); }).catch(function () {});
      });
      prow.appendChild(el.pDel);
      // (the ring and the rest of what the place holds: a change is drawn at once, and a view nobody has touched is fitted to the new ring)
      if (window.GVWpPlace) {
        edit = window.GVWpPlace.make({ live: function () { return L; }, toast: api.toast, points: outline, saved: function (p, f) { if (f === "edge" || f === "scans") { lastSig = ""; poll(); return; } if (!touched && (f === "ring_m" || f === "shape")) { size(); fit(); syncUi(); } need(); } });
        pc.appendChild(edit.root);
      }
      el.typing = function () { return document.activeElement === el.pNote || !!(edit && edit.typing()); };
      // a circle is taken with the right button (wpdrag.js, feedback 32): this file is asked first at every press
      if (window.GVWpDrag) {
        carry = window.GVWpDrag({ stage: el.stage, tr: tr, h: h, cv: cv, scr: function (a, b) { if (is3()) M3.prepare(); return scr(a, b); }, geo: geo, R: R, known: sizeKnown, places: function () { return cur; }, place: placeById, dist: distance, bearing: bearing, dest: dest, fmt: fmtM, me: pos, need: need,
          save: setF, done: function () { api.reload().then(function () { rebuildCur(); side(); need(); }); }, scanR: window.GVWpScan ? window.GVWpScan.r() : 2000, busy: function () { return !!tool.on(); } });
        top.appendChild(carry.root);
      }
      var mine = false; cv.addEventListener("contextmenu", function (e) { if (is3() || mine || (carry && carry.on())) e.preventDefault(); });
      cv.addEventListener("pointerdown", function (e) { cv.focus({ preventScroll: true }); var m = mouse(e); mine = false;
        if (carry && (mine = carry.down(e, m, function () { drag = null; mine = true; cv.classList.remove("drag"); }))) { touched = true; drag = null; try { cv.setPointerCapture(e.pointerId); } catch (x) {} return; }
        drag = { x: m[0], y: m[1], c: { lat: V.c.lat, lon: V.c.lon }, b: { lat: V.b.lat, lon: V.b.lon }, moved: !!drag && drag.id !== e.pointerId, id: e.pointerId, slack: e.pointerType === "touch" ? 12 : 4, orbit: is3() && (e.button === 2 || e.shiftKey), yaw: V.yaw, pitch: V.pitch, snap: is3() ? M3.snap() : null }; try { cv.setPointerCapture(e.pointerId); } catch (x) {} });
      cv.addEventListener("pointermove", function (e) {
        var m = mouse(e);
        if (carry && carry.move(m)) return;
        if (drag) {
          var dx = m[0] - drag.x, dy = m[1] - drag.y;
          if (!drag.moved && Math.hypot(dx, dy) > drag.slack) { drag.moved = true; cv.classList.add("drag"); if (carry) carry.away(); }
          if (drag.moved) {
            touched = true;
            if (drag.orbit) { V.yaw = drag.yaw - dx * 0.006; V.pitch = Math.max(0, Math.min(window.GVWpMap3D.PITCH_MAX, drag.pitch - dy * 0.005)); need(); return; }
            if (V.follow) { V.follow = false; syncUi(); }
            if (drag.snap) {
              var g0 = M3.groundAt(drag.snap, drag.x, drag.y), g1 = M3.groundAt(drag.snap, m[0], m[1]);
              if (g0 && g1) { var cc = V.mode === "local" ? drag.c : drag.b, dl = g0[0] - g1[0], dn = wrap180(g0[1] - g1[1]); if (V.mode === "local") V.c = { lat: clampLat(cc.lat + dl), lon: wrap180(cc.lon + dn) }; else { V.b.lat = Math.max(-90, Math.min(90, cc.lat + dl)); V.b.lon = wrap180(cc.lon + dn); } }
            }
            else if (V.mode === "local") { var a = ROT(), ca = Math.cos(-a), sa = Math.sin(-a), ux = dx * ca - dy * sa, uy = dx * sa + dy * ca; var c2 = lInv(R(), drag.c, -ux * V.mpp, -uy * V.mpp); if (c2) V.c = { lat: clampLat(c2[0]), lon: c2[1] }; }
            else { V.b.lon = wrap180(drag.b.lon - dx / V.b.ppd); V.b.lat = Math.max(-90, Math.min(90, drag.b.lat + dy / V.b.ppd)); }
            need();
          }
          return;
        }
        var hit = hitTest(m[0], m[1]), id = hit ? hit.id : null; cv.classList.toggle("hit", !!hit); if (id !== hoverId) { hoverId = id; need(); }
        cv.classList.toggle("carry", !!carry && carry.over(m));
        var hs = null; if (!hit && siteNow() && window.GVWpSite) { if (is3()) M3.prepare(); hs = window.GVWpSite.hit(is3() ? M3.scr : scr, siteArgs(), m[0], m[1], is3()); }
        if ((hs ? hs.i : -1) !== (hoverSite ? hoverSite.i : -1)) { hoverSite = hs; need(); }
        readout(m);
      });
      cv.addEventListener("pointerleave", function () { el.read.textContent = ""; if (hoverId != null) { hoverId = null; need(); } if (hoverSite) { hoverSite = null; need(); } });
      cv.addEventListener("pointerup", function (e) {
        if (carry && carry.up()) { drag = null; try { cv.releasePointerCapture(e.pointerId); } catch (x) {} return; }
        var d = drag; drag = null; cv.classList.remove("drag"); if (!d) return; try { cv.releasePointerCapture(e.pointerId); } catch (x) {} if (d.moved || d.orbit) return;
        var m = mouse(e); readout(m);
        if (tool.on()) { if (e.button === 0) tool.click(geo(m[0], m[1])); return; }
        var hit = hitTest(m[0], m[1]);
        if (hit) pick(hit);
        // (19 Dec 2026, Burak: a click on the empty map does not add a place, it made moving about the map hard. Only while Add Place is pressed: wptool.js.)
      });
      cv.addEventListener("wheel", function (e) { e.preventDefault(); var dy = e.deltaMode === 1 ? e.deltaY * 33 : e.deltaY; zoomAt(mouse(e), Math.exp(-dy * 0.0015)); }, { passive: false });
      cv.addEventListener("pointercancel", function () { drag = null; if (carry) carry.cancel(); cv.classList.remove("drag"); });   // (the system took the finger: no click comes of it)
      el.stage.addEventListener("pointerenter", function () { heldRot = rotLive(); inside = true; });
      el.stage.addEventListener("pointerleave", function () { inside = false; need(); });
      if (window.ResizeObserver) new ResizeObserver(function () { need(); }).observe(el.stage);
      return root;
    }
    var root = build();
    return {
      show: function () { visible = true; lastSig = ""; readColours(); start(); poll(); need(); },
      hide: function () { visible = false; stop(); },
      /** another page of the app was opened: a tool that is on is over and nothing is asked until `show` */
      left: stop,
      /** the list asked for it: this place on the map, and its outline clicked now */
      points: function (id) {
        var p = api.data().filter(function (w) { return w.id === id && hasPos(w); })[0]; if (!p) return;
        picked = true; syncBodies(); var k = String(p.body || "").trim().toLowerCase();
        if (k !== key) { setBody(k); el.body.value = k; }
        fittedFor = key; fittedPos = onThis(); size(); fit(); pick(p); syncUi(); outline(p);
      },
      root: root
    };
  }
  window.GVWpMap = { mount: mount };
})();
