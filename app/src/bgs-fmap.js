"use strict";
/* BGS Watch, part 11 (0.9.66): the FACTION MAP. Only the squadron's systems, drawn like the Visits map (dark, glowing balloons), as a network around one centre system:
   the farther a system is from the centre (light years, from Spansh), the farther it sits from the middle. Balloon size = influence from YOUR screenshots, colour = up (green),
   down (red) or no change (grey) since the reading the "Compare with" choice sets. Click a balloon: controller, state, population, factions, stations and settlements.
   Positions, controllers and stations come from Spansh (names only go out, see fmap.rs). Influence never comes from Spansh: it is what you read from the game. */
(function () {
  var T = window.__TAURI__ || {}, invoke = T.core && T.core.invoke, BG = window.BG = window.BG || {};
  var t = function (k, v) { return BG.tr(k, v); };
  var esc = function (s) { return String(s == null ? "" : s).replace(/[&<>"']/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]; }); };

  // ---------- the pure part (also tested in node): the squadron's faction, the layout, the links ----------
  var FM = BG.fmap = {};
  // The squadron's faction is the one whose influence in Spansh's list matches the value you read from the game, in most systems.
  FM.guessFaction = function (sysList, infOf) {
    var w = {};   // Spansh can be hours behind your screenshots: an exact match counts 3, the nearest presence within 12 points counts 1
    sysList.forEach(function (s) {
      var v = infOf(s.name); if (v == null || !s.pres) return;
      var near = null, nd = 1e9;
      s.pres.forEach(function (p) { if (!p.n || p.i == null) return; var d = Math.abs(p.i * 100 - v); if (d <= 0.35) w[p.n] = (w[p.n] || 0) + 3; if (d < nd) { nd = d; near = p.n; } });
      if (near && nd <= 12) w[near] = (w[near] || 0) + 1;
    });
    var best = null, bc = 0; Object.keys(w).forEach(function (k) { if (w[k] > bc) { bc = w[k]; best = k; } });
    return bc >= 2 || (bc >= 1 && sysList.length === 1) ? best : null;
  };

  FM.dist = function (a, b) { var dx = a.x - b.x, dy = a.y - b.y, dz = a.z - b.z; return Math.sqrt(dx * dx + dy * dy + dz * dz); };
  // position of every system around the centre c: radius = the real distance in ly, direction = the direction on the galactic plane (+x right, +z up)
  FM.layout = function (sysList, c) {
    return sysList.map(function (s) {
      var d = FM.dist(s, c), dx = s.x - c.x, dz = s.z - c.z, th = (dx === 0 && dz === 0) ? 0 : Math.atan2(dz, dx);
      return { s: s, d: d, px: d * Math.cos(th), py: -d * Math.sin(th) };
    });
  };
  // the network: every system is linked to its nearest neighbours (at most k) that are not farther than the link range, by real distance
  FM.links = function (sysList, range, k) {
    var n = sysList.length, seen = {}, out = [], i, j;
    for (i = 0; i < n; i++) {
      var near = [];
      for (j = 0; j < n; j++) { if (i === j) continue; var d = FM.dist(sysList[i], sysList[j]); if (d <= range) near.push([d, j]); }
      near.sort(function (a, b) { return a[0] - b[0]; });
      near.slice(0, k).forEach(function (q) { var a = Math.min(i, q[1]), b = Math.max(i, q[1]), key = a + "_" + b; if (!seen[key]) { seen[key] = 1; out.push([a, b, q[0]]); } });
    }
    return out;
  };
  FM.LAND = [{ n: "Sagittarius A*", x: 25.2, y: -20.9, z: 25899 }, { n: "Colonia", x: -9530, y: -910, z: 19808 }];   // real StarPos (Spansh), x is not mirrored
  FM.nice = function (maxLy) { var steps = [5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000], r = [], i; for (i = 0; i < steps.length; i++) { if (steps[i] <= Math.max(maxLy * 1.05, 500)) r.push(steps[i]); } return r.slice(-5); };   // 500 ly is always offered

  function pct(x) { return x == null ? "" : (Math.round(x * 10) / 10).toFixed(1); }
  function sgn(x) { return (x > 0 ? "+" : x < 0 ? "-" : "") + Math.abs(Math.round(x * 10) / 10).toFixed(1); }
  var LS = { get: function (k) { try { return localStorage.getItem(k); } catch (e) { return null; } }, set: function (k, v) { try { localStorage.setItem(k, v); } catch (e) {} } };

  function section(parent, h) {
    var mk = h.mk, tr = h.tr, root = mk("div", "fm-wrap"), msg = mk("p", "bg-msg fm-msg"), bar = mk("div", "fm-bar"), stage = mk("div", "fm-stage"), side = mk("aside", "fm-side");
    parent.appendChild(root); root.appendChild(bar); root.appendChild(msg); root.appendChild(stage); stage.appendChild(side);
    var st = { data: null, busy: false, err: "", center: LS.get("gvFmCenter") || "", range: +LS.get("gvFmRange") || 20, sel: null, zoom: 1, ox: 0, oy: 0, fit: true, sig: "", asked: false, W: 800, H: 560, flip: LS.get("gvVisView") === "game", ring: +LS.get("gvFmRing") || 0, focus: null };

    var selC = h.tip(mk("select", "bg-in fm-center"), "tip.bgs.fm.center"), rng = h.tip(mk("input", "bg-num"), "tip.bgs.fm.link"), refB = h.tip(mk("button", "btn", tr("bgs.fm.refresh")), "tip.bgs.fm.refresh"), fitB = h.tip(mk("button", "btn", tr("bgs.fm.fit")), "tip.bgs.fm.fit"), ringI = h.tip(mk("input", "bg-num"), "tip.bgs.fm.ring"), flipB = h.tip(mk("button", "btn", tr("bgs.fm.flip")), "tip.bgs.fm.flip");
    refB.type = "button"; fitB.type = "button"; flipB.type = "button"; flipB.classList.toggle("on", st.flip); rng.type = "text"; rng.setAttribute("inputmode", "decimal"); rng.value = st.range;
    var l1 = mk("label"); l1.appendChild(document.createTextNode(tr("bgs.fm.center") + " ")); l1.appendChild(selC);
    var l2 = mk("label"); l2.appendChild(document.createTextNode(tr("bgs.fm.link") + " ")); l2.appendChild(rng);
    ringI.type = "text"; ringI.setAttribute("inputmode", "decimal"); ringI.value = st.ring || "";
    var l3 = mk("label"); l3.appendChild(document.createTextNode(tr("bgs.fm.ring") + " ")); l3.appendChild(ringI);
    // 0.9.81: the search box is the bar's own (one box for every BGS tab). These controls are the bar's second row on this tab (BG.fmDock below).
    bar.appendChild(l1); bar.appendChild(l2); bar.appendChild(l3); bar.appendChild(fitB); bar.appendChild(flipB); bar.appendChild(refB);
    var legend = mk("p", "note fm-legend", tr("bgs.fm.legend")); root.appendChild(legend);
    var svgBox = mk("div", "fm-svg"); stage.insertBefore(svgBox, side);

    function say(text, kind) { msg.textContent = text || ""; msg.className = "bg-msg fm-msg " + (kind || ""); msg.hidden = !text; }
    function model() { return BG.M || null; }
    function infMap() { var M = model(), m = {}; if (M) M.sys.forEach(function (s) { m[s.n.toLowerCase()] = s; }); return m; }
    function list() { // the squadron's systems that have a position, in the order of the newest snapshot
      if (!st.data) return [];
      return st.data.systems.filter(function (s) { return s && s.x != null; });
    }
    function load(force) {
      if (!invoke || st.busy) return;
      st.busy = true; st.err = ""; draw();
      (force || !st.data ? invoke("bgs_fmap_refresh", { force: !!force }) : invoke("bgs_fmap_get")).then(function (r) {
        st.busy = false;
        if (!r || !r.ok) { st.err = BG.errText ? BG.errText(r && r.error) : String(r && r.error || ""); } else { st.data = r; st.fit = true; }
        draw();
      }).catch(function (e) { st.busy = false; st.err = String(e); draw(); });
    }
    function first() { // get the saved data at once, then ask Spansh once (only when the Spansh switch is on)
      if (!invoke || st.first) return; st.first = true;
      invoke("bgs_fmap_get").then(function (r) { if (r && r.ok) { st.data = r; draw(); } st.asked = true; load(false); }).catch(function () { st.asked = true; });
    }

    // ----- drawing -----
    function draw() {
      var M = model(), g = list(), infs = infMap();
      refB.disabled = st.busy || !M;
      if (!M) { svgBox.innerHTML = ""; side.innerHTML = ""; side.hidden = true; say(tr("bgs.fm.nosnap")); selC.innerHTML = ""; return; }
      if (st.busy && !g.length) { svgBox.innerHTML = ""; side.hidden = true; say(tr("bgs.fm.loading", { n: M.sys.length })); return; }
      if (st.err) say(tr("bgs.fm.err", { e: st.err }), "err");
      else if (st.data && st.data.off && !g.length) say(tr("bgs.fm.off"));
      else if (!g.length) say(st.asked ? tr("bgs.fm.none") : tr("bgs.fm.loading", { n: M.sys.length }));
      else say(st.busy ? tr("bgs.fm.loading", { n: M.sys.length }) : tr("bgs.fm.sum", { n: g.length, m: Math.max(0, M.sys.length - g.length), t: st.data.updated_utc ? new Date(st.data.updated_utc).toLocaleString(BG.lang || undefined) : "-" }));
      if (!g.length) { svgBox.innerHTML = ""; side.hidden = true; selC.innerHTML = ""; return; }
      var fac = FM.guessFaction(g, function (n) { var s = infs[n.toLowerCase()]; return s ? s.last : null; });
      // the centre: the one you picked, else the system with the highest influence
      var names = g.map(function (s) { return s.name; });
      if (!st.center || names.indexOf(st.center) < 0) { var best = g.slice().sort(function (a, b) { var x = infs[a.name.toLowerCase()], y = infs[b.name.toLowerCase()]; return (y ? y.last : -1) - (x ? x.last : -1); })[0]; st.center = best.name; }
      var sig = names.join("|"); if (sig !== st.sig || !selC.options.length) { st.sig = sig; selC.innerHTML = names.slice().sort(function (a, b) { return a.toLowerCase() < b.toLowerCase() ? -1 : 1; }).map(function (n) { return "<option>" + esc(n) + "</option>"; }).join(""); }
      selC.value = st.center;
      var c = g.filter(function (s) { return s.name === st.center; })[0], L = FM.layout(g, c), maxD = Math.max(10, Math.max.apply(0, L.map(function (q) { return q.d; })));
      var W = st.W, Hh = st.H, k0 = Math.min(W, Hh) / 2 * 0.86 / maxD;
      if (st.fit) { st.zoom = 1; st.ox = W / 2; st.oy = Hh / 2; st.fit = false; }
      if (st.focus) {   // the search: zoom in on that system, in the middle of the part the drawer leaves free
        var fq = L.filter(function (q) { return q.s.name === st.focus; })[0], ff = st.flip ? -1 : 1; st.focus = null;
        if (fq) { st.zoom = Math.max(st.zoom, 4); var kk = k0 * st.zoom, bw = svgBox.clientWidth || W, scx = W / Math.max(1, bw), tx = bw > 720 ? (bw - 340) / 2 * scx : W / 2; st.ox = tx - ff * fq.px * kk; st.oy = Hh / 2 - ff * fq.py * kk; }
      }
      var k = k0 * st.zoom, links = FM.links(g, st.range, 2), o = "";
      o += '<svg viewBox="0 0 ' + W + " " + Hh + '" class="fm-canvas" xmlns="http://www.w3.org/2000/svg"><defs>' + [["up", "#7dff9b"], ["dn", "#ff6a7d"], ["fl", "#a77bff"]].map(function (g) { return '<radialGradient id="fmg-' + g[0] + '"><stop offset="0" stop-color="' + g[1] + '" stop-opacity=".55"/><stop offset="1" stop-color="' + g[1] + '" stop-opacity="0"/></radialGradient>'; }).join("") + '</defs>';
      var rings = FM.nice(maxD); if (st.ring > 0 && rings.indexOf(st.ring) < 0) rings = rings.concat([st.ring]).sort(function (a, b) { return a - b; });
      rings.forEach(function (rg) { o += '<circle class="fm-ring" cx="' + st.ox.toFixed(1) + '" cy="' + st.oy.toFixed(1) + '" r="' + (rg * k).toFixed(1) + '"/><text class="fm-rt" x="' + (st.ox + rg * k + 4).toFixed(1) + '" y="' + (st.oy - 3).toFixed(1) + '">' + rg + " ly</text>"; });
      var f = st.flip ? -1 : 1, P = L.map(function (q) { return { x: st.ox + f * q.px * k, y: st.oy + f * q.py * k }; });
      links.forEach(function (e) { o += '<line class="fm-link" x1="' + P[e[0]].x.toFixed(1) + '" y1="' + P[e[0]].y.toFixed(1) + '" x2="' + P[e[1]].x.toFixed(1) + '" y2="' + P[e[1]].y.toFixed(1) + '"><title>' + esc(g[e[0]].name + " - " + g[e[1]].name + ": " + pct(e[2]) + " ly") + "</title></line>"; });
      var showNames = g.length <= 70 || st.zoom >= 2.5, hq = String((BG.ui && BG.ui.sq) || "").trim().toLowerCase(); if (hq.length < 2) hq = "";
      L.forEach(function (q, i) {
        var s = q.s, m = infs[s.name.toLowerCase()], v = m ? m.last : null, d = m && m.d != null ? m.d : null;
        var r = 3 + (v == null ? 1 : Math.max(0, Math.min(100, v)) * 0.09), cls = d == null || Math.abs(d) < 0.05 ? "fl" : d > 0 ? "up" : "dn", mine = fac && s.ctrl === fac;
        var cur = s.name === st.center, hl = hq && s.name.toLowerCase().indexOf(hq) >= 0, zt = zone(m);
        o += '<g class="fm-n ' + cls + (mine ? " mine" : "") + (st.sel === s.name ? " sel" : "") + (hl ? " hl" : "") + '" data-fm="' + esc(s.name) + '" transform="translate(' + P[i].x.toFixed(1) + " " + P[i].y.toFixed(1) + ')">' +
          '<circle class="fm-glow" r="' + (r * 2.3).toFixed(1) + '" fill="url(#fmg-' + cls + ')"/><circle class="fm-dot" r="' + r.toFixed(1) + '"/>' + (cur ? '<circle class="fm-home" r="' + (r + 5).toFixed(1) + '"/>' : "") +
          (showNames || cur || hl || st.sel === s.name ? '<text class="fm-lb" y="' + (-r - 5).toFixed(1) + '">' + esc(s.name) + "</text>" : "") +
          "<title>" + esc(s.name + (v == null ? "" : " · " + pct(v) + " %") + (d == null ? "" : " (" + sgn(d) + ")") + (zt ? " · " + zt : "") + " · " + pct(q.d) + " ly") + "</title></g>";
      });
      // Sagittarius A* and Colonia: far outside the map, so each one is a marker on the edge, in its real direction from the centre system (a compass)
      FM.LAND.forEach(function (m) {
        var dx = m.x - c.x, dz = m.z - c.z, th = Math.atan2(dz, dx), ux = f * Math.cos(th), uy = -f * Math.sin(th), pad = 30, hx = W / 2 - pad, hy = Hh / 2 - pad;
        var tt = Math.min(Math.abs(ux) > 1e-6 ? hx / Math.abs(ux) : 1e9, Math.abs(uy) > 1e-6 ? hy / Math.abs(uy) : 1e9), X = W / 2 + ux * tt, Y = Hh / 2 + uy * tt, ang = Math.atan2(uy, ux) * 180 / Math.PI;
        var vert = (Math.abs(uy) > 1e-6 ? hy / Math.abs(uy) : 1e9) <= (Math.abs(ux) > 1e-6 ? hx / Math.abs(ux) : 1e9), dist = Math.round(FM.dist(m, c)).toLocaleString(BG.lang || undefined);
        var an = vert ? "middle" : ux < 0 ? "start" : "end", tx = vert ? 0 : ux < 0 ? 12 : -12, ty = vert ? (uy < 0 ? 20 : -26) : -2;
        o += '<g class="fm-land" transform="translate(' + X.toFixed(1) + " " + Y.toFixed(1) + ')"><g transform="rotate(' + ang.toFixed(1) + ')"><path d="M-8 -6 L6 0 L-8 6 Z"/></g><text x="' + tx + '" y="' + ty + '" text-anchor="' + an + '">' + esc(m.n) + '</text><text class="fm-ld" x="' + tx + '" y="' + (ty + 12) + '" text-anchor="' + an + '">' + dist + ' ly</text></g>';
      });
      svgBox.innerHTML = o + "</svg>";
      st.view = { L: L, g: g, fac: fac, infs: infs, c: c };
      side.hidden = !st.sel; if (st.sel) panel(st.sel);
    }

    // the Band from the bar: "below 50 by 3.2" or "above 65 by 1.0", nothing inside it
    function zone(m) {
      var M = model(); if (!m || !M || !M.st || m.last == null) return "";
      return m.zone === "low" ? tr("bgs.why.below", { lo: M.st.lo, d: pct(M.st.lo - m.last) }) : m.zone === "high" ? tr("bgs.why.above", { hi: M.st.hi, d: pct(m.last - M.st.hi) }) : "";
    }
    // ----- the side panel -----
    function panel(name) {
      var V = st.view; if (!V) return;
      var s = V.g.filter(function (x) { return x.name === name; })[0]; if (!s) { side.hidden = true; return; }
      var m = V.infs[name.toLowerCase()], M = model(), q = V.L.filter(function (x) { return x.s === s; })[0], o = "";
      o += '<button type="button" class="fm-x" data-fmx="1" aria-label="' + esc(tr("bgs.fm.close")) + '">×</button><h3>' + esc(s.name) + ' <button type="button" class="fm-cp" data-fmcp="1" data-tip="' + esc(tr("tip.bgs.fm.copy")) + '" aria-label="' + esc(tr("tip.bgs.fm.copy")) + '">⧉</button></h3>'
        + '<div class="fm-lk"><span>' + esc(tr("bgs.fm.open")) + '</span><a href="#" data-fmu="s" data-tip="' + esc(tr("tip.bgs.fm.spansh")) + '">Spansh</a><a href="#" data-fmu="i" data-tip="' + esc(tr("tip.bgs.fm.inara")) + '">Inara</a></div>';
      o += '<div class="fm-kv"><span>' + esc(tr("bgs.fm.ctrl")) + "</span><b>" + esc(s.ctrl || "-") + (V.fac && s.ctrl === V.fac ? ' <i class="fm-mine">' + esc(tr("bgs.fm.squad")) + "</i>" : "") + "</b></div>";
      if (s.state) o += '<div class="fm-kv"><span>' + esc(tr("bgs.fm.state")) + "</span><b>" + esc(s.state) + "</b></div>";
      if (s.pop != null) o += '<div class="fm-kv"><span>' + esc(tr("bgs.fm.pop")) + "</span><b>" + esc(Number(s.pop).toLocaleString(BG.lang || undefined)) + "</b></div>";
      var extra = [s.gov, s.alleg, s.econ, s.sec && (s.sec + " security")].filter(Boolean).join(" · "); if (extra) o += '<div class="fm-kv fm-sub">' + esc(extra) + "</div>";
      o += '<div class="fm-kv"><span>' + esc(tr("bgs.fm.dist", { c: V.c.name })) + "</span><b>" + (q ? pct(q.d) : "") + " ly</b></div>";
      if (m) {
        var chg = m.d == null ? tr("bgs.fm.nochg") : tr("bgs.fm.chg", { d: sgn(m.d), p: m.base ? sgn(m.d / m.base * 100) : "-", t: M && M.cmp && M.cmp.a >= 0 ? BG.calc.tm(M.snaps[M.cmp.a].t, true) : "" });
        o += '<div class="fm-inf"><span>' + esc(tr("bgs.fm.inf")) + "</span><b>" + pct(m.last) + ' %</b><em class="' + (m.d == null || Math.abs(m.d) < 0.05 ? "" : m.d > 0 ? "up" : "dn") + '">' + (m.d != null && Math.abs(m.d) >= 0.05 ? (m.d > 0 ? "▲ " : "▼ ") : "") + esc(chg) + "</em>" + (zone(m) ? '<em class="fm-zone">' + esc(tr("bgs.bar.band") + ": " + zone(m)) + "</em>" : "") + "</div>";
      }
      if (s.pres && s.pres.length) {
        o += "<h4>" + esc(tr("bgs.fm.pres")) + '</h4><p class="fm-pnote">' + esc(tr("bgs.fm.presnote")) + "</p>";
        s.pres.map(function (p) { return { n: p.n, i: (V.fac && p.n === V.fac && m) ? m.last / 100 : p.i }; }).sort(function (a, b) { return (b.i || 0) - (a.i || 0); }).forEach(function (p) { o += '<div class="fm-pr"><span class="' + (V.fac && p.n === V.fac ? "mine" : "") + '">' + esc(p.n) + '</span><i style="width:' + Math.round((p.i || 0) * 100) + '%"></i><b>' + pct((p.i || 0) * 100) + "</b></div>"; });
      }
      o += "<h4>" + esc(tr("bgs.fm.st")) + "</h4>";
      if (!s.st || !s.st.length) o += '<p class="note">' + esc(tr("bgs.fm.nost")) + "</p>";
      else {
        var grp = {}, order = [], fcs = [];
        s.st.forEach(function (x) { if (/carrier/i.test(x.t || "")) { fcs.push(x); return; } var k = x.c || ""; if (!grp[k]) { grp[k] = []; order.push(k); } grp[k].push(x); });
        order.sort(function (a, b) { return (V.fac && b === V.fac) - (V.fac && a === V.fac) || grp[b].length - grp[a].length; });
        var row = function (x) { return '<div class="fm-st" data-sn="' + esc((x.n || "").toLowerCase()) + '"><b>' + esc(x.n) + "</b><span>" + esc((x.t || "") + (x.d != null ? " · " + Math.round(x.d) + " ls" : "")) + '<em class="fm-bd"></em></span></div>'; };
        var det = function (title, arr, open, mine) { return '<details class="fm-grp"' + (open ? " open" : "") + "><summary" + (mine ? ' class="mine"' : "") + ">" + esc(title) + " <em>" + arr.length + "</em></summary>" + arr.map(row).join("") + "</details>"; };
        order.forEach(function (k) { o += det(k || tr("bgs.fm.nofac"), grp[k], false, V.fac && k === V.fac); });
        if (fcs.length) o += det(tr("bgs.fm.fc"), fcs, false, false);
      }
      var openG = {}, sc0 = side.scrollTop; [].forEach.call(side.querySelectorAll("details.fm-grp[open] > summary"), function (el) { openG[el.firstChild ? el.firstChild.textContent.trim() : ""] = 1; });
      var same = side.getAttribute("data-sys") === name; side.setAttribute("data-sys", name);
      side.innerHTML = o;
      if (same) { [].forEach.call(side.querySelectorAll("details.fm-grp"), function (el) { if (openG[el.firstChild ? el.firstChild.textContent.trim() : ""]) el.open = true; }); side.scrollTop = sc0; }
      bodies(name);
    }
    // on which body each station is (Spansh's page for this one system, asked when its panel opens, kept for the session)
    function fillBodies(name) {
      var mp = st.bodies && st.bodies[name.toLowerCase()]; if (!mp || typeof mp !== "object") return;
      [].forEach.call(side.querySelectorAll(".fm-st[data-sn]"), function (el) {
        var b = mp[el.getAttribute("data-sn")], em = el.querySelector(".fm-bd"); if (!b || !em) return;
        if (b.n && !el.getAttribute("data-fn")) { var nb = el.querySelector("b"), sp = el.querySelector("span"); if (nb && sp && sp.firstChild) { sp.firstChild.textContent = nb.textContent + " · " + sp.firstChild.textContent; nb.textContent = b.n; el.setAttribute("data-fn", "1"); } }
        if (b.b) { em.textContent = " · " + (b.x ? "" : "≈ ") + b.b; if (!b.x) em.title = tr("bgs.fm.nearbody"); }
      });
    }
    function bodies(name) {
      st.bodies = st.bodies || {}; var key = name.toLowerCase(), cur = st.bodies[key];
      if (cur) { fillBodies(name); return; }
      if (!invoke || !st.data || st.data.off || st.bodyAsk === key) return;
      st.bodyAsk = key;
      invoke("bgs_fmap_bodies", { system: name }).then(function (r) { st.ids = st.ids || {}; if (r && r.ok && r.id) st.ids[key] = r.id; st.bodies[key] = r && r.ok && r.map ? r.map : {}; if (st.sel === name) fillBodies(name); }).catch(function () { st.bodies[key] = {}; });
    }

    // ----- pan, zoom, click -----
    var drag = null;
    svgBox.addEventListener("pointerdown", function (e) { if (e.target.closest && e.target.closest("[data-fm]")) return; drag = { x: e.clientX, y: e.clientY, ox: st.ox, oy: st.oy }; st.moved = false; try { svgBox.setPointerCapture(e.pointerId); } catch (er) {} });
    svgBox.addEventListener("pointermove", function (e) { if (!drag) return; if (Math.abs(e.clientX - drag.x) + Math.abs(e.clientY - drag.y) > 4) st.moved = true; var r = svgBox.getBoundingClientRect(), sc = st.W / Math.max(1, r.width); st.ox = drag.ox + (e.clientX - drag.x) * sc; st.oy = drag.oy + (e.clientY - drag.y) * sc; draw(); });
    svgBox.addEventListener("pointerup", function () { drag = null; });
    svgBox.addEventListener("pointercancel", function () { drag = null; });
    svgBox.addEventListener("wheel", function (e) {
      e.preventDefault();
      var r = svgBox.getBoundingClientRect(), sc = st.W / Math.max(1, r.width), mx = (e.clientX - r.left) * sc, my = (e.clientY - r.top) * sc, f = e.deltaY < 0 ? 1.18 : 1 / 1.18, nz = Math.max(0.3, Math.min(40, st.zoom * f)), a = nz / st.zoom;
      st.ox = mx - (mx - st.ox) * a; st.oy = my - (my - st.oy) * a; st.zoom = nz; draw();
    }, { passive: false });
    root.addEventListener("click", function (e) {
      var n = e.target.closest && e.target.closest("[data-fm]");
      if (n) { st.sel = n.getAttribute("data-fm"); draw(); return; }
      if (e.target.closest && e.target.closest("[data-fmx]")) { st.sel = null; draw(); return; }
      var cp = e.target.closest && e.target.closest("[data-fmcp]");
      if (cp && st.sel) {
        var nm = st.sel, done = function () { cp.textContent = "✓"; setTimeout(function () { cp.textContent = "⧉"; }, 1200); };
        try { navigator.clipboard.writeText(nm).then(done, function () {}); } catch (er) {}
        return;
      }
      var lk = e.target.closest && e.target.closest("[data-fmu]");
      if (lk && st.sel) {
        e.preventDefault(); var q = encodeURIComponent(st.sel);
        var V = st.view, sy = V && V.g.filter(function (x) { return x.name === st.sel; })[0], sid = (sy && sy.id) || (st.ids && st.ids[st.sel.toLowerCase()]);
        BG.openUrl(lk.getAttribute("data-fmu") === "s" ? (/^\d+$/.test(sid || "") ? "https://spansh.co.uk/system/" + sid + "#system-factions" : "https://spansh.co.uk/search/" + q) : "https://inara.cz/elite/starsystem/?search=" + q);
        return;
      }
      if (st.sel && !st.moved && e.target.closest && svgBox.contains(e.target)) { st.sel = null; draw(); }
    });
    selC.onchange = function () { st.center = selC.value; LS.set("gvFmCenter", st.center); st.fit = true; draw(); };
    ringI.onchange = function () { var v = parseFloat(String(ringI.value).replace(",", ".")); st.ring = isFinite(v) && v > 0 ? Math.min(100000, v) : 0; ringI.value = st.ring || ""; LS.set("gvFmRing", st.ring || ""); draw(); };
    function find(q) { // exact name first, then names that start with the text, then names that hold it
      q = String(q || "").trim().toLowerCase(); if (!q || !st.view) return null;
      var g = st.view.g, a = g.filter(function (s) { return s.name.toLowerCase() === q; })[0] || g.filter(function (s) { return s.name.toLowerCase().indexOf(q) === 0; })[0] || g.filter(function (s) { return s.name.toLowerCase().indexOf(q) >= 0; })[0];
      return a ? a.name : null;
    }
    // 0.9.81: the bar (bgs-ui.js) asks these. Only the map on the screen now answers (a language change builds a new one, the old one is gone).
    BG.fmFind = function (q) {   // the bar's search on this tab: zoom in on that system and open its panel (a system Spansh has no position for is not on the map)
      if (!root.isConnected) return;
      var k = String(q || "").trim().toLowerCase(), hit = st.view && st.view.g.filter(function (s) { return s.name.toLowerCase() === k; })[0], n = hit ? hit.name : null;   // the bar already made it a full name: exact only, so "Kalume" never opens "Kalume 2"
      if (!n) { if (BG.toast) BG.toast(tr("bgs.fm.nopos", { n: q })); return; }
      st.sel = n; st.focus = n; draw();
    };
    BG.fmHl = function () { if (GVC.onScreen(root)) draw(); };   // typing in the search box lights the balloons
    BG.fmDock = function (pin) {   // the map's controls become the bar's second row; back to their own place when there is no bar (no snapshot yet)
      if (!root.isConnected) return;
      if (pin) { if (bar.parentNode !== pin) { pin.appendChild(bar); bar.classList.add("fm-row"); } if (!st.docked) { st.docked = true; st.key = ""; setTimeout(tick, 0); } }   // measured again ONCE: the bar pushed the map down
      else if (bar.parentNode !== root) { bar.classList.remove("fm-row"); root.insertBefore(bar, msg); }
    };
    rng.onchange = function () { var v = parseFloat(String(rng.value).replace(",", ".")); if (!isFinite(v)) { rng.value = st.range; return; } st.range = Math.max(1, Math.min(500, v)); rng.value = st.range; LS.set("gvFmRange", st.range); draw(); };
    fitB.onclick = function () { st.fit = true; draw(); };
    flipB.onclick = function () { st.flip = !st.flip; LS.set("gvVisView", st.flip ? "game" : "core"); flipB.classList.toggle("on", st.flip); st.fit = true; draw(); };
    refB.onclick = function () { load(true); };
    document.addEventListener("keydown", function (e) { if (e.key === "Escape" && st.sel && GVC.onScreen(root)) { st.sel = null; draw(); } });

    // follow the model (a new snapshot, a new compare choice) while the tab is on the screen; read the size of the stage
    var lastRev = -1, lastSq = "";
    function tick() {
      if (!GVC.onScreen(root)) return;
      // the stage is as wide as its box and no taller than what is left of the window below it (so the edge markers at the bottom are never under the fold);
      // measured when the tab first shows and again only when the window itself changes size (opening the drawer never changes it)
      var w = Math.round(svgBox.clientWidth || 800), key = window.innerWidth + "x" + window.innerHeight;
      if (w > 200 && st.key !== key) {
        st.key = key; var top = svgBox.getBoundingClientRect().top, avail = Math.floor(window.innerHeight - Math.max(0, top) - 28), h = Math.max(380, Math.min(Math.round(w * 0.9), avail));
        if (Math.abs(w - st.W) > 8 || Math.abs(h - st.H) > 8) { st.W = w; st.H = h; st.fit = true; lastRev = -1; }
      }
      var rev = BG.store ? BG.store.rev : 0;
      var sq = String((BG.ui && BG.ui.sq) || "");
      if (rev !== lastRev || sq !== lastSq) { lastRev = rev; lastSq = sq; if (!st.asked && model()) first(); draw(); }
    }
    BG.poll(root, tick, 1500); draw(); setTimeout(tick, 300);
  }
  if (window.GVC) GVC.add("bgsfmap", function (parent) { section(parent, GVC.h); });
})();
