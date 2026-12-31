"use strict";
// WAYPOINTS: the strip that shows while the edge of an area is driven in the SRV (feedback row 10, Dec 2026): how long the line is, what is missing in it, and
// Stop, Continue and Throw Away. The line itself is kept by Rust (waypoints/shape.rs) from the positions the game wrote; this file only shows and asks.
// Two of them exist: in the page's live strip (the List) and over the map. They are filled from the page's own reading of `wp_live`, no timer of their own.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk, tr = function (k, v) { return h.tr(k, v); }, call = function (n, a) { return h.invoke(n, a); };

  /** k: { toast(text), nameOf(id) (the place's note), changed() (something was asked: read again) } */
  window.GVWpEdge = function (k) {
    var root = mk("div", "we"), t = mk("div", "we-t"), s = mk("div", "we-s"), row = mk("div", "row"), delAt = 0, sig = "", busy = false, body = "";
    root.hidden = true; root.setAttribute("role", "status"); var words = mk("div", "we-w"); words.appendChild(t); words.appendChild(s); root.appendChild(words); root.appendChild(row);
    function btn(key, cls, fn) { var b = mk("button", "btn sm " + (cls || ""), tr("we." + key)); b.type = "button"; h.tip(b, "tip.we." + key); b.onclick = fn; row.appendChild(b); return b; }
    function ask(step, then) { if (busy) return; busy = true; call("wp_edge", { step: step, id: null }).then(function (r) { busy = false; then(r); k.changed(); }, function (e) { busy = false; k.toast(tr("we.e." + (/^(few|flat|big|place|renamed|disk)$/.test(String(e)) ? e : "place"), { body: body })); k.changed(); }); }
    btn("stop", "go map", function () { ask("stop", function (w) { k.toast(window.GVWpPlace.saved(w)); }); });
    var bGo = btn("go", "", function () { ask("go", function () {}); });
    var bDrop = btn("drop", "wm-del", function () {
      if (!delAt || Date.now() - delAt > 3000) { delAt = Date.now(); bDrop.textContent = tr("we.drop2"); setTimeout(function () { if (Date.now() - delAt >= 2900) { delAt = 0; bDrop.textContent = tr("we.drop"); } }, 3000); return; }
      delAt = 0; bDrop.textContent = tr("we.drop"); ask("drop", function () { k.toast(tr("we.t.dropped")); });
    });
    return {
      root: root,
      /** e: wp_live's "edge" (null: none is being driven), off: Waypoints is switched off, so nobody reads where you drive */
      update: function (e, off) {
        var g = e ? [e.id, e.n, e.len_m, e.open_m, e.gaps, e.gap_m, e.paused, e.away, off, k.nameOf(e.id)].join("|") : "";
        if (g === sig) return; sig = g; root.hidden = !e; if (!e) return; body = e.body;
        var D = window.GVWpPlace.dist, a = [];
        t.textContent = tr(e.paused ? "we.paused" : "we.driving", { note: k.nameOf(e.id) });
        a.push(tr("we.len", { d: D(e.len_m), n: e.n }));
        if (off) a.push(tr("we.away.off")); else if (e.paused) a.push(tr("we.p." + e.paused)); else if (e.away) a.push(tr("we.away." + e.away, { body: e.body }));
        if (e.n > 2) a.push(tr("we.open", { d: D(e.open_m) }));
        if (e.gaps) a.push(tr("we.gaps", { n: e.gaps, d: D(e.gap_m) }));
        s.textContent = a.join(" "); bGo.hidden = !e.paused; root.classList.toggle("paused", !!e.paused);
      }
    };
  };
})();
