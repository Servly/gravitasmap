// SLINGSHOT's route on the GRAVITAS MAP: the app puts this into its own map window (WebView2 eval) and hands it the route. It is not part
// of the website. It draws the galaxy from above (x to the right, z up) with the route on it. Nothing goes back to the app, nothing is
// sent anywhere, and nothing moves by itself: it draws only when something changed or the player drags or zooms.
(function () {
  if (window.__gvRoute) return;
  var D = null, dots = null, open = false, root = null, cv = null, cx = null, back = null, btn = null, tip = null, head = null;
  var view = null, drag = null, raf = 0, backKey = "";

  var CSS = "#gvr-btn{position:fixed;right:14px;top:12px;z-index:2147482000;font:600 12px/1 system-ui,sans-serif;letter-spacing:.08em;text-transform:uppercase;color:#0b0618;background:linear-gradient(135deg,#6ae8ff,#a978ff);border:0;border-radius:99px;padding:10px 18px;cursor:pointer;box-shadow:0 6px 22px -8px #6ae8ff}" +
    "#gvr{position:fixed;inset:0;z-index:2147482001;background:#04030a;color:#e9ddff;font:13px/1.45 system-ui,sans-serif;display:none}" +
    "#gvr.on{display:block}#gvr canvas{position:absolute;inset:0;width:100%;height:100%;cursor:grab;touch-action:none}#gvr canvas.drag{cursor:grabbing}" +
    "#gvr .gvr-head{position:absolute;left:16px;top:14px;max-width:calc(100% - 32px);pointer-events:none;text-shadow:0 1px 4px #000}" +
    "#gvr .gvr-head h2{margin:0;font-size:12px;letter-spacing:.2em;color:#ff6ad5;font-weight:700}#gvr .gvr-head b{display:block;font-size:20px;margin-top:4px}#gvr .gvr-head span{display:block;color:#b9acd8}" +
    "#gvr .gvr-bar{position:absolute;right:14px;top:14px;display:flex;gap:8px}" +
    "#gvr .gvr-bar button{font:600 12px/1 system-ui,sans-serif;color:#e9ddff;background:rgba(255,255,255,.07);border:1px solid rgba(255,255,255,.18);border-radius:10px;padding:9px 14px;cursor:pointer}" +
    "#gvr .gvr-bar button:hover{background:rgba(255,255,255,.15)}" +
    "#gvr .gvr-tip{position:absolute;pointer-events:none;background:#140c26;border:1px solid rgba(106,232,255,.5);border-radius:8px;padding:6px 10px;white-space:nowrap;display:none}" +
    "#gvr .gvr-hint{position:absolute;left:16px;bottom:12px;color:#7d7199;font-size:11.5px;pointer-events:none}";

  function el(tag, cls, text) { var e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }

  function build() {
    if (root) return;
    var st = el("style"); st.textContent = CSS; document.head.appendChild(st);
    btn = el("button", null, ""); btn.id = "gvr-btn"; btn.type = "button"; btn.onclick = function () { show(true); }; document.body.appendChild(btn);
    root = el("div"); root.id = "gvr";
    cv = el("canvas"); root.appendChild(cv); cx = cv.getContext("2d");
    head = el("div", "gvr-head"); root.appendChild(head);
    var bar = el("div", "gvr-bar"); root.appendChild(bar);
    ["near", "fit", "close"].forEach(function (k) {
      var b = el("button", null, ""); b.type = "button"; b.dataset.k = k; bar.appendChild(b);
      b.onclick = function () { if (k === "close") show(false); else if (k === "fit") { fit(); ask(); } else { near(); ask(); } };
    });
    tip = el("div", "gvr-tip"); root.appendChild(tip);
    root.appendChild(el("div", "gvr-hint"));
    document.body.appendChild(root);
    cv.addEventListener("pointerdown", function (e) { if (e.button !== 0) return; drag = { x: e.clientX, y: e.clientY }; cv.setPointerCapture(e.pointerId); cv.classList.add("drag"); tip.style.display = "none"; });
    cv.addEventListener("pointermove", function (e) {
      if (drag && view) { view.x -= (e.clientX - drag.x) / view.k; view.z += (e.clientY - drag.y) / view.k; drag = { x: e.clientX, y: e.clientY }; ask(); } else hover(e.clientX, e.clientY);
    });
    cv.addEventListener("pointerup", function () { drag = null; cv.classList.remove("drag"); });
    cv.addEventListener("pointercancel", function () { drag = null; cv.classList.remove("drag"); });
    cv.addEventListener("pointerleave", function () { tip.style.display = "none"; });
    cv.addEventListener("wheel", function (e) {
      if (!view) return;
      e.preventDefault();
      var w = cv.clientWidth, h = cv.clientHeight, px = e.clientX - w / 2, py = e.clientY - h / 2;
      var wx = view.x + px / view.k, wz = view.z - py / view.k;
      view.k = Math.max(0.002, Math.min(4, view.k * Math.pow(1.0015, -e.deltaY)));
      view.x = wx - px / view.k; view.z = wz + py / view.k; tip.style.display = "none"; ask();
    }, { passive: false });
    // (the site's own keys do not act behind this view)
    window.addEventListener("keydown", function (e) { if (!open) return; e.stopPropagation(); if (e.key === "Escape") show(false); }, true);
    window.addEventListener("resize", function () { if (open) ask(); });
  }

  function show(on) {
    if (!D) on = false;
    open = on; if (!root) return;
    root.classList.toggle("on", on); btn.style.display = D && !on ? "" : "none";
    if (on) { if (!view) fit(); ask(); }
  }

  // the whole route, with the ship, in the middle
  function fit() {
    if (!D) return;
    var p = D.stops.slice(); if (D.from) p.push(D.from); if (D.here) p.push(D.here);
    var x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9;
    p.forEach(function (s) { x0 = Math.min(x0, s.x); x1 = Math.max(x1, s.x); z0 = Math.min(z0, s.z); z1 = Math.max(z1, s.z); });
    var w = cv.clientWidth || window.innerWidth, h = cv.clientHeight || window.innerHeight;
    var k = Math.min((w - 140) / Math.max(x1 - x0, 200), (h - 220) / Math.max(z1 - z0, 200));
    view = { x: (x0 + x1) / 2, z: (z0 + z1) / 2, k: Math.max(0.002, Math.min(4, k)) };
  }
  // close up: the ship and the next few stops
  function near() {
    if (!D || !D.here) return fit();
    var far = 400;
    D.stops.slice(D.next, D.next + 4).forEach(function (s) { far = Math.max(far, Math.abs(s.x - D.here.x), Math.abs(s.z - D.here.z)); });
    var h = Math.min(cv.clientWidth || window.innerWidth, cv.clientHeight || window.innerHeight);
    view = { x: D.here.x, z: D.here.z, k: Math.max(0.002, Math.min(4, (h / 2 - 70) / far)) };
  }

  function ask() { if (open && !raf) raf = requestAnimationFrame(function () { raf = 0; draw(); }); }
  function sx(x, w) { return w / 2 + (x - view.x) * view.k; }
  function sz(z, h) { return h / 2 - (z - view.z) * view.k; }

  // the galaxy behind the route: the neutron stars, on a canvas of its own, drawn again only when the view moved
  function backdrop(w, h, dpr) {
    var key = [w, h, dpr, view.x.toFixed(1), view.z.toFixed(1), view.k.toFixed(5), dots ? dots.length : 0].join();
    if (key === backKey && back) return;
    backKey = key;
    if (!back) back = document.createElement("canvas");
    back.width = w * dpr; back.height = h * dpr;
    var g = back.getContext("2d"); g.setTransform(dpr, 0, 0, dpr, 0, 0);
    g.fillStyle = "#04030a"; g.fillRect(0, 0, w, h);
    if (!dots) return;
    g.fillStyle = "rgba(122,140,255,.38)";
    var s = view.k > 0.05 ? 2 : 1.2;
    for (var i = 0; i < dots.length; i += 2) {
      var X = sx(dots[i] * 4, w), Y = sz(dots[i + 1] * 4, h);
      if (X >= 0 && X < w && Y >= 0 && Y < h) g.fillRect(X, Y, s, s);
    }
  }

  function draw() {
    if (!D || !view) return;
    var dpr = window.devicePixelRatio || 1, w = cv.clientWidth, h = cv.clientHeight;
    if (cv.width !== Math.round(w * dpr) || cv.height !== Math.round(h * dpr)) { cv.width = Math.round(w * dpr); cv.height = Math.round(h * dpr); }
    backdrop(w, h, dpr);
    cx.setTransform(1, 0, 0, 1, 0, 0); cx.drawImage(back, 0, 0);
    cx.setTransform(dpr, 0, 0, dpr, 0, 0);
    var st = D.stops, next = D.next;
    function path(from, to, col, width, dash) {
      cx.beginPath(); cx.setLineDash(dash || []); cx.strokeStyle = col; cx.lineWidth = width;
      var first = from === 0 ? D.from : st[from - 1];
      var began = false;
      if (first) { cx.moveTo(sx(first.x, w), sz(first.z, h)); began = true; }
      for (var i = from; i < to; i++) { var X = sx(st[i].x, w), Y = sz(st[i].z, h); if (began) cx.lineTo(X, Y); else { cx.moveTo(X, Y); began = true; } }
      cx.stroke(); cx.setLineDash([]);
    }
    cx.lineJoin = "round";
    path(0, Math.min(next, st.length), "rgba(150,135,180,.55)", 1.5);
    if (next < st.length) { path(next, st.length, "rgba(106,232,255,.22)", 6); path(next, st.length, "#6ae8ff", 1.8); }
    var dot = view.k > 0.03 ? 3.5 : 2.2;
    st.forEach(function (s, i) {
      var X = sx(s.x, w), Y = sz(s.z, h); if (X < -20 || Y < -20 || X > w + 20 || Y > h + 20) return;
      cx.beginPath(); cx.arc(X, Y, dot, 0, 6.2832); cx.fillStyle = i < next ? "#6d6288" : s.nt ? "#7fc4ff" : "#ffd28a"; cx.fill();
    });
    function label(text, X, Y, col, bold) {
      cx.font = (bold ? "700 " : "500 ") + "12px system-ui,sans-serif"; cx.textBaseline = "middle";
      var tw = cx.measureText(text).width, left = X + 14 + tw > w;
      cx.fillStyle = "rgba(4,3,10,.82)"; cx.fillRect(left ? X - 17 - tw : X + 11, Y - 10, tw + 8, 20);
      cx.fillStyle = col; cx.fillText(text, left ? X - 13 - tw : X + 15, Y);
    }
    function ring(X, Y, r, col, wd) { cx.beginPath(); cx.arc(X, Y, r, 0, 6.2832); cx.strokeStyle = col; cx.lineWidth = wd; cx.stroke(); }
    var last = st[st.length - 1];
    if (D.from) { ring(sx(D.from.x, w), sz(D.from.z, h), 5, "#b9acd8", 1.5); }
    if (last) { var LX = sx(last.x, w), LY = sz(last.z, h); ring(LX, LY, 8, "#ff6ad5", 2.2); ring(LX, LY, 3, "#ff6ad5", 2); label(last.n, LX, LY, "#ff9be3", true); }
    if (next < st.length) { var s = st[next], NX = sx(s.x, w), NY = sz(s.z, h); ring(NX, NY, 9, "#3ddc84", 2.2); if (s !== last) label(s.n, NX, NY + (D.here && Math.abs(NY - sz(D.here.z, h)) < 22 ? 22 : 0), "#8dffc0", true); }
    if (D.here) {
      var X = sx(D.here.x, w), Y = sz(D.here.z, h);
      ring(X, Y, 7, "#ff9a3c", 2.5);
      cx.beginPath(); [[0, -14, 0, -9], [0, 9, 0, 14], [-14, 0, -9, 0], [9, 0, 14, 0]].forEach(function (l) { cx.moveTo(X + l[0], Y + l[1]); cx.lineTo(X + l[2], Y + l[3]); });
      cx.strokeStyle = "#ff9a3c"; cx.lineWidth = 2; cx.stroke();
      label(D.here.n, X, Y - (next < st.length && Math.abs(Y - sz(st[next].z, h)) < 22 ? 20 : 0), "#ffc48a", false);
    }
    // a ruler: how far a length on the screen is
    var ly = [100, 500, 1000, 5000, 10000, 25000].filter(function (v) { return v * view.k <= 180; }).pop() || 100;
    var rx = w - 24 - ly * view.k, ry = h - 22;
    cx.strokeStyle = "#8a7fae"; cx.lineWidth = 1.5; cx.beginPath(); cx.moveTo(rx, ry - 4); cx.lineTo(rx, ry); cx.lineTo(w - 24, ry); cx.lineTo(w - 24, ry - 4); cx.stroke();
    cx.fillStyle = "#8a7fae"; cx.font = "11px system-ui,sans-serif"; cx.textAlign = "right"; cx.textBaseline = "bottom"; cx.fillText(ly.toLocaleString() + " " + (D.unit || "ly"), w - 24, ry - 6); cx.textAlign = "left";
  }

  function hover(mx, my) {
    if (!D || !view) return;
    var w = cv.clientWidth, h = cv.clientHeight, best = -1, bd = 144;
    D.stops.forEach(function (s, i) { var dx = sx(s.x, w) - mx, dy = sz(s.z, h) - my, d = dx * dx + dy * dy; if (d < bd) { bd = d; best = i; } });
    if (best < 0) { tip.style.display = "none"; return; }
    var s = D.stops[best];
    tip.textContent = (best + 1) + "/" + D.stops.length + " · " + s.n + (s.j ? " · " + s.jt : "");
    tip.style.display = "block";
    tip.style.left = Math.min(mx + 14, w - tip.offsetWidth - 8) + "px"; tip.style.top = Math.min(my + 14, h - tip.offsetHeight - 8) + "px";
  }

  window.__gvRoute = {
    // the galaxy's dots: base64 of pairs of 16-bit x, z in units of 4 ly
    dots: function (b64) {
      var bin = atob(b64), n = bin.length, u = new Uint8Array(n);
      for (var i = 0; i < n; i++) u[i] = bin.charCodeAt(i);
      dots = new Int16Array(u.buffer, 0, Math.floor(n / 4) * 2); backKey = ""; ask();
    },
    // d = null: no route (the button goes away)
    set: function (d, openNow) {
      build();
      var other = !D || !d || D.id !== d.id;
      D = d;
      if (!D) { view = null; show(false); btn.style.display = "none"; return; }
      var tips = D.tip || {};
      btn.textContent = D.t.open; btn.title = tips.open || ""; head.textContent = "";
      head.appendChild(el("h2", null, "SLINGSHOT"));
      head.appendChild(el("b", null, D.title)); head.appendChild(el("span", null, D.sub)); if (D.sub2) head.appendChild(el("span", null, D.sub2));
      root.querySelectorAll(".gvr-bar button").forEach(function (b) { b.textContent = D.t[b.dataset.k]; b.title = tips[b.dataset.k] || ""; });
      root.querySelector(".gvr-hint").textContent = D.t.hint;
      if (other) view = null;
      if (openNow) show(true); else if (open) { if (!view) fit(); ask(); } else btn.style.display = "";
    },
    state: function () { return { open: open, has: !!D }; }
  };
})();
