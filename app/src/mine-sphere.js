"use strict";
// THE MINING PAGE, the sphere: the systems of the answer round the chosen one, like the game's Strategic View, on a plain 2D canvas. Drawn only when something changed (new
// answer, a drag, a choice, a new size or theme), never by a clock. Drag or arrow keys turn it, a click or Enter chooses a system, a double click makes it the middle.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk;
  /** k: { pick(system), centre(system) } */
  window.GVMineSphere = function (k) {
    var box = mk("div", "mn-sph"), cv = mk("canvas"), yaw = 0.6, tilt = 0.45, D = null, sel = "", hits = [], drag = null, waiting = 0;
    cv.tabIndex = 0; cv.setAttribute("data-k", "sphere"); cv.setAttribute("role", "img"); h.tip(cv, "tip.mine.sphere"); box.appendChild(cv);
    function css(n) { return getComputedStyle(cv).getPropertyValue(n).trim(); }
    function redraw() { if (!waiting) waiting = requestAnimationFrame(function () { waiting = 0; draw(); }); }
    function draw() {
      var w = box.clientWidth, hh = box.clientHeight; if (!w || !hh || !D) return;
      var r = Math.min(window.devicePixelRatio || 1, 2); if (cv.width !== Math.round(w * r) || cv.height !== Math.round(hh * r)) { cv.width = Math.round(w * r); cv.height = Math.round(hh * r); }
      var g = cv.getContext("2d"), cx = w / 2, cy = hh / 2, R = Math.min(w, hh) / 2 - 26, far = D.far, z = R / far, ca = Math.cos(yaw), sa = Math.sin(yaw), ct = Math.sin(tilt);
      g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, hh);
      var text = css("--text"), dim = css("--dim"), line = css("--line-2"), cyan = css("--mn-mine"), warn = css("--warn"), good = css("--good"), acc = css("--accent");
      // (the page's own font and colours: every theme)
      g.font = "12px " + (css("--font-ui") || "sans-serif"); g.textBaseline = "middle";
      D.rings.forEach(function (n) {
        if (n > far * 1.01) return;
        g.strokeStyle = line; g.lineWidth = 1; g.setLineDash([]); g.beginPath(); g.arc(cx, cy, n * z, 0, 7); g.stroke();
        g.setLineDash([3, 5]); g.beginPath(); g.ellipse(cx, cy, n * z, n * z * Math.abs(ct), 0, 0, 7); g.stroke(); g.setLineDash([]);
        g.fillStyle = dim; g.textAlign = "center"; g.fillText(h.tr("mine.ly", { n: n }), cx, cy - n * z - 8);
      });
      var P = D.pts.map(function (p) {
        var x = p.sys.x - D.c.x, y = p.sys.y - D.c.y, zz = p.sys.z - D.c.z, X = x * ca - zz * sa, Z = x * sa + zz * ca;
        return { p: p, x: cx + X * z, y: cy - (y * Math.cos(tilt) + Z * ct) * z, f: cy - Z * ct * z, d: Z };
      }).sort(function (a, b) { return b.d - a.d; });
      hits = P;
      var used = P.map(function (o) { return [o.x - 8, o.y - 8, o.x + 8, o.y + 8]; }), back = css("--win1") || "#000";
      function label(o, big) {
        var t = o.p.sys.name, tw = g.measureText(t).width, spots = [[o.x + 12, o.y], [o.x - 12 - tw, o.y], [o.x - tw / 2, o.y + 17], [o.x - tw / 2, o.y - 17]].map(function (q) { return [Math.max(4, Math.min(q[0], w - tw - 4)), Math.max(9, Math.min(q[1], hh - 9))]; });
        function free(q) { return !used.some(function (u) { return q[0] < u[2] && q[0] + tw > u[0] && q[1] - 8 < u[3] && q[1] + 8 > u[1]; }); }
        var q = spots.filter(free)[0] || (big ? spots[0] : null); if (!q) return;
        used.push([q[0], q[1] - 8, q[0] + tw, q[1] + 8]); g.textAlign = "left"; g.lineJoin = "round"; g.lineWidth = 4; g.strokeStyle = back; g.strokeText(t, q[0], q[1]); g.fillStyle = big ? text : dim; g.fillText(t, q[0], q[1]);
      }
      P.forEach(function (o) {
        var p = o.p, on = p.sys.name === sel, rad = p.centre ? 6 : p.top ? 6 : 4;
        g.strokeStyle = line; g.lineWidth = 1; g.beginPath(); g.moveTo(o.x, o.y); g.lineTo(o.x, o.f); g.stroke();
        g.fillStyle = p.centre ? text : p.mine && p.sale ? good : p.sale ? warn : p.mine ? cyan : dim;
        g.beginPath(); if (p.sale && !p.mine) g.rect(o.x - rad, o.y - rad, rad * 2, rad * 2); else if (p.base) { g.moveTo(o.x, o.y - 7); g.lineTo(o.x + 7, o.y); g.lineTo(o.x, o.y + 7); g.lineTo(o.x - 7, o.y); g.closePath(); } else g.arc(o.x, o.y, rad, 0, 7); g.fill();
        if (on || p.top) { g.strokeStyle = on ? acc : g.fillStyle; g.lineWidth = on ? 2.5 : 1.2; g.beginPath(); g.arc(o.x, o.y, rad + 5, 0, 7); g.stroke(); }
      });
      P.filter(function (o) { return o.p.centre || o.p.top || o.p.sys.name === sel; }).forEach(function (o) { label(o, true); });
      P.forEach(function (o) { if (!(o.p.centre || o.p.top || o.p.sys.name === sel)) label(o, false); });
    }
    function at(e) { var b = cv.getBoundingClientRect(), x = e.clientX - b.left, y = e.clientY - b.top, best = null, d = 16; hits.forEach(function (o) { var q = Math.hypot(o.x - x, o.y - y); if (q < d) { d = q; best = o; } }); return best && best.p.sys; }
    cv.onpointerdown = function (e) { if (e.button) return; drag = { x: e.clientX, y: e.clientY, yaw: yaw, tilt: tilt, moved: false }; try { cv.setPointerCapture(e.pointerId); } catch (x) { } };
    cv.onpointermove = function (e) {
      if (!drag) { cv.style.cursor = at(e) ? "pointer" : "grab"; return; }
      var dx = e.clientX - drag.x, dy = e.clientY - drag.y; if (Math.abs(dx) + Math.abs(dy) > 4) drag.moved = true;
      if (drag.moved) { yaw = drag.yaw - dx * 0.008; tilt = Math.max(-1.4, Math.min(1.4, drag.tilt + dy * 0.008)); redraw(); }
    };
    cv.onpointerup = function (e) { var d = drag; drag = null; if (d && !d.moved) { var s = at(e); if (s) k.pick(s); } };
    cv.onpointercancel = function () { drag = null; };
    cv.ondblclick = function (e) { var s = at(e); if (s && !(D && s.name === D.c.name)) k.centre(s); };
    cv.onkeydown = function (e) {
      var K = e.key;
      if (/^Arrow/.test(K)) { e.preventDefault(); if (K === "ArrowLeft") yaw += 0.12; if (K === "ArrowRight") yaw -= 0.12; if (K === "ArrowUp") tilt = Math.min(1.4, tilt + 0.1); if (K === "ArrowDown") tilt = Math.max(-1.4, tilt - 0.1); redraw(); }
      else if ((K === "Enter" || K === " ") && D && D.pts.length) { e.preventDefault(); var i = -1; D.pts.forEach(function (p, j) { if (p.sys.name === sel) i = j; }); k.pick(D.pts[(i + 1) % D.pts.length].sys); }   // (the next system)
    };
    if (window.ResizeObserver) new ResizeObserver(redraw).observe(box);
    new MutationObserver(redraw).observe(document.documentElement, { attributes: true, attributeFilter: ["style", "class", "data-theme"] });
    return {
      root: box,
      /** c: the middle, pts: [{ sys, centre, mine, sale, base, top }], rings: [ly], label: what a screen reader hears */
      show: function (c, pts, rings, label) {
        pts = pts.filter(function (p) { return p.sys.x != null; });
        var far = Math.max.apply(null, rings.concat([5])), q = pts.map(function (p) { return Math.hypot(p.sys.x - c.x, p.sys.y - c.y, p.sys.z - c.z); }).filter(function (d) { return d <= 100; });
        D = c.x == null ? null : { c: c, pts: pts.filter(function (p) { return Math.hypot(p.sys.x - c.x, p.sys.y - c.y, p.sys.z - c.z) <= 100; }), rings: rings, far: Math.max.apply(null, q.concat([far])) };
        cv.setAttribute("aria-label", label); box.hidden = !D; redraw();
      },
      select: function (n) { sel = n; redraw(); }, state: function () { return { yaw: yaw, tilt: tilt, hits: hits.map(function (o) { return [o.p.sys.name, Math.round(o.x), Math.round(o.y)]; }) }; }
    };
  };
})();
