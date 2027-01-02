"use strict";
// WAYPOINTS: a circle on the page's map is moved with the right mouse button (feedback row 32, Jan 2027). Press on its line or on the point in its middle and
// drag: the place goes with its circle, a scanned circle (wpscan.js) goes alone. Two on each other: the smaller one. Saved once, when the button is let go;
// Escape puts it back. One Undo after it. What was driven or drawn on the ground (the area, the rig places, the scans of a moved place) stays where it is.
// On a touch screen: a long press on the circle, then drag. wpmap.js owns the map and asks this file first at every press.
(function () {
  var NEAR = 8, DOT = 13, HOLD = 450, SHOW = 15000;

  /** k: { stage, tr, h, cv, scr(la, lo), geo(x, y), R(), known(), places(), place(id), dist(R, a, b, c, d), bearing(..), dest(R, la, lo, brg, d), fmt(m), me(), need(),
   *       save(id, field, value) -> promise, done() (read the list again), scanR, busy() (a tool is on) } */
  window.GVWpDrag = function (k) {
    var mk = k.h.mk, tr = k.tr, d = null, hold = 0, hideAt = 0, last = null;
    var tip = mk("div", "wm-dragtip"); tip.hidden = true; k.stage.appendChild(tip);
    var bar = mk("div", "wm-tool wm-moved"), txt = mk("span", "t"), un = mk("button", "btn sm", tr("wm.move.undo")); bar.hidden = true; bar.setAttribute("role", "status"); un.type = "button"; k.h.tip(un, "tip.wm.move.undo");
    bar.appendChild(txt); bar.appendChild(un);
    function off() { clearTimeout(hideAt); bar.hidden = true; last = null; }
    un.onclick = function () { var l = last; off(); if (l) put(l.id, l.scan, l.was).then(function (ok) { if (ok) k.h.toast(tr("wm.move.back")); }); };

    function six(p) { return [+p[0].toFixed(6), +p[1].toFixed(6)]; }
    /** every circle there is: {id, scan (its number in the survey, -1 = the place's own), at, r} */
    function all() {
      var l = []; k.places().forEach(function (w) {
        if (!w.on) return;
        if (w.ring_m > 0) l.push({ id: w.id, scan: -1, at: [w.lat, w.lon], r: w.ring_m });
        if (w.scans && w.scans.pts) w.scans.pts.forEach(function (p, i) { l.push({ id: w.id, scan: i, at: p, r: k.scanR }); });
      });
      return l;
    }
    function hit(m) {
      if (!k.known()) return null;
      var q = k.geo(m[0], m[1]), R = k.R(), best = null;
      all().forEach(function (c) {
        if (best && best.r < c.r) return;
        var mid = k.scr(c.at[0], c.at[1]), on = !!mid && Math.hypot(mid[0] - m[0], mid[1] - m[1]) <= DOT;
        // (the point of the line that is nearest to the pointer, as it stands on the screen: right in 2D, in Whole Body and in 3D)
        if (!on && q) { var e = k.dest(R, c.at[0], c.at[1], k.bearing(c.at[0], c.at[1], q[0], q[1]), c.r), s = e && k.scr(e[0], e[1]); on = !!s && Math.hypot(s[0] - m[0], s[1] - m[1]) <= NEAR; }
        // (the first scan lies on the place itself: there the big circle's point wins only by its line, so a press in the middle takes the place)
        if (on && (!best || c.r < best.r)) best = c;
      });
      if (best && best.scan >= 0) { var w = k.place(best.id), p = w && k.scr(w.lat, w.lon); if (w && w.ring_m > 0 && p && Math.hypot(p[0] - m[0], p[1] - m[1]) <= DOT && k.dist(R, w.lat, w.lon, best.at[0], best.at[1]) < 50) best = { id: w.id, scan: -1, at: [w.lat, w.lon], r: w.ring_m }; }
      return best;
    }
    /** shown there, not saved (the list may have been read again since: the place is looked up each time) */
    function show(id, scan, p) { var w = k.place(id); if (!w) return; if (scan < 0) { w.lat = p[0]; w.lon = p[1]; } else if (w.scans && w.scans.pts[scan]) w.scans.pts[scan] = p; k.need(); }
    function put(id, scan, p) {
      return k.save(id, scan < 0 ? "pos" : "scan_move", (scan < 0 ? "" : scan + ",") + p[0] + "," + p[1]).then(function () { k.done(); return true; })
        .catch(function (e) { k.h.toast((window.GVSecond && GVSecond.said(e)) || tr("wm.move.e")); k.done(); return false; });
    }
    function begin(c, m, pid) {
      var g = k.geo(m[0], m[1]) || c.at, R = k.R();
      d = { c: c, was: c.at.slice(), now: c.at.slice(), pid: pid, b: k.bearing(g[0], g[1], c.at[0], c.at[1]), o: k.dist(R, g[0], g[1], c.at[0], c.at[1]), m: m, moved: false };
      off(); k.cv.classList.add("grab"); document.addEventListener("keydown", key, true);
    }
    function end() { d = null; tip.hidden = true; k.cv.classList.remove("grab"); document.removeEventListener("keydown", key, true); }
    function cancel() { clearTimeout(hold); if (!d) return; var x = d; end(); show(x.c.id, x.c.scan, x.was); }
    function key(e) { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); cancel(); } }
    return {
      root: bar,
      on: function () { return !!d; },
      cancel: cancel,
      left: function () { cancel(); off(); },
      /** a press on the map. True: it is mine. took(): called later when a long press of a finger became mine */
      down: function (e, m, took) {
        clearTimeout(hold); if (d) return true; if (k.busy()) return false;
        if (e.pointerType === "touch") { var t = hit(m); if (t) hold = setTimeout(function () { took(); begin(t, m, e.pointerId); tipAt(m); }, HOLD); return false; }
        if (e.button !== 2) return false;
        var c = hit(m); if (!c) return false;
        begin(c, m, e.pointerId); return true;
      },
      /** the finger moved on or was lifted before the long press was one */
      away: function () { clearTimeout(hold); },
      move: function (m) {
        if (!d) return false;
        if (!d.moved && Math.hypot(m[0] - d.m[0], m[1] - d.m[1]) < 4) return true;
        if (!k.place(d.c.id)) { end(); return true; }
        var g = k.geo(m[0], m[1]); if (!g) return true;   // (past the edge of the body: it waits where it was)
        d.moved = true; var p = d.o > 0.5 ? k.dest(k.R(), g[0], g[1], d.b, d.o) : g; if (Math.abs(p[0]) > 89.999) return true;
        d.now = six(p); show(d.c.id, d.c.scan, d.now); tipAt(m); return true;
      },
      up: function () {
        clearTimeout(hold); if (!d) return false;
        var x = d, R = k.R(), far = k.dist(R, x.was[0], x.was[1], x.now[0], x.now[1]); end();
        if (!x.moved || far < 0.5) { show(x.c.id, x.c.scan, x.was); return true; }
        put(x.c.id, x.c.scan, x.now).then(function (ok) {
          if (!ok) return;
          last = { id: x.c.id, scan: x.c.scan, was: x.was }; txt.textContent = tr(x.c.scan < 0 ? "wm.moved" : "wm.moved.scan", { d: k.fmt(far), n: x.c.scan + 1 }); bar.hidden = false; clearTimeout(hideAt); hideAt = setTimeout(off, SHOW);
        });
        return true;
      },
      /** is there a circle to take hold of under the pointer */
      over: function (m) { return !d && !k.busy() && !!hit(m); }
    };
    function tipAt(m) {
      if (!d) return; var me = k.me(), R = k.R(), t = tr("wm.move.by", { d: k.fmt(k.dist(R, d.was[0], d.was[1], d.now[0], d.now[1])) });
      if (me) t += "  |  " + tr("wm.move.you", { d: k.fmt(k.dist(R, me[0], me[1], d.now[0], d.now[1])) });
      tip.textContent = t; tip.hidden = false; var W = k.stage.clientWidth, w = tip.offsetWidth, H = k.stage.clientHeight;
      tip.style.left = Math.max(6, Math.min(W - w - 6, m[0] + 18)) + "px"; tip.style.top = Math.max(6, Math.min(H - 34, m[1] + 18)) + "px";
    }
  };
})();
