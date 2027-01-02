"use strict";
// The Combat controls, ONE set of them for the app's window and for the GRAVITAS menu over the game (Ctrl+Shift+K): both build their pages from
// this file, so they are the same things in the same state. The Rust side keeps the state (settings.json); this file shows it and sends changes.
(function () {
  var T = window.__TAURI__ || {};
  var invoke = T.core && T.core.invoke;
  var tr = function (k, v) { return k; };       // set by init
  var getLang = function () { return "en"; };
  var shortRows = false;   // 0.9.81: set by the app's pages only (app.js GVC.init short: true): every window list there has short rows with a Settings button. The GRAVITAS menu over the game keeps the full rows.
  var inMenu = false;      // the GRAVITAS menu over the game: short rows too, without the app's "open the menu" notes and per-page previews
  var toast = function () {};
  var S = {}, info = {}, ov = {}, extra = {}, roots = [], timer = null;
  var renders = [];                              // every control's own "show the state" function
  var menuKey = null, menuKeyAsked = false;     // 0.9.81: the GRAVITAS menu key ("Ctrl+Shift+K"), for the app's Thargoid windows note (asked once)
  var plSeq = 0;                                 // ids for the rows of a row list (rowList)

  // 0.9.81: a kept fight's or hunt's date in the APP's language, never the PC's (a Turkish Windows showed "08 Ara" on an English page).
  // The same six languages as visits-data.js G.locale, 24-hour clock as everywhere else in GRAVITAS.
  function locOf(code) { code = String(code || "en").toLowerCase(); if (code === "pt-br" || code === "pt") return "pt-BR"; code = code.slice(0, 2); return code === "de" || code === "es" || code === "fr" || code === "ru" ? code : "en"; }
  var whenFmt = null, whenLoc = "";
  function when(t) {
    var l = locOf(getLang());
    if (l !== whenLoc) { whenLoc = l; try { whenFmt = new Intl.DateTimeFormat(l, { day: "2-digit", month: "short", hour: "2-digit", minute: "2-digit", hourCycle: "h23" }); } catch (e) { whenFmt = null; } }
    return whenFmt ? whenFmt.format(new Date(t)) : new Date(t).toISOString().slice(0, 16).replace("T", " ");
  }
  function $$w(el, sel) { return Array.prototype.slice.call(el.querySelectorAll(sel)); }
  function mk(tag, cls, text) { var e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }
  function card(titleKey, parent) { var c = mk("div", "card"); if (titleKey) c.appendChild(mk("h2", null, tr(titleKey))); parent.appendChild(c); return c; }
  // a short hover tip (the tooltip habit: every control gets one, as "tip.<name>" in all six language files; no tip key in the language = no tooltip)
  function tip(el, key) { if (el && key) { var s = tr(key); if (s !== key) el.title = s; } return el; }
  function row(label, ctl, small, tipKey) {
    var d = mk("div", "opt"), l = mk("div"); tip(d, tipKey); l.appendChild(mk("div", null, label)); if (small) l.appendChild(mk("small", null, small));
    d.appendChild(l); if (ctl) d.appendChild(ctl); return d;
  }
  // a small control group: its label right next to its control (On, Perspective, Shows with, Colour): used by the multi-control rows (.rw, rows.css)
  function cg(label, ctl, tipKey) { var s = mk("span", "cg"); tip(s, tipKey); s.appendChild(mk("small", null, label)); s.appendChild(ctl); return s; }
  function sw(getter, send) {
    var b = mk("button", "sw"); b.setAttribute("role", "switch"); b.setAttribute("aria-checked", "false");
    b.onclick = function () { var n = b.getAttribute("aria-checked") !== "true"; b.setAttribute("aria-checked", n); send(n); };
    renders.push(function () { b.setAttribute("aria-checked", !!getter()); });
    return b;
  }
  function op(name, value) { if (invoke) invoke("combat_op", { name: name, value: value }); }
  // the windows' names, "Shows with" and the timed ones: hudgroups.js, the same table as Edit HUD's
  var WHEN = GVHud.WHEN, PANELS = GVHud.PANELS;
  var SNAPS = [["left", "menu.w.snap.left"], ["centre", "menu.w.snap.centre"], ["right", "menu.w.snap.right"], ["top", "menu.w.snap.top"], ["bottom", "menu.w.snap.bottom"]];
  function set(key, value) { if (invoke) invoke("combat_setting", { key: key, value: value }); var p = key.split("."), o = S; for (var i = 0; i < p.length - 1; i++) { o = o[p[i]] = o[p[i]] || {}; } o[p[p.length - 1]] = value; }
  // how far a window turns with the game's panel on its side: -1 = flat, 0 = as the panel, +1 = twice as far (saved as 0 to 200; Edit HUD has
  // the same slider). Its middle is 0: it fills from there and a double click goes back.
  function leanRange(key) {
    var d = mk("div", "rng mid"), i = document.createElement("input"), b = mk("b");
    i.type = "range"; i.min = -100; i.max = 100; i.step = 5;
    var paint = function () {
      var v = +i.value, at = (v + 100) / 2;
      b.textContent = v === 0 ? "0" : (v > 0 ? "+" : "−") + String(+(Math.abs(v) / 100).toFixed(2));
      i.style.setProperty("--a", Math.min(50, at) + "%"); i.style.setProperty("--b", Math.max(50, at) + "%");
    };
    var now = function () { var w = S.win && S.win[key]; return !w ? 100 : w.persp === false ? 0 : (w.tilt != null ? w.tilt : 100); };
    i.oninput = paint;
    i.onchange = function () { var v = parseInt(i.value, 10) + 100; set("win." + key + ".tilt", v); set("win." + key + ".persp", v > 0); };
    i.ondblclick = function () { i.value = 0; paint(); i.onchange(); };
    renders.push(function () { if (document.activeElement !== i) { i.value = now() - 100; paint(); } });
    d.appendChild(i); d.appendChild(b); return d;
  }
  function rng(key, lo, hi, unit) {
    var d = mk("div", "rng"), i = document.createElement("input"), b = mk("b");
    i.type = "range"; i.min = lo; i.max = hi;
    i.oninput = function () { b.textContent = i.value + unit; };
    i.onchange = function () { set(key, parseInt(i.value, 10)); };
    d.appendChild(i); d.appendChild(b);
    renders.push(function () { if (document.activeElement !== i && S[key] != null) { i.value = S[key]; b.textContent = S[key] + unit; } });
    return d;
  }

  function named(keys) { return keys.map(function (k) { return [k, GVHud.NAMES[k]]; }); }
  var WINS = named(["status", "alert", "targets", "feed", "fight", "speed", "bounty", "sysmap", "report", "banner", "shortcuts", "modecard", "lookout", "lookwarn"]);
  // the Thargoid page's own windows
  var TWINS = named(["thargoid", "xenoreport"]);
  // the Debrief page's own windows
  var DWINS = named(["inputs"]);   // (the "debrief" report window is gone, Burak 8 and 9 Dec 2026: Debrief keeps no record)
  // the PVP page's own window
  var PWINS = named(["pvp"]);
  var WPWINS = named(["waypoints", "wpcompass", "wpmap"]);   // (the Waypoints page's three windows)
  var SWINS = named(["slingshot"]);   // (on the app's Slingshot page only: the GRAVITAS menu keeps its own list)
  // the keys' jobs that are worth a button (flip free look is not: the game's own button does that)
  var ACTS = [["reset", "menu.act.reset"], ["clear", "menu.act.clear"], ["report", "menu.act.report"], ["hide", "menu.act.hide"], ["claims", "menu.act.claims"], ["claims_show", "menu.act.claims_show"], ["claims_restore", "menu.act.claims_restore"], ["report_clear", "menu.act.report_clear"]];
  // behaviour switches (the wing ones, the dark ground and the Bounty counter's brief mode have their own places)
  var FLAGS = [["always", "menu.k.always"], ["hide_maps", "menu.k.maps"], ["look_hide", "menu.k.look"], ["bonds", "menu.k.bonds"], ["front", "menu.k.front"],
               ["drop_lost", "menu.k.droplost"], ["sc_ends", "menu.k.scends"]];
  var DEFAULT_COLOUR = "#ff7100";

  // 0.9.81 (Burak: "all of them alike, and fitting the theme"): a kept list as rows, the one look of every history list in the app (Fight history,
  // Hunt history, PVP fights): the date, then the line; the picked row lit. A listbox: arrows, Page Up and Down, Home and End move the pick as in
  // a select box. The look is hub.css .plist / .pl-r, from the theme's colours (accent, lines, dim text).
  function rowList(label, tipKey, onPick) {
    var L = mk("div", "plist"), uid = "pl" + (++plSeq), n = 0, at = -1;
    L.setAttribute("role", "listbox"); L.tabIndex = 0; L.setAttribute("aria-label", label); tip(L, tipKey);
    // shows `at` (lit, aria-selected), and in sight only after a key or a click (`see`): a refill never scrolls the page
    function mark(see) {
      $$w(L, ".pl-r").forEach(function (r, i) { var on = i === at; r.classList.toggle("on", on); r.setAttribute("aria-selected", on ? "true" : "false"); if (on) L.setAttribute("aria-activedescendant", r.id); });
      if (at < 0) L.removeAttribute("aria-activedescendant");
      var r = see && L.children[at]; if (r && r.scrollIntoView) r.scrollIntoView({ block: "nearest" });
    }
    function pick(i) { if (!n) return; i = Math.max(0, Math.min(i, n - 1)); if (i === at) return; at = i; mark(true); onPick(at); }
    L.onkeydown = function (e) {
      var k = e.key; if (!n) return;
      var to = k === "ArrowDown" ? at + 1 : k === "ArrowUp" ? at - 1 : k === "Home" ? 0 : k === "End" ? n - 1 : k === "PageDown" ? at + 7 : k === "PageUp" ? at - 7 : null;
      if (to == null) return; e.preventDefault(); pick(to);
    };
    return {
      el: L,
      /** rows = [[date, line], ...]; `to` = the row to pick (kept in range: an empty list that gets its first row picks it) */
      fill: function (rows, to) {
        L.innerHTML = ""; n = rows.length;
        rows.forEach(function (x, i) {
          var r = mk("div", "pl-r"); r.id = uid + "-" + i; r.setAttribute("role", "option");
          r.appendChild(mk("span", "pl-d", x[0])); r.appendChild(mk("span", "pl-l", x[1]));
          r.onclick = function () { pick(i); }; L.appendChild(r);
        });
        at = n ? Math.max(0, Math.min(to || 0, n - 1)) : -1; mark(false);
      },
      at: function () { return at; }
    };
  }

  /** A kept list (fights or hunts): pick one, read it, copy it, show it on the game, delete it (with undo), star it. The list is rowList's rows. */
  function pastList(p, o) {
    var c = card(o.h, p), pre = o.pre;
    c.appendChild(mk("p", "note", tr(o.note)));
    var items = [], sig = null;
    var L = rowList(tr(o.h), o.tip, function () { text(); }); c.appendChild(L.el);
    var bar = mk("div", "opt"), b1 = mk("button", "btn", tr("past.copy")), b2 = mk("button", "btn", tr("past.show")), b5 = tip(mk("button", "btn", tr("past.fav")), "tip.past.fav"), b3 = mk("button", "btn", tr("past.del")), b4 = mk("button", "btn", tr("past.undo"));
    tip(b1, "tip.past.copy"); tip(b2, "tip.past.show"); tip(b3, "tip.past.del"); tip(b4, "tip.past.undo"); b4.hidden = true;
    [b1, b2, b5, b3, b4].forEach(function (b) { bar.appendChild(b); }); c.appendChild(bar);
    var pre_ = mk("pre", "note"); pre_.style.cssText = "white-space:pre-wrap;user-select:text;max-height:260px;overflow:auto"; c.appendChild(pre_);
    function chosen() { var i = L.at(); return i >= 0 ? items[i] || null : null; }
    function text() {
      var x = chosen(); [b1, b2, b3, b5].forEach(function (b) { b.disabled = !x; });
      b5.textContent = tr(x && x.fav ? "past.unfav" : "past.fav"); tip(b5, x && x.fav ? "tip.past.unfav" : "tip.past.fav");
      if (!x) { pre_.textContent = tr(o.none); return; }
      invoke(pre + "_report", { t0: x.t0, lang: getLang() }).then(function (r) { pre_.textContent = r ? r.details : ""; });
    }
    function fill(pick_, keep) {
      if (!invoke) return;
      invoke(pre + "_list", { lang: getLang() }).then(function (a) {
        items = a; sig = JSON.stringify(a.map(function (x) { return [x.t0, x.fav]; }));
        var to = pick_ || 0;
        if (keep != null) a.forEach(function (it, i) { if (it.t0 === keep) to = i; });
        L.fill(a.map(function (it) { return [(it.fav ? "\u2605 " : "") + (it.t0 ? when(it.t0) : "?"), it.line]; }), to);
        text();
      }).catch(function () {});
    }
    b1.onclick = function () { var x = chosen(); if (x) invoke(pre + "_report", { t0: x.t0, lang: getLang() }).then(function (r) { if (r && navigator.clipboard) navigator.clipboard.writeText(r.text).then(function () { toast(tr("past.copied")); }); }); };
    b2.onclick = function () { var x = chosen(); if (x) { invoke(pre + "_show", { t0: x.t0 }); toast(tr("past.shown")); } };
    b5.onclick = function () { var x = chosen(); if (x) invoke(pre + "_fav", { t0: x.t0, on: !x.fav }).then(function () { fill(0, x.t0); }); };
    b3.onclick = function () { var x = chosen(), i = L.at(); if (!x) return; invoke(pre + "_delete", { t0: x.t0 }).then(function () { fill(i); b4.hidden = false; setTimeout(function () { b4.hidden = true; }, 8000); }); };
    b4.onclick = function () { invoke(pre + "_undo").then(function () { b4.hidden = true; fill(0); }); };
    p._pastFill = fill; fill(0);
    every(3000, c, function () {   // (only while the card is on the screen)
      if (!invoke) return;
      invoke(pre + "_list", { lang: getLang() }).then(function (a) {
        if (JSON.stringify(a.map(function (x) { return [x.t0, x.fav]; })) !== sig) { var x = chosen(); fill(L.at(), x ? x.t0 : null); }
      }).catch(function () {});
    });
  }

  // a window's own dark ground, the same setting as in Edit HUD (editor.js): 0 % = none, not set yet = the global switch at its level, about 75 %
  function groundRange(key) {
    var d = mk("div", "rng"), i = document.createElement("input"), b = mk("b");
    i.type = "range"; i.min = 0; i.max = 100; i.step = 5;
    var now = function () { var w = S.win && S.win[key], g = w && w.ground != null ? w.ground : -1; return g >= 0 ? g : (S.bg ? 75 : 0); };
    i.oninput = function () { b.textContent = i.value + "%"; };
    i.onchange = function () { set("win." + key + ".ground", parseInt(i.value, 10)); };
    renders.push(function () { if (document.activeElement !== i) { var g = now(); i.value = g; b.textContent = g + "%"; } });
    d.appendChild(i); d.appendChild(b); return d;
  }
  // how long a timed window stays, seconds (the same setting as in Edit HUD): an emptied box goes back to the window's own default
  function durBox(key) {
    var d = mk("span", "dur"), i = document.createElement("input"), t = GVHud.timed({}, key);
    i.type = "number"; i.className = "txt"; i.min = t.min; i.max = t.max; i.step = 1;
    i.onchange = function () { var at = GVHud.timed(S, key), v = GVHud.secsValue(at, i.value); set(at.key, v); i.value = v > 0 ? v : at.def; };
    renders.push(function () { if (document.activeElement !== i) i.value = GVHud.timed(S, key).now; });
    d.appendChild(i); d.appendChild(mk("b", null, "s")); return d;
  }
  // the looks every window shares, and the three settings for all of them: the menu's Main tab has them in one card, the app's Combat page where they were
  function lookAll(c) {
    c.appendChild(row(tr("menu.k.opacity"), rng("opacity", 40, 100, "%"), undefined, "tip.k.opacity"));
    c.appendChild(row(tr("menu.k.sizeauto"), sw(function () { return S.size_auto; }, function (n) { set("size_auto", n); }), undefined, "tip.k.sizeauto"));
    c.appendChild(row(tr("menu.k.size"), rng("size_pct", 50, 200, "%"), undefined, "tip.k.size"));
    c.appendChild(row(tr("menu.k.boot"), sw(function () { return S.boot; }, function (n) { set("boot", n); }), undefined, "tip.k.boot"));
  }
  function allTop(c) {
    c.appendChild(row(tr("menu.w.auto"), sw(function () { return S.auto; }, function (n) { set("auto", n); }), tr("menu.w.auto.d"), "tip.w.auto"));
    c.appendChild(row(tr("menu.k.bg"), sw(function () { return S.bg; }, function (n) { set("bg", n); }), tr("menu.k.bg.d"), "tip.w.bg"));
    var top = mk("div", "opt"), def = mk("button", "btn", tr("menu.w.defaults")); tip(def, "tip.w.defaults"); def.onclick = function () { op("defaults", {}); };
    top.appendChild(mk("div", null, tr("menu.w.defaults.d"))); top.appendChild(def); c.appendChild(top);
  }

  // the PVP mode's three switches: the same in the GRAVITAS menu's PVP card (pvpmode) and on the app's PVP page (pvpapp, 0.9.81)
  function pvpRows(c) {
    c.appendChild(row(tr("pvp.on"), sw(function () { return !!info.pvp; }, function (n) { if (invoke) invoke("mode_set", { name: "pvp", on: n }); }), tr("pvp.on.d"), "tip.pvp.on"));
    c.appendChild(row(tr("pvp.shield"), sw(function () { return !!info.pvp_shield; }, function (n) { if (invoke) invoke("mode_set", { name: "pvp_shield", on: n }); }), tr("pvp.shield.d"), "tip.pvp.shield"));
    c.appendChild(row(tr("pvp.build"), sw(function () { return info.pvp_build !== false; }, function (n) { if (invoke) invoke("mode_set", { name: "pvp_build", on: n }); }), tr("pvp.build.d"), "tip.pvp.build"));
    // 0.9.81 (Burak, 9 Dec): the Observations switch came here from Debrief, its report is gone and it only changes a PVP fight's graph
    // (the setting keeps its name, debrief_rules, so a saved choice stays)
    c.appendChild(row(tr("pvp.obs.on"), sw(function () { return !!info.debrief_rules; }, function (n) { if (invoke) invoke("mode_set", { name: "debrief_rules", on: n }); }), tr("pvp.obs.on.d"), "tip.pvp.obs"));
  }

  // the Claims undo button and its "last reset" line (the Claims card in the menu, Quick actions in the app):
  // a second click within 4 s confirms (no browser dialog), the first one only changes the button
  function claimsUndo() {
    var st = mk("p", "note"), b = tip(mk("button", "btn", tr("menu.claims.undo")), "tip.claims.undo"), armed = 0, back = null;
    function disarm() { armed = 0; clearTimeout(back); b.textContent = tr("menu.claims.undo"); b.classList.remove("warn"); }
    b.onclick = function () {
      if (armed) { disarm(); op("claims.undo", {}); return; }
      armed = 1; b.textContent = tr("menu.claims.undo.sure"); b.classList.add("warn");
      back = setTimeout(disarm, 4000);
    };
    renders.push(function () { var at = extra.claims_reset; st.textContent = at ? tr("menu.claims.at", { at: at }) : tr("menu.claims.none"); b.disabled = !at; });
    return { st: st, b: b };
  }
  // the two Claims switches
  function claimSw(c) {
    c.appendChild(row(tr("menu.claims.bonds"), sw(function () { return S.claim_bonds !== false; }, function (n) { set("claim_bonds", n); }), tr("menu.claims.bonds.d"), "tip.claims.bonds"));
    c.appendChild(row(tr("menu.claims.note"), sw(function () { return S.claims_note !== false; }, function (n) { set("claims_note", n); }), tr("menu.claims.note.d"), "tip.claims.note"));
  }
  // one of the keys' jobs (ACTS) as a button
  function actBtn(name) {
    var x = ACTS.filter(function (z) { return z[0] === name; })[0], b = tip(mk("button", "btn", tr(x[1])), "tip.act." + name);
    b.onclick = function () { if (invoke) invoke("combat_action", { name: name }); }; return b;
  }
  // a behaviour switch from FLAGS, as a row
  function flagRow(key) {
    var f = FLAGS.filter(function (z) { return z[0] === key; })[0];
    return row(tr(f[1]), sw(function () { return S[key]; }, function (n) { set(key, n); }), key === "always" ? tr("menu.k.always.d") : undefined, "tip.k." + key);
  }
  // the free look button and the line that says what free look sees now
  function lookRows(c) {
    var lb = mk("select", "sel"); [["m3", "Mouse 3 (middle)"], ["m4", "Mouse 4"], ["m5", "Mouse 5"]].forEach(function (o) { var e = mk("option", null, o[1]); e.value = o[0]; lb.appendChild(e); });
    lb.onchange = function () { set("look_btn", lb.value); };
    renders.push(function () { if (S.look_btn && document.activeElement !== lb) lb.value = S.look_btn; });
    c.appendChild(row(tr("menu.k.lookbtn"), lb, tr("menu.k.lookbtn.d"), "tip.k.lookbtn"));
    c.appendChild(row(tr("menu.k.lookhold"), sw(function () { return S.look_hold; }, function (n) { set("look_hold", n); }), undefined, "tip.k.lookhold"));
    var li = mk("p", "note"); li.style.cssText = "font-size:11.5px;margin-top:10px"; c.appendChild(li);
    renders.push(function () { li.textContent = info.look || ""; });
  }
  // the Combat mode's state line under its switch
  function combatState(c) {
    var st = mk("p", "note"); c.appendChild(st);
    renders.push(function () { st.textContent = !info.on ? tr("combat.state.off") : info.error ? info.error : tr("combat.state.on", { shown: info.shown || 0, windows: info.windows || 0 }); });
  }

  /** a note that says what stays on this PC. In the menu over the game it gets one more sentence while Second Screen is on (the window does that by itself, app.js t()) */
  function stays(c, key) {
    var n = mk("p", "note", tr(key)); c.appendChild(n);
    if (inMenu) renders.push(function () { var s = tr(key) + (info.shares ? " " + tr("ss.near") : ""); if (n.textContent !== s) n.textContent = s; });
  }
  var SEC = {
    /** the mode switch */
    modes: function (p) {
      var c = card("menu.main.modes", p);
      c.appendChild(mk("p", "note", tr("menu.mode.auto")));
      c.appendChild(row(tr("menu.mode.combat"), sw(function () { return info.on; }, function (n) { if (invoke) invoke("combat_set", { on: n }); }), tr("menu.mode.combat.d"), "tip.combat.on"));
      c.appendChild(row(tr("menu.mode.thargoid"), sw(function () { return info.thargoid !== false; }, function (n) { if (invoke) invoke("mode_set", { name: "thargoid", on: n }); }), tr("menu.mode.thargoid.d"), "tip.mode.thargoid.on"));
      c.appendChild(row(tr("menu.mode.foot"), sw(function () { return info.foot !== false; }, function (n) { if (invoke) invoke("mode_set", { name: "foot", on: n }); }), tr("menu.mode.foot.d"), "tip.mode.foot.on"));
      combatState(c);
    },
    /** 0.9.81, the app's Combat page: only its own mode switch (Thargoid's is on its own page: thmode, On Foot is planned).
     *  The GRAVITAS menu over the game keeps modes, with all three. */
    cbmode: function (p) {
      var c = card(null, p);
      c.appendChild(row(tr("menu.mode.combat"), sw(function () { return info.on; }, function (n) { if (invoke) invoke("combat_set", { on: n }); }), tr("menu.mode.combat.d"), "tip.combat.on"));
      c.appendChild(mk("p", "note", tr("cb.mode.note")));
      combatState(c);
    },
    /** 0.9.81, the app's Thargoid page: its mode switch (it was on the Combat page) */
    thmode: function (p) {
      var c = card(null, p);
      c.appendChild(row(tr("menu.mode.thargoid"), sw(function () { return info.thargoid !== false; }, function (n) { if (invoke) invoke("mode_set", { name: "thargoid", on: n }); }), tr("menu.mode.thargoid.d"), "tip.mode.thargoid.on"));
      c.appendChild(mk("p", "note", tr("th.mode.note")));
    },
    /** the few jobs the keys do, as buttons */
    actions: function (p) {
      var c = card("menu.combat.actions", p), a = mk("div", "acts");
      ACTS.forEach(function (x) { a.appendChild(actBtn(x[0])); });
      c.appendChild(a);
    },
    /** 0.9.81, the app's Combat page: the same buttons in groups, with the Claims undo next to the other Claims buttons */
    cbacts: function (p) {
      var c = card("menu.combat.actions", p);
      function grp(k, names) { c.appendChild(mk("div", "ogrp", tr(k))); var a = mk("div", "acts"); names.forEach(function (n) { a.appendChild(actBtn(n)); }); c.appendChild(a); return a; }
      grp("cb.act.g.fight", ["reset", "clear"]);
      grp("cb.act.g.report", ["report", "report_clear"]);
      var u = claimsUndo(); grp("cb.act.g.claims", ["claims", "claims_show", "claims_restore"]).appendChild(u.b); c.appendChild(u.st);
      grp("cb.act.g.win", ["hide"]);
    },
    windows: function (p, which) {
      // li (0.9.81): only the two Local Instance rows, for the app's Local Instance page (the same rows as in Combat > Windows)
      // cb (0.9.81): the app's Combat > Windows: the Combat windows without the System map (Overlay page) and the two Local Instance ones
      // (Local Instance page), each row only its name, On and a Settings button that opens the rest below it.
      // 0.9.81 (Burak: "the default style for every similar content"): every window list on the app's pages has these short rows (shortRows),
      // Thargoid, Debrief, PVP and Local Instance too. The GRAVITAS menu over the game keeps the full rows.
      var cb = which === "cb", short = cb || shortRows;
      var li = which === "li", pv = which === "pvp", db = which === "db" || pv, th = which === "th" || db, mp = which === "map", sl = which === "sl", wp = which === "wp";
      var list = wp ? WPWINS : sl ? SWINS : cb ? WINS.filter(function (x) { return ["sysmap", "lookout", "lookwarn"].indexOf(x[0]) < 0; }) : li ? WINS.filter(function (x) { return x[0] === "lookout" || x[0] === "lookwarn"; }) : mp ? [["sysmap", "System Map"]] : pv ? PWINS : which === "db" ? DWINS : th ? TWINS : WINS;
      var c = card(wp ? "wp.ui.win" : sl ? "sl.ui.win" : li ? "page.instance.win" : mp ? "map.ov.pos" : pv ? "menu.pvp.windows" : db ? "menu.db.windows" : th ? "menu.th.windows" : "menu.combat.windows", p);
      var need = mk("p", "note"); c.appendChild(need);
      // 0.9.81, the app's Thargoid and PVP pages: the note says where Edit HUD is (a button in the GRAVITAS menu over the game, opened by its key)
      var keyNote = inMenu ? null : shortRows && which === "th" ? "th.wnote.app" : shortRows && pv ? "pvp.wnote.app" : shortRows && which === "db" ? "db.wnote.app" : shortRows && li ? "li.wnote.app" : shortRows && sl ? "sl.wnote.app" : shortRows && wp ? "wp.wnote.app" : null;   // (+ "0": the same without the key)
      if (keyNote && !menuKeyAsked && invoke) { menuKeyAsked = true; invoke("hotkeys_get").then(function (a) { (a || []).forEach(function (k) { if (k[0] === "menu" && k[1]) menuKey = k[1]; }); }).catch(function () {}); }
      renders.push(function () { need.textContent = keyNote ? (menuKey ? tr(keyNote, { key: menuKey }) : tr(keyNote + "0")) : mp ? tr("map.ov.pnote") : pv ? tr("menu.pvp.wnote") : db ? tr("menu.db.wnote") : th ? tr("menu.th.wnote") : inMenu && (li || sl || wp) ? tr("menu.ls.wnote") : info.on ? tr("menu.w.edit") : tr("menu.w.needon"); });
      if (!th && !mp && !li && !sl && !wp && !inMenu) allTop(c);   // (in the menu these are in the Main tab: allwin)
      // 0.9.81 (Burak, 9 Dec): Always show is ONE setting for both Local Instance windows, so the app's page has one switch above them
      // (it was in both rows: flipping one flipped the other). The GRAVITAS menu keeps it in each row.
      if (li) c.appendChild(row(tr("win.lkalways"), sw(function () { return !!info.lookout_always; }, function (n) { if (invoke) invoke("mode_set", { name: "lookout_always", on: n }); }), tr("win.lkalways.d"), "tip.win.lkalways"));
      // each window is one row (rows.css): its name on the left, its controls grouped on the right in a fixed order:
      // On, Perspective, Shows with, Colour (Apply, Default), Default position (no arrows: windows are dragged in Edit HUD)
      var GROUPS = PANELS;
      list.forEach(function (x) {
        var key = x[0], r = mk("div", "rw"), tt = mk("div", "rw-t"), cs = mk("div", "rw-c");
        tt.appendChild(mk("div", "wname", x[1]));
        if (key === "lookout" || key === "lookwarn") {
          // LOOKOUT's two windows share one switch that keeps the HUD loop running even with every mode off: it is on while either window is on
          var other = key === "lookout" ? "lookwarn" : "lookout";
          cs.appendChild(cg(tr("win.on"), sw(function () { return !!info.lookout && !!(S.win && S.win[key] && S.win[key].on); }, function (n) {
            set("win." + key + ".on", n);
            var anyOn = n || !!(S.win && S.win[other] && S.win[other].on);
            if (invoke) invoke("mode_set", { name: "lookout", on: anyOn });
          }), "tip.win.on"));
          // (both windows: shown whichever panel of the game is open, the lobby and the operations page too)
          if (!li) cs.appendChild(cg(tr("win.lkalways"), sw(function () { return !!info.lookout_always; }, function (n) {
            if (invoke) invoke("mode_set", { name: "lookout_always", on: n });
          }), "tip.win.lkalways"));
        } else if (!sl) cs.appendChild(cg(tr("win.on"), sw(function () { return S.win && S.win[key] && S.win[key].on; }, function (n) { set("win." + key + ".on", n); }), "tip.win.on"));   // (Slingshot: the page's switch at the top is this one)
        // (the menu has no Slingshot page above the row: its switch is here, the same two calls as that page's)
        else if (inMenu) cs.appendChild(cg(tr("win.on"), sw(function () { return info.slingshot_card !== false && S.win && S.win[key] && S.win[key].on; }, function (n) { if (invoke) invoke("mode_set", { name: "slingshot", on: n }); set("win." + key + ".on", n); }), "tip.sl.on"));
        var xs = cs;   // (where the other controls go: in the row, or (cb) in a part below it that the Settings button opens)
        if (short) {
          xs = mk("div", "rw-x"); xs.hidden = true;
          var more = tip(mk("button", "btn sm ghost more", tr("win.more")), th ? "tip.win.more2" : "tip.win.more"); more.setAttribute("aria-expanded", "false");   // (Thargoid, Debrief, PVP: no Shows with)
          more.onclick = function () { var o = xs.hidden; xs.hidden = !o; more.setAttribute("aria-expanded", o ? "true" : "false"); };
          cs.appendChild(more);
        }
        xs.appendChild(cg(tr("win.persp"), leanRange(key), "tip.win.persp"));
        // 0.9.81 (the app's short rows only): this window's own dark ground, the same setting as in Edit HUD (editor.js): 0 % = none, not set yet =
        // the global switch (Combat > Windows) at its level, about 75 %. Default position puts it back to the global one.
        if (short) xs.appendChild(cg(tr("win.ground"), groundRange(key), "tip.win.ground"));
        var sel = mk("select", "sel");
        if (!th) GROUPS.forEach(function (g) {
          var og = document.createElement("optgroup"); og.label = tr(g[0]);
          g[1].forEach(function (k) { var w = WHEN.filter(function (z) { return z[0] === k; })[0]; var o = mk("option", null, w[1]); o.value = k; og.appendChild(o); });
          sel.appendChild(og);
        });
        sel.onchange = function () { set("win." + key + ".when", sel.value); };
        renders.push(function () { var w = S.win && S.win[key]; if (w && document.activeElement !== sel) sel.value = w.when; });
        if (!th) xs.appendChild(cg(tr("win.where"), sel, "tip.win.where"));
        if (GVHud.timed({}, key)) xs.appendChild(cg(tr("win.secs"), durBox(key), "tip.win.secs"));
        var col = document.createElement("input"), pend = false; col.type = "color"; col.className = "swatch";
        var okb = mk("button", "btn sm", tr("col.apply")), dfb = mk("button", "btn sm ghost", tr("col.default")); okb.hidden = true;
        col.oninput = function () { pend = true; okb.hidden = false; };
        okb.onclick = function () { set("win." + key + ".colour", col.value); pend = false; okb.hidden = true; };
        dfb.onclick = function () { col.value = DEFAULT_COLOUR; set("win." + key + ".colour", DEFAULT_COLOUR); pend = false; okb.hidden = true; };
        var cw = cg(tr("win.colour"), col, "tip.win.colour"); cw.appendChild(okb); cw.appendChild(dfb); tip(okb, "tip.col.apply"); tip(dfb, "tip.col.default"); xs.appendChild(cw);
        renders.push(function () { var w = S.win && S.win[key]; if (w && !pend && document.activeElement !== col) col.value = w.colour; });
        var rs = mk("button", "btn sm ghost", tr("menu.w.defpos")); rs.title = tr("menu.w.defpos.d"); rs.onclick = function () { op("reset", { key: key }); }; xs.appendChild(rs);
        var zf = mk("button", "btn sm ghost", tr("menu.w.front")), zb = mk("button", "btn sm ghost", tr("menu.w.back"));
        tip(zf, "tip.w.front"); tip(zb, "tip.w.back");
        zf.onclick = function () { op("zorder", { key: key, dir: "front" }); }; zb.onclick = function () { op("zorder", { key: key, dir: "back" }); };
        xs.appendChild(zf); xs.appendChild(zb);
        r.appendChild(tt); r.appendChild(cs); if (xs !== cs) r.appendChild(xs); c.appendChild(r);
      });
      // 0.9.81 (Burak: "each mode its own preview", 10 s by default and its length can be set): the app's window lists end with their mode's
      // Preview (combat_preview with the mode: only this mode's windows, no mode is turned on) and the length, shared by all modes (preview_s).
      // Only the windows turned on show (Burak: "only the panels he turned on", host.rs draws a window only when it is on): with none on,
      // the switch says so and nothing starts. The GRAVITAS menu over the game keeps its one Tests switch (every window).
      if (shortRows && !inMenu && (cb || th || li || sl || wp)) {
        var pvn = wp ? "wp" : sl ? "sl" : cb ? "combat" : li ? "li" : pv ? "pvp" : which === "db" ? "db" : "th";
        var pg = mk("div", "ogrp", tr("win.preview.h")); c.appendChild(pg);
        var anyOn = function () { return list.some(function (x) { var w = S.win && S.win[x[0]], lk = x[0] === "lookout" || x[0] === "lookwarn"; return !!(w && w.on) && (!lk || !!info.lookout); }); };
        var pvb = sw(function () { return !!info.preview && info.preview_of === pvn; }, function (n) {
          if (n && !anyOn()) { pvb.setAttribute("aria-checked", "false"); toast(tr("win.preview.none")); return; }
          if (invoke) invoke("combat_preview", { on: n, mode: pvn });
        });
        c.appendChild(row(tr("win.preview"), pvb, tr("win.preview.d"), "tip.win.preview"));
        c.appendChild(row(tr("win.preview.len"), rng("preview_s", 5, 60, " s"), tr("win.preview.len.d"), "tip.win.preview.len"));
      }
    },
    /** profiles: the windows set up for a ship, kept under a name; switched by itself when you board that ship */
    profiles: function (p) {
      var c = card("menu.prof.h", p);
      c.appendChild(mk("p", "note", tr("menu.prof.note")));
      var sel = mk("select", "sel"), name = document.createElement("input"); name.className = "txt"; name.placeholder = tr("menu.prof.name");
      var bar = mk("div", "opt"), save = mk("button", "btn", tr("menu.prof.save")), del = mk("button", "btn", tr("menu.prof.delete")), add = mk("button", "btn", tr("menu.prof.new"));
      sel.onchange = function () { if (sel.value) { op("profile.load", sel.value); name.value = sel.value; } };
      save.onclick = function () { if (name.value.trim()) op("profile.save", name.value.trim()); };
      del.onclick = function () { if (sel.value) { op("profile.delete", sel.value); name.value = ""; } };
      add.onclick = function () { name.value = ""; sel.value = ""; name.focus(); };
      c.appendChild(row(tr("menu.prof.active"), sel, undefined, "tip.prof.active")); c.appendChild(row(tr("menu.prof.as"), name, undefined, "tip.prof.as"));
      tip(save, "tip.prof.save"); tip(add, "tip.prof.new"); tip(del, "tip.prof.delete");
      [save, add, del].forEach(function (b) { bar.appendChild(b); }); c.appendChild(bar);
      renders.push(function () {
        var pr = extra.profiles || { names: [], active: "" };
        if (document.activeElement === sel) return;
        var key = pr.names.join("|") + "#" + pr.active;
        if (sel._k !== key) { sel._k = key; sel.innerHTML = ""; var o0 = mk("option", null, pr.names.length ? "" : tr("menu.prof.none")); o0.value = ""; sel.appendChild(o0); pr.names.forEach(function (n) { var o = mk("option", null, n); o.value = n; sel.appendChild(o); }); sel.value = pr.active || ""; if (pr.active && document.activeElement !== name && !name.value) name.value = pr.active; }
      });
    },
    /** the one-button profile picker: choose the ship from the list, save the windows for it, or load / delete a saved profile */
    shipprof: function (p) {
      var c = mk("div", "pp"); p.appendChild(c);
      c.appendChild(mk("p", "note", tr("prof.note")));
      var ship = mk("select", "sel"), save = mk("button", "btn", tr("prof.save")), sv = mk("select", "sel"), del = mk("button", "btn", tr("menu.prof.delete"));
      var custom = document.createElement("input"); custom.className = "txt"; custom.placeholder = tr("prof.custom");
      var cs = mk("button", "btn sm", tr("menu.prof.save"));
      var o0 = mk("option", null, tr("prof.pick")); o0.value = ""; ship.appendChild(o0);
      if (invoke) invoke("ship_names_list").then(function (a) { a.forEach(function (n) { var o = mk("option", null, n); o.value = n; ship.appendChild(o); }); });
      save.onclick = function () { if (ship.value) { op("profile.save", ship.value); ship.value = ""; } };
      sv.onchange = function () { if (sv.value) op("profile.load", sv.value); };
      del.onclick = function () { if (sv.value) op("profile.delete", sv.value); };
      cs.onclick = function () { if (custom.value.trim()) { op("profile.save", custom.value.trim()); custom.value = ""; } };
      c.appendChild(row(tr("prof.ship"), ship, undefined, "tip.prof.ship")); tip(save, "tip.prof.saveship"); c.appendChild(save);
      c.appendChild(row(tr("menu.prof.active"), sv, undefined, "tip.prof.active")); tip(del, "tip.prof.delete"); c.appendChild(del);
      tip(custom, "tip.prof.custom"); tip(cs, "tip.prof.as"); var cr = mk("div", "opt"); cr.appendChild(custom); cr.appendChild(cs); c.appendChild(cr);
      renders.push(function () {
        var pr = extra.profiles || { names: [], active: "" };
        var lab = document.getElementById("profLabel"); if (lab) lab.textContent = pr.active ? tr("prof.btn") + ": " + pr.active : tr("prof.btn");
        if (document.activeElement === sv) return;
        var key = pr.names.join("|") + "#" + pr.active;
        if (sv._k !== key) { sv._k = key; sv.innerHTML = ""; var e0 = mk("option", null, pr.names.length ? "" : tr("menu.prof.none")); e0.value = ""; sv.appendChild(e0); pr.names.forEach(function (n) { var o = mk("option", null, n); o.value = n; sv.appendChild(o); }); sv.value = pr.active || ""; }
      });
    },
    /** ship order: your ships first in Targets by value */
    order: function (p, _x, inner) {
      var c = inner ? p : card("menu.ord.h", p), list = mk("div", "chips"), sel = mk("select", "sel");
      c.appendChild(mk("p", "note", tr("menu.ord.note"))); c.appendChild(list);
      c.appendChild(row(tr("menu.ord.add"), sel, undefined, "tip.ord.add"));
      var names = null;
      function sendOrder(a) { set("order", a); }
      sel.onchange = function () { if (sel.value && (S.order || []).length < 12 && (S.order || []).indexOf(sel.value) < 0) sendOrder((S.order || []).concat([sel.value])); sel.value = ""; };
      renders.push(function () {
        if (!names && invoke) { names = []; invoke("ship_names_list").then(function (a) { names = a; sel.innerHTML = ""; var o0 = mk("option", null, tr("menu.ord.pick")); o0.value = ""; sel.appendChild(o0); a.forEach(function (n) { var o = mk("option", null, n); o.value = n; sel.appendChild(o); }); }); }
        var key = (S.order || []).join("|"); if (list._k === key) return; list._k = key; list.innerHTML = "";
        (S.order || []).forEach(function (n, i) { var ch = mk("span", "chip2", (i + 1) + ". " + n), x = tip(mk("button", "x", "\u2715"), "tip.ord.remove"); x.onclick = function () { var a = (S.order || []).slice(); a.splice(i, 1); sendOrder(a); }; ch.appendChild(x); list.appendChild(ch); });
        if (!(S.order || []).length) list.appendChild(mk("span", "note", tr("menu.ord.none")));
      });
    },
    /** the Claims reset line */
    claims: function (p) {
      var c = card("menu.claims.h", p), u = claimsUndo();
      claimSw(c);
      // Show claims and Restore claims: the same two jobs as the keys (Settings > Key Bindings)
      var bs = tip(mk("button", "btn", tr("menu.act.claims_show")), "tip.act.claims_show"), br = tip(mk("button", "btn", tr("menu.act.claims_restore")), "tip.act.claims_restore");
      bs.onclick = function () { if (invoke) invoke("combat_action", { name: "claims_show" }); };
      br.onclick = function () { if (invoke) invoke("combat_action", { name: "claims_restore" }); };
      var ar = mk("div", "acts"); ar.appendChild(bs); ar.appendChild(br);
      c.appendChild(u.st); c.appendChild(ar); c.appendChild(u.b);
    },
    /** 0.9.81, the app's Combat > Behaviour: the Claims card with its two switches only (its buttons are in Overview > Quick actions) */
    cbclaims: function (p) { claimSw(card("menu.claims.h", p)); },
    /** how the windows look */
    look: function (p) { lookAll(card("menu.combat.look", p)); },
    /** the GRAVITAS menu's Main tab: what counts for every window of every mode, then when the windows show at all */
    allwin: function (p) { var c = card("menu.all.h", p); lookAll(c); allTop(c); },
    showwhen: function (p) {
      var c = card("beh.g.show", p);
      ["always", "front", "hide_maps", "look_hide"].forEach(function (k) { c.appendChild(flagRow(k)); });
      c.appendChild(mk("div", "ogrp", tr("beh.g.look"))); lookRows(c);
    },
    /** Targets by value: what is in the list, in which order, and your ships */
    targets: function (p) {
      var c = card("tg.h", p);
      c.appendChild(mk("p", "note", tr("tg.note")));
      c.appendChild(row(tr("menu.k.rows"), rng("rows", 1, 20, ""), undefined, "tip.k.rows"));
      var sel = mk("select", "sel");
      [["v", tr("tg.sort.v")], ["s", tr("tg.sort.s")]].forEach(function (o) { var e = mk("option", null, o[1]); e.value = o[0]; sel.appendChild(e); });
      sel.onchange = function () { set("sort", sel.value); };
      renders.push(function () { if (S.sort && document.activeElement !== sel) sel.value = S.sort; });
      c.appendChild(row(tr("tg.sort"), sel, undefined, "tip.tg.sort"));
      c.appendChild(row(tr("menu.k.gone"), sw(function () { return S.show_gone; }, function (n) { set("show_gone", n); }), undefined, "tip.k.gone"));
      c.appendChild(mk("h3", "sub2", tr("tg.ships")));
      SEC.order(c, null, true);
    },
    /** the wing bonus */
    wing: function (p) {
      var c = card("beh.wing.h", p);
      c.appendChild(mk("p", "note", tr("beh.wing.note")));
      c.appendChild(row(tr("menu.k.wing"), sw(function () { return S.wing_bonus_on; }, function (n) { set("wing_bonus_on", n); }), undefined, "tip.k.wing"));
      c.appendChild(row(tr("menu.k.wingop"), sw(function () { return S.wing_bonus_op; }, function (n) { set("wing_bonus_op", n); }), undefined, "tip.k.wingop"));
    },
    /** how the windows behave */
    behave: function (p) {
      var c = card("beh.h", p);
      c.appendChild(row(tr("menu.k.feedrows"), rng("feed_rows", 1, 10, ""), tr("menu.k.feedrows.d"), "tip.k.feedrows"));
      c.appendChild(row(tr("menu.k.brief"), sw(function () { return S.brief; }, function (n) { set("brief", n); }), tr("menu.k.brief.d"), "tip.k.brief"));
      c.appendChild(row(tr("menu.k.calm"), rng("calm_s", 3, 60, " s"), tr("menu.k.calm.d"), "tip.k.calm"));
      c.appendChild(row(tr("menu.k.report"), rng("report_s", 5, 600, " s"), undefined, "tip.k.report"));
      FLAGS.forEach(function (f) { c.appendChild(flagRow(f[0])); });
      lookRows(c);
    },
    /** Combat > Behaviour, in groups. The GRAVITAS menu has only the fight and the feed here: "when the windows show" and free look are in its
     *  Main tab (showwhen), and the report's duration is in the Combat Report's own row. */
    cbbehave: function (p) {
      var c = card("beh.h", p);
      function head(k) { c.appendChild(mk("div", "ogrp", tr(k))); }
      if (!inMenu) { head("beh.g.show"); ["always", "front", "hide_maps", "look_hide"].forEach(function (k) { c.appendChild(flagRow(k)); }); }
      head("beh.g.fight");
      c.appendChild(row(tr("menu.k.calm"), rng("calm_s", 3, 60, " s"), tr("menu.k.calm.d"), "tip.k.calm"));
      ["sc_ends", "drop_lost"].forEach(function (k) { c.appendChild(flagRow(k)); });
      head("beh.g.feed");
      c.appendChild(row(tr("menu.k.feedrows"), rng("feed_rows", 1, 10, ""), tr("menu.k.feedrows.d"), "tip.k.feedrows"));
      c.appendChild(row(tr("menu.k.brief"), sw(function () { return S.brief; }, function (n) { set("brief", n); }), tr("menu.k.brief.d"), "tip.k.brief"));
      c.appendChild(flagRow("bonds"));
      if (!inMenu) { head("beh.g.look"); lookRows(c); }
    },
    /** tests: the test panel, made-up fights */
    tests: function (p) {
      var c = card("menu.tests", p);
      // Preview shows what one Edit HUD tab shows: the same rule (hudgroups.js), sent as the windows to leave out (short-lived ones too, as there)
      c.appendChild(mk("h3", "sub2", tr("win.preview"))); c.appendChild(mk("p", "note", tr("combat.preview.desc")));
      var shownTab = "", tabSw = [], tabNone = [];
      GVHud.TABS.forEach(function (g) {
        var none = mk("p", "note", tr("prev.none")); none.style.display = "none";
        var b = sw(function () { return !!info.preview && info.preview_of === "hud" && shownTab === g; }, function (n) {
          tabNone.forEach(function (x) { x.style.display = "none"; });
          if (!n) { if (invoke) invoke("combat_preview", { on: false, mode: "hud" }); return; }
          var hide = [], any = false;
          Object.keys(S.win || {}).forEach(function (k) {
            if (!GVHud.inTab(g, k, S.win[k].when) || GVHud.BRIEF[k] || (k === "slingshot" && info.slingshot_card === false)) hide.push(k);
            else if (k !== "debrief" && S.win[k].on && ((k !== "lookout" && k !== "lookwarn") || info.lookout)) any = true;
          });
          if (!any) { b.setAttribute("aria-checked", "false"); none.style.display = ""; return; }
          shownTab = g;
          tabSw.forEach(function (x) { if (x !== b) x.setAttribute("aria-checked", "false"); }); // (at once: one tab at a time)
          if (invoke) invoke("combat_preview", { on: true, mode: "hud", hidden: hide });
        });
        tabSw.push(b); tabNone.push(none);
        c.appendChild(row(tr("ed.tab." + g), b, undefined, "tip.prev." + g)); c.appendChild(none);
      });
    },
    /** Fight history and Hunt history: one list builder (o.pre = the command family, "past" or "th"), rows since 0.9.81 */
    past: function (p) { pastList(p, { pre: "past", h: "past.h", note: "past.note", none: "past.none", tip: "tip.past.list" }); },
    thpast: function (p) { pastList(p, { pre: "th", h: "th.past.h", note: "th.past.note", none: "th.past.none", tip: "tip.th.past.list" }); },
    /** the System map over the game (mapwin.rs): on or off, how big, where */
    /** 0.9.56: where the System map shows (which game panel, perspective, colour, default position): the same row as every other window */
    mapwin: function (p) { SEC.windows(p, "map"); },
    liwin: function (p) { SEC.windows(p, "li"); },
    slwin: function (p) { SEC.windows(p, "sl"); },
    /** WAYPOINTS (app 0.9.85): its two windows (short rows, a Preview) and its own switches: the mode, the nearest place on arrival, how many places the list shows */
    wpwin: function (p) { SEC.windows(p, "wp"); },
    wpmode: function (p) {
      var c = card(null, p);
      c.appendChild(row(tr("wp.mode"), sw(function () { return info.waypoints !== false; }, function (n) { if (invoke) invoke("mode_set", { name: "waypoints", on: n }); }), tr("wp.mode.d"), "tip.wp.mode"));
      c.appendChild(row(tr("wp.auto"), sw(function () { return info.waypoints_auto !== false; }, function (n) { if (invoke) invoke("wp_setting", { key: "auto", value: n ? 1 : 0 }); }), tr("wp.auto.d"), "tip.wp.auto"));
      var rows = mk("input", "txt"); rows.type = "number"; rows.min = 1; rows.max = 12; rows.style.width = "80px"; tip(rows, "tip.wp.rows"); rows.setAttribute("aria-label", tr("wp.rows"));
      rows.onchange = function () { var n = Math.max(1, Math.min(12, parseInt(rows.value, 10) || 5)); rows.value = n; if (invoke) invoke("wp_setting", { key: "rows", value: n }); };
      renders.push(function () { if (document.activeElement !== rows && info.waypoints_rows != null) rows.value = info.waypoints_rows; });
      c.appendChild(row(tr("wp.rows"), rows, tr("wp.rows.d"), "tip.wp.rows"));
      // the map's direction (heading up: the nose is up, or north up)
      var dir = mk("select", "sel"); tip(dir, "tip.wp.orient"); dir.setAttribute("aria-label", tr("wp.orient"));
      [["1", "wp.orient.head"], ["0", "wp.orient.north"]].forEach(function (o) { var e = mk("option", null, tr(o[1])); e.value = o[0]; dir.appendChild(e); });
      dir.onchange = function () { if (invoke) invoke("wp_setting", { key: "orient", value: parseInt(dir.value, 10) }); };
      renders.push(function () { if (document.activeElement !== dir && info.waypoints_heading_up != null) dir.value = info.waypoints_heading_up ? "1" : "0"; });
      c.appendChild(row(tr("wp.orient"), dir, tr("wp.orient.d"), "tip.wp.orient"));
      // Smooth Motion: between the game's readings the compass and the map move on by an estimate (off: only what the game wrote)
      c.appendChild(row(tr("wp.smooth"), sw(function () { return info.waypoints_smooth !== false; }, function (n) { if (invoke) invoke("wp_setting", { key: "smooth", value: n ? 1 : 0 }); }), tr("wp.smooth.d"), "tip.wp.smooth"));
      // Auto Zoom: the in-game map chooses how far it reaches (off: the player, with the zoom keys, which turn it off by themselves)
      c.appendChild(row(tr("wp.zoom"), sw(function () { return info.waypoints_zoom_auto !== false; }, function (n) { if (invoke) invoke("wp_setting", { key: "zoom", value: n ? 1 : 0 }); }), tr("wp.zoom.d"), "tip.wp.zoom"));
      // Online Name Suggestions: the System and Body boxes of the page also ask gravitasmap.com (the typed letters, or the system name, nothing else)
      c.appendChild(row(tr("wp.online"), sw(function () { return info.waypoints_online !== false; }, function (n) { if (invoke) invoke("wp_setting", { key: "online", value: n ? 1 : 0 }); }), tr("wp.online.d"), "tip.wp.online"));
    },
    /** Local Instance's warning sound (warnsound.rs): on or off, which one, how loud (0 to 100 %) and a button to hear it. A build without the
     *  sounds has no card. */
    lisound: function (p) {
      var c = card("li.snd.h", p);
      function now() { return info.li_sound || {}; }
      function send(key, value) { if (info.li_sound) info.li_sound[key] = value; if (invoke) invoke("li_sound_set", { key: key, value: value }); }
      c.appendChild(row(tr("li.snd.on"), sw(function () { return now().on !== false; }, function (n) { send("on", n); }), tr("li.snd.on.d"), "tip.li.snd.on"));
      var pick = tip(mk("select", "sel"), "tip.li.snd.pick"), test = tip(mk("button", "btn sm ghost", tr("li.snd.test")), "tip.li.snd.test"), two = mk("span", "cg"), filled = 0;
      pick.onchange = function () { send("pick", pick.value); };
      test.onclick = function () { if (invoke) invoke("li_sound_test"); };
      two.appendChild(pick); two.appendChild(test);
      c.appendChild(row(tr("li.snd.pick"), two, null, "tip.li.snd.pick"));
      var vol = mk("div", "rng"), i = tip(document.createElement("input"), "tip.li.snd.vol"), b = mk("b");
      i.type = "range"; i.min = 0; i.max = 100; i.step = 5;
      i.oninput = function () { b.textContent = i.value + "%"; };
      i.onchange = function () { send("volume", parseInt(i.value, 10)); };
      vol.appendChild(i); vol.appendChild(b);
      c.appendChild(row(tr("li.snd.vol"), vol, null, "tip.li.snd.vol"));
      renders.push(function () {
        var s = now(), list = s.list || [];
        c.hidden = !list.length;
        if (list.length !== filled) { filled = list.length; pick.textContent = ""; list.forEach(function (x) { var o = mk("option", null, x[1]); o.value = x[0]; pick.appendChild(o); }); }
        if (document.activeElement !== pick && s.pick) pick.value = s.pick;
        if (document.activeElement !== i && s.volume != null) { i.value = s.volume; b.textContent = s.volume + "%"; }
      });
    },
    /** 0.9.81 (Burak, 9 Dec): what Local Instance reads, as the Debrief and PVP pages say what they read (PRIVACY.md says it in full) */
    liinfo: function (p) { var c = card("li.info.h", p); c.appendChild(mk("p", "note", tr("li.info"))); stays(c, "li.info2"); },
    /** 0.9.81 (Burak, 9 Dec), the app's On Foot page: one card with the mode's switch and what it does today. The GRAVITAS menu's
     *  On Foot tab shows the same card. */
    footapp: function (p) {
      var c = card(null, p);
      c.appendChild(row(tr("menu.mode.foot"), sw(function () { return info.foot !== false; }, function (n) { if (invoke) invoke("mode_set", { name: "foot", on: n }); }), tr("foot.on.d"), "tip.mode.foot.on"));
    },
    cbwin: function (p) { SEC.windows(p, "cb"); },   // (0.9.81: the app's Combat > Windows, short rows)
    mapov: function (p) {
      var c = card("map.ov.h", p), M = {};
      c.appendChild(mk("p", "note", tr("map.ov.note")));
      function put(k, v) { M[k] = v; if (invoke) invoke("map_set", { key: k, value: v }); }
      c.appendChild(row(tr("map.ov.on"), sw(function () { return !!(S.win && S.win.sysmap && S.win.sysmap.on); }, function (n) { set("win.sysmap.on", n); }), undefined, "tip.map.on"));
      [["w", "map.ov.w", 300, 1100, "tip.map.w"], ["h", "map.ov.hh", 160, 800, "tip.map.hh"]].forEach(function (r) {
        var d = mk("div", "rng"), i = document.createElement("input"), b = mk("b");
        i.type = "range"; i.min = r[2]; i.max = r[3];
        var tm = 0;
        i.oninput = function () { b.textContent = i.value; if (!tm) tm = setTimeout(function () { tm = 0; put(r[0], parseInt(i.value, 10)); }, 90); }; // (the card follows the slider while it moves)
        i.onchange = function () { clearTimeout(tm); tm = 0; put(r[0], parseInt(i.value, 10)); };
        i.setAttribute("aria-label", tr(r[1])); tip(i, r[4]); d.appendChild(i); d.appendChild(b); c.appendChild(row(tr(r[1]), d, undefined, r[4]));
        renders.push(function () { if (document.activeElement !== i && M[r[0]] != null) { i.value = M[r[0]]; b.textContent = Math.round(M[r[0]]); } });
      });
      renders.push(function () { if (invoke) invoke("map_get").then(function (m) { if (m && !(c.contains(document.activeElement) && document.activeElement.type === "range")) M = m; }).catch(function () {}); });
    },
    /** the GRAVITAS MAP: the main button of the Map page and of the menu's Map tab */
    mapopen: function (p) {
      var c = card(null, p), l = mk("div", "hd-l"), h = mk("div", "hdrow");
      l.appendChild(mk("h2", null, tr("map.open.h"))); l.appendChild(mk("p", "note", tr("map.open.note")));
      var b = tip(mk("button", "btn go map", tr("map.open.btn")), "tip.map.site"); b.onclick = function () { if (invoke) invoke("map_open_site", { mode: null }); };
      h.appendChild(l); h.appendChild(b); c.appendChild(h);
    },
    /** 0.9.81: the app's Overlay page (the Overlay button on the Map card): the System map over the game in ONE card. Its switch shows once
     *  (mapov and the mapwin row both had one: the same setting), then Size, Look and Place. The GRAVITAS menu over the game keeps mapov + mapwin. */
    mapoverlay: function (p) {
      var c = card("map.ov.h", p), key = "sysmap", M = {};
      function w() { return S.win && S.win[key]; }
      function head(k) { c.appendChild(mk("div", "ogrp", tr(k))); }
      function put(k, v) { M[k] = v; if (invoke) invoke("map_set", { key: k, value: v }); }
      c.appendChild(mk("p", "note", tr("map.ov.note")));
      c.appendChild(row(tr("map.ov.on"), sw(function () { return !!(w() && w().on); }, function (n) { set("win." + key + ".on", n); }), undefined, "tip.map.on"));
      head("map.ov.g.size");   // (the same sliders as mapov: map_set / map_get)
      [["w", "map.ov.w", 300, 1100, "tip.map.w"], ["h", "map.ov.hh", 160, 800, "tip.map.hh"]].forEach(function (r) {
        var d = mk("div", "rng"), i = document.createElement("input"), b = mk("b");
        i.type = "range"; i.min = r[2]; i.max = r[3];
        var tm = 0;
        i.oninput = function () { b.textContent = i.value; if (!tm) tm = setTimeout(function () { tm = 0; put(r[0], parseInt(i.value, 10)); }, 90); };
        i.onchange = function () { clearTimeout(tm); tm = 0; put(r[0], parseInt(i.value, 10)); };
        i.setAttribute("aria-label", tr(r[1])); tip(i, r[4]); d.appendChild(i); d.appendChild(b); c.appendChild(row(tr(r[1]), d, undefined, r[4]));
        renders.push(function () { if (document.activeElement !== i && M[r[0]] != null) { i.value = M[r[0]]; b.textContent = Math.round(M[r[0]]); } });
      });
      renders.push(function () { if (invoke && onScreen(c)) invoke("map_get").then(function (m) { if (m && !(c.contains(document.activeElement) && document.activeElement.type === "range")) M = m; }).catch(function () {}); });
      head("map.ov.g.look");   // (the same controls as the window row: windows())
      c.appendChild(row(tr("win.persp"), leanRange(key), undefined, "tip.win.persp"));
      c.appendChild(row(tr("win.ground"), groundRange(key), undefined, "tip.win.ground"));
      var col = document.createElement("input"), pend = false; col.type = "color"; col.className = "swatch"; tip(col, "tip.win.colour");
      var okb = tip(mk("button", "btn sm", tr("col.apply")), "tip.col.apply"), dfb = tip(mk("button", "btn sm ghost", tr("col.default")), "tip.col.default"); okb.hidden = true;
      col.oninput = function () { pend = true; okb.hidden = false; };
      okb.onclick = function () { set("win." + key + ".colour", col.value); pend = false; okb.hidden = true; };
      dfb.onclick = function () { col.value = DEFAULT_COLOUR; set("win." + key + ".colour", DEFAULT_COLOUR); pend = false; okb.hidden = true; };
      var cb = mk("div", "obtns"); [col, okb, dfb].forEach(function (e) { cb.appendChild(e); }); c.appendChild(row(tr("win.colour"), cb, undefined, "tip.win.colour"));
      renders.push(function () { var x = w(); if (x && !pend && document.activeElement !== col) col.value = x.colour; });
      head("map.ov.g.place");
      var sel = mk("select", "sel"); tip(sel, "tip.win.where");
      PANELS.forEach(function (g) {
        var og = document.createElement("optgroup"); og.label = tr(g[0]);
        g[1].forEach(function (k) { var z = WHEN.filter(function (q) { return q[0] === k; })[0]; var o = mk("option", null, z[1]); o.value = k; og.appendChild(o); });
        sel.appendChild(og);
      });
      sel.onchange = function () { set("win." + key + ".when", sel.value); };
      renders.push(function () { var x = w(); if (x && document.activeElement !== sel) sel.value = x.when; });
      c.appendChild(row(tr("win.where"), sel, undefined, "tip.win.where"));
      var bb = mk("div", "obtns"), rs = mk("button", "btn sm ghost", tr("menu.w.defpos")), zf = tip(mk("button", "btn sm ghost", tr("menu.w.front")), "tip.w.front"), zb = tip(mk("button", "btn sm ghost", tr("menu.w.back")), "tip.w.back");
      rs.title = tr("menu.w.defpos.d"); rs.onclick = function () { op("reset", { key: key }); };
      zf.onclick = function () { op("zorder", { key: key, dir: "front" }); }; zb.onclick = function () { op("zorder", { key: key, dir: "back" }); };
      [rs, zf, zb].forEach(function (e) { bb.appendChild(e); }); c.appendChild(row(tr("map.ov.order"), bb, undefined, "tip.map.order"));
    },
    /** Visits: the retrospective travel map (visits*.js builds it, the Rust side sends an index (visits_index) and one month at a time (visits_month)) */
    visits: function (p) { if (window.GVV) GVV.mount(p, window.GVC.h); },
    /** the Debrief page: its mode switch. 0.9.81 (Burak, 9 Dec): no report, no record, so the Observations switch went to PVP (pvpRows).
     *  The app's page starts with the switch (no card title saying the page again, as Combat, Thargoid and PVP), then what it reads;
     *  the GRAVITAS menu keeps its title and the note first. */
    dbmode: function (p) {
      var c = card(shortRows ? null : "db.mode.h", p), note = mk("p", "note", tr("db.privacy"));
      if (!shortRows) c.appendChild(note);
      c.appendChild(row(tr("db.mode.on"), sw(function () { return !!info.debrief; }, function (n) { if (invoke) invoke("mode_set", { name: "debrief", on: n }); }), tr("db.mode.on.d"), "tip.db.on"));
      if (shortRows) c.appendChild(note);
    },
    dbwin: function (p) { SEC.windows(p, "db"); },
    /** which of the game's ship keys Debrief follows (from the Bindings file), and which it cannot */
    dbbinds: function (p) {
      var c = card("db.binds.h", p), box = mk("div", "note");
      c.appendChild(mk("p", "note", tr("db.binds.note"))); c.appendChild(box);
      function load() {
        if (!invoke) return;
        invoke("db_binds").then(function (b) {
          box.innerHTML = "";
          if (!b || !(b.followed || []).length) { box.textContent = tr("db.binds.none"); return; }
          var axn = function (k) { return { Bindings_MouseRoll: "roll", Bindings_MousePitch: "pitch", Bindings_MouseYaw: "yaw", Bindings_MousePitchInverted: "pitch" }[k]; };
          var ul = mk("div"); ul.style.cssText = "columns:2;column-gap:24px;font-size:12px;line-height:1.7";
          b.followed.forEach(function (x) { ul.appendChild(mk("div", null, x.key + "  \u2192  " + x.acts.join(" / "))); });
          if ((b.wheel.up || []).length) ul.appendChild(mk("div", null, tr("db.binds.wheelup") + "  \u2192  " + b.wheel.up.join(" / ")));
          if ((b.wheel.down || []).length) ul.appendChild(mk("div", null, tr("db.binds.wheeldown") + "  \u2192  " + b.wheel.down.join(" / ")));
          box.appendChild(ul);
          if (b.untracked.length) box.appendChild(mk("p", "note", tr("db.binds.untracked") + " " + b.untracked.map(function (x) { return x.key + " (" + x.acts.join(" / ") + ")"; }).join(", ")));
          if (b.elsewhere.length) box.appendChild(mk("p", "note", tr("db.binds.else") + " " + b.elsewhere.join(", ")));
          var m = b.mouse || {};
          box.appendChild(mk("p", "note", tr("db.binds.mouse", { x: tr("db.ax." + (axn(m.x) || "x")), y: tr("db.ax." + (axn(m.y) || "x")), decay: m.decay ? tr("db.binds.decay") : "" })));
        }).catch(function () {});
      }
      load(); every(6000, c, load);
    },
    /** Past debriefs: the list, and the graph of the one picked */
    dbpast: function (p) {
      var c = card("db.past.h", p);
      c.appendChild(mk("p", "note", tr("db.past.note")));
      var sel = mk("select", "sel"); sel.size = 8; sel.style.cssText = "width:100%;margin:8px 0"; c.appendChild(sel); tip(sel, "tip.db.past.list");
      var bar = mk("div", "opt"), b2 = mk("button", "btn", tr("past.show")), b5 = tip(mk("button", "btn", tr("past.fav")), "tip.past.fav"), b3 = mk("button", "btn", tr("past.del")), b4 = mk("button", "btn", tr("past.undo"));
      tip(b2, "tip.db.past.show"); tip(b3, "tip.past.del"); tip(b4, "tip.past.undo"); b4.hidden = true;
      [b2, b5, b3, b4].forEach(function (b) { bar.appendChild(b); }); c.appendChild(bar);
      var view = mk("div"); c.appendChild(view);
      var items = [], sig = null;
      function chosen() { var i = sel.selectedIndex; return i >= 0 ? items[i] : null; }
      function show() {
        var x = chosen(); [b2, b3, b5].forEach(function (b) { b.disabled = !x; });
        b5.textContent = tr(x && x.fav ? "past.unfav" : "past.fav"); tip(b5, x && x.fav ? "tip.past.unfav" : "tip.past.fav");
        view.innerHTML = "";
        if (!x) { view.appendChild(mk("p", "note", tr("db.past.none"))); return; }
        invoke("db_get", { t0: x.t0, lang: getLang() }).then(function (v) { view.innerHTML = ""; if (v && window.GVG) view.appendChild(GVG.draw(v, tr)); }).catch(function () {});
      }
      function fill(pick, keep) {
        if (!invoke) return;
        invoke("db_list", { lang: getLang() }).then(function (a) {
          items = a; sel.innerHTML = ""; sig = JSON.stringify(a.map(function (x) { return [x.t0, x.fav]; }));
          a.forEach(function (it, i) { var o2 = mk("option", null, (it.fav ? "\u2605 " : "") + (it.t0 ? when(it.t0) : "?") + "  " + it.line); o2.value = i; sel.appendChild(o2); });
          var at = Math.min(pick || 0, a.length - 1);
          if (keep != null) a.forEach(function (it, i) { if (it.t0 === keep) at = i; });
          if (a.length) sel.selectedIndex = at;
          show();
        }).catch(function () {});
      }
      sel.onchange = show;
      b2.onclick = function () { var x = chosen(); if (x) { invoke("db_show", { t0: x.t0 }); toast(tr("past.shown")); } };
      b5.onclick = function () { var x = chosen(); if (x) invoke("db_fav", { t0: x.t0, on: !x.fav }).then(function () { fill(0, x.t0); }); };
      b3.onclick = function () { var x = chosen(), i = sel.selectedIndex; if (!x) return; invoke("db_delete", { t0: x.t0 }).then(function () { fill(i); b4.hidden = false; setTimeout(function () { b4.hidden = true; }, 8000); }); };
      b4.onclick = function () { invoke("db_undo").then(function () { b4.hidden = true; fill(0); }); };
      fill(0);
      every(3000, c, function () {
        if (!invoke) return;
        invoke("db_list", { lang: getLang() }).then(function (a) {
          if (JSON.stringify(a.map(function (x) { return [x.t0, x.fav]; })) !== sig) { var x = chosen(); fill(sel.selectedIndex, x ? x.t0 : null); }
        }).catch(function () {});
      });
    },
    /** the PVP page: the mode switch, the two options, where the files are */
    pvpmode: function (p) {
      var c = card("pvp.mode.h", p);
      stays(c, "pvp.privacy");
      pvpRows(c);
      var b = tip(mk("button", "btn", tr("pvp.folder")), "tip.pvp.folder"); b.onclick = function () { if (invoke) invoke("pvp_folder"); };
      c.appendChild(b); c.appendChild(mk("p", "note", tr("pvp.where")));
    },
    /** 0.9.81, the app's PVP page: as the Combat and Thargoid pages, the mode's switch first (no card title saying it again), then what a
     *  file holds, then the files in one row with their folder button (no raw path). The GRAVITAS menu keeps pvpmode. */
    pvpapp: function (p) {
      var c = card(null, p);
      pvpRows(c);
      stays(c, "pvp.privacy");
      var b = tip(mk("button", "btn", tr("pvp.folder")), "tip.pvp.folder"); b.type = "button"; b.onclick = function () { if (invoke) invoke("pvp_folder"); };
      c.appendChild(row(tr("pvp.files"), b, tr("pvp.files.d")));
    },
    pvpwin: function (p) { SEC.windows(p, "pvp"); },
    /** the PVP fights kept as files: the list, and the graph of the one picked */
    pvpfights: function (p) {
      var c = card("pvp.list.h", p);
      c.appendChild(mk("p", "note", tr("pvp.list.note")));
      var items = [], sig = null;
      var L = rowList(tr("pvp.list.h"), "tip.pvp.list", function () { show(); }); c.appendChild(L.el);   // (0.9.81: rows, as the Fight and Hunt history)
      c.appendChild(mk("p", "note", tr("pvp.next")));
      var view = mk("div"); c.appendChild(view);
      function chosen() { var i = L.at(); return i >= 0 ? items[i] || null : null; }
      function show() {
        var x = chosen(); view.innerHTML = "";
        if (!x) { view.appendChild(mk("p", "note", tr("pvp.list.none"))); return; }
        invoke("pvp_get", { name: x.name, lang: getLang() }).then(function (v) { view.innerHTML = ""; if (v && window.GVG) view.appendChild(GVG.draw(v, tr)); }).catch(function () {});
      }
      function fill(keep) {
        if (!invoke) return;
        invoke("pvp_list").then(function (a) {
          items = a; sig = JSON.stringify(a.map(function (x) { return x.name; }));
          var at = 0; if (keep) a.forEach(function (it, i) { if (it.name === keep) at = i; });
          L.fill(a.map(function (it) {
            return [it.t0 ? when(it.t0) : "?", tr("pvp.vs", { opp: it.opp }) + "  #" + it.no + "  \u00b7  " + tr("pvp.res." + (it.result || "unknown")) + "  \u00b7  " + Math.floor((it.len || 0) / 60) + ":" + String(Math.round(it.len || 0) % 60).padStart(2, "0")];
          }), at);
          show();
        }).catch(function () {});
      }
      fill();
      every(3000, c, function () {
        if (!invoke) return;
        invoke("pvp_list").then(function (a) { if (JSON.stringify(a.map(function (x) { return x.name; })) !== sig) { var x = chosen(); fill(x ? x.name : null); } }).catch(function () {});
      });
    },
    /** PVP: your fight files and the other commander's, matched by who fought whom and when, put on one clock and read together */
    pvpcompare: function (p) {
      var c = card("pvp.cmp.h", p);
      c.appendChild(mk("p", "note", tr("pvp.cmp.note")));
      var mine = [], theirs = [], pairs = null, nudge = 0, shown = null;
      function pick(multi, cb) {
        var i = document.createElement("input"); i.type = "file"; i.multiple = !!multi; i.accept = ".gravitas,.json,application/json";
        i.onchange = function () {
          var fs = Array.prototype.slice.call(i.files || []).filter(function (f) { return f.size <= 4000000; });
          Promise.all(fs.map(function (f) { return f.text().then(function (t) { return { name: f.name, text: t }; }); })).then(cb);
        };
        i.click();
      }
      var box = mk("div", "pvp-cmp"); box.style.cssText = "display:grid;grid-template-columns:1fr 1fr;gap:14px;margin:10px 0";
      function col(titleKey, list, extra) {
        var d = mk("div"); d.appendChild(mk("h3", null, tr(titleKey))); d.style.cssText = "font-size:12.5px";
        var bar = mk("div", "opt"); extra.forEach(function (b) { bar.appendChild(b); }); d.appendChild(bar);
        var ul = mk("div", "note"); d.appendChild(ul); d._ul = ul; return d;
      }
      var bMine = tip(mk("button", "btn", tr("pvp.cmp.mine")), "tip.pvp.cmp.mine"), bMineF = tip(mk("button", "btn", tr("pvp.cmp.files")), "tip.pvp.cmp.files");
      var bThe = tip(mk("button", "btn", tr("pvp.cmp.files")), "tip.pvp.cmp.files"), bClear = tip(mk("button", "btn", tr("pvp.cmp.clear")), "tip.pvp.cmp.clear2");
      var bClearMine = tip(mk("button", "btn", tr("pvp.cmp.clear")), "tip.pvp.cmp.clear1");   // (0.9.81: each side its own Clear; the one Clear sat on the other side and cleared both)
      var cMine = col("pvp.cmp.you", mine, [bMine, bMineF, bClearMine]), cThe = col("pvp.cmp.them", theirs, [bThe, bClear]);
      box.appendChild(cMine); box.appendChild(cThe); c.appendChild(box);
      // (0.9.81: the fights found in both sets as rows, the look of every list in the app: rowList)
      var L = rowList(tr("pvp.cmp.h"), "tip.pvp.cmp.list", function () { nudge = 0; ni.value = 0; nb.textContent = "0 s"; open(); }); L.el.hidden = true; c.appendChild(L.el);
      var info = mk("p", "note"); c.appendChild(info);
      var nud = mk("div", "rng"), ni = document.createElement("input"), nb = mk("b"); ni.type = "range"; ni.min = -30; ni.max = 30; ni.step = 0.5; ni.value = 0; nb.textContent = "0 s";
      nud.appendChild(ni); nud.appendChild(nb); var nrow = row(tr("pvp.cmp.nudge"), nud, tr("pvp.cmp.nudge.d"), "tip.pvp.cmp.nudge"); c.appendChild(nrow); nrow.hidden = true;
      var view = mk("div"); c.appendChild(view);
      function names(list, ul) { ul.textContent = list.length ? list.map(function (x) { return x.name; }).join(", ") : tr("pvp.cmp.none"); }
      function render() {
        names(mine, cMine._ul); names(theirs, cThe._ul);
        L.fill([], 0); L.el.hidden = true; view.innerHTML = ""; info.textContent = ""; nrow.hidden = true; pairs = null; shown = null;
        if (!mine.length || !theirs.length || !invoke) return;
        invoke("pvp_pairs", { mine: mine.map(function (x) { return x.text; }), theirs: theirs.map(function (x) { return x.text; }) }).then(function (r) {
          pairs = r;
          var bad = r.mine.concat(r.theirs).filter(function (x) { return !x; }).length;
          L.fill(r.pairs.map(function (p) {
            var a = r.mine[p.ai], b = r.theirs[p.bi];
            return [a.t0 ? when(a.t0) : "?", tr("pvp.vs", { opp: a.opp }) + "  #" + a.no + " \u2194 #" + b.no + "  \u00b7  " + tr("pvp.res." + (a.result || "unknown")) + "  \u00b7  " + tr("pvp.sync." + p.kind + ".s") + "  \u00b7  " + Math.floor(p.overlap / 60) + ":" + String(Math.round(p.overlap) % 60).padStart(2, "0")];
          }), 0);
          info.textContent = (r.pairs.length ? "" : tr("pvp.cmp.nopair")) + (bad ? " " + tr("pvp.cmp.bad", { n: bad }) : "");
          if (r.pairs.length) { L.el.hidden = false; open(); }
        }).catch(function () {});
      }
      function open() {
        var i = L.at(); if (i < 0 || !pairs) return;
        var p = pairs.pairs[i]; shown = p;
        invoke("pvp_pair_get", { a: mine[p.ai].text, b: theirs[p.bi].text, nudge: nudge, lang: getLang() }).then(function (v) {
          view.innerHTML = ""; if (!v) return;
          nrow.hidden = false;
          info.textContent = tr("pvp.sync." + v.sync.kind, { s: Math.abs(v.sync.off).toFixed(1) }) + (nudge ? "  " + tr("pvp.cmp.moved", { s: nudge }) : "");
          if (window.GVP) view.appendChild(GVP.draw(v, tr));
        }).catch(function () {});
      }
      var tm = 0;
      ni.oninput = function () { nb.textContent = ni.value + " s"; clearTimeout(tm); tm = setTimeout(function () { nudge = parseFloat(ni.value); open(); }, 160); };
      bMineF.onclick = function () { pick(true, function (a) { mine = mine.concat(a).slice(0, 40); render(); }); };
      bThe.onclick = function () { pick(true, function (a) { theirs = theirs.concat(a).slice(0, 40); render(); }); };
      bMine.onclick = function () {
        if (!invoke) return;
        invoke("pvp_list").then(function (l) { return Promise.all(l.map(function (x) { return invoke("pvp_text", { name: x.name }).then(function (t) { return t ? { name: x.name, text: t } : null; }); })); }).then(function (a) {
          mine = a.filter(function (x) { return x; }); render();
        }).catch(function () {});
      };
      bClearMine.onclick = function () { mine = []; nudge = 0; ni.value = 0; nb.textContent = "0 s"; render(); };
      bClear.onclick = function () { theirs = []; nudge = 0; ni.value = 0; nb.textContent = "0 s"; render(); };
      render();
    },
    /** the Thargoid page's windows (same blocks as the Combat windows, only its own three) */
    thwin: function (p) { SEC.windows(p, "th"); },
    /** 0.9.81, the app's Thargoid page: what is recorded, and a button to the recordings' folder (the GRAVITAS menu keeps threc, the path as text) */
    thinfo: function (p) {
      var c = card("th.rec.h", p);
      c.appendChild(mk("p", "note", tr("menu.th.rec")));
      var bar = mk("div", "opt"), b = tip(mk("button", "btn", tr("th.rec.open")), "tip.th.rec.open"); b.type = "button";
      b.onclick = function () { if (invoke) invoke("folder_open", { which: "threc" }).then(function (ok) { if (!ok) toast(tr("th.rec.none")); }).catch(function () {}); };
      bar.appendChild(b); c.appendChild(bar);
    },
    /** a planned mode */
    /** the Thargoid page: what is recorded for now (the mode itself is being built) */
    threc: function (p) {
      var c = card("menu.th.h", p);
      stays(c, "menu.th.rec");
      c.appendChild(mk("p", "note", tr("menu.th.path")));
    },
    soon: function (p, key) { var c = card(null, p); c.appendChild(mk("h2", null, tr(key || "menu.soon"))); c.appendChild(mk("p", "note", tr("menu.mode.soon.d"))); }
  };

  /** is `el` on the screen? Its tab is open (a closed tab is display:none) and, in the app window, its page is the one shown. A page that is not
      shown is only visibility:hidden, so offsetParent alone stays set on it: the .view must be "on" (0.9.81, found in the Settings review) */
  function onScreen(el) { if (!el || !el.isConnected || !el.offsetParent) return false; var v = el.closest(".view"); return !v || v.classList.contains("on"); }
  /** a timer for a card: `fn` runs only while the card is on the screen, and the timer stops for good once the card has left the page
      (a language change builds the cards again, and the old ones used to keep their timers) */
  function every(ms, el, fn) {
    var was = false, t = setInterval(function () {
      if (!el.isConnected) { if (was) clearInterval(t); return; }
      was = true;
      if (document.visibilityState !== "hidden" && onScreen(el)) fn();
    }, ms);
    return t;
  }

  var lastPoll = 0;
  function poll() {
    if (!invoke || document.visibilityState === "hidden") return;
    // a page nobody is working in (another program has the focus, the game for example) looks at the app only every 3 s instead of twice a second
    var now = Date.now();
    if (!document.hasFocus() && now - lastPoll < 3000) return;
    lastPoll = now;
    Promise.all([invoke("combat_info"), invoke("combat_settings"), invoke("overlay_info"), invoke("combat_extra")]).then(function (r) {
      info = r[0] || {}; S = r[1] || {}; ov = r[2] || {}; extra = r[3] || {}; renders.forEach(function (f) { f(); });
    }).catch(function () {});
  }

  window.GVC = {
    tip: function (el, k) { return tip(el, k); },
    /** t: the page's translate function, lang: () => code, toast */
    init: function (o) { tr = o.t; getLang = o.lang; if (o.toast) toast = o.toast; if (o.short != null) shortRows = !!o.short; inMenu = !!o.menu; },
    /** fills `el` with the named sections (each is a card); the same call in the window and in the menu */
    mount: function (el, names) {
      names.forEach(function (n) { var s = typeof n === "string" ? n : n[0]; if (SEC[s]) SEC[s](el, typeof n === "string" ? undefined : n[1]); });
      if (!timer) { timer = setInterval(poll, 500); }
      poll();
    },
    /** the page was translated again: the controls are built again by the caller */
    reset: function () { renders = []; },
    onScreen: onScreen,
    /** what keybind.js needs to build its cards the same way */
    h: { lang: function () { return getLang(); }, toast: function (m) { toast(m); }, mk: mk, card: card, row: row, tip: tip, sw: sw, op: op, set: set, tr: function (k, v) { return tr(k, v); }, invoke: function (n, a) { return invoke ? invoke(n, a) : Promise.reject(); }, S: function () { return S; } },
    /** another file adds a section */
    add: function (name, fn) { SEC[name] = fn; },
    poll: poll,
    info: function () { return info; },
    /** a date in the app's language (0.9.81: the Updates tab's "last checked" uses it too) */
    when: function (t) { return when(t); }
  };
})();
