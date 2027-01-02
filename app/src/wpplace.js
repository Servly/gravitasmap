"use strict";
// WAYPOINTS: what a place holds besides its position (feedback row 10, Dec 2026): the ring round it, the size of the area, the rigs, what is mined there, the
// density, the location's number and the shape. One editor for both views: in the map's side card, and in a small window from the list's row menu.
// All fields are optional and each goes to Rust at once (`wp_update`), as everywhere on this page. The names of the fields are Rust's (waypoints/place.rs).
// Also here: `window.GVWp.addPlace(fields)`, the one way for another page (Mining) to add a place with these fields in one step.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk, tr = function (k, v) { return h.tr(k, v); }, call = function (n, a) { return h.invoke(n, a); };
  var EXTRA = ["ring_m", "area_km2", "rigs", "mined", "density", "location_no", "shape", "spots", "scans", "mined_t", "mined_at", "body_r_m"], OLD = ["system", "body", "note", "lat", "lon", "on"];
  var RINGS = [2000, 5000, 7000];   // (an older place with another size keeps it: it shows as Custom)

  function loc() { var l = String(h.lang() || "en"); return l === "pt-br" ? "pt-BR" : l; }
  function num(x, d) { try { return x.toLocaleString(loc(), { maximumFractionDigits: d }); } catch (e) { return String(x); } }
  function dist(m) { return m < 1000 ? num(m, 0) + " m" : num(m / 1000, m < 100000 ? 2 : 0) + " km"; }
  /** an area in words of its size: three figures are more than the positions of the game hold */
  function km2(k) { return num(k, k >= 100 ? 0 : k >= 10 ? 1 : k >= 1 ? 2 : k >= 0.1 ? 3 : 4); }
  function area(k) { return k < 0.001 ? num(k * 1e6, 0) + " m²" : km2(k) + " km²"; }
  /** Rust's answer to a change becomes the place (a field that is gone there goes here) */
  function take(w, r) { if (!r) return; OLD.forEach(function (k) { if (k in r) w[k] = r[k]; }); EXTRA.forEach(function (k) { if (k in r) w[k] = r[k]; else delete w[k]; }); }
  function has(w) { return EXTRA.some(function (k) { return k !== "body_r_m" && w[k] != null; }); }
  function shapeText(w) { return !w.shape ? "" : w.shape.km2 > 0 ? tr("wq.about", { a: area(w.shape.km2) }) : tr("wq.noarea"); }
  /** the words after a shape was saved */
  function saved(w) { return w && w.shape && w.shape.km2 > 0 ? tr("we.t.saved", { a: area(w.shape.km2) }) : tr("we.t.saved0"); }
  /** one line of what the place holds: "Ring 5 km, Iridium, Rigs 4, about 3.42 km²" */
  function line(w) {
    var a = [];
    if (w.location_no) a.push(tr("wq.no") + " " + num(w.location_no, 0));
    if (w.ring_m) a.push(tr("wq.ring") + " " + dist(w.ring_m));
    if (w.mined) a.push(w.mined);
    if (w.rigs) a.push(tr("wq.rigs") + " " + num(w.rigs, 0));
    if (w.density) a.push(tr("wq.density") + ": " + tr("wq.d." + w.density));
    if (w.area_km2) a.push(tr("wq.size") + " " + km2(w.area_km2));   // (the unit is in its name)
    if (w.shape) a.push(tr("wq.shape") + ": " + shapeText(w));
    return a.join(", ");
  }

  /** k: { saved(place, field), points(place) (click the outline on the map), live() (the page's live part), toast(text), open: all fields shown at once } */
  function make(k) {
    var root = mk("div", "wq"), cur = null, F = {}, delAt = 0, open = !!k.open, other = false;   // (other: "Other" was chosen and no number is saved yet)
    function field(key, el, cls) { var l = mk("label", "wq-f " + (cls || "")); l.appendChild(mk("span", null, tr("wq." + key))); l.appendChild(el); h.tip(el, "tip.wq." + key); el.setAttribute("aria-label", tr("wq." + key)); return l; }
    function text(f, key, mode) { var i = mk("input", "txt"); i.type = "text"; i.setAttribute("data-f", f); i.autocomplete = "off"; if (mode) i.inputMode = mode; F[f] = i; return i; }
    function option(sel, v, t) { var o = mk("option", null, t); o.value = v; sel.appendChild(o); }
    function btn(key, cls, fn) { var b = mk("button", "btn sm " + (cls || ""), tr("wq." + key)); b.type = "button"; h.tip(b, "tip.wq." + key); b.onclick = fn; return b; }

    // the ring: the usual sizes, or a number
    var ring = mk("select", "sel"); option(ring, "", tr("wq.off")); RINGS.forEach(function (r) { option(ring, String(r), dist(r)); }); option(ring, "own", tr("wq.own"));
    var own = text("ring_m", "ownkm", "decimal"); own.placeholder = "km"; own.setAttribute("aria-label", tr("wq.ownkm")); h.tip(own, "tip.wq.ownkm");
    var rr = field("ring", ring, "wide"), ownw = mk("span", "wq-own"); ownw.appendChild(own); ownw.appendChild(mk("em", null, "km")); root.appendChild(rr); root.appendChild(ownw);
    // the circle as big as the way from its middle to where the player is now (feedback 31)
    var bSize = btn("tohere", "", function () { var w = cur, m = w && away(w, [w.lat, w.lon]); if (!m) return; var r = Math.round(m[0]); if (r < 10) { k.toast(tr("wq.t.ring")); return; } other = false; save("ring_m", r, null).then(function (ok) { if (ok) k.toast(tr("wq.ring") + " " + dist(r)); }); }); bSize.classList.add("wq-size"); root.appendChild(bSize);
    /** from the player to a point on the place's body: [metres, degrees], null when the player is not there */
    function away(w, p) {
      var L = k.live() || {}; if (typeof L.lat !== "number" || typeof L.lon !== "number" || !(L.radius > 0) || String(L.body || "").trim().toLowerCase() !== String(w.body || "").trim().toLowerCase()) return null;
      var q = L.raw && typeof L.raw[0] === "number" ? L.raw : [L.lat, L.lon], r = Math.PI / 180, a = q[0] * r, b = p[0] * r, o = (p[1] - q[1]) * r, s = Math.sin((b - a) / 2), t = Math.sin(o / 2);
      return [2 * L.radius * Math.asin(Math.min(1, Math.sqrt(s * s + Math.cos(a) * Math.cos(b) * t * t))), (Math.atan2(Math.sin(o) * Math.cos(b), Math.cos(a) * Math.sin(b) - Math.sin(a) * Math.cos(b) * Math.cos(o)) / r + 360) % 360];
    }
    var warn = mk("div", "wq-warn"); root.appendChild(warn);
    var more = mk("button", "btn sm wq-more", ""); more.type = "button"; h.tip(more, "tip.wq.more"); if (!k.open) root.appendChild(more);
    var box = mk("div", "wq-box"); root.appendChild(box);
    more.onclick = function () { open = !open; fold(); };
    function fold() { box.hidden = !open; if (root.classList) root.classList.toggle("open", open); more.textContent = tr(open ? "wq.less" : "wq.more"); more.setAttribute("aria-expanded", open ? "true" : "false"); }
    fold();
    // what GRAVITAS fills in by itself while you mine (waypoints/digs.rs); each can be put right. It stands over the rest, and only when there is something to say
    var auto = mk("div", "wq-auto"), got = mk("div", "wq-got"); auto.appendChild(got);
    auto.appendChild(field("mined", text("mined", "mined"), "wide"));
    auto.appendChild(field("rigs", text("rigs", "rigs", "numeric")));
    auto.appendChild(field("no", text("location_no", "no", "numeric")));
    var den = mk("div", "wq-den"), dens = {}; den.setAttribute("role", "group"); den.setAttribute("aria-label", tr("wq.density"));
    ["low", "medium", "high"].forEach(function (d) { var b = mk("button", "btn sm", tr("wq.d." + d)); b.type = "button"; h.tip(b, "tip.wq.density"); b.onclick = function () { save("density", cur && cur.density === d ? "" : d, null); }; dens[d] = b; den.appendChild(b); });
    var dl = mk("div", "wq-f wide"); dl.appendChild(mk("span", null, tr("wq.density"))); dl.appendChild(den); auto.appendChild(dl);
    root.insertBefore(auto, rr);
    var sh = mk("div", "wq-f wide"), shT = mk("div", "wq-sh"), shB = mk("div", "row"); sh.appendChild(mk("span", null, tr("wq.shape"))); sh.appendChild(shT); sh.appendChild(shB); box.appendChild(sh);
    var bDrive = btn("drive", "", function () { if (cur) startEdge(cur); }), bPts = btn("points", "", function () { if (cur) k.points(cur); });
    var bDel = btn("remove", "wm-del", function () {
      if (!cur) return;
      if (!delAt || Date.now() - delAt > 3000) { delAt = Date.now(); bDel.textContent = tr("wq.remove2"); setTimeout(function () { if (Date.now() - delAt >= 2900) { delAt = 0; bDel.textContent = tr("wq.remove"); } }, 3000); return; }
      delAt = 0; save("shape", "", null);
    });
    // where the rigs go in it (wprigs.js, feedback 22)
    var rig = window.GVWpRigs ? window.GVWpRigs({ shape: function (w, pts) { return call("wp_shape", { id: w.id, pts: pts }).then(function (r) { take(w, r); if (cur && cur.id === w.id) { cur = w; fill(); } k.saved(w, "shape"); }); }, save: function (v) { return save("spots", v, null); }, toast: k.toast, radius: function (w) { var L = k.live() || {}; return w.body_r_m || (String(L.body || "").toLowerCase() === String(w.body || "").trim().toLowerCase() ? L.radius : 0) || 0; }, from: function (w) { var L = k.live() || {}; return typeof L.lat === "number" && typeof L.lon === "number" && String(L.body || "").toLowerCase() === String(w.body || "").trim().toLowerCase() ? [L.lat, L.lon] : null; } }) : null;
    if (rig) root.insertBefore(rig.root, more.parentNode === root ? more : box);
    // the survey of the location (wpscan.js, feedback 31)
    var scan = window.GVWpScan ? window.GVWpScan.panel({ save: function (f, v) { return save(f, v, null); }, km: dist, toast: k.toast, here: function (w) { return !!away(w, [w.lat, w.lon]); },
      from: function (p) { var m = cur && away(cur, p); return m ? tr("wm.dist.line", { d: dist(m[0]), b: Math.round(m[1]) }) : ""; },
      job: function (j) { var w = cur; return call("wp_scan", { id: w.id, job: j }).then(function (r) { k.saved(w, "scans"); return r; }); } }) : null;
    if (scan) root.insertBefore(scan.root, more.parentNode === root ? more : box);
    shB.appendChild(bDrive); shB.appendChild(bPts); shB.appendChild(bDel);

    function save(f, v, el) {
      var w = cur; if (!w) return Promise.resolve(false);
      return call("wp_update", { id: w.id, field: f, value: String(v) }).then(function (r) { if (el) el.classList.remove("bad"); take(w, r); if (cur && cur.id === w.id) { cur = w; fill(); } k.saved(w, f); return true; })
        .catch(function (e) { var s = window.GVSecond && GVSecond.said(e); if (s) { k.toast(s); return false; } if (el) el.classList.add("bad"); k.toast(tr(f === "ring_m" ? "wq.t.ring" : "wp.t.badnum")); return false; });
    }
    function startEdge(w) {
      call("wp_edge", { step: "start", id: w.id }).then(function () { k.toast(tr("we.t.start")); k.saved(w, "edge"); }).catch(function (e) { k.toast(tr("we.e." + (/^(nopos|body|busy|place)$/.test(String(e)) ? e : "place"))); });
    }
    ring.onchange = function () {
      other = ring.value === "own";
      if (other) { ownw.hidden = false; own.focus(); return; }
      save("ring_m", ring.value, null);
    };
    // (metres go to Rust: "2,5" and "2.5" are both two and a half kilometres)
    own.addEventListener("change", function (e) {
      e.stopPropagation();
      var t = own.value.trim().replace(",", "."), v = /^\d+(\.\d+)?$/.test(t) ? Math.round(parseFloat(t) * 1000) : t === "" ? "" : NaN;
      if (v !== v) { own.classList.add("bad"); k.toast(tr("wq.t.ring")); return; }
      other = false;
      save("ring_m", v, own).then(function (ok) { if (ok && v) k.toast(tr("wq.ring") + " " + dist(v)); });   // (what was understood: "1,000" is one kilometre)
    });
    own.addEventListener("blur", function () { if (other && !own.value.trim()) { other = false; fill(); } });   // (left without a number: the ring is what it was)
    root.addEventListener("change", function (e) { var f = e.target.getAttribute && e.target.getAttribute("data-f"); if (f && F[f] === e.target) save(f, e.target.value, e.target); });
    root.addEventListener("keydown", function (e) { if (e.target.tagName === "INPUT") { if (e.key === "Enter") e.target.blur(); if (e.key !== "Escape") e.stopPropagation(); } });
    if (window.GVWpNames) GVWpNames(root, null);   // (what is mined there: the known goods and what you wrote before)

    function set(el, v) { if (el !== document.activeElement && el.value !== v) { el.value = v; el.classList.remove("bad"); } }
    function fill() {
      var w = cur; if (!w) return;
      var r = w.ring_m, std = r ? RINGS.indexOf(r) >= 0 : false;
      // ("Other" stays while the player is still in the list or in the box: a new position every second must not take the number away under the keys)
      var a = document.activeElement; if (a !== own && a !== ring) other = false;
      if (!other && (a !== own || std)) { set(ring, r ? (std ? String(r) : "own") : ""); ownw.hidden = !r || std; set(own, r && !std ? String(r / 1000) : ""); }
      set(F.mined, w.mined || ""); set(F.rigs, w.rigs != null ? String(w.rigs) : ""); set(F.location_no, w.location_no != null ? String(w.location_no) : ""); ["low", "medium", "high"].forEach(function (d) { dens[d].classList.toggle("on", w.density === d); dens[d].setAttribute("aria-pressed", String(w.density === d)); });
      got.textContent = w.mined_t ? tr("wq.got", { t: num(w.mined_t, 0), d: w.mined_at ? new Date(w.mined_at * 1000).toLocaleDateString(loc()) : "" }) : tr(typeof w.lat === "number" ? "wq.got.none" : "wq.got.land");
      got.classList.toggle("on", !!w.mined_t); auto.classList.toggle("bare", !(w.mined_t || w.mined || w.rigs || w.location_no || w.density));
      // a ring or a shape needs the body's size: without it nothing is drawn, and it says so
      var L = k.live() || {}, known = w.body_r_m > 0 || (L.radius > 0 && String(L.body || "").toLowerCase() === String(w.body || "").trim().toLowerCase());
      var at = typeof w.lat === "number" && typeof w.lon === "number", named = !!String(w.body || "").trim();
      var t = at && !named ? tr("wq.nobody") : (r || w.shape) && !known ? tr("wq.nosize") : r && w.body_r_m > 0 && r >= Math.PI * w.body_r_m ? tr("wq.toobig") : r && !at ? tr("wq.nopos") : "";
      warn.textContent = t; warn.hidden = !t;
      var e = L.edge, mine = !!(e && e.id === w.id);
      shT.textContent = mine ? tr("wq.driving") : w.shape ? tr(w.shape.by === "driven" ? "wq.by.driven" : "wq.by.clicked") + ", " + shapeText(w) : tr("wq.noshape");
      bDrive.disabled = !!e; bPts.disabled = mine || !at || !named; bDel.hidden = !w.shape || mine;
      bSize.disabled = !at || !away(w, [w.lat, w.lon]);
      if (scan) scan.show(w);
      if (rig) rig.show(mine ? null : w);
    }
    return {
      root: root,
      show: function (w) { if (!cur || !w || cur.id !== w.id) { delAt = 0; bDel.textContent = tr("wq.remove"); root.querySelectorAll(".bad").forEach(function (x) { x.classList.remove("bad"); }); ring.value = ""; own.value = ""; other = false; } cur = w; fill(); },
      typing: function () { var a = document.activeElement; return !!(a && a.tagName === "INPUT" && root.contains(a)); }
    };
  }

  /** The same editor in a window of its own (the list's row menu). k.closed gives the keyboard back to where it was. */
  function dialog(w, k) {
    var bg = mk("div", "modal wq-bg"), card = mk("div", "card wq-card"); bg.setAttribute("role", "dialog"); bg.setAttribute("aria-modal", "true"); bg.setAttribute("aria-label", tr("wq.title"));
    card.appendChild(mk("h2", null, tr("wq.title"))); card.appendChild(mk("p", "wq-sub", (w.note && w.note.trim() ? w.note.trim() : tr("wp.nonote")) + (w.body ? "  /  " + w.body : "")));
    // (a box that was typed in is left first: what stands in it is saved, whichever way the window closes)
    function close() { document.removeEventListener("keydown", key, true); var a = document.activeElement; if (a && card.contains(a)) a.blur(); bg.remove(); if (k.closed) k.closed(); }
    var ed = make({ open: true, live: k.live, toast: k.toast, saved: function (p, f) { k.saved(p, f); if (f === "edge") close(); }, points: function (p) { close(); k.points(p); } });
    card.appendChild(ed.root);
    var row = mk("div", "wq-end"), ok = mk("button", "btn go map", tr("wq.close")); ok.type = "button"; h.tip(ok, "tip.wq.close"); ok.onclick = close; row.appendChild(ok); card.appendChild(row);
    bg.appendChild(card); document.body.appendChild(bg);
    function key(e) {
      if (e.key === "Escape") { if (e.target.getAttribute && e.target.getAttribute("aria-expanded") === "true" && e.target.tagName === "INPUT") return; e.preventDefault(); e.stopPropagation(); close(); }
      else if (e.key === "Tab") {   // (the keyboard stays in the window)
        var a = [].filter.call(card.querySelectorAll("button,input,select"), function (x) { return !x.disabled && x.offsetParent !== null; }); if (!a.length) return;
        if (e.shiftKey && document.activeElement === a[0]) { e.preventDefault(); a[a.length - 1].focus(); } else if (!e.shiftKey && document.activeElement === a[a.length - 1]) { e.preventDefault(); a[0].focus(); }
      }
    }
    document.addEventListener("keydown", key, true);
    bg.addEventListener("pointerdown", function (e) { if (e.target === bg) { e.preventDefault(); close(); } });
    ed.show(w); var first = card.querySelector("select"); if (first) first.focus();
    return { close: close, fill: function () { ed.show(w); } };
  }

  window.GVWpPlace = { make: make, dialog: dialog, take: take, has: has, line: line, saved: saved, area: area, dist: dist };
  // For other pages (Mining): fields { system, body, lat, lon, note, ring_m, area_km2, rigs, mined, density ("low" | "medium" | "high"), location_no, shape { by, pts } },
  // all optional. Answers with the place as it was saved (its id included), or fails with the reason; then nothing was added. The Waypoints page need not be open.
  window.GVWp = window.GVWp || {};
  window.GVWp.addPlace = function (fields) { return call("wp_add_place", { place: fields || {} }); };
})();
