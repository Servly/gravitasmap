"use strict";
// WAYPOINTS' page (app 0.9.85): the places you saved on planets and moons. Rust (waypoints/) keeps the list in the app's own data folder and
// follows the game's Status.json (read only); this page shows it, edits it and sends what the player asks. The list is virtual: only the rows
// on screen exist, so thousands of places cost nothing. Distances here are worked out in this page from the live position (the same
// great-circle formula as waypoints/geo.rs, a test in Rust keeps the two numbers equal), so they follow the game's position while the page is open.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk;
  var tr = function (k, v) { return h.tr(k, v); };
  var call = function (n, a) { return h.invoke(n, a); };
  var FALLBACK_R = 1000000;          // (the radius geo.rs uses while the game gave none)
  var ROW = 46, ROW_NARROW = 84, NARROW_AT = 960;

  var DATA = [], LIVE = {}, view = [], guided = null;
  var flt = "all", sortBy = "new", query = "";
  var lastRevDrawn = -1, dirty = false;
  function typing() { var a = document.activeElement; return !!(a && el && el.rows.contains(a)); }
  var el = null, keyText = "", busy = false, lastRev = -1, lastSig = "", poll = 0;

  function loc() { var l = String(h.lang() || "en"); return l === "pt-br" ? "pt-BR" : l; }
  function num(n) { try { return Math.round(n).toLocaleString(loc()); } catch (e) { return String(Math.round(n)); } }
  function toast(m) { h.toast(m); }
  function btn(text, tipKey, cls, fn) { var b = mk("button", "btn " + (cls || ""), text); b.type = "button"; h.tip(b, tipKey); if (fn) b.onclick = fn; return b; }
  function same(a, b) { return String(a || "").toLowerCase() === String(b || "").toLowerCase(); }
  function byId(id) { for (var i = 0; i < DATA.length; i++) if (DATA[i].id === id) return DATA[i]; return null; }
  function hasPos(w) { return typeof w.lat === "number" && typeof w.lon === "number" && isFinite(w.lat) && isFinite(w.lon); }
  function fixed() { return LIVE && typeof LIVE.lat === "number" && typeof LIVE.lon === "number"; }

  // ---- the maths: the great-circle distance (haversine) and the straight way from a height, as geo.rs does them ----
  // from a height the way to a place is the straight line, round the ball's edge when it is below the horizon
  function straight(R, ground, alt) {
    if (!(alt > 0)) return ground;
    var th = Math.min(ground / R, Math.PI), dip = Math.acos(Math.min(1, R / (R + alt)));
    if (th <= dip) { var s = Math.sin(th / 2); return Math.sqrt(alt * alt + 4 * R * (R + alt) * s * s); }
    return Math.sqrt(alt * (2 * R + alt)) + R * (th - dip);
  }
  window.GVWpStraight = straight;
  function dist(w) {
    if (!fixed() || !hasPos(w) || !same(w.body, LIVE.body)) return null;
    var R = LIVE.radius > 0 ? LIVE.radius : FALLBACK_R, k = Math.PI / 180;
    var dl = (w.lat - LIVE.lat) * k, dn = (w.lon - LIVE.lon) * k;
    var a = Math.sin(dl / 2) * Math.sin(dl / 2) + Math.cos(LIVE.lat * k) * Math.cos(w.lat * k) * Math.sin(dn / 2) * Math.sin(dn / 2);
    return straight(R, 2 * R * Math.asin(Math.min(1, Math.sqrt(a))), LIVE.fly ? LIVE.alt : 0);
  }
  function fmtD(m) {
    if (m < 1000) return num(m) + " m";
    var km = m / 1000, d = km < 10 ? 2 : km < 100 ? 1 : 0;
    try { return km.toLocaleString(loc(), { minimumFractionDigits: d, maximumFractionDigits: d }) + " km"; } catch (e) { return km.toFixed(d) + " km"; }
  }
  function onBody(w) { return fixed() && same(w.body, LIVE.body); }

  // ---- reading Rust ----
  function loadAll() {
    return call("wp_all").then(function (r) { DATA = (r && r.items) || []; lastRev = r ? r.rev : -1; }).catch(function () {});
  }
  function loadLive() {
    return call("wp_live").then(function (r) { LIVE = r || {}; guided = LIVE.guide != null ? LIVE.guide : null; }).catch(function () {});
  }
  function refresh(all) {
    var p = all ? loadAll() : Promise.resolve();
    return p.then(loadLive).then(function () { if (el && el.root.isConnected) { lastSig = sigOf(); lastRevDrawn = LIVE.rev; strip(); rebuild(); } });
  }
  // what the page asked for after its own change: the list is already as Rust has it, only the live part is read again
  function live2() { return loadLive().then(function () { lastRev = LIVE.rev; lastRevDrawn = LIVE.rev; lastSig = sigOf(); strip(); distOnly(); }); }
  function edgeSig() { var e = LIVE.edge; return e ? [e.id, e.n, e.paused, e.away, LIVE.mode].join(",") : ""; }
  function sigOf() { return [edgeSig(), LIVE.rev, LIVE.lat, LIVE.lon, LIVE.body, LIVE.scope, LIVE.guide, LIVE.system, LIVE.radius, LIVE.alt, LIVE.fly].join("|"); }
  // every 0.4 s while the page shows (nothing else is running for it): the live part is read, the rest only when something moved
  function tick() {
    if (busy) return;
    busy = true;
    loadLive().then(function () {
      var s = sigOf(); if (s === lastSig) return "same";
      lastSig = s;
      return LIVE.rev !== lastRev ? loadAll() : null;
    }).then(function (r) {
      busy = false;
      if (r === "same" || !el || !el.root.isConnected) return;
      strip(); if (dlg) dlg.fill();
      // (a change made elsewhere, a key in the game: the rows are built again, but never under a box the player is typing in: that waits for the box to be left)
      if (LIVE.rev !== lastRevDrawn) { if (typing()) { dirty = true; distOnly(); } else { lastRevDrawn = LIVE.rev; rebuild(); } } else softRows();
    }).catch(function () { busy = false; });
  }

  // ---- the live strip ----
  function strip() {
    var on = fixed();
    el.live.classList.toggle("off", !on);
    el.dot.className = "dot" + (on ? " on" : "");
    el.lbl.textContent = tr(on ? "wp.live.on" : "wp.live.off");
    el.where.textContent = on ? (LIVE.system ? LIVE.system + "  /  " : "") + LIVE.body : tr("wp.where.none");
    el.save.disabled = !on; el.save.style.opacity = on ? "" : ".45";
    el.nums.textContent = "";
    if (on) {
      [["wp.lat", LIVE.lat.toFixed(6)], ["wp.lon", LIVE.lon.toFixed(6)], ["wp.heading", LIVE.heading != null ? Math.round(LIVE.heading) + "°" : "-"], ["wp.alt", LIVE.alt != null ? num(LIVE.alt) + " m" : "-"]].forEach(function (x) {
        var s = mk("span", null, tr(x[0]) + " "); s.appendChild(mk("b", null, x[1])); el.nums.appendChild(s);
      });
    } else el.nums.appendChild(mk("span", null, tr("wp.nums.hint")));
    var g = guided != null ? byId(guided) : null, d = g && dist(g);
    el.guide.textContent = g && d !== null ? tr("wp.guided", { note: g.note || tr("wp.nonote"), dist: fmtD(d) }) : "";
    el.key.textContent = keyText;
    el.key.hidden = !keyText;
    if (el.edge) el.edge.update(viewNow === "map" ? null : LIVE.edge, LIVE.mode === false);   // (over the map there is one too)
  }

  // ---- the list ----
  function rebuild() {
    var q = query.trim().toLowerCase();
    view = DATA.filter(function (w) {
      if (flt === "body" && !(LIVE.scope ? same(w.body, LIVE.scope) : same(w.body, LIVE.body))) return false;
      if (flt === "sys" && !same(w.system, LIVE.system)) return false;
      return !q || (w.note + " " + w.system + " " + w.body + " " + (w.mined || "")).toLowerCase().indexOf(q) >= 0;
    });
    if (sortBy === "new") view.sort(function (a, b) { return (b.added - a.added) || (b.id - a.id); });
    else if (sortBy === "sys") view.sort(function (a, b) { return a.system.localeCompare(b.system) || a.body.localeCompare(b.body) || (a.id - b.id); });
    else view.sort(function (a, b) { var x = dist(a), y = dist(b); return ((x === null) - (y === null)) || (x - y) || (b.added - a.added); });
    el.cnt.textContent = view.length === DATA.length ? tr(DATA.length === 1 ? "wp.count1" : "wp.count", { n: num(DATA.length) }) : tr("wp.count.of", { n: num(view.length), m: num(DATA.length) });
    el.sp.style.height = view.length * rowH() + "px";
    paint();
  }
  function rowH() { return el.lb.classList.contains("narrow") ? ROW_NARROW : ROW; }
  function esc(s) { return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;"); }
  function rowHtml(w) {
    var d = dist(w), g = w.id === guided, bad = function (v, lim) { return v != null && !(isFinite(v) && Math.abs(v) <= lim); };
    var T_ = function (k) { return esc(tr(k)); }, P = window.GVWpPlace;
    return '<div class="wp-row' + (g ? " guided" : "") + (w.on ? "" : " off") + '" data-id="' + w.id + '">' +
      '<button class="sw" role="switch" aria-checked="' + w.on + '" data-a="on" title="' + T_("tip.wp.r.on") + '" aria-label="' + T_("wp.h.on") + '"></button>' +
      '<button class="wp-ib' + (g ? " on" : "") + '" data-a="go" title="' + T_("tip.wp.r.go") + '" aria-label="' + T_("tip.wp.r.go") + '"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/></svg></button>' +
      '<input class="wp-cell" data-f="system" value="' + esc(w.system) + '" placeholder="' + T_("wp.h.system") + '" title="' + T_("tip.wp.r.sys") + '" aria-label="' + T_("wp.h.system") + '">' +
      '<input class="wp-cell" data-f="body" value="' + esc(w.body) + '" placeholder="' + T_("wp.h.body") + '" title="' + T_("tip.wp.r.body") + '" aria-label="' + T_("wp.h.body") + '">' +
      '<input class="wp-cell" data-f="note" value="' + esc(w.note) + '" placeholder="' + T_("wp.ph.note") + '" title="' + T_("tip.wp.r.note") + '" aria-label="' + T_("wp.h.note") + '">' +
      '<input class="wp-cell num' + (bad(w.lat, 90) ? " bad" : "") + '" data-f="lat" value="' + (w.lat != null ? w.lat : "") + '" placeholder="' + T_("wp.lat") + '" title="' + T_("tip.wp.r.lat") + '" aria-label="' + T_("wp.lat") + '">' +
      '<input class="wp-cell num' + (bad(w.lon, 180) ? " bad" : "") + '" data-f="lon" value="' + (w.lon != null ? w.lon : "") + '" placeholder="' + T_("wp.lon") + '" title="' + T_("tip.wp.r.lon") + '" aria-label="' + T_("wp.lon") + '">' +
      '<span class="wp-dist' + (d !== null && d < 500 ? " near" : "") + '" title="' + T_("tip.wp.r.dist") + '">' + (d === null ? "-" : fmtD(d)) + '</span>' +
      '<button class="wp-ib' + (P && P.has(w) ? " has" : "") + '" data-a="more" title="' + (P && P.has(w) ? esc(P.line(w)) + "\n" : "") + T_("tip.wp.r.more") + '" aria-label="' + T_("tip.wp.r.more") + '"><svg viewBox="0 0 24 24"><circle cx="5" cy="12" r="1.3"/><circle cx="12" cy="12" r="1.3"/><circle cx="19" cy="12" r="1.3"/></svg></button></div>';
  }
  function paint() {
    var rh = rowH(), top = el.vp.scrollTop, hh = el.vp.clientHeight || 400;
    var a = Math.max(0, Math.floor(top / rh) - 5), b = Math.min(view.length, Math.ceil((top + hh) / rh) + 5), s = "";
    // (a box being typed in keeps its row: the rows are not rebuilt under the player's hand)
    for (var i = a; i < b; i++) s += rowHtml(view[i]);
    if (!view.length) s = '<div class="wp-empty">' + esc(tr(DATA.length ? "wp.empty.match" : "wp.empty.none")) + "</div>";
    el.rows.style.transform = "translateY(" + a * rh + "px)"; el.rows.innerHTML = s;
  }
  // a new position or guide: the numbers in the rows on screen change, the rows and the box being typed in stay as they are
  function softRows() {
    if (flt === "body" || flt === "sys" || sortBy === "near") { if (typing()) { distOnly(); return; } rebuild(); return; }
    distOnly();
  }
  function distOnly() {
    var rs = el.rows.querySelectorAll(".wp-row");
    for (var i = 0; i < rs.length; i++) {
      var w = byId(+rs[i].getAttribute("data-id")); if (!w) continue;
      var d = dist(w), s = rs[i].querySelector(".wp-dist"), g = w.id === guided;
      s.textContent = d === null ? "-" : fmtD(d); s.classList.toggle("near", d !== null && d < 500);
      rs[i].classList.toggle("guided", g); rs[i].querySelector('[data-a="go"]').classList.toggle("on", g);
    }
  }

  // ---- editing: each change goes to Rust at once, the file is saved there ----
  function setField(w, f, v, input) {
    return call("wp_update", { id: w.id, field: f, value: v }).then(function (r) {
      if (r) { w.system = r.system; w.body = r.body; w.note = r.note; w.lat = r.lat; w.lon = r.lon; w.on = r.on; if (window.GVWpPlace) GVWpPlace.take(w, r); }
      if (input) input.classList.remove("bad");
      return true;
    }).catch(function (e) { if (farSaid(e)) return false; if (input) input.classList.add("bad"); toast(tr("wp.t.badnum")); return false; });
  }
  function onChange(e) {
    var r = e.target.closest && e.target.closest(".wp-row"); if (!r || !e.target.getAttribute("data-f")) return;
    var w = byId(+r.getAttribute("data-id")), f = e.target.getAttribute("data-f"); if (!w) return;
    setField(w, f, e.target.value, e.target).then(function (ok) {
      if (!ok) return;
      if (f === "lat" || f === "lon") { var o = r.querySelector('[data-f="' + (f === "lat" ? "lon" : "lat") + '"]'); if (o) o.classList.toggle("bad", o.value.trim() !== "" && !(isFinite(+o.value.replace(",", ".")))); }
      live2();
    });
  }
  function onPaste(e) {
    var f = e.target.getAttribute && e.target.getAttribute("data-f"); if (f !== "lat" && f !== "lon") return;
    var text = (e.clipboardData || window.clipboardData).getData("text"), r = e.target.closest(".wp-row"), w = byId(+r.getAttribute("data-id"));
    if (!w || !text) return;
    // (the same reader as the file import: Rust says whether the text is exactly one position, a plain number is left to the box)
    e.preventDefault();
    call("wp_parse", { text: text }).then(function (p) {
      if (!p) { e.target.value = text.trim(); e.target.dispatchEvent(new Event("change", { bubbles: true })); return; }
      return setField(w, "lat", String(p[0]), null).then(function () { return setField(w, "lon", String(p[1]), null); }).then(function () {
        r.querySelector('[data-f="lat"]').value = w.lat; r.querySelector('[data-f="lon"]').value = w.lon;
        r.querySelector('[data-f="lat"]').classList.remove("bad"); r.querySelector('[data-f="lon"]').classList.remove("bad");
        toast(tr("wp.t.filled", { lat: w.lat, lon: w.lon })); live2();
      });
    }).catch(function () {});
  }
  function onClick(e) {
    var b = e.target.closest && e.target.closest("button"); if (!b) return;
    var r = b.closest(".wp-row"), w = r && byId(+r.getAttribute("data-id")), a = b.getAttribute("data-a"); if (!w) return;
    if (a === "on") {
      var on = b.getAttribute("aria-checked") !== "true";
      setField(w, "on", on ? "true" : "false").then(function () { b.setAttribute("aria-checked", w.on); r.classList.toggle("off", !w.on); live2(); });
    } else if (a === "go") {
      if (!onBody(w) && guided !== w.id) { toast(tr("wp.t.notbody")); return; }
      call("wp_set_guide", { id: guided === w.id ? null : w.id }).then(function () { return live2(); }).catch(function () { toast(tr("wp.t.notbody")); });
    } else if (a === "more") menu(b, w);
  }
  function closeMenu() { var m = document.getElementById("wpm"); if (m) m.remove(); }
  function menu(b, w) {
    closeMenu();
    var m = mk("div", "wp-menu"); m.id = "wpm";
    [["area", "wp.m.area", "tip.wp.m.area", ""], ["here", "wp.m.here", "tip.wp.m.here", ""], ["dup", "wp.m.dup", "tip.wp.m.dup", ""], ["del", "wp.m.del", "tip.wp.m.del", "wp-del"]].forEach(function (x) {
      var i = mk("button", x[3], tr(x[1])); i.type = "button"; h.tip(i, x[2]); i.setAttribute("data-m", x[0]); m.appendChild(i);
    });
    var rc = b.getBoundingClientRect(); m.style.left = Math.max(8, rc.right - 240) + "px"; m.style.top = Math.max(8, Math.min(innerHeight - 188, rc.bottom + 4)) + "px";
    document.body.appendChild(m);
    m.onclick = function (e) {
      var k = e.target.getAttribute && e.target.getAttribute("data-m"); if (!k) return;
      // (the edge of this place is being driven: Delete takes that line along, so it says so and asks once more. The click must not close the menu.)
      var drove = k === "del" && LIVE.edge && LIVE.edge.id === w.id;
      if (drove && !e.target.classList.contains("sure")) { e.stopPropagation(); e.target.classList.add("sure"); e.target.textContent = tr("we.del"); return; }
      closeMenu();
      if (k === "area" && window.GVWpPlace) {
        // (the row says what the place holds: painted again when the window closes, and once more when its last box is saved after that)
        var row = function () { if (dlg || !el || !el.root.isConnected || viewNow !== "list" || typing() && document.activeElement.tagName === "INPUT") return; paint(); var i = el.rows.querySelector('[data-id="' + w.id + '"] [data-a="more"]'); if (i) i.focus({ preventScroll: true }); };
        dlg = GVWpPlace.dialog(w, { live: function () { return LIVE; }, toast: toast, saved: function (p) { var q = byId(p.id); if (q && q !== p) GVWpPlace.take(q, p); row(); live2(); }, closed: function () { dlg = null; row(); },
          points: function (p) { setView("map"); if (map) map.points(p.id); } });
      }
      if (k === "here") call("wp_use_here", { id: w.id }).then(function (r) { if (r) { w.system = r.system; w.body = r.body; w.lat = r.lat; w.lon = r.lon; if (window.GVWpPlace) GVWpPlace.take(w, r); } toast(tr("wp.t.here")); rebuild(); }).catch(function () { toast(tr("wp.t.nopos")); });
      if (k === "dup") call("wp_dup", { id: w.id }).then(function () { return refresh(true); }).catch(farSaid);
      if (k === "del") call("wp_delete", { id: w.id }).then(function () { toast(tr(drove ? "we.t.deleted" : "wp.t.deleted")); return refresh(true); });
    };
    setTimeout(function () { document.addEventListener("click", closeMenu, { once: true }); });
  }
  // (a second screen: the gaming PC did not do it, and said why)
  function farSaid(e) { var s = window.GVSecond && GVSecond.said(e); if (s) toast(s); return !!s; }
  function addEmpty() {
    call("wp_add").then(function (w) {
      if (!w) return;
      DATA.unshift(w); flt = "all"; sortBy = "new"; query = ""; el.q.value = ""; el.sort.value = "new"; tabs();
      return live2().then(function () { rebuild(); el.vp.scrollTop = 0; paint(); var i = el.rows.querySelector('[data-id="' + w.id + '"] [data-f="system"]'); if (i) i.focus(); });
    }).catch(farSaid);
  }
  function saveHere() {
    if (!fixed()) { toast(tr("wp.t.nopos")); return; }
    call("wp_save_here").then(function (w) {
      if (!w) return;
      DATA.unshift(w); flt = "all"; sortBy = "new"; query = ""; el.q.value = ""; el.sort.value = "new"; tabs();
      return live2().then(function () { rebuild(); el.vp.scrollTop = 0; paint(); var i = el.rows.querySelector('[data-id="' + w.id + '"] [data-f="note"]'); if (i) { i.focus(); i.select(); } toast(tr("wp.t.saved")); });
    }).catch(function (e) { if (!farSaid(e)) toast(tr("wp.t.nopos")); });
  }

  // ---- import and export ----
  function doImport(file) {
    if (!file) return;
    var rd = new FileReader();
    rd.onload = function () {
      call("wp_import", { text: String(rd.result || "") }).then(function (r) {
        if (!r || (!r.added && !r.already)) { toast(tr("wp.t.badfile")); return; }
        toast(tr("wp.t.imported", { n: num(r.added || 0), a: num(r.already || 0), b: num(r.bad || 0) }) + (r.filled ? " " + tr("wp.t.filled2", { n: num(r.filled) }) : "")); return refresh(true);
      }).catch(function () { toast(tr("wp.t.badfile")); });
    };
    rd.onerror = function () { toast(tr("wp.t.badfile")); };
    rd.readAsText(file);
  }
  function doExport() {
    call("wp_export", { kind: "csv" }).then(function (text) {
      return call("save_text_file", { kind: "waypoints", text: text });
    }).then(function (path) { toast(tr("wp.t.exported", { n: num(DATA.length), path: path })); }).catch(function (e) { toast(String(e || tr("wp.t.badfile"))); });
  }

  // ---- the two views ----
  var map = null, viewNow = "list", dlg = null;   // (dlg: the ring and area window while it is open)
  function setView(v) {
    viewNow = v;
    el.vtabs.forEach(function (x) { x[1].classList.toggle("on", x[0] === v); x[1].setAttribute("aria-selected", x[0] === v ? "true" : "false"); });
    var m = v === "map" && window.GVWpMap;
    el.bar.hidden = el.lb.hidden = !!m; el.mapHost.hidden = !m;
    if (el.edge) el.edge.update(m ? null : LIVE.edge, LIVE.mode === false);
    if (m) {
      if (window.innerHeight < 900) el.vtabs[0][1].scrollIntoView({ block: "start" });   // (a short window: the map first, not the live strip above it)
      if (!map) map = GVWpMap.mount(el.mapHost, { h: h, tr: tr, call: call, toast: toast, data: function () { return DATA; }, rev: function () { return lastRev; }, reload: loadAll });
      map.show();
    } else {
      if (map) map.hide();
      if (v === "list") { rebuild(); paint(); }
    }
  }
  // ---- the page ----
  function tabs() { el.tabs.forEach(function (b) { b.classList.toggle("on", b.getAttribute("data-f") === flt); b.setAttribute("aria-selected", b.getAttribute("data-f") === flt ? "true" : "false"); }); }
  function build(p) {
    if (map) { map.hide(); map = null; }   // (the page is built again, a new language: the old map's host is gone)
    viewNow = "list";
    var root = mk("div", "wp-page"); p.appendChild(root);
    el = { root: root };
    // the live strip
    var live = mk("div", "card wp-live"); el.live = live; root.appendChild(live);
    var l = mk("div", "l"); live.appendChild(l);
    var nowl = mk("div", "nowl"); el.dot = mk("span", "dot"); el.lbl = mk("span"); nowl.appendChild(el.dot); nowl.appendChild(el.lbl); l.appendChild(nowl);
    el.where = mk("div", "where"); el.nums = mk("div", "nums"); el.guide = mk("div", "wp-guide");
    l.appendChild(el.where); l.appendChild(el.nums); l.appendChild(el.guide);
    el.key = mk("div", "wp-keyc"); live.appendChild(el.key);
    el.save = btn(tr("wp.save"), "tip.wp.save", "go map", saveHere); el.save.id = "wpSave"; live.appendChild(el.save);
    if (window.GVWpEdge) { el.edge = GVWpEdge({ toast: toast, nameOf: function (id) { var w = byId(id); return w && w.note.trim() ? w.note.trim() : tr("wp.nonote"); }, changed: function () { refresh(true); } }); root.appendChild(el.edge.root); }
    // the two views: the list and the map (the map is built the first time it is asked for)
    var vw = mk("div", "wp-bar wp-views"); root.appendChild(vw);
    var vt = mk("div", "tabs"); vt.setAttribute("role", "tablist"); vw.appendChild(vt); el.vtabs = [];
    [["list", "wp.view.list", "tip.wp.view.list"], ["map", "wp.view.map", "tip.wp.view.map"]].forEach(function (x) {
      var b = mk("button", "tab" + (x[0] === "list" ? " on" : ""), tr(x[1])); b.type = "button"; b.setAttribute("role", "tab"); b.setAttribute("aria-selected", x[0] === "list" ? "true" : "false"); h.tip(b, x[2]);
      b.onclick = function () { setView(x[0]); }; vt.appendChild(b); el.vtabs.push([x[0], b]);
    });
    // the bar
    var bar = mk("div", "wp-bar"); el.bar = bar; root.appendChild(bar);
    el.q = mk("input", "txt"); el.q.type = "search"; el.q.placeholder = tr("wp.search"); el.q.setAttribute("aria-label", tr("wp.search")); h.tip(el.q, "tip.wp.search"); bar.appendChild(el.q);
    var tb = mk("div", "tabs"); tb.setAttribute("role", "tablist"); bar.appendChild(tb); el.tabs = [];
    [["all", "wp.f.all", "tip.wp.f.all"], ["body", "wp.f.body", "tip.wp.f.body"], ["sys", "wp.f.sys", "tip.wp.f.sys"]].forEach(function (x) {
      var b = mk("button", "tab", tr(x[1])); b.type = "button"; b.setAttribute("data-f", x[0]); b.setAttribute("role", "tab"); h.tip(b, x[2]);
      b.onclick = function () { flt = x[0]; tabs(); rebuild(); el.vp.scrollTop = 0; paint(); }; tb.appendChild(b); el.tabs.push(b);
    });
    el.sort = mk("select", "sel"); h.tip(el.sort, "tip.wp.sort"); el.sort.setAttribute("aria-label", tr("tip.wp.sort"));
    [["new", "wp.sort.new"], ["near", "wp.sort.near"], ["sys", "wp.sort.sys"]].forEach(function (x) { var o = mk("option", null, tr(x[1])); o.value = x[0]; el.sort.appendChild(o); });
    el.sort.onchange = function () { sortBy = el.sort.value; rebuild(); el.vp.scrollTop = 0; paint(); };
    bar.appendChild(el.sort);
    el.cnt = mk("span", "cnt"); bar.appendChild(el.cnt);
    bar.appendChild(btn(tr("wp.add"), "tip.wp.add", "sm go map", addEmpty));
    var file = mk("input"); file.type = "file"; file.accept = ".json,.csv,.txt,application/json,text/csv"; file.hidden = true; file.onchange = function () { doImport(file.files && file.files[0]); file.value = ""; };
    bar.appendChild(file); bar.appendChild(btn(tr("wp.import"), "tip.wp.import", "sm", function () { file.click(); })); bar.appendChild(btn(tr("wp.export"), "tip.wp.export", "sm", doExport));
    var qt = 0; el.q.oninput = function () { query = el.q.value; clearTimeout(qt); qt = setTimeout(function () { rebuild(); el.vp.scrollTop = 0; paint(); }, 60); };
    // the list
    var lb = mk("div", "wp-listbox"); el.lb = lb; root.appendChild(lb);
    el.mapHost = mk("div", "wp-maphost"); el.mapHost.hidden = true; root.appendChild(el.mapHost);
    var hd = mk("div", "wp-head");
    [["wp.h.on"], [""], ["wp.h.system"], ["wp.h.body"], ["wp.h.note"], ["wp.lat", 1], ["wp.lon", 1], ["wp.h.dist"], [""]].forEach(function (x) { var s = mk("span", null, x[0] ? tr(x[0]) : ""); if (x[1]) s.style.textAlign = "right"; hd.appendChild(s); });
    lb.appendChild(hd);
    el.vp = mk("div", "wp-vp"); el.sp = mk("div", "wp-sp"); el.rows = mk("div", "wp-rows"); el.vp.appendChild(el.sp); el.vp.appendChild(el.rows); lb.appendChild(el.vp);
    var ft = mk("div", "wp-foot"); ft.appendChild(mk("span", null, tr("wp.foot"))); lb.appendChild(ft);
    var raf = 0; el.vp.addEventListener("scroll", function () { if (!raf) raf = requestAnimationFrame(function () { raf = 0; paint(); }); });
    el.rows.addEventListener("focusout", function () { setTimeout(function () { if (dirty && !typing()) { dirty = false; lastRevDrawn = LIVE.rev; rebuild(); } }, 60); });
    el.rows.addEventListener("change", onChange); el.rows.addEventListener("paste", onPaste); el.rows.addEventListener("click", onClick);
    if (window.GVWpNames) GVWpNames(el.rows, el.vp);   // (the names offered in the System and Body boxes, wpnames.js)
    // (the rows keep Enter for "done with this box")
    el.rows.addEventListener("keydown", function (e) { if (e.key === "Enter" && e.target.getAttribute && e.target.getAttribute("data-f")) e.target.blur(); });
    if (window.ResizeObserver) new ResizeObserver(function () {
      var n = lb.clientWidth < NARROW_AT;
      if (n !== lb.classList.contains("narrow")) { lb.classList.toggle("narrow", n); rebuild(); } else paint();
    }).observe(lb);
    tabs();
  }
  function keys() {
    call("hotkeys_get").then(function (a) { (a || []).forEach(function (k) { if (k[0] === "wp_save") { keyText = k[1] || ""; if (el) { el.key.textContent = keyText; el.key.hidden = !keyText; } } }); }).catch(function () {});
  }
  // the page is opened, or the window wakes while it is open. (Nothing was asked while it was not seen: where you are now comes first, then the list.)
  function show() { if (el && el.root.isConnected) { loadLive().then(function () { if (el && el.root.isConnected) strip(); }); keys(); refresh(true); if (map && viewNow === "map") map.show(); } }
  window.GVWp = window.GVWp || {}; window.GVWp.show = show;   // (wpplace.js puts addPlace there)
  window.GVWp.left = function () { if (map) map.left(); };   // (another page was opened)
  document.addEventListener("visibilitychange", function () { if (document.visibilityState === "visible" && el && GVC.onScreen(el.root)) show(); });

  GVC.add("wplive", function (p) { build(p); keys(); refresh(true); clearInterval(poll); poll = setInterval(function () { if (el && GVC.onScreen(el.root) && document.visibilityState === "visible") tick(); }, 400); });
})();
