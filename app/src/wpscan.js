"use strict";
// WAYPOINTS / MINING: a location is scanned in order (feedback row 31, Jan 2027). The place's circle is what has to be covered, every scan of the Rhino's scanner
// puts a green circle by itself (waypoints/scan.rs: one press of the game's fire button in analysis mode, or the key Scanned Here), and the route shows where to
// scan next. Everything is worked out in Rust (`wp_scan_view`), here are the panel in the place's card and the drawing on the page's map.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk, tr = function (k, v) { return h.tr(k, v); };
  var GREEN = "#3ddc84", RED = "#ff5d5d", SCAN = 2000, PI2 = Math.PI * 2;
  var plan = null, sig = "", waits = [];
  function sigOf(w) { return JSON.stringify([w.id, w.lat, w.lon, w.ring_m, w.body_r_m, w.scans]); }
  /** the route of a place, asked for once per change; `then` is called when it is there */
  function want(w, then) {
    var s = sigOf(w); if (then) waits = [then]; if (s === sig) return; sig = s;
    h.invoke("wp_scan_view", { id: w.id }).then(function (r) { if (s !== sig) return; plan = r || null; if (r && r.r > 0) SCAN = r.r; waits.forEach(function (f) { f(); }); }).catch(function () { if (s === sig) sig = ""; });
  }
  function planOf(w) { return plan && w && plan.id === w.id && sig === sigOf(w) ? plan : null; }

  /** k: { save(field, value) -> promise, job(name) -> promise of the word that came of it, toast(text), km(m), from(w) -> [metres to p, bearing] of a function of p, here(w) (is the player on its body with a position) } */
  function panel(k) {
    var root = mk("div", "ws"), cur = null, sure = 0;
    var head = mk("div", "ws-h", tr("ws.h")), say = mk("div", "ws-say"), how = mk("div", "ws-how"), row = mk("div", "ws-row"); say.setAttribute("role", "status");
    function btn(key, cls, fn) { var b = mk("button", "btn sm " + (cls || ""), tr("ws." + key)); b.type = "button"; h.tip(b, "tip.ws." + key); b.onclick = function () { if (cur) fn(cur); }; row.appendChild(b); return b; }
    root.appendChild(head); root.appendChild(say); root.appendChild(row); root.appendChild(how);
    var bOn = btn("start", "go map", function (w) { k.save("scan_on", w.scans && w.scans.on ? "" : "1"); });
    var bHere = btn("here", "", function () { k.job("here").then(function (r) { k.toast(tr("ws.t." + r)); }).catch(function (e) { k.toast((window.GVSecond && GVSecond.said(e)) || tr("ws.t.nopos")); }); });
    var bBack = btn("back", "", function () { k.job("back").then(function (r) { k.toast(tr("ws.t." + r)); }).catch(function () { k.toast(tr("ws.t.nothing")); }); });
    var bRoute = btn("route", "", function (w) { k.save("scan_route", w.scans && w.scans.route ? "" : "1"); });
    var bClear = btn("clear", "wm-del", function () {
      if (!sure || Date.now() - sure > 3000) { sure = Date.now(); bClear.textContent = tr("ws.clear2"); setTimeout(function () { if (Date.now() - sure >= 2900) { sure = 0; draw(); } }, 3000); return; }
      sure = 0; k.save("scans", "");
    });
    function name(b, key) { b.textContent = tr("ws." + key); h.tip(b, "tip.ws." + key); }
    function draw() {
      var w = cur; root.hidden = !w || typeof w.lat !== "number" || typeof w.lon !== "number"; if (root.hidden) return;
      var s = w.scans, n = s ? s.pts.length : 0, here = k.here(w), p = s ? planOf(w) : null, next = p && p.next || [], t = [];
      if (s) want(w, draw);
      name(bOn, s && s.on ? "stop" : n ? "goon" : "start"); bOn.classList.toggle("go", !(s && s.on)); bOn.classList.toggle("map", !(s && s.on));
      bHere.hidden = !(s && s.on); bHere.disabled = !here; bBack.hidden = !n; bRoute.hidden = !s; bRoute.disabled = !(w.ring_m > 0) || (p && w.ring_m > p.most); name(bRoute, s && s.route ? "unroute" : "route"); bClear.hidden = !n;
      if (!sure) bClear.textContent = tr("ws.clear");
      if (s) {
        t.push(tr("ws.n", { n: n }));
        if (p && typeof p.pct === "number") t.push(next.length ? tr("ws.pct", { p: p.pct }) : tr("ws.all"));
        if (s.route && next.length) { var a = here ? k.from(next[0]) : null; t.push(tr("ws.next", { n: n + 1, m: n + next.length }) + (a ? ": " + a : "")); }
      }
      say.textContent = t.join("  |  "); say.hidden = !t.length; say.classList.toggle("on", !!(p && p.pct === 100 && !next.length));
      how.textContent = !s ? tr("ws.how", { r: k.km(SCAN) }) : !(w.ring_m > 0) ? tr("ws.nocircle") : p && w.ring_m > p.most ? tr("ws.toobig", { r: k.km(p.most) }) : s.on ? tr("ws.how.on") : ""; how.hidden = !how.textContent;
    }
    return { root: root, show: function (w) { if (!cur || !w || cur.id !== w.id) sure = 0; cur = w; draw(); } };
  }

  /** under the map's lines: o as GVWpRing.draw has it. The route belongs to the picked place, else to the one that is being scanned */
  function paint(g, o) {
    if (!o.known || !window.GVWpRing) return;
    var l = o.places.filter(function (w) { return w.on && w.scans && (w.scans.pts.length || w.scans.route); }); if (!l.length) return;
    var R = GVWpRing, t = R.tracer(g, o), px = SCAN / o.mpx; if (px < 1.5) return;
    var main = l.filter(function (w) { return w.id === o.selId; })[0] || l.filter(function (w) { return w.scans.on; })[0], p = null;
    if (main) { want(main, o.need); p = main.scans.route ? planOf(main) : null; }
    function circle(at, col, line, fill, wide, dash) {
      var q = o.scr(at[0], at[1]), far = 2.5 * px + 60; if (q && (q[0] < -far || q[0] > o.W + far || q[1] < -far || q[1] > o.H + far)) return;
      g.beginPath(); t.curve(R.ringAt(at[0], at[1], SCAN / o.R), 0, PI2, Math.max(12, Math.min(48, Math.round(px / 3))));
      if (fill) { g.globalAlpha = fill; g.fillStyle = col; g.fill(); }
      g.globalAlpha = line; g.strokeStyle = col; g.lineWidth = wide; g.setLineDash(dash || []); g.stroke(); g.setLineDash([]);
    }
    function word(at, n, col, big) {
      var q = o.scr(at[0], at[1]); if (!q || px < 14) return; g.globalAlpha = 1; g.font = (big ? "700 15px" : "600 12px") + ' "Segoe UI",system-ui,sans-serif'; g.textAlign = "center"; g.textBaseline = "middle";
      g.lineWidth = 3; g.strokeStyle = "rgba(5,7,15,.85)"; g.strokeText(String(n), q[0], q[1] + (big ? 0 : 1)); g.fillStyle = col; g.fillText(String(n), q[0], q[1] + (big ? 0 : 1));
      if (big) { g.beginPath(); g.arc(q[0], q[1], 14, 0, PI2); g.strokeStyle = col; g.lineWidth = 2; g.stroke(); }
    }
    g.save();
    if (p) p.next.slice(1).forEach(function (q) { circle(q, RED, .5, .05, 1.2, [5, 5]); });
    l.forEach(function (w) { w.scans.pts.forEach(function (q) { circle(q, GREEN, w === main ? .95 : .5, w === main ? .13 : .06, w === main ? 1.8 : 1.3); }); });
    if (p && p.next.length) circle(p.next[0], "#ffffff", 1, .08, 2.2, [9, 5]);
    if (main) main.scans.pts.forEach(function (q, i) { if (i) word(q, i + 1, GREEN); });   // (the first one lies on the place's own point)
    if (p) p.next.forEach(function (q, i) { word(q, main.scans.pts.length + i + 1, i ? RED : "#ffffff", !i); });
    g.restore();
  }
  window.GVWpScan = { panel: panel, draw: paint, r: function () { return SCAN; } };
})();
