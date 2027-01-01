"use strict";
// GRAVITAS app v0.1: the window. The Rust side reads the Journal and sends "journal-state"; this file only shows it.
(function () {
  var T = window.__TAURI__ || {};
  var invoke = T.core && T.core.invoke;
  var listen = T.event && T.event.listen;
  var win = T.window && T.window.getCurrentWindow ? T.window.getCurrentWindow() : null;
  var $ = function (s, r) { return (r || document).querySelector(s); };
  var $$ = function (s, r) { return Array.prototype.slice.call((r || document).querySelectorAll(s)); };
  var reduce = window.matchMedia && matchMedia("(prefers-reduced-motion:reduce)").matches;
  var store = {
    get: function (k, d) { try { var v = localStorage.getItem("gv_" + k); return v == null ? d : JSON.parse(v); } catch (e) { return d; } },
    set: function (k, v) { try { localStorage.setItem("gv_" + k, JSON.stringify(v)); } catch (e) {} }
  };
  var CODES = ["en", "de", "es", "fr", "pt-br", "ru"];
  var dict = {}, en = {}, lang = store.get("lang", "en"), state = null, cur = "hub", version = "0.1.0";

  /* ---------- languages: lang/<code>.json, English fills any gap ---------- */
  function load(code) {
    return fetch("lang/" + code + ".json").then(function (r) { return r.json(); }).catch(function () { return {}; });
  }
  function t(key, vars) {
    var s = window.GVSecond && GVSecond.far ? dict["far." + key] || en["far." + key] : null;   // (on a second screen "this PC" would be the wrong one)
    if (s == null) s = dict[key]; if (s == null) s = en[key]; if (s == null) s = key;
    if (vars) s = s.replace(/\{(\w+)\}/g, function (m, k) { return vars[k] != null ? vars[k] : m; });
    return window.GVSecond && GVSecond.near ? s + GVSecond.more(key) : s;
  }
  function applyLang() {
    document.documentElement.lang = lang.slice(0, 2);
    $$("[data-i18n]").forEach(function (e) { e.textContent = t(e.dataset.i18n); });
    $$("[data-i18n-title]").forEach(function (e) { e.title = t(e.dataset.i18nTitle); });
    $("#ribbon").textContent = t("ribbon") + " \u00b7 v" + version;
    $("#ver").textContent = t("about.version", { v: version });
    renderHello(); renderModes(); renderLangs(); renderLog(); if (window.JL) JL.relang(); renderChip(); renderSyncCard(); if (window.GVSecond) GVSecond.relang(); renderAbout(); buildPages(); var uc = $("#updCard"); if (uc) { uc._built = false; renderUpdates(); }
    requestAnimationFrame(moveInd);
  }
  function setLang(code) {
    lang = code; store.set("lang", code); if (invoke) invoke("set_hud_language", { code: code });
    return (code === "en" ? Promise.resolve({}) : load(code)).then(function (d) { dict = d; applyLang(); });
  }

  /* ---------- logo (the real file, with its orbiting dot) ---------- */
  fetch("assets/gravitas-logo.svg").then(function (r) { return r.text(); }).then(function (svg) {
    ["lg", "lgBig"].forEach(function (id, i) {
      var e = document.getElementById(id);
      // the site's logo has a dot that orbits (SVG animateMotion). Measured on the real app: that alone kept the GPU process at one
      // full core, so here the dot stands still (v0.1: performance first, the app runs next to a game)
      if (e) e.innerHTML = svg.replace(/<animateMotion[\s\S]*?<\/animateMotion>/, "").replace('<circle r="3" fill="#ff6ad5">', '<circle cx="49" cy="19" r="3" fill="#ff6ad5">').replace(/id="(gl\w+)"/g, 'id="$1' + i + '"').replace(/url\(#(gl\w+)\)/g, 'url(#$1' + i + ')').replace(/href="#(glorb)"/g, 'href="#$1' + i + '"');
    });
  }).catch(function () {});

  var TH = window.GVTH ? GVTH.tint : function (c) { return c; };   // colour themes (themes.js)
  /* ---------- starfield: drawn once, never animated (the app runs next to a game) ---------- */
  function stars() {
    // painted once into ONE opaque background image of the window: a second full-window layer that has to be blended again on every
    // frame kept the GPU process busy (measured), this costs nothing after the first paint
    var cv = document.createElement("canvas"), cx = cv.getContext("2d"), d = 1, W = innerWidth, H = innerHeight;
    cv.width = W * d; cv.height = H * d; cx.setTransform(d, 0, 0, d, 0, 0);
    var n = Math.round(W * H / 9000);
    for (var i = 0; i < n; i++) {
      var c = Math.random(); cx.globalAlpha = Math.random() * .55 + .12;
      cx.fillStyle = c < .16 ? TH("#ff9ae6") : c < .3 ? TH("#9eeeff") : "#fff";
      cx.beginPath(); cx.arc(Math.random() * W, Math.random() * H, Math.random() * 1.1 + .2, 0, 6.283); cx.fill();
    }
    var cs = getComputedStyle(document.documentElement);   // the theme's tones (themes.js); the default gives the same colours as before
    $("#win").style.backgroundImage = "url(" + cv.toDataURL("image/png") + "), linear-gradient(160deg," + (cs.getPropertyValue("--win1").trim() || "#150d28") + "," + (cs.getPropertyValue("--win2").trim() || "#070511") + ")";
  }
  addEventListener("gv-theme", function () { stars(); });
  stars(); var rz; addEventListener("resize", function () { clearTimeout(rz); rz = setTimeout(function () { stars(); moveInd(); }, 150); });

  /* ---------- nothing moves while the window is hidden or minimized ---------- */
  document.addEventListener("visibilitychange", function () { document.body.classList.toggle("idle", document.hidden); });

  /* ---------- window buttons ---------- */
  if (win) {
    $("#wMin").onclick = function () { if (invoke) invoke("hide_to_tray"); else win.minimize(); };
    $("#wMax").onclick = function () { win.toggleMaximize(); };
    $("#wClose").onclick = function () { win.close(); };
  }
  function openUrl(u) {
    var o = T.opener && T.opener.openUrl;
    if (o) o(u); else window.open(u, "_blank");
  }
  document.addEventListener("click", function (e) {
    var a = e.target.closest("a[data-ext]");
    if (a) { e.preventDefault(); openUrl(a.href); }
  });

  /* ---------- toast ---------- */
  function toast(msg) {
    var x = document.createElement("div"); x.className = "toast"; x.textContent = msg;
    $("#toasts").appendChild(x); setTimeout(function () { x.remove(); }, 3700);
  }

  /* ---------- navigation ---------- */
  var VIEWS = ["hub", "map", "slingshot", "combat", "thargoid", "debrief", "pvp", "foot", "bgs", "visits", "instance", "waypoints", "mining", "logbook", "sync", "live", "second", "keys", "prefs", "about"];
  function moveInd() {
    var b = $(".nav.on"), r = $("#rail"), p = $("#pill"); if (!b) return;
    var br = b.getBoundingClientRect(), rr = r.getBoundingClientRect();
    p.style.width = br.width + "px"; p.style.height = br.height + "px";
    p.style.transform = "translate(" + (br.left - rr.left + r.scrollLeft) + "px," + (br.top - rr.top + r.scrollTop) + "px)";
  }
  // Favourites (0.9.81): under Modes the left menu shows only the favourites, in the player's own order (drag a button, or Alt+arrow keys).
  // A star on a card adds one (at the end) or takes it away. Only what has a page and works gets a star: not the map's tools, not the
  // planned On Foot (its button shows only while its page is open). Kept in localStorage gv_favs (an empty list is kept too).
  var FAV = ["map", "slingshot", "combat", "thargoid", "pvp", "debrief", "instance", "bgs", "visits", "waypoints", "mining", "logbook"];   // (our order, for the ones that are not favourites)
  var FAV_START = ["map", "combat", "thargoid", "instance", "bgs", "visits"];
  var RAIL_REST = ["foot", "live"];   // (second: always at the bottom, next to Sync, feedback 16)
  function favs() {
    var o = store.get("favs", null); if (!Array.isArray(o)) return FAV_START.slice();
    return GVSep.tidy(o.filter(function (v, i) { return GVSep.is(v) || (FAV.indexOf(v) >= 0 && o.indexOf(v) === i); }));   // (a line may come many times: railsep.js)
  }
  try { localStorage.removeItem("gv_favoff"); } catch (e) {}   // (the test builds B and C kept the "not favourite" list under this name)
  function railFav() {
    var r = $("#rail"), sp = $(".sp", r), on = favs();
    var want = on.concat(FAV.filter(function (v) { return on.indexOf(v) < 0; }), RAIL_REST);
    var lines = GVSep.nodes(r, on.filter(GVSep.is).length, t), k = 0;
    var els = want.map(function (v) { return GVSep.is(v) ? lines[k++] : $('.nav[data-view="' + v + '"]', r); }).filter(Boolean);
    var now = Array.prototype.filter.call(r.children, function (e) { return els.indexOf(e) >= 0; });
    if (now.length !== els.length || els.some(function (e, i) { return now[i] !== e; })) els.forEach(function (e) { r.insertBefore(e, sp); });   // (moved only when the order changed: a moved button loses the focus)
    want.forEach(function (v) {
      var b = $('.nav[data-view="' + v + '"]', r); if (!b) return;
      var out = on.indexOf(v) < 0;
      b.classList.toggle("unfav", out && v !== cur);    // not a favourite: no button...
      b.classList.toggle("unfav-on", out && v === cur); // ...unless its page is open: then a dim one
      b.classList.toggle("fv", !out);                   // (a favourite: it can be dragged)
    });
  }
  // the star on a card (and on the home screen's Logbook box)
  function favStar(id) {
    var st = document.createElement("button"); st.type = "button"; st.className = "fav";
    st.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3.3l2.7 5.5 6 .9-4.4 4.2 1.1 6L12 17l-5.4 2.9 1.1-6-4.4-4.2 6-.9z"/></svg>';
    function paint(on) { st.setAttribute("aria-pressed", on ? "true" : "false"); st.setAttribute("aria-label", t("hub.fav")); st.title = t(on ? "tip.hub.fav.on" : "tip.hub.fav.off"); }
    paint(favs().indexOf(id) >= 0);
    st.addEventListener("click", function (e) {
      e.stopPropagation();
      var o = favs(), k = o.indexOf(id); if (k >= 0) o.splice(k, 1); else o.push(id);
      store.set("favs", GVSep.tidy(o)); paint(k < 0); railFav(); moveInd();
    });
    st.addEventListener("keydown", function (e) { e.stopPropagation(); });   // (Enter and Space press the star, not the card)
    return st;
  }
  // a favourite changes place: dragged with the mouse (moved, or held still for a moment), or Alt+arrow keys on its button.
  // While one is dragged the other buttons fade, it follows the pointer and a glowing line shows the gap it will land in; on release
  // the buttons glide to their new places (transform only, a handful of buttons, nothing runs between drags). The click after a drag opens nothing.
  (function () {
    var r = $("#rail"), d = null, eat = false, line = document.createElement("span");
    var ITEMS = ".nav.fv, .fsep";   // (what has a place in the favourites: a button, or a line between them)
    line.className = "dropln"; line.setAttribute("aria-hidden", "true"); r.appendChild(line);
    function save() { store.set("favs", GVSep.tidy($$(ITEMS, r).map(function (b) { return b.classList.contains("fsep") ? GVSep.MARK : b.dataset.view; }))); }
    function across() { return r.clientWidth > r.clientHeight; }   // (a narrow window: the menu is a bar at the bottom)
    // every button glides from where it was to where it is after move() (FLIP: measured, moved, then eased back to no transform)
    function glide(move) {
      var list = $$(".nav, .fsep", r), was = list.map(function (b) { return b.getBoundingClientRect(); });
      move();
      list.forEach(function (b, i) {
        var o = was[i], n = b.getBoundingClientRect();
        var dx = (o.left + o.width / 2) - (n.left + n.width / 2), dy = (o.top + o.height / 2) - (n.top + n.height / 2), k = n.width ? o.width / n.width : 1;
        if (Math.abs(dx) < .5 && Math.abs(dy) < .5 && Math.abs(k - 1) < .01) return;
        b.style.transition = "none"; b.style.transform = "translate(" + dx + "px," + dy + "px) scale(" + k + ")";
      });
      void r.offsetWidth;   // (one layout here, then the glide runs on its own)
      list.forEach(function (b) { if (b.style.transform) { b.style.transition = ""; b.style.transform = ""; } });
    }
    function start() {
      if (!d || d.on) return;
      clearTimeout(d.t);
      if ($$(ITEMS, r).length < 2) { d = null; return; }   // (one favourite: nothing to move)
      d.on = true; d.h = across();
      r.classList.toggle("across", d.h); r.classList.add("dragging"); d.b.classList.add("drag");
      place(d.px, d.py);
    }
    // the button follows the pointer, the line goes to the gap it would land in
    function place(x, y) {
      var h = d.h, list = $$(ITEMS, r), others = list.filter(function (o) { return o !== d.b; }), at = h ? x : y, before = null;
      d.b.style.setProperty("--dd", (h ? x - d.x : y - d.y) + "px");
      others.some(function (o) {
        var q = o.getBoundingClientRect();
        if (at < (h ? q.left + q.width / 2 : q.top + q.height / 2)) { before = o; return true; }
        return false;
      });
      d.before = before;
      var rr = r.getBoundingClientRect(), q = (before || others[others.length - 1]).getBoundingClientRect();
      var v = h ? (before ? q.left : q.right) - rr.left + r.scrollLeft : (before ? q.top : q.bottom) - rr.top + r.scrollTop;
      var tf = h ? "translateX(" + v + "px)" : "translateY(" + v + "px)";
      if (!line.classList.contains("on")) { line.style.transition = "none"; line.style.transform = tf; void line.offsetWidth; line.style.transition = ""; line.classList.add("on"); }
      else line.style.transform = tf;
    }
    r.addEventListener("pointerdown", function (e) {
      var b = e.target.closest && e.target.closest(ITEMS);
      if (!b || e.button !== 0 || e.target.closest(".fsx")) return;   // (a line's x only removes it)
      d = { b: b, x: e.clientX, y: e.clientY, px: e.clientX, py: e.clientY, on: false };
      d.t = setTimeout(start, 350);   // (held still for a moment: it lifts, ready to be dragged)
    });
    document.addEventListener("pointermove", function (e) {
      if (!d) return;
      d.px = e.clientX; d.py = e.clientY;
      if (!d.on) { if (Math.abs(e.clientX - d.x) + Math.abs(e.clientY - d.y) < 6) return; start(); if (!d) return; }
      place(e.clientX, e.clientY);
    });
    function end() {
      if (!d) return;
      clearTimeout(d.t);
      if (d.on) {
        var b = d.b, before = d.before, others = $$(ITEMS, r).filter(function (o) { return o !== b; });
        glide(function () {
          b.classList.remove("drag"); b.style.removeProperty("--dd"); r.classList.remove("dragging"); line.classList.remove("on");
          var ref = before || others[others.length - 1].nextSibling;
          if (ref !== b) r.insertBefore(b, ref);
        });
        save(); railFav(); moveInd();
        eat = true; setTimeout(function () { eat = false; }, 0);
      }
      d = null;
    }
    document.addEventListener("pointerup", end);
    document.addEventListener("pointercancel", end);
    r.addEventListener("click", function (e) { if (eat) { eat = false; e.stopPropagation(); e.preventDefault(); } }, true);
    r.addEventListener("keydown", function (e) {
      var b = e.target.closest && e.target.closest(ITEMS); if (!b || !e.altKey) return;
      var back = e.key === "ArrowUp" || e.key === "ArrowLeft", fwd = e.key === "ArrowDown" || e.key === "ArrowRight"; if (!back && !fwd) return;
      e.preventDefault();
      var list = $$(ITEMS, r), i = list.indexOf(b), j = back ? i - 1 : i + 1; if (j < 0 || j >= list.length) return;
      glide(function () { r.insertBefore(b, back ? list[j] : list[j].nextSibling); });
      b.focus(); save(); railFav(); moveInd();
    });
    GVSep.init(r, { t: t, busy: function () { return !!(d && d.on); }, changed: function (move) { glide(move); save(); railFav(); moveInd(); } });
  })();
  // the left menu's size: S, M, L under About. The buttons, their icons and words grow or shrink, the window's first column (and the
  // line on its right) with them; the icons pop one after the other and the pill follows. Kept in localStorage gv_railsize. S is the size the menu always had (the default), M and L are bigger.
  // Costs one short animation on a click (about 0.4 s), nothing between clicks.
  (function () {
    var w = $("#win"), r = $("#rail"), box = $("#railSize"), SIZES = ["s", "m", "l"];
    if (!w || !box) return;
    function show(k, anim) {
      SIZES.forEach(function (x) { w.classList.toggle("rs-" + x, x === k); });
      box.style.setProperty("--k", SIZES.indexOf(k));
      $$("button", box).forEach(function (b) { b.setAttribute("aria-checked", b.dataset.rs === k ? "true" : "false"); });
      if (!anim) { moveInd(); return; }
      $$(".nav", r).forEach(function (b, i) { b.style.setProperty("--n", i); });
      r.classList.remove("pop"); void r.offsetWidth; r.classList.add("pop", "sizing");
      var t0 = performance.now();
      requestAnimationFrame(function follow(now) { moveInd(); if (now - t0 < 480) requestAnimationFrame(follow); else { r.classList.remove("sizing"); moveInd(); } });
      clearTimeout(show.t); show.t = setTimeout(function () { r.classList.remove("pop", "sizing"); moveInd(); }, 1000);   // (also a last fix of the pill, if frames were held back)
    }
    var k = store.get("railsize", "s"); if (SIZES.indexOf(k) < 0) k = "s";
    w.classList.add("rs-still"); show(k, false);   // (as it was left, with no animation at the start)
    requestAnimationFrame(function () { requestAnimationFrame(function () { w.classList.remove("rs-still"); moveInd(); }); });
    w.addEventListener("transitionend", function (e) { if (e.target === w) moveInd(); });   // (the column has settled: one last line-up of the pill)
    box.addEventListener("click", function (e) {
      var b = e.target.closest && e.target.closest("button[data-rs]"); if (!b || w.classList.contains("rs-" + b.dataset.rs)) return;
      store.set("railsize", b.dataset.rs); show(b.dataset.rs, true);
    });
  })();
  railFav();   // (at once, before the language files load: the menu never shows every button for a moment)
  function go(v) {
    if (v === "keys") { v = "prefs"; var kt = document.querySelector('.tabs[data-scope="prefs"] .tab[data-tab="keys"]'); if (kt) kt.click(); } // (Key Bindings live in Settings now)
    if (v === "updates") { v = "prefs"; var ut = document.querySelector('.tabs[data-scope="prefs"] .tab[data-tab="updates"]'); if (ut) ut.click(); } // (Updates too, since 0.9.81)
    if (VIEWS.indexOf(v) < 0) v = "hub"; cur = v;
    $$(".nav").forEach(function (b) { var on = b.dataset.view === v; b.classList.toggle("on", on); if (on) b.setAttribute("aria-current", "page"); else b.removeAttribute("aria-current"); });
    $$(".view").forEach(function (s) { s.classList.toggle("on", s.id === "v-" + v); });
    railFav();
    var nb = $(".nav.on"); if (nb && nb.scrollIntoView) nb.scrollIntoView({ block: "nearest", inline: "nearest" });   // (a small window scrolls the menu: keep the page's button in sight)
    moveInd();
    if (v === "hub" || v === "sync") devPoll(true);
    if ((v === "hub" || v === "logbook") && window.GVL) GVL.poke();   // (the Logbook asks Rust only while one of these two shows)
    if (window.JL) JL.view(v);   // (the Detailed Logbook runs only while its own tab shows)
    if (v === "waypoints" && window.GVWp) GVWp.show();   // (the list and the live position are read when the page opens; while it shows it asks again by itself)
    else if (window.GVWp && GVWp.left) GVWp.left();   // (Add Place or an outline on its map does not wait there for a click or a key)
    if (window.GVMine) GVMine[v === "mining" ? "show" : "left"]();   // (the Mining page looks at the newest Journal only while it shows)
    if (window.GVSecond) GVSecond.view(v);   // (Second Screen: its page and card ask Rust only while they show; on a second screen a line on top of the page)
    if (v === "slingshot" && window.GVSling) GVSling.show();   // (asks once on opening; after that Rust says when something changes)
  }
  // 0.9.81: Map opens the GRAVITAS MAP window at once (no page between). Its page (#v-map) is now the Overlay page, opened by the Overlay
  // button on the Map card: the rail's Map button stays lit there, because the page belongs to the map
  function openMap() { toast(t("toast.map")); if (invoke) invoke("map_open_site", { mode: null }); }
  $$(".nav").forEach(function (b) { b.addEventListener("click", function () { if (b.dataset.view === "map") openMap(); else go(b.dataset.view); }); });
  // any button with data-go jumps to that page (the Key Bindings button on the mode pages). A name that is no page is left alone: a button of another
  // part that carries a number there (a line, a stop) must not throw the player to Modes
  document.addEventListener("click", function (e) { var g = e.target.closest && e.target.closest("[data-go]"), v = g && g.dataset.go; if (v && (VIEWS.indexOf(v) >= 0 || v === "updates")) go(v); });

  /* ---------- modes ---------- */
  var ICON = {
    combat: '<circle cx="12" cy="12" r="7"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/><circle cx="12" cy="12" r="1.2"/>',
    map: '<circle cx="12" cy="12" r="3"/><ellipse cx="12" cy="12" rx="10" ry="4.5" transform="rotate(-24 12 12)"/>',
    slingshot: '<circle cx="9.5" cy="13.5" r="3.2"/><path d="M3 20.5C5 11 11.5 5.5 20.5 4.8"/><path d="M16.5 2.5l4.3 2.3-2.6 4"/>',
    collisions: '<circle cx="9" cy="12" r="5"/><circle cx="15" cy="12" r="5"/>',
    sono: '<path d="M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4"/>',
    lenses: '<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.4-4.4"/>',
    thargoid: '<path d="M12 2l9 5v10l-9 5-9-5V7z"/><circle cx="12" cy="12" r="3"/>',
    debrief: '<rect x="2.5" y="6" width="19" height="12" rx="2.5"/><path d="M6 15l3-4 3 3 3-5 3 4"/>',
    pvp: '<path d="M4 20L14 10M14 4h6v6M20 20L10 10M10 4H4v6"/>',
    foot: '<ellipse cx="8" cy="8" rx="2.6" ry="4.2"/><ellipse cx="16" cy="16" rx="2.6" ry="4.2"/>',
    bgs: '<path d="M3 20V9M9 20V4M15 20v-8M21 20V7"/><path d="M2 20h20"/>',
    visits: '<path d="M3.5 12a8.5 8.5 0 1 0 2.6-6.1"/><path d="M3.5 4.5v4h4"/><path d="M12 8v4.2l2.8 1.8"/>',
    instance: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="4.5"/><path d="M12 12l6.4-6.4"/>',
    mining: '<path d="M4 20.5L15 9"/><path d="M8.5 4.5c5-1.8 10 1 11.5 7-2.3-2.7-4.5-3.9-6.8-4.2z"/>',
    waypoints: '<path d="M12 21s-6.5-5.6-6.5-11a6.5 6.5 0 0 1 13 0c0 5.4-6.5 11-6.5 11z"/><circle cx="12" cy="10" r="2.3"/>'
  };
  // the home screen in blocks (0.9.81). What each card is today: "ready" (works now: the map and its tools open in the GRAVITAS MAP window,
  // no tag shown), "preview" (works, Preview tag), "planned" (Planned tag, dim), "plain" (no tag)
  var GROUPS = [
    ["map", [["map", "ready"], ["slingshot", "plain"], ["collisions", "ready"], ["sono", "ready"], ["lenses", "ready"]]],
    ["fight", [["combat", "plain"], ["thargoid", "plain"], ["pvp", "preview"], ["debrief", "plain"]]],
    ["foot", [["foot", "planned"]]],
    ["mining", [["mining", "plain"]]],
    ["intel", [["instance", "plain"], ["bgs", "plain"], ["visits", "plain"], ["waypoints", "plain"]]]   // (last: the Logbook box under the cards belongs to it)
  ];
  var TOOL = { collisions: "coll", sono: "sono", lenses: "lenses" };   // the tools of the GRAVITAS MAP window
  var PAGE = { slingshot: "slingshot", combat: "combat", thargoid: "thargoid", debrief: "debrief", pvp: "pvp", foot: "foot", bgs: "bgs", visits: "visits", instance: "instance", waypoints: "waypoints", mining: "mining" };
  function renderModes() {
    var g = $("#modes"); g.innerHTML = ""; var i = 0;
    GROUPS.forEach(function (grp) {
      var h = document.createElement("div"); h.className = "grp rise"; h.style.setProperty("--i", ++i); h.textContent = t("hub.g." + grp[0]); g.appendChild(h);
      var grid = document.createElement("div"); grid.className = "grid"; g.appendChild(grid);
      grp[1].forEach(function (m) {
        var id = m[0], kind = m[1], name = t("mode." + id + ".name"), tagged = kind === "preview" || kind === "planned";
        var a = document.createElement("article");
        a.className = "mode rise" + (kind === "planned" ? " planned" : ""); a.style.setProperty("--i", ++i); a.tabIndex = 0; a.title = t("tip.mode." + id);
        // top right: the star. Bottom right (.ft): the card's small oval (Preview, Planned tag, the Overlay button)
        a.innerHTML = '<div class="row"><div class="ico"><svg viewBox="0 0 24 24" aria-hidden="true">' + ICON[id] + '</svg></div><div class="rt"></div></div>' +
          '<div><h3></h3><p></p></div>' + (tagged || id === "map" ? '<div class="ft">' + (tagged ? '<span class="tag ' + (kind === "preview" ? "next" : kind) + '">' + t("tag." + kind) + "</span>" : "") + '</div>' : "");
        $("h3", a).textContent = name; $("p", a).textContent = t("mode." + id + ".desc");
        var rt = $(".rt", a);
        if (id === "map") {   // the Overlay button: the page of the System map over the game (stopPropagation: the card itself opens the map)
          var ob = document.createElement("button"); ob.type = "button"; ob.className = "ovl"; ob.textContent = t("hub.overlay"); ob.title = t("tip.hub.overlay");
          ob.addEventListener("click", function (e) { e.stopPropagation(); go("map"); });
          ob.addEventListener("keydown", function (e) { e.stopPropagation(); });   // (Enter and Space press this button, not the card)
          $(".ft", a).appendChild(ob);
        }
        if (FAV.indexOf(id) >= 0) rt.appendChild(favStar(id));   // the star: this mode in the left menu's Favourites, or not
        a.addEventListener("pointermove", function (e) { var r = a.getBoundingClientRect(); a.style.setProperty("--mx", (e.clientX - r.left) + "px"); a.style.setProperty("--my", (e.clientY - r.top) + "px"); });
        function act() {
          if (PAGE[id]) go(PAGE[id]);                      // the modes with a page of their own (planned ones too: On Foot, Waypoints)
          else if (id === "map") openMap();
          else if (kind === "ready") { toast(t("toast.tool", { name: name })); if (invoke) invoke("map_open_site", { mode: TOOL[id] || null }); }
          else toast(t("toast.planned", { name: name }));
        }
        a.addEventListener("click", act);
        a.addEventListener("keydown", function (e) { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); act(); } });
        grid.appendChild(a);
      });
    });
    var lb = $("#lbBox");   // the Logbook box has its star too, in its top right corner (built again with the language, never twice)
    if (lb) { var old = $(".fav", lb); if (old) old.remove(); lb.appendChild(favStar("logbook")); }
    railFav(); moveInd();   // (the left menu as the stars say, from the start)
  }
  // the Logbook box on the home screen opens the Logbook page
  (function () { var b = $("#lbBox"); if (!b) return; b.addEventListener("click", function () { go("logbook"); });
    b.addEventListener("keydown", function (e) { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); go("logbook"); } }); })();
  if (window.GVSecond) GVSecond.start({ t: t, invoke: invoke, go: go, toast: toast, words: applyLang });   // (starts nothing by itself)
  if (window.GVL) GVL.start({ t: t, invoke: invoke, view: function () { return cur; }, lang: function () { return lang; } });   // (lang: its times and numbers, never the PC's)
  if (window.JL) JL.start({ t: t, invoke: invoke, view: function () { return cur; }, lang: function () { return lang; } });   // (the Detailed Logbook: starts nothing until its tab is opened)

  /* ---------- hub header, chip, Journal list, Live ---------- */
  function renderHello() {
    var n = state && state.commander;
    $("#hello").textContent = n ? t("hub.hello", { name: n }) : t("hub.hello.anon");
  }
  function renderChip() {
    var on = state && state.game_running, none = state && !state.folder, parts = [];
    parts.push(none ? t("status.nofolder") : on ? t("status.running") : t("status.idle"));
    if (state && state.system) parts.push(t("status.in", { system: state.system }));
    var cut = window.GVSecond ? GVSecond.cut(state) : "";   // (a second screen without its gaming PC: old data never looks live)
    $("#chipText").textContent = cut || parts.join(" · ");
    $("#dot").className = "dot" + (on ? " on" : "");
    renderSyncCard();
  }
  /* ---------- the Sync page's card: the map follows the jumps by itself, the app hands it the Journal; then phones and tablets ---------- */
  function renderSyncCard() {
    renderHubSync();
    var box = $("#sync-main"); if (!box) return;
    var on = !!(state && state.game_running), sys = state && state.system;
    var msg = on ? (sys ? t("hub.sync.on", { system: sys }) : t("hub.sync.on2")) : t("hub.sync.off");
    if (window.GVSecond) msg = GVSecond.cut(state) || msg;
    if (!box._built) {
      box._built = true; box.innerHTML = "";
      var c = document.createElement("div"); c.className = "card sync rise"; c.style.setProperty("--i", 8);
      c.innerHTML = '<div class="syncrow"><span class="dot" id="syncDot"></span><div class="syncbody"><h2></h2><p class="note" id="syncNote"></p><p class="syncst" id="syncSt"></p></div><button class="btn go map" id="syncBtn"></button></div><div class="devbox" id="devBox"></div>';
      box.appendChild(c);
      $("#syncBtn").onclick = function () { if (invoke) invoke("map_open_site", { mode: null }); };
    }
    $("h2", box).textContent = t("hub.sync.h"); $("#syncNote").textContent = t("hub.sync.note"); $("#syncSt").textContent = msg;
    $("#syncDot").className = "dot" + (on ? " on" : ""); $("#syncBtn").textContent = t("map.open.btn"); $("#syncBtn").title = t("tip.hub.sync");
    renderDevices();
    if (window.GVSecond) GVSecond.cards();
  }
  /* ---------- Phones and tablets: the same list as in the GRAVITAS MAP window and on the site. The server holds it, the app asks (pair_status), only while this page shows ---------- */
  // (ok: the last good answer, still shown while the server does not answer for a moment; at: when the server was last asked; stopArm: until when
  // "Stop sharing" waits for its second click)
  var dev = { st: null, ok: null, busy: false, goneAt: 0, link: null, linkT: 0, at: 0, stopArm: 0, stopT: 0 };
  function devBtn(label, tip, cls, fn) { var b = document.createElement("button"); b.className = "btn " + cls; b.textContent = label; b.title = t(tip); b.onclick = fn; return b; }
  // every answer goes through here: a good one is kept, a failed one (error, busy) keeps the last good list, none or gone forgets it
  function devSet(r) {
    if (r.state === "gone") dev.goneAt = Date.now();
    if (r.state === "ok") dev.ok = r; else if (r.state !== "error" && r.state !== "busy") dev.ok = null;
    dev.st = r;
  }
  // what both places show: the answer, and the list (the last good one while the server does not answer)
  function devView() {
    var s = dev.st || { state: "none" }, flaky = (s.state === "error" || s.state === "busy") && !!dev.ok, src = flaky ? dev.ok : s, ok = s.state === "ok" || flaky;
    return { s: s, src: src, ok: ok, list: ok ? src.devices || [] : [] };
  }
  // "Stop sharing" ends the pairing for every device: the first click only asks (the button says so for 4 s), the second one stops it
  function stopBtn(cls) {
    var armed = dev.stopArm > Date.now();
    var b = devBtn(t(armed ? "dev.stop.sure" : "dev.stop"), "tip.dev.stop", cls + (armed ? " warn" : ""), function () {
      clearTimeout(dev.stopT);
      if (dev.stopArm > Date.now()) { dev.stopArm = 0; devAct("pair_stop"); return; }
      dev.stopArm = Date.now() + 4000;
      dev.stopT = setTimeout(function () { dev.stopArm = 0; renderDevices(); }, 4000);
      renderDevices();
    });
    b.setAttribute("data-stop", "");
    return b;
  }
  function renderDevices() {
    var box = $("#devBox"); if (!box) return;
    var v = devView(), ok = v.ok, list = v.list;
    // the list is built again on each answer: a keyboard on "Stop sharing" keeps its place (so a second Enter confirms)
    var ae = document.activeElement, back = ae && ae.hasAttribute && ae.hasAttribute("data-stop") ? (ae.closest("#hdBar") ? "#hdBar" : "#devBox") : "";
    box.textContent = "";
    var h = document.createElement("h3"); h.textContent = t("dev.h"); box.appendChild(h);
    var p = document.createElement("p"); p.className = "note"; p.textContent = t("dev.note"); box.appendChild(p);
    var line = document.createElement("p"); line.className = "syncst";
    var a = list.filter(function (d) { return d.awake; }).length;
    line.textContent = devLineText(v);
    box.appendChild(line);
    if (ok && !v.src.hostOn) { var nh = document.createElement("p"); nh.className = "note"; nh.textContent = t("dev.nohost"); box.appendChild(nh); }
    if (list.length) {
      var ul = document.createElement("ul"); ul.className = "devlist"; ul.title = t("tip.dev.list");
      list.forEach(function (d) {
        var li = document.createElement("li"); li.className = d.awake ? "" : "zz";
        var n = document.createElement("span"); n.className = "dn"; n.textContent = d.n || "?"; li.appendChild(n);   // (text only: a device's name is never HTML)
        var m = document.createElement("span"); m.className = "dm"; m.textContent = (d.awake ? t("dev.awake") + " \u00b7 " + (d.mode === "direct" ? t("dev.direct") : t("dev.server")) : t("dev.asleep")); li.appendChild(m);
        li.appendChild(devBtn(t("dev.remove"), "tip.dev.remove", "sm", function () { devAct("pair_kick", { id: d.id }); }));
        ul.appendChild(li);
      });
      box.appendChild(ul);
      var lim = document.createElement("p"); lim.className = "note"; lim.textContent = t("dev.limit"); box.appendChild(lim);
    }
    var lk = dev.link;
    if (ok && lk) {   // the one-time link code: shown here only, never kept, gone when its time is up
      var lb = document.createElement("div"); lb.className = "linkbox";
      if (lk.code && lk.until > Date.now()) {
        var lc = document.createElement("b"); lc.className = "linkcode"; lc.id = "linkCode"; lc.textContent = lk.code; lc.title = t("tip.dev.linkcode"); lb.appendChild(lc);
        var lh = document.createElement("p"); lh.className = "note"; lh.id = "linkHow"; lh.textContent = t("dev.link.how", { time: linkLeft() }); lb.appendChild(lh);
      } else { var le = document.createElement("p"); le.className = "note"; le.textContent = lk.err || t("dev.link.expired"); lb.appendChild(le); }
      box.appendChild(lb);
    }
    var bar = document.createElement("div"); bar.className = "opt";
    bar.appendChild(devBtn(t(ok ? "dev.add" : "dev.pair"), ok ? "tip.dev.add" : "tip.dev.pair", "go map", devPair));
    if (ok) {
      bar.appendChild(devBtn(t("dev.browser"), "tip.dev.browser", "", function () { if (invoke) invoke("pair_open_browser"); }));
      bar.appendChild(devBtn(t("dev.link"), "tip.dev.link", "", devLink));
      bar.appendChild(stopBtn(""));
    }
    box.appendChild(bar);
    renderHubDev();
    if (back) { var nb = document.querySelector(back + " [data-stop]"); if (nb) nb.focus(); }
  }
  function devPair() { if (invoke) invoke("map_open_site", { mode: "pair" }); }
  function devLineText(v) {
    var s = v.s, list = v.list, a = list.filter(function (d) { return d.awake; }).length, max = v.src.max || 4;
    if (s.state === "error" || s.state === "busy") return t("dev.err");
    return v.ok ? (list.length ? t("dev.count", { a: a, s: list.length - a, max: max }) : t("dev.count0", { max: max })) :
      s.state === "gone" || Date.now() - dev.goneAt < 20000 ? t("dev.gone") : t("dev.none");
  }
  /* ---------- the two Sync cards on the home screen (0.9.81): the game, and phones and tablets. The full list and the link code are on the Sync page ---------- */
  function renderHubSync() {
    var box = $("#hub-sync"); if (!box) return;
    var on = !!(state && state.game_running);
    if (!box._built) {
      box._built = true;
      box.innerHTML = '<div class="card rise" style="--i:16"><h2 id="hsH"></h2><div class="stline"><span class="dot" id="hsDot"></span><p class="syncst" id="hsSt"></p></div><div class="grow"></div><div class="acts"><button class="btn go map" id="hsBtn"></button></div></div>' +
        '<div class="card rise" style="--i:17"><h2 id="hdH"></h2><p class="note" id="hdNote"></p><p class="syncst" id="hdSt"></p><div class="grow"></div><div class="acts" id="hdBar"></div></div>';
      $("#hsBtn").onclick = function () { if (invoke) invoke("map_open_site", { mode: null }); };
      // the Logbook box takes this card's height (it changes with the language and the window's width: watched, not polled)
      var lbb = $("#lbBox"), first = box.firstElementChild;
      if (lbb && first && window.ResizeObserver) new ResizeObserver(function () {
        var h = first.offsetHeight; if (h) lbb.style.height = window.matchMedia("(max-width:620px)").matches ? "" : h + "px";
      }).observe(first);
    }
    $("#hsH").textContent = t("hub.sync.h"); $("#hsSt").textContent = (window.GVSecond && GVSecond.cut(state)) || t(on ? "hub.sync.st.on" : "hub.sync.st.off");
    $("#hsDot").className = "dot" + (on ? " on" : ""); $("#hsBtn").textContent = t("hub.sync.btn"); $("#hsBtn").title = t("tip.hub.sync");
    renderHubDev();
    if (window.GVSecond) GVSecond.cards();
  }
  function renderHubDev() {
    var bar = $("#hdBar"); if (!bar) return;
    var v = devView(), ok = v.ok;
    $("#hdH").textContent = t("dev.h"); $("#hdNote").textContent = t("dev.note2"); $("#hdSt").textContent = devLineText(v);
    bar.textContent = "";
    if (!ok) { bar.appendChild(devBtn(t("dev.pair"), "tip.dev.pair", "", devPair)); return; }
    bar.appendChild(devBtn(t("dev.add"), "tip.dev.add", "sm", devPair));
    bar.appendChild(devBtn(t("dev.link"), "tip.dev.link", "sm", function () { go("sync"); devLink(); }));   // (the one-time code shows on the Sync page only)
    bar.appendChild(devBtn(t("dev.browser"), "tip.dev.browser", "sm", function () { if (invoke) invoke("pair_open_browser"); }));
    bar.appendChild(stopBtn("sm"));
  }
  function linkLeft() { var s = Math.max(0, Math.ceil((dev.link.until - Date.now()) / 1000)); return Math.floor(s / 60) + ":" + ("0" + (s % 60)).slice(-2); }
  function devLink() {   // asks the server (through the app) for a code: HK-authenticated, 2 minutes, once
    if (!invoke || dev.busy) return; dev.busy = true;
    invoke("pair_link_code").then(function (r) {
      if (r.state === "ok") { dev.link = { code: r.code, until: Date.now() + r.ttl * 1000 }; clearInterval(dev.linkT); dev.linkT = setInterval(linkTick, 1000); }
      else if (r.state === "gone") { devSet(r); dev.link = null; }
      else if (r.state === "none") dev.link = null;
      else dev.link = { err: t("dev.link.err") };
      renderDevices();
    }).catch(function () { dev.link = { err: t("dev.link.err") }; renderDevices(); }).then(function () { dev.busy = false; });
  }
  function linkTick() {   // runs only while a code is showing: the countdown, then the code goes away
    if (!dev.link || !dev.link.until || dev.link.until <= Date.now()) { clearInterval(dev.linkT); dev.linkT = 0; if (dev.link) dev.link = { code: "" }; renderDevices(); return; }
    var h = document.getElementById("linkHow"); if (h) h.textContent = t("dev.link.how", { time: linkLeft() });
  }
  // a click while the list is being asked for waits for it (it was lost before)
  function devAct(cmd, args, tries) {
    if (!invoke) return;
    if (dev.busy) { if ((tries || 0) < 20) setTimeout(function () { devAct(cmd, args, (tries || 0) + 1); }, 250); return; }
    dev.busy = true;
    invoke(cmd, args || {}).then(function (r) { devSet(r); if (r.state !== "ok") dev.link = null; renderDevices(); }).catch(function () {}).then(function () { dev.busy = false; });
  }
  // With a pairing, each ask is one call to the server: every 5 s on the Sync page, every 30 s on the home screen (it shows only the count).
  // Without one, the app only reads its settings (no call), so the home screen asks every 5 s too and shows a new pairing at once.
  function devPoll(force) {
    if (!invoke || dev.busy || (!force && ((cur !== "hub" && cur !== "sync") || document.hidden))) return;
    var st = dev.st && dev.st.state;   // (a pairing: ok, or the server not answering; none and gone make no call)
    if (!force && cur === "hub" && (st === "ok" || st === "error" || st === "busy") && Date.now() - dev.at < 29000) return;
    dev.busy = true; dev.at = Date.now();
    invoke("pair_status").then(function (r) { devSet(r); renderDevices(); }).catch(function () {}).then(function () { dev.busy = false; });
  }
  setInterval(devPoll, 5000);   // (only while the home screen or the Sync page shows and the window is visible: no call to the server otherwise)
  /* ---------- About: thanks and the tools we support (names stay as they are, the sentences are translated) ---------- */
  var THANKS = [["TRGE: Turkish Galactic Empire Squadron", "", "thanks.trge"], ["CMDR Cyanidex", "https://inara.cz/elite/cmdr/175753/", "thanks.cyanidex"], ["Taha Koçer", "", "thanks.taha"], ["CMDR Nermesos", "", "thanks.nermesos"], ["CMDR War Khan", "", "thanks.warkhan"],
    ["Spansh, Gareth Harper", "https://spansh.co.uk/", "thanks.spansh"], ["Canonn Science", "https://science.canonn.tech/", "thanks.canonn"],
    ["Frontier Developments, Elite Dangerous", "https://www.elitedangerous.com/", "thanks.frontier"], ["Anthropic, Claude", "https://www.anthropic.com/claude", "thanks.claude"]];
  var APPS = [["Inara", "https://inara.cz/", "apps.inara"], ["EDSY", "https://edsy.org/", "apps.edsy"], ["SRV Survey", "https://github.com/njthomson/SrvSurvey", "apps.srv"],
    ["EDOMH", "https://github.com/jixxed/ed-odyssey-materials-helper", "apps.edomh"], ["ED-UP", "https://github.com/characterecho-sean/ed-unofficial-patch", "apps.edup"]];
  // "Developed by CMDR Hongark and CMDR Cyanidex. Built on Tauri and WebView2. Claude ... helped with the coding" (Burak, 9 Dec): the two commanders link to their Inara pages (opened in the browser, like the other links)
  function renderBy() {
    var el = $("#abBy"); if (!el) return;
    var link = function (name, url) { return '<a href="' + url + '" data-ext title="' + esc2(t("tip.about.link")) + '">' + name + "</a>"; };
    el.innerHTML = esc2(t("about.by")).replace("{h}", link("CMDR Hongark", "https://inara.cz/elite/cmdr/88456/")).replace("{c}", link("CMDR Cyanidex", "https://inara.cz/elite/cmdr/175753/")).replace("{ai}", "<b>" + esc2(t("about.ai")) + "</b>");
  }
  function esc2(s) { return String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"); }
  function renderAbout() {
    renderBy();
    [["#thanks", THANKS], ["#apps", APPS]].forEach(function (g) {
      var ul = $(g[0]); if (!ul) return; ul.innerHTML = "";
      g[1].forEach(function (r) {
        var li = document.createElement("li"), n, d = document.createElement("span");
        if (r[1]) { n = document.createElement("a"); n.href = r[1]; n.setAttribute("data-ext", ""); n.title = t("tip.about.link"); } else n = document.createElement("b");
        n.textContent = r[0]; d.className = "ab-d"; d.textContent = t(r[2]); li.appendChild(n); li.appendChild(d); ul.appendChild(li);
      });
    });
  }
  // the Logbook (logbook.js, 0.9.81): the latest Journal lines, kept in memory by Rust (logbook.rs). The home box shows the newest
  // five rows, the Logbook page all of them (the same event in a row shares one row). Before 0.9.81 the box showed state.recent (only where you docked); Rust still sends that list.
  function renderLog() { if (window.GVL) GVL.redraw(); }
  /* ---------- the pages: Combat, Map, Thargoid, On Foot and Settings are built from combatui.js (the GRAVITAS menu uses the same file) ---------- */
  function fillPane(id, names) { var el = document.getElementById(id); if (!el) return; el.innerHTML = ""; if (window.GVC) GVC.mount(el, names); }
  function buildPages() {
    if (!window.GVC) return;
    GVC.init({ t: t, lang: function () { return lang; }, toast: toast, short: true });   // 0.9.81: short window rows with a Settings button on every page (combatui.js shortRows)
    GVC.reset();
    fillPane("profPop", ["shipprof"]);
    (function () { var b = $("#profBtn"), p = $("#profPop"); b.onclick = function (e) {
      e.stopPropagation(); p.hidden = !p.hidden;
      if (!p.hidden) { // the pop-up is placed on the window itself, under the button, so no parent can cut it
        // 0.9.78: moved to <body> first: a parent with a backdrop filter made "fixed" count from that parent, and half the pop-up was off the window
        if (p.parentNode !== document.body) document.body.appendChild(p);
        var r = b.getBoundingClientRect(), w = Math.min(340, innerWidth - 24);
        p.style.position = "fixed"; p.style.width = w + "px"; p.style.top = (r.bottom + 8) + "px";
        p.style.left = Math.max(12, Math.min(r.right - w, innerWidth - w - 12)) + "px"; p.style.right = "auto";
        p.style.maxHeight = Math.max(160, innerHeight - r.bottom - 24) + "px";
      }
    };
      document.addEventListener("click", function (e) { if (!p.hidden && !p.contains(e.target) && e.target !== b) p.hidden = true; }); })();
    fillPane("combat-overview", ["cbmode", "cbacts"]);   // (0.9.81: the app's own Combat sections; the GRAVITAS menu's Combat tab has the same cards)
    fillPane("combat-windows", ["cbwin", "profiles"]);
    fillPane("combat-look", ["look", "targets"]);
    fillPane("combat-behaviour", ["wing", "cbbehave", "cbclaims"]);
    fillPane("keys-main", ["kbmain"]);   fillPane("keys-map", ["kbmap"]);
    fillPane("keys-combat", ["kbcombat"]);   // (Thargoid and On foot get a Key Bindings tab back when they have keys: 0.9.81 hid the two empty ones)
    fillPane("combat-past", ["past"]);
    fillPane("prefs-x", ["themes", "prefsx"]);
    fillPane("map-overview", ["mapoverlay"]);             fillPane("visits-main", ["visits"]);   // (Visits has its own page since 0.9.81)
    fillPane("slingshot-main", ["slingshot", "slwin"]);
    fillPane("waypoints-main", ["wplive", "wpmode", "wpwin", "kbwp"]);   // (0.9.85: the places, then the switches, the two windows and the three keys)
    fillPane("mining-main", ["mining"]);
    fillPane("instance-main", ["liwin", "lisound", "liinfo"]);   // the two Local Instance windows (the same rows as in Combat > Windows), the warning sound
    fillPane("thargoid-overview", ["thmode", "thwin", "thinfo"]); fillPane("thargoid-past", ["thpast"]);   // (0.9.81: the recordings with a folder button; the GRAVITAS menu keeps threc)
    fillPane("debrief-overview", ["dbmode", "dbwin", "dbbinds"]);   // (the Past debriefs list is not reachable from the UI for now: SEC.dbpast and the db_* commands stay)
    fillPane("pvp-overview", ["pvpapp", "pvpwin"]); fillPane("pvp-past", ["pvpfights"]); fillPane("pvp-cmp", ["pvpcompare"]);
    fillPane("bgs-setup", ["bgssetup", "bgsscan"]);
    ["defend", "changes", "overview", "trends", "squad", "tick", "report"].forEach(function (k) { fillPane("bgs-" + k, [["bgsview", k]]); });
    fillPane("bgs-fmap", [["bgsview", "pin"], "bgsfmap"]);   // 0.9.81: the same bar as the other BGS tabs, the map's own controls dock in as its second row
    fillPane("bgs-edit", ["bgsedit"]);
    fillPane("foot-overview", ["footapp"]);   // (0.9.81: the mode's switch and what it does today, one card; the GRAVITAS menu shows the same one)
  }
  /* ---------- updates: only "a newer version exists" ever comes from the server (updater.rs) ---------- */
  var upd = {};
  function renderUpdates() {
    var u = upd || {}, b = $("#upd"), txt = $("#updText"), btn = $("#updBtn");
    var show = u.status === "available" || u.status === "required" || u.status === "downloading" || u.status === "installing";
    b.hidden = !show; b.className = "upd" + (u.status === "required" ? " req" : "");
    if (show) {
      txt.textContent = u.status === "downloading" ? t("upd.down", { p: u.progress || 0 }) : u.status === "installing" ? t("upd.inst", { v: u.latest }) : u.status === "required" ? t("upd.required", { v: u.latest }) : t("upd.new", { v: u.latest });
      btn.textContent = t("upd.btn"); btn.hidden = u.status === "downloading" || u.status === "installing";
    }
    var c = $("#updCard"); if (!c) return;
    if (!c._built) {
      c._built = true; c.innerHTML = "";
            var s1 = document.createElement("p"); s1.className = "note"; s1.id = "updCur"; c.appendChild(s1);
      var s2 = document.createElement("p"); s2.className = "note"; s2.id = "updSt"; c.appendChild(s2);
      var bar = document.createElement("div"); bar.className = "opt";
      var ck = document.createElement("button"); ck.className = "btn go"; ck.id = "updCheck"; ck.onclick = function () { invoke && invoke("update_check"); }; bar.appendChild(ck); c.appendChild(bar);
      var row = document.createElement("div"); row.className = "opt";
      var l = document.createElement("div"); l.innerHTML = '<div id="updAutoT"></div><small id="updAutoD"></small>'; row.appendChild(l);
      var sw = document.createElement("button"); sw.className = "sw"; sw.id = "updAuto"; sw.setAttribute("role", "switch");
      sw.onclick = function () { var n = sw.getAttribute("aria-checked") !== "true"; sw.setAttribute("aria-checked", n); invoke && invoke("set_auto_update", { on: n }); };
      row.appendChild(sw); c.appendChild(row);
    }
    $("#updCur").textContent = t("upd.cur", { v: u.current || version });
    var st = u.status === "checking" ? t("upd.checking") : u.status === "error" ? (String(u.error).indexOf("blocked:") === 0 ? t("upd.blocked") : t("upd.err", { e: u.error })) : u.status === "uptodate" ? t("upd.uptodate") : (u.status === "available" || u.status === "required") ? t("upd.new", { v: u.latest }) : "";
    if (u.checked && u.status !== "error") st += (st ? " · " : "") + t("upd.last", { t: window.GVC && GVC.when ? GVC.when(u.checked * 1000) : new Date(u.checked * 1000).toLocaleString() });
    $("#updSt").textContent = st;
    $("#updCheck").title = t("tip.upd.check"); $("#updAuto").parentNode.title = t("tip.upd.auto"); $("#updBtn").title = t("tip.upd.btn"); $("#updCheck").textContent = t("upd.check"); $("#updAutoT").textContent = t("upd.auto"); $("#updAutoD").textContent = t("upd.auto.d");
    $("#updAuto").setAttribute("aria-checked", u.auto !== false);
  }
  /* the Microsoft Store build has no updater (the Store updates the app): no Updates page, no banner, no polling */
  var storeBuild = false;
  if (invoke) invoke("store_build").then(function (on) {
    if (!on) return;
    storeBuild = true;
    var nb = document.querySelector('.tabs[data-scope="prefs"] .tab[data-tab="updates"]'); if (nb) nb.style.display = "none";   // (Updates is a tab of Settings since 0.9.81)
    var ub = $("#upd"); if (ub) ub.hidden = true;
  }).catch(function () {});
  function pollUpdates() { if (invoke && !storeBuild && !document.hidden) invoke("update_status").then(function (u) { upd = u; renderUpdates(); }).catch(function () {}); }
  $("#updBtn").onclick = function () { invoke && invoke("update_install"); };
  setInterval(pollUpdates, 2000); document.addEventListener("visibilitychange", function () { if (!document.hidden) pollUpdates(); });   // (not while the window is hidden: it asks once when it is shown again)
  setTimeout(pollUpdates, 1500);

  /* ---------- What's new: shown once after an update; its notes are in the app itself (whatsnew.json), never from the server ---------- */
  function vnum(v) { return String(v || "0").split(".").map(function (x) { return parseInt(x, 10) || 0; }); }
  function vnewer(a, b) { var x = vnum(a), y = vnum(b); for (var i = 0; i < Math.max(x.length, y.length); i++) { var p = x[i] || 0, q = y[i] || 0; if (p !== q) return p > q; } return false; }
  function showWhatsNew(state, force) {
    fetch("whatsnew.json").then(function (r) { return r.json(); }).then(function (all) {
      var cur = state.current, list = (all.versions || []).filter(function (e) { return force ? e.v === cur : (vnewer(e.v, state.seen || "0") && !vnewer(e.v, cur)); });
      if (!list.length) { if (!force && invoke) invoke("whatsnew_seen"); return; }
      $("#wnT").textContent = t("wn.title", { v: cur });
      var body = $("#wnBody"); body.innerHTML = "";
      list.forEach(function (e) {
        if (list.length > 1) { var h = document.createElement("h3"); h.textContent = e.v; body.appendChild(h); }
        var ul = document.createElement("ul"); (e[lang] || e.en || []).forEach(function (s) { var li = document.createElement("li"); li.textContent = s; ul.appendChild(li); }); body.appendChild(ul);
      });
      $("#wnOk").textContent = t("wn.ok"); $("#wn").hidden = false; $("#wnOk").focus();
    }).catch(function () {});
  }
  $("#wnOk").onclick = function () { $("#wn").hidden = true; if (invoke) invoke("whatsnew_seen"); };
  document.addEventListener("keydown", function (e) { if (e.key === "Escape" && !$("#wn").hidden) { e.preventDefault(); $("#wnOk").click(); } });   // (0.9.81: Esc is the same as Got it)
  /* ---------- diagnostic report (About): counts kept in memory by the app, copied only when the player clicks; the licences file ---------- */
  function copyText(txt) {
    if (navigator.clipboard && navigator.clipboard.writeText) return navigator.clipboard.writeText(txt);
    return new Promise(function (ok, no) {
      var a = document.createElement("textarea"); a.value = txt; a.style.cssText = "position:fixed;opacity:0"; document.body.appendChild(a); a.select();
      var r = false; try { r = document.execCommand("copy"); } catch (e) {} a.remove(); r ? ok() : no();
    });
  }
  if ($("#diagCopy")) $("#diagCopy").onclick = function () {
    if (!invoke) return;
    invoke("diagnostic_report").then(copyText).then(function () { toast(t("toast.diag.copied")); }).catch(function () { toast(t("toast.diag.fail")); });
  };
  if ($("#fbOpen")) $("#fbOpen").onclick = function () { if (window.GVFeedback) GVFeedback.open(); };
  if ($("#licOpen")) $("#licOpen").onclick = function () {
    if (invoke) invoke("open_licences").catch(function (e) { toast(t("toast.lic.fail", { err: String(e) })); });
  };
  /* the one-line note above the Sync card: shown only when the game wrote something this version does not know (asked at most every 10 s, only while the Modes page shows) */
  function pollDrift() {
    var hub = $("#v-hub");
    if (!invoke || document.hidden || !hub || !hub.classList.contains("on")) return;
    invoke("drift_flag").then(function (on) { var n = $("#driftNote"); if (n) n.hidden = !on; }).catch(function () {});
  }
  setInterval(pollDrift, 10000); setTimeout(pollDrift, 4000);
  if ($("#wnOpen")) $("#wnOpen").onclick = function () { invoke && invoke("whatsnew_state").then(function (s) { showWhatsNew(s, true); }); };
  function checkWhatsNew() {
    if (!invoke) return;
    invoke("whatsnew_state").then(function (s) {
      if (s.fresh || !s.seen && !s.current) { invoke("whatsnew_seen"); return; }   // a first install has nothing to say
      if (s.seen !== s.current) showWhatsNew(s, false);
    }).catch(function () {});
  }

  $$(".tabs[data-scope]").forEach(function (nav) {
    var scope = nav.dataset.scope;
    $$(".tab", nav).forEach(function (b) {
      b.addEventListener("click", function () {
        $$(".tab", nav).forEach(function (x) { x.classList.toggle("on", x === b); });
        $$(".pane", nav.parentNode).forEach(function (p) { if (p.parentNode !== nav.parentNode) return; p.classList.toggle("on", p.id === scope + "-" + b.dataset.tab); });
      });
    });
  });

  /* ---------- settings: language ---------- */
  var NAMES = {};
  function renderLangs() {
    var l = $("#langs"); l.innerHTML = "";
    CODES.forEach(function (c) {
      var b = document.createElement("button"); b.className = "li"; b.setAttribute("role", "radio"); b.setAttribute("aria-checked", c === lang);
      var nm = NAMES[c] || c, draft = / \((draft|Entwurf|brouillon|borrador|rascunho|черновик)\)$/.test(nm);
      var base = nm.replace(/ \((draft|Entwurf|brouillon|borrador|rascunho|черновик)\)$/, "");
      b.innerHTML = '<span><span class="nm"></span></span><span class="check"></span>';
      $(".nm", b).textContent = base;
      if (draft) { var d = document.createElement("span"); d.className = "draft"; d.textContent = t("prefs.draft"); $(".nm", b).parentNode.appendChild(d); }
      b.title = t("tip.lang"); b.addEventListener("click", function () { setLang(c).then(function () { toast(t("toast.lang", { name: base })); }); });
      l.appendChild(b);
    });
  }

  /* ---------- state from the Rust side ---------- */
  function onState(s) { state = s; renderHello(); renderChip(); if (window.GVSecond) GVSecond.state(s); if (window.GVL && (cur === "hub" || cur === "logbook")) GVL.poke(); }
  if (listen) listen("journal-state", function (e) { onState(e.payload); });
  // the menu over the game asks the window to open on a page and tab (for example the BGS confirm table)
  if (listen) listen("go-view", function (e) {
    var p = e.payload || {}; go(p.view || "hub");
    if (p.tab) { var tb = document.querySelector('.tabs[data-scope="' + p.view + '"] .tab[data-tab="' + p.tab + '"]'); if (tb) tb.click(); setTimeout(function () { var sc = document.querySelector(".bg-scan"); if (sc && sc.scrollIntoView) sc.scrollIntoView({ block: "start" }); }, 400); }
  });
  if (invoke) invoke("get_state").then(onState).catch(function () {});
  if (T.app && T.app.getVersion) T.app.getVersion().then(function (v) { version = v; $("#ver").textContent = t("about.version", { v: version }); $("#ribbon").textContent = t("ribbon") + " \u00b7 v" + version; }).catch(function () {});

  /* ---------- start: English first, the saved language on top ---------- */
  Promise.all(CODES.map(load)).then(function (all) {
    en = all[0]; CODES.forEach(function (c, i) { NAMES[c] = (all[i] && all[i]._name) || c; });
    return setLang(CODES.indexOf(lang) >= 0 ? lang : "en");
  }).then(function () { go((window.GVSecond && GVSecond.first()) || "hub"); setTimeout(moveInd, 120); setTimeout(checkWhatsNew, 600); });
})();
