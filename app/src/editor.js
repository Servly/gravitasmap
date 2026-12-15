"use strict";
// Edit HUD: a transparent layer over the game while it is on. Every window of the chosen tab shows with a name tag; unlocked, it is dragged
// with the mouse and Lock keeps it in the profile. The controls are in a DRAWER that slides out of the GRAVITAS menu (upwards, or downwards
// when there is only room there) and goes where the menu goes: the tabs, the windows of the tab, and the selected window's lock, colour,
// size, opacity, dark ground and perspective.
// A tab shows only windows that can be on screen together. The app is told what is left out (editor_ping), and only then draws them.
// Each window is in one tab. Its switch, "Show With" and duration are the menu's own settings, sent the same way (hudgroups.js has the table).
// A short-lived window is drawn only while it is chosen in the list.
(function () {
  var T = window.__TAURI__ || {}, invoke = T.core && T.core.invoke;
  var lang = "en", dict = {}, en = {};
  try { var v = localStorage.getItem("gv_lang"); if (v) lang = JSON.parse(v); } catch (e) {}
  var NAMES = GVHud.NAMES;
  var LOCK = '<svg viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="10" rx="2.5"/><path d="M8 11V7.5a4 4 0 0 1 8 0V11"/></svg>';
  var OPEN = '<svg viewBox="0 0 24 24"><rect x="5" y="11" width="14" height="10" rx="2.5"/><path d="M8 11V7.5a4 4 0 0 1 7.8-1.3"/></svg>';
  var FLIP = '<svg viewBox="0 0 24 24"><path d="M8 20V5M4 9l4-4 4 4M16 4v15M12 15l4 4 4-4"/></svg>';
  var CLOCK = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/></svg>';
  var BAND = 0.08, MARGIN = 0.015, DEFAULT = "#ff7100", GAP = 6, PAD = 18;
  var stage = document.getElementById("stage"), guides = document.getElementById("guides"), hint = document.getElementById("hint");
  var clip = document.getElementById("clip"), drawer = document.getElementById("drawer");
  var rects = null, S = {}, info = {}, menu = null, free = {}, pending = {}, drag = null, pause = 0, built = "", drawn = "", sel = null, els = {};
  var side = null, mySide = null; // above or below the menu: chosen on opening and when the menu moves, or by the player's button
  var shut = true, fresh = false, askedRoom = false, turn = 0; // turn: an answer that comes back after Edit HUD was closed or opened again is dropped
  // CSS pixels per game pixel: this layer is the size of the game's window, so the ratio is read from the two sizes, not guessed from the screen's scale
  function K() { return rects && rects.gw ? innerWidth / rects.gw : 1 / (window.devicePixelRatio || 1); }
  function raise() { if (invoke) invoke("menu_raise").catch(function () {}); }
  var lastSend = 0, down = false, downT = 0, lastRaise = 0;
  // the name tags live in their own layer ABOVE every box: a window that lies over another must never hide the other one's tag
  var bars = document.createElement("div"); bars.id = "bars"; document.body.insertBefore(bars, clip);
  var tab = "combat";
  // what was just changed (kept until the app says the same), the short-lived window being placed, the "Show With" list being open
  var asked = {}, peek = null, picking = false;
  try { tab = localStorage.getItem("gv_edtab") || tab; } catch (e) {}
  var TABS = GVHud.TABS; // (which window is in which tab: hudgroups.js, the menu's Preview reads the same rule)
  if (TABS.indexOf(tab) < 0) tab = "combat";
  function whenOf(k) { return (S.win && S.win[k] && S.win[k].when) || "always"; }
  function inTabOf(id, k) { return GVHud.inTab(id, k, whenOf(k)); }
  function inTab(k) { return inTabOf(tab, k); }
  // on, as the menu's own switch shows it (combatui.js): Local Instance's windows need their mode too, the Slingshot card its switch
  function isOn(k) {
    if (!S.win) return true; // (not read yet: what is drawn is on)
    var w = S.win[k];
    if (!w || !w.on) return false;
    if (k === "lookout" || k === "lookwarn") return !!info.lookout;
    return k !== "slingshot" || info.slingshot_card !== false;
  }
  function shown(k) { return inTab(k) && isOn(k) && (!GVHud.BRIEF[k] || peek === k); }
  // Edit HUD draws every window with made-up data, the game does not: the mode a window needs (the engine skips it while that is off,
  // host.rs windows()), and for a window that waits for something, when it comes. Without it a window "disappeared" on closing (15 Dec).
  var MODE = { thargoid: ["thargoid", "thargoid", "menu.mode.thargoid"], xenoreport: ["thargoid", "thargoid", "menu.mode.thargoid"], pvp: ["pvp", "pvp", "pvp.on"], inputs: ["debrief", "debrief", "db.mode.on"], waypoints: ["waypoints", "waypoints", "menu.mode.waypoints"], wpcompass: ["waypoints", "waypoints", "menu.mode.waypoints"], wpmap: ["waypoints", "waypoints", "menu.mode.waypoints"] };
  var COMBAT = ["combat", "on", "menu.mode.combat"], OWN = { lookout: 1, lookwarn: 1, slingshot: 1, modecard: 1, sysmap: 1 };
  function offMode(k) { var m = MODE[k] || (OWN[k] ? null : COMBAT); return m && info[m[1]] === false ? m : null; }
  var COMES = { status: 1, alert: 1, report: 1, banner: 1, shortcuts: 1, thargoid: 1, xenoreport: 1, modecard: 1, inputs: 1, lookwarn: 1, slingshot: 1, waypoints: 1, wpcompass: 1, wpmap: 1 };
  var FRAMES = { targets: 1, feed: 1, fight: 1, speed: 1 }; // (they wait as empty frames only with "show enabled windows ... no activity" on)
  function gameLine(k) {
    if (GVHud.tabOf(k, whenOf(k)) === "side") return t("ed.game.panel").replace("{p}", whenName(whenOf(k))); // (it waits for that side panel)
    return COMES[k] ? t("ed.game." + k) : FRAMES[k] && S.always === false ? t("ed.game.fights") : "";
  }
  // the line under a window's name: its mode is off (an amber line with a Turn On button) or when the window comes. paintModes writes it again in place.
  function modeLine(ml, k) {
    ml.innerHTML = "";
    var need = offMode(k), comes = gameLine(k);
    if (need) {
      var line = mk("div", "gline"), go = mk("button", "pb on", t("ed.mode.go")); go.title = t("tip.ed.mode.go");
      line.appendChild(mk("span", null, t("ed.mode.off").replace("{m}", t(need[2]))));
      go.onclick = function () { modeOn(need); refresh(); };
      line.appendChild(go); ml.appendChild(line);
    } else if (comes) ml.appendChild(mk("small", "why comes", comes));
  }
  // the amber "!" of a list row: the window is on, but its mode is off, so the game does not show it
  function sleepMark(item, k) {
    var old = item.querySelector(".zz"); if (old) old.remove();
    var need = isOn(k) && offMode(k);
    item.classList.toggle("asleep", !!need);
    if (!need) return;
    var z = mk("i", "zz", "!"); z.title = t("ed.mode.off").replace("{m}", t(need[2]));
    var brief = item.querySelector(".brief"); if (brief) item.insertBefore(z, brief); else item.appendChild(z);
  }
  // a mode switched somewhere else (the GRAVITAS menu) shows here at once: only the marks and the line change, in place, so it needs no rebuild
  // (a rebuild waits while a button is held or the duration box is typed in, 15 Dec: the drawer then kept saying "off" for a mode that was on)
  var MODES = ["on", "thargoid", "pvp", "debrief", "lookout", "slingshot_card", "waypoints"];
  var painted = ""; // (the modes the marks and the line on the page were written for: fill and paintModes keep it)
  function modeSig() { return JSON.stringify(MODES.map(function (f) { return info[f]; })); }
  function paintModes() {
    painted = modeSig();
    drawer.querySelectorAll(".item[data-k]").forEach(function (it) { sleepMark(it, it.getAttribute("data-k")); });
    var ml = drawer.querySelector(".mline");
    if (ml) {
      modeLine(ml, ml.getAttribute("data-k"));
      var tilt = ml.querySelector(".gline") && drawer.querySelector(".insp .why.tilt"); if (tilt) tilt.remove(); // (one note only: the drawer has room for one)
    }
  }
  function watchModes() {
    if (!invoke || shut || !fresh) return; // (no look at the page's visibility: the poll waits for that, this one must not)
    var mine = turn;
    invoke("combat_info").then(function (r) {
      if (mine !== turn || shut || !r) return;
      MODES.forEach(function (f) { if (r[f] !== undefined) info[f] = r[f]; });
      holdAsked(); // (a switch pressed here a moment ago stays as pressed until the app has taken it)
      if (modeSig() !== painted) paintModes(); // (the poll may have read the new mode already, but its rebuild is the one that waits)
    }).catch(function () {});
  }
  function modeOn(m) {
    if (m[0] === "combat") { if (invoke) invoke("combat_set", { on: true }); keep("mode.on", true, function () { return info.on; }, function (v) { info.on = v; }); }
    else mode(m[0], m[1], true);
  }
  // every window with a switch, on or off. ("target" is not drawn any more and "debrief" has no window: a switch for them would do nothing.)
  function allKeys() {
    var now = rects ? rects.wins.map(function (w) { return w.key; }) : [];
    if (!S.win) return now;
    return Object.keys(S.win).filter(function (k) { return k !== "debrief" && k !== "target" && (NAMES[k] || now.indexOf(k) >= 0); }); // (a drawn window without a name here is listed too)
  }
  function onKeys() { return allKeys().filter(isOn); }
  function hiddenKeys() { return allKeys().filter(function (k) { return !shown(k); }); }

  function load(code) { return fetch("lang/" + code + ".json").then(function (r) { return r.json(); }).catch(function () { return {}; }); }
  function t(k) { var s = dict[k]; if (s == null) s = en[k]; return s == null ? k : s; }
  function mk(tag, cls, text) { var e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }
  function op(name, value) { if (invoke) invoke("combat_op", { name: name, value: value }); }
  function setting(key, value) { if (invoke) invoke("combat_setting", { key: key, value: value }); S[key] = value; }
  // (the app takes a change a moment later: its older answer must not undo it on the page, so for 2 s at most what was asked stays)
  function keep(id, v, read, write) { asked[id] = { v: v, t: Date.now(), read: read, write: write }; write(v); }
  function holdAsked() {
    Object.keys(asked).forEach(function (id) { var a = asked[id]; if (a.read() === a.v || Date.now() - a.t > 2000) delete asked[id]; else a.write(a.v); });
  }
  function nameOf(k) { return NAMES[k] || k; }
  // a window's own setting: sent to the app and kept here too, so the drawer shows it at once
  function own(k, prop, value) {
    setting("win." + k + "." + prop, value);
    keep(k + "." + prop, value, function () { var w = S.win && S.win[k]; return w && w[prop]; }, function (v) { S.win = S.win || {}; S.win[k] = S.win[k] || {}; S.win[k][prop] = v; });
  }
  function leanOf(k) { var w = (S.win && S.win[k]) || {}; return w.persp === false ? 0 : (w.tilt != null ? w.tilt : 100); }
  function setLean(k, v) { own(k, "tilt", v); own(k, "persp", v > 0); }
  function leanText(v) { return v === 0 ? "0" : (v > 0 ? "+" : "−") + String(+(Math.abs(v) / 100).toFixed(2)); }
  function boxOf(k) { return rects ? rects.wins.filter(function (w) { return w.key === k; })[0] : null; }

  // ---------------------------------------------------------------- the screen: boxes, tags, guides

  // the snap guides and the three zones show only while a window is being dragged
  function guideLayer(active) {
    guides.innerHTML = "";
    if (!rects || !active) return;
    var W = rects.gw * K(), H = rects.gh * K();
    [["left", 0, W / 2 - W * BAND], ["mid", W / 2 - W * BAND, W / 2 + W * BAND], ["right", W / 2 + W * BAND, W]].forEach(function (z) {
      var d = mk("div", "zone" + (active === z[0] ? " on" : "")); d.style.left = z[1] + "px"; d.style.width = (z[2] - z[1]) + "px"; guides.appendChild(d);
    });
    [[W / 2, 0, 1, H], [W * MARGIN, 0, 1, H], [W - W * MARGIN - 1, 0, 1, H], [0, H * MARGIN, W, 1], [0, H - H * MARGIN - 1, W, 1]].forEach(function (g, i) {
      var d = mk("div", "g" + (i ? "" : " mid")); d.style.cssText = "left:" + g[0] + "px;top:" + g[1] + "px;width:" + g[2] + "px;height:" + g[3] + "px"; guides.appendChild(d);
    });
  }
  function say(text) { hint.textContent = text || ""; hint.classList.toggle("on", !!text); }

  function mark() {
    Object.keys(els).forEach(function (k) {
      var e = els[k], on = k === sel;
      e.box.classList.toggle("picked", on); e.tag.classList.toggle("on", on); e.box.style.zIndex = on ? 400 : e.z; // (the selected one can be grabbed even when covered)
    });
  }
  function select(k) { if (sel === k) return; sel = k; picking = false; mark(); fill(); }
  function refresh() { pause = 0; built = ""; ping(); build(); fill(); raise(); } // (a switch counts as input: its pause must not delay the boxes)
  // the row's switch: the same calls as the window's own row in the menu (combatui.js), so the two always agree
  function mode(name, field, on) {
    if (invoke) invoke("mode_set", { name: name, on: on });
    keep("mode." + field, on, function () { return info[field]; }, function (v) { info[field] = v; });
  }
  function switchWin(k, on) {
    if (k === "slingshot") mode("slingshot", "slingshot_card", on);
    own(k, "on", on);
    if (k === "lookout" || k === "lookwarn") { // (the two share one mode: it stays on while either window is on)
      var other = k === "lookout" ? "lookwarn" : "lookout";
      mode("lookout", "lookout", on || !!(S.win[other] && S.win[other].on));
    }
  }
  // "Show With": a window that waits for a side panel belongs to the Side Panels tab, and the drawer goes there with it
  function showWith(k, v) {
    own(k, "when", v); picking = false; sel = k;
    var to = GVHud.tabOf(k, v);
    if (to !== tab) { tab = to; peek = GVHud.BRIEF[k] ? k : null; try { localStorage.setItem("gv_edtab", to); } catch (x) {} }
    refresh();
  }
  // a timed window's duration, seconds: the same setting as in the menu (the Combat Report's is the one for all, report_s)
  function setSecs(k, text) {
    var d = GVHud.timed(S, k), v = GVHud.secsValue(d, text);
    if (d.prop) own(k, d.prop, v);
    else { setting(d.key, v); keep(d.key, v, function () { return S[d.key]; }, function (x) { S[d.key] = x; }); }
    fill();
  }
  function durBox(k, d) {
    var g = mk("span", "grp dur"), line = mk("span", "line"), step = d.now > 30 ? 5 : 1, i = mk("input", "dur-in");
    g.title = t("tip.win.secs"); g.appendChild(mk("small", null, t("win.secs")));
    var less = mk("button", "pb", "\u2212"), more = mk("button", "pb", "+");
    less.onclick = function () { setSecs(k, d.now - step); }; more.onclick = function () { setSecs(k, d.now + step); };
    i.type = "text"; i.inputMode = "numeric"; i.maxLength = 3; i.value = d.now;
    // (this layer never has the keyboard, so the game keeps it: it takes it only while this box is typed in, menu.rs editor_typing)
    i.onpointerdown = function (e) {
      if (document.activeElement === i && document.hasFocus()) return;
      e.preventDefault();
      var go = function () { setTimeout(function () { i.focus(); i.select(); }, 40); };
      if (invoke) invoke("editor_typing", { on: true }).then(go, go); else go();
    };
    i.onkeydown = function (e) {
      e.stopPropagation(); // (Escape leaves the box, it does not close the menu)
      if (e.key === "Enter") i.blur(); else if (e.key === "Escape") { e.preventDefault(); i.value = d.now; i.blur(); }
    };
    i.onblur = function () { if (invoke) invoke("editor_typing", { on: false }); if (String(i.value) !== String(d.now)) setSecs(k, i.value); };
    i.onwheel = function (e) { e.preventDefault(); setSecs(k, d.now + (e.deltaY < 0 ? step : -step)); };
    line.appendChild(less); line.appendChild(i); line.appendChild(mk("em", null, "s")); line.appendChild(more); g.appendChild(line);
    return g;
  }

  // every tag sits just above its window; one that would cover an earlier tag moves down below it
  function placeTags(list) {
    var put = [];
    list.forEach(function (e) {
      var w = e.tag.offsetWidth, h = e.tag.offsetHeight, x = Math.max(0, Math.min(e.x, innerWidth - w)), y = e.y >= h + 3 ? e.y - h - 3 : e.y + 3, hit;
      do {
        hit = put.filter(function (r) { return x < r[0] + r[2] && x + w > r[0] && y < r[1] + r[3] && y + h > r[1]; })[0];
        if (hit) y = hit[1] + hit[3] + 2;
      } while (hit);
      e.tag.style.left = x + "px"; e.tag.style.top = y + "px"; put.push([x, y, w, h]);
    });
  }

  // where each box is drawn: where the window is, except for a window that was just dropped: its box stays where it was dropped until the window's
  // new place has been reported (the window is repainted a moment after the drop, a grab in that moment must not start from the old place)
  function placeOf(w) {
    var x = w.x * K(), y = w.y * K(), p = pending[w.key];
    if (p) {
      if (w.x !== p.px || w.y !== p.py || Date.now() - p.t > 4000) delete pending[w.key]; else { x = p.x; y = p.y; }
    }
    return [x, y];
  }

  function build() {
    if (!rects || shut) return;
    // (the app's next picture may still hold a window that was just hidden: its box goes at once)
    var wins = rects.wins.filter(function (w) { return shown(w.key); });
    var key = tab + JSON.stringify([onKeys(), hiddenKeys()]) + JSON.stringify(wins.map(function (w) { var q = placeOf(w); return [w.key, q[0], q[1], w.w, w.h, w.colour, !!free[w.key]]; })) + K();
    if (key === built) return;
    built = key; stage.innerHTML = ""; bars.innerHTML = ""; els = {}; guideLayer(null);
    if (sel && (allKeys().indexOf(sel) < 0 || !inTab(sel))) { sel = null; picking = false; }
    // overlapping windows: the boxes are stacked in the same order as the windows on the game (the app sends them bottom to top: the player's To front /
    // To back first, then the smaller one on top), so what you see is what you grab; a box being dragged is raised
    var zOf = {};
    wins.forEach(function (w, i) { zOf[w.key] = 10 + i; });
    wins.forEach(function (w, wi) {
      var q = placeOf(w);
      var box = mk("div", "box" + (free[w.key] ? " free" : "")), x = q[0], y = q[1], bw = w.w * K(), bh = w.h * K();
      box.style.cssText = "left:" + x + "px;top:" + y + "px;width:" + bw + "px;height:" + bh + "px";
      var tag = mk("button", "wtag" + (free[w.key] ? " free" : ""), nameOf(w.key)); tag.title = t("tip.ed.pick"); tag.style.zIndex = 1000 + wi;
      if (free[w.key]) tag.appendChild(mk("small", null, t("ed.unlocked")));
      tag.onclick = function (e) { e.stopPropagation(); select(w.key); raise(); };
      bars.appendChild(tag);
      els[w.key] = { box: box, tag: tag, x: x, y: y, z: zOf[w.key] || 10 };
      function send(d, last) {
        // only the dashed box follows the mouse; the window itself takes its new place when the mouse is let go (one repaint, no cost while dragging)
        var now = Date.now(); if (!last && now - lastSend < 50) return; lastSend = now;
        op("drag_to", { key: d.key, dx: d.dx / K(), dy: d.dy / K(), gw: rects.gw, gh: rects.gh });
      }
      function finish(e) {
        if (!drag || drag.box !== box) return;
        var d = drag; drag = null; box.classList.remove("drag"); say("");
        try { box.releasePointerCapture(e.pointerId); } catch (x) {}
        // snapping: a window that ends near the edge guides or the centre line settles on them
        var W = rects.gw * K(), H = rects.gh * K(), L = d.x + d.dx, T = d.y + d.dy, R = L + d.w, B = T + d.h, sx = 0, sy = 0, TH = 16;
        [[L, W * MARGIN], [R, W - W * MARGIN], [L + d.w / 2, W / 2]].forEach(function (c) { var diff = c[1] - c[0]; if (Math.abs(diff) < TH && (!sx || Math.abs(diff) < Math.abs(sx))) sx = diff; });
        [[T, H * MARGIN], [B, H - H * MARGIN]].forEach(function (c) { var diff = c[1] - c[0]; if (Math.abs(diff) < TH && (!sy || Math.abs(diff) < Math.abs(sy))) sy = diff; });
        d.dx += sx; d.dy += sy;
        // the box now STAYS where it was dropped: its own place is moved there and the drag's transform dropped, so a grab straight after starts from here
        // (the transform used to be overwritten by the next grab, which sent the box back to where it was before the first move)
        x = d.x + d.dx; y = d.y + d.dy; box.style.left = x + "px"; box.style.top = y + "px"; box.style.transform = "";
        if (d.dx || d.dy) {
          send(d, true);
          var cur = boxOf(d.key);
          if (cur) pending[d.key] = { px: cur.x, py: cur.y, x: d.x + d.dx, y: d.y + d.dy, t: Date.now() };
        }
        pause = Date.now() + 500; built = ""; guideLayer(null); raise();
      }
      box.onpointerdown = function (e) {
        select(w.key);
        if (!free[w.key]) return;
        drag = { key: w.key, box: box, sx: e.clientX, sy: e.clientY, x: x, y: y, w: bw, h: bh, dx: 0, dy: 0 }; box.classList.add("drag"); box.style.zIndex = 500; box.setPointerCapture(e.pointerId);
        drag.along = [tag];
        op("drag_begin", { key: w.key });
      };
      box.onpointermove = function (e) {
        if (!drag || drag.box !== box) return;
        var dx = e.clientX - drag.sx, dy = e.clientY - drag.sy; box.style.transform = "translate(" + dx + "px," + dy + "px)";
        drag.along.forEach(function (a) { a.style.transform = "translate(" + dx + "px," + dy + "px)"; });
        var W = rects.gw * K(), cx = drag.x + dx + drag.w / 2, mid = Math.abs(cx - W / 2) < W * BAND; drag.dx = dx; drag.dy = dy;
        guideLayer(mid ? "mid" : cx < W / 2 ? "left" : "right");
        say(t(mid ? "ed.flat" : cx < W / 2 ? "ed.left" : "ed.right"));
      };
      box.onpointerup = finish; box.onpointercancel = finish; box.onlostpointercapture = finish;
      stage.appendChild(box);
    });
    placeTags(wins.map(function (w) { return els[w.key]; }));
    mark();
  }

  // ---------------------------------------------------------------- the drawer

  function whenName(v) { var w = GVHud.WHEN.filter(function (z) { return z[0] === v; })[0]; return w ? w[1] : v; }
  // size, opacity, dark ground and perspective are the selected window's own (size and the like follow the settings for all windows until set)
  function controls(c, k) {
    var o = (S.win && S.win[k]) || {};
    var head = mk("div", "ihead"), name = mk("h4", null, nameOf(k)); name.title = nameOf(k); head.appendChild(name);
    var lk = mk("button", "pb" + (free[k] ? " on" : "")); lk.innerHTML = free[k] ? OPEN : LOCK; lk.appendChild(mk("span", null, t(free[k] ? "ed.unlocked" : "ed.locked"))); // (the button says the state the window is in now)
    lk.title = t("tip.ed.lock");
    lk.onclick = function () { free[k] = !free[k]; if (!free[k]) op("editor.lock", { key: k }); built = ""; build(); fill(); raise(); };
    head.appendChild(lk);
    var col = document.createElement("input"); col.type = "color"; col.value = o.colour || DEFAULT; col.title = t("tip.ed.colour");
    var ok = mk("button", "pb on", t("col.apply")), df = mk("button", "pb", t("col.default")); ok.hidden = true; ok.title = t("tip.ed.apply"); df.title = t("tip.ed.default");
    col.oninput = function () { ok.hidden = false; df.hidden = true; pause = Date.now() + 8000; };
    ok.onclick = function () { own(k, "colour", col.value); ok.hidden = true; df.hidden = false; pause = 0; };
    df.onclick = function () { col.value = DEFAULT; own(k, "colour", DEFAULT); pause = 0; };
    head.appendChild(col); head.appendChild(ok); head.appendChild(df); c.appendChild(head);
    if (!isOn(k) && !picking) c.appendChild(mk("small", "why", t("ed.win.off")));
    else if (!picking) {
      var ml = mk("div", "mline"); ml.setAttribute("data-k", k); modeLine(ml, k); c.appendChild(ml);
    }
    if (picking) {
      c.appendChild(mk("small", "why", t("win.where")));
      var chips = mk("div", "whens");
      GVHud.PANELS.forEach(function (g) {
        g[1].forEach(function (v) {
          var b = mk("button", "pb" + (v === whenOf(k) ? " on" : ""), whenName(v)); b.title = whenName(v);
          b.onclick = function () { showWith(k, v); };
          chips.appendChild(b);
        });
      });
      c.appendChild(chips);
      return;
    }
    var grid = mk("div", "sliders");
    // (fmt: how the value is written. A slider with its middle at 0 fills from the middle and goes back there on a double click)
    function slider(label, tip, lo, hi, now, live, send, off, fmt) {
      var mid = lo < 0, l = mk("label", "sl" + (off ? " off" : "") + (mid ? " mid" : "")), top = mk("span", "slh"), val = mk("b"), i = document.createElement("input"), tm = 0;
      top.appendChild(mk("span", null, label)); top.appendChild(val); l.appendChild(top); l.appendChild(i); l.title = t(off || tip);
      i.type = "range"; i.min = lo; i.max = hi; if (mid) i.step = 5; i.value = now; i.disabled = !!off;
      function paint() {
        var at = (i.value - lo) / (hi - lo) * 100;
        val.textContent = off ? "–" : fmt ? fmt(+i.value) : i.value + "%";
        i.style.setProperty("--p", at + "%"); i.style.setProperty("--a", Math.min(50, at) + "%"); i.style.setProperty("--b", Math.max(50, at) + "%");
      }
      paint();
      i.oninput = function () { paint(); if (live && !tm) tm = setTimeout(function () { tm = 0; send(parseInt(i.value, 10)); }, 90); };
      i.onchange = function () { clearTimeout(tm); tm = 0; send(parseInt(i.value, 10)); };
      if (mid) i.ondblclick = function () { i.value = 0; paint(); i.onchange(); };
      grid.appendChild(l);
    }
    // (no panel to lean with in the middle of the screen, nor when windows are placed without the game's panels)
    var w = boxOf(k), why = S.auto === false ? "ed.tilt.off" : w && w.slant === false ? "ed.tilt.flat" : "";
    slider(t("menu.k.size"), "tip.ed.size", 30, 200, o.size > 0 ? o.size : (S.size_pct != null ? S.size_pct : 90), true, function (v) { own(k, "size", v); });
    slider(t("menu.k.opacity"), "tip.ed.opacity", 10, 100, o.opacity > 0 ? o.opacity : (S.opacity != null ? S.opacity : 92), true, function (v) { own(k, "opacity", v); });
    // this window's own dark ground: 0 is off (a window not set yet follows the global switch)
    slider(t("ed.bg"), "tip.ed.bg", 0, 100, o.ground >= 0 ? o.ground : (S.bg ? 75 : 0), false, function (v) { own(k, "ground", v); });
    // -1 flat, 0 the game's own panel, +1 turned twice as far (saved as 0 to 200)
    slider(t("ed.persp"), "tip.ed.persp", -100, 100, leanOf(k) - 100, true, function (v) { setLean(k, v + 100); }, why, leanText);
    c.appendChild(grid);
    if (why && !c.querySelector(".gline, .comes")) c.appendChild(mk("small", "why tilt", t(why))); // (one line fits: the slider's own tip says why it is off)
    var foot = mk("div", "ifoot");
    var same = mk("button", "pb", t("ed.same")); same.title = t("tip.ed.same");
    same.onclick = function () { ["size", "opacity", "ground"].forEach(function (p) { own(k, p, -1); }); setLean(k, 100); drawn = ""; fill(); };
    var all = mk("button", "pb", t("ed.tilt.all")); all.title = t("tip.ed.tilt.all");
    all.onclick = function () { var v = leanOf(k); Object.keys(S.win || {}).forEach(function (x) { if (x !== "debrief") setLean(x, v); }); drawn = ""; fill(); };
    foot.appendChild(same); foot.appendChild(all); c.appendChild(foot);
    var extra = mk("div", "imore"), d = GVHud.timed(S, k);
    if (!GVHud.NO_WHEN[k]) {
      var sw = mk("span", "grp grow"), wb = mk("button", "pb when"); sw.title = t("tip.win.where"); sw.appendChild(mk("small", null, t("win.where")));
      wb.appendChild(mk("span", null, whenName(whenOf(k)))); wb.appendChild(mk("i", null, "\u25be"));
      wb.onclick = function () { picking = true; fill(); };
      sw.appendChild(wb); extra.appendChild(sw);
    }
    if (d) extra.appendChild(durBox(k, d));
    if (k === "lookout" || k === "lookwarn") { // (Local Instance: the one switch both windows share, the same setting as on its page and in the menu)
      var al = mk("label", "grp"), tk = document.createElement("input"); tk.type = "checkbox"; tk.className = "tick"; tk.checked = !!info.lookout_always;
      al.title = t("tip.win.lkalways"); tk.title = t("tip.win.lkalways"); tk.setAttribute("aria-label", t("win.lkalways"));
      al.appendChild(tk); al.appendChild(mk("small", null, t("win.lkalways")));
      tk.onchange = function () { mode("lookout_always", "lookout_always", tk.checked); drawn = ""; fill(); };
      extra.appendChild(al);
    }
    if (extra.children.length) c.appendChild(extra);
  }

  function fill() {
    if (shut) return;
    // (the box being typed in is not rebuilt under the player's fingers)
    var typing = document.activeElement;
    if (typing && typing.classList && typing.classList.contains("dur-in") && document.hasFocus()) return;
    var keys = onKeys(), mine = allKeys().filter(inTab).sort(function (a, b) { return nameOf(a).localeCompare(nameOf(b)); });
    if (sel && mine.indexOf(sel) < 0) { sel = null; picking = false; }
    var w = sel && boxOf(sel);
    var state = JSON.stringify([tab, TABS.map(function (id) { return keys.filter(function (k) { return inTabOf(id, k); }).length; }), mine, mine.map(isOn), peek, picking, sel, sel && !!free[sel], sel && S.win && S.win[sel], sel && S.report_s, sel && w && w.slant, S.auto, S.size_pct, S.opacity, S.bg, !!info.lookout, !!info.lookout_always, info.on, info.thargoid, info.pvp, info.debrief, S.always, lang]);
    if (state === drawn) return;
    drawn = state; painted = modeSig(); drawer.innerHTML = "";
    var head = mk("div", "dhead"); head.appendChild(mk("div", "dtitle", t("menu.edit")));
    var tabs = mk("div", "dtabs");
    TABS.forEach(function (id) {
      var n = keys.filter(function (k) { return inTabOf(id, k); }).length;
      var b = mk("button", "dtab" + (id === tab ? " on" : "") + (n ? "" : " none"), t("ed.tab." + id)); b.title = t("tip.ed.tab." + id);
      b.appendChild(mk("i", null, n));
      b.onclick = function () { tab = id; peek = null; picking = false; try { localStorage.setItem("gv_edtab", id); } catch (x) {} refresh(); };
      tabs.appendChild(b);
    });
    head.appendChild(tabs);
    var flip = mk("button", "dflip"); flip.innerHTML = FLIP; flip.title = t("tip.ed.flip"); flip.hidden = true;
    flip.onclick = function () { mySide = side = (clip.className === "below" ? "above" : "below"); place(); raise(); };
    head.appendChild(flip); drawer.appendChild(head);
    var body = mk("div", "dbody"), list = mk("div", "dlist"), c = mk("div", "insp");
    // (the drawer keeps its side on a tab change, so it can stand on this tab's windows: place() shows this then)
    if (mine.length) {
      var move = mk("button", "behind", t("ed.behind")); move.title = t("tip.ed.behind"); move.hidden = true;
      move.onclick = function () { side = clip.className === "below" ? "above" : "below"; place(); raise(); };
      list.appendChild(move);
    }
    mine.forEach(function (k) {
      var on = isOn(k), brief = !!GVHud.BRIEF[k];
      var item = mk("div", "item" + (k === sel ? " picked" : "") + (on ? "" : " away")), tick = document.createElement("input"); tick.type = "checkbox"; tick.className = "tick"; tick.checked = on; tick.title = t("tip.ed.show");
      tick.onchange = function () { switchWin(k, tick.checked); sel = k; peek = brief && tick.checked ? k : null; picking = false; refresh(); };
      var b = mk("button", null, nameOf(k)); b.title = nameOf(k) + ". " + t(brief ? "tip.ed.brief" : "tip.ed.pick");
      b.onclick = function () { sel = k; peek = brief ? k : null; picking = false; refresh(); }; // (the list only: a box on the screen is never rebuilt under the mouse)
      item.appendChild(tick); item.appendChild(b);
      item.setAttribute("data-k", k); sleepMark(item, k);
      if (brief) { var m = mk("i", "brief"); m.innerHTML = CLOCK; m.title = t("tip.ed.brief"); item.appendChild(m); }
      list.appendChild(item);
    });
    if (!mine.length) {
      var none = mk("div", "dempty"); none.appendChild(mk("b", null, t("ed.none"))); none.appendChild(mk("span", null, t(tab === "side" ? "ed.none.side" : "ed.none.menu"))); list.appendChild(none);
    }
    if (sel) controls(c, sel);
    else { var p = mk("div", "dempty"); p.appendChild(mk("b", null, t("ed.pick"))); p.appendChild(mk("span", null, t("ed.hint"))); c.appendChild(p); }
    body.appendChild(list); body.appendChild(c); drawer.appendChild(body);
    place();
  }

  // the drawer hangs on the menu, as wide as it, above it or below it
  function spots() {
    var k = K(), mx = menu[0] * k, my = menu[1] * k, mw = menu[2] * k, mh = menu[3] * k;
    var w = Math.min(Math.max(mw, 640), innerWidth - 8);
    drawer.style.width = w + "px";
    // (where the tabs would need a second row, the drawer's own title gives them its place)
    var row = drawer.querySelector(".dtabs"); drawer.classList.remove("tight"); if (row && row.offsetHeight > 40) drawer.classList.add("tight");
    var h = drawer.offsetHeight, need = h + GAP, under = innerHeight - my - mh;
    return { k: k, w: w, h: h, need: need, above: my >= need, below: under >= need, roomier: under > my ? "below" : "above",
      x: Math.max(4, Math.min(mx + mw / 2 - w / 2, innerWidth - w - 4)), up: Math.max(0, my - need), down: Math.min(my + mh + GAP, innerHeight - need) };
  }
  // how many of the tab's windows have their middle under the drawer at this height (they could not be grabbed there). Counted from
  // the app's own list, not from the boxes on the page: it holds no matter whether they are laid out yet.
  function drawnWins() { return rects ? rects.wins.filter(function (w) { return shown(w.key); }) : []; }
  function missing() {
    var have = drawnWins().map(function (w) { return w.key; });
    return onKeys().filter(shown).some(function (k) { return have.indexOf(k) < 0; });
  }
  function hides(g, top) {
    return drawnWins().filter(function (w) {
      var q = placeOf(w), cx = q[0] + w.w * K() / 2, cy = q[1] + w.h * K() / 2;
      return cx >= g.x && cx <= g.x + g.w && cy >= top && cy <= top + g.h;
    }).length;
  }
  // upwards, unless only below has room or hides fewer windows; not looked at again on a tab change, so the tabs never jump from under the mouse
  function decide() {
    if (!menu || shut) return;
    var g = spots();
    side = g.above && g.below ? mySide || (hides(g, g.up) > hides(g, g.down) ? "below" : "above") : g.above ? "above" : g.below ? "below" : null;
  }
  // with room on neither side the menu is asked to make it (it moves down, and gets shorter on a small screen)
  function place() {
    if (!menu || shut) return;
    var g = spots();
    if (!g.above && !g.below && !askedRoom) {
      askedRoom = true;
      if (invoke) invoke("menu_room", { need: Math.ceil(g.need / g.k) }).catch(function () {});
    }
    var at = side && g[side] ? side : g.above ? "above" : g.below ? "below" : askedRoom ? "above" : g.roomier;
    clip.className = at;
    clip.style.left = (g.x - PAD) + "px"; clip.style.width = (g.w + 2 * PAD) + "px";
    clip.style.top = (at === "below" ? g.down : g.up - PAD) + "px";
    clip.style.height = (g.h + PAD) + "px";
    var both = g.above && g.below, y = { above: g.up, below: g.down }, f = drawer.querySelector(".dflip"), m = drawer.querySelector(".behind");
    if (f) f.hidden = !both;
    if (m) m.hidden = !(both && hides(g, y[at]) > hides(g, y[at === "below" ? "above" : "below"]));
  }
  // the app says where the menu is each time it is dragged or folded
  window.gvMenu = function (x, y, w, h) {
    if (menu && menu[0] === x && menu[1] === y && menu[2] === w && menu[3] === h) return;
    menu = [x, y, w, h]; decide(); place();
  };

  // ---------------------------------------------------------------- open, shut, the app's news

  function get() {
    return Promise.all([invoke("editor_rects"), invoke("combat_settings"), invoke("combat_info").catch(function () { return info; }), invoke("menu_rect").catch(function () { return menu; })]).then(function (r) {
      if (r[0] && r[0].wins) rects = r[0];
      S = r[1] || S; info = r[2] || info; menu = r[3] || menu;
      holdAsked();
    });
  }
  // Edit HUD switched on: everything is read again, the app is told what this tab leaves out (it draws after that), the drawer slides out
  function open() {
    if (!invoke) return;
    var mine = ++turn;
    shut = false; fresh = false; askedRoom = false; side = null; pause = 0; built = ""; drawn = ""; rects = null; drag = null; say("");
    asked = {}; peek = null; picking = false;
    stage.innerHTML = ""; bars.innerHTML = ""; els = {}; guideLayer(null);
    document.body.classList.remove("closing"); drawer.classList.remove("open");
    alpha();
    ready.then(function () { return get(); }).then(function () {
      if (mine !== turn) return;
      fresh = true; ping(); build(); fill(); place();
      var tries = 0;
      // the side is chosen once the app has drawn every window of the tab (it draws after the ping; about half a second at most for one it
      // never draws), then the drawer slides out
      (function slide() {
        if (mine !== turn) return;
        if (missing() && ++tries < 8) { setTimeout(function () { get().then(function () { if (mine === turn) { build(); fill(); slide(); } }).catch(function () {}); }, 60); return; }
        decide(); place();
        setTimeout(function () { if (mine === turn) { place(); drawer.classList.add("open"); } }, askedRoom ? 200 : 60); // (one frame shut first; longer while the menu is still moving out of the way)
      })();
    }).catch(function () { if (mine === turn) shut = true; }); // (the next second's look tries again)
  }
  function close() {
    turn++; shut = true; fresh = false; drag = null; say("");
    var a = document.activeElement; if (a && a.classList && a.classList.contains("dur-in")) a.blur(); // (the keyboard is given back)
    drawer.classList.remove("open"); document.body.classList.add("closing");
  }
  window.gvOpen = open; window.gvClose = close;

  function poll() {
    // (nothing is rebuilt while a mouse button is down: a box rebuilt between the press and the release ate the click)
    if (shut || !fresh || drag || document.visibilityState === "hidden" || Date.now() < pause || (down && Date.now() - downT < 15000)) return;
    var mine = turn;
    get().then(function () { if (mine === turn) { build(); fill(); place(); } }).catch(function () {});
  }
  // any click on the layer puts the menu back on top of it (before, only some buttons did), and no rebuild happens under the mouse
  addEventListener("pointerdown", function () { down = true; downT = Date.now(); if (Date.now() - lastRaise > 150) { lastRaise = Date.now(); raise(); } }, true);
  addEventListener("pointerup", function () { down = false; }, true);
  addEventListener("pointercancel", function () { down = false; }, true);
  // (a press whose release never came here, the layer was raised or the pointer left: the page waited 15 s for it. A move with no button down, or leaving the window, ends it.)
  addEventListener("pointermove", function (e) { if (down && e.buttons === 0) down = false; }, true);
  addEventListener("blur", function () { down = false; });
  drawer.addEventListener("input", function () { pause = Math.max(pause, Date.now() + 1500); }); // (a slider or the colour square is in use)
  // a sign of life for the watchdog in the app (it closes Edit HUD when this stops), also while a box is being dragged
  function ping() { if (invoke) invoke("editor_ping", fresh && S.win ? { hidden: hiddenKeys() } : {}).catch(function () {}); }
  // (the app's call to open can arrive before this page has loaded: the page also asks for itself)
  function ask() { if (invoke && shut) invoke("edit_hud_state").then(function (on) { if (on && shut) open(); }).catch(function () {}); }
  setInterval(function () { ping(); ask(); }, 1000); ping();
  addEventListener("keydown", function (e) { if (e.key === "Escape") { e.preventDefault(); invoke && invoke("menu_close"); } });
  addEventListener("contextmenu", function (e) { e.preventDefault(); });
  // the tags grow with a tall screen (1440p, 4K at 100 %), so they stay readable; the drawer keeps the menu's own size
  function fit() { document.documentElement.style.fontSize = (12 * Math.max(1, Math.min(1.8, innerHeight / 1200))) + "px"; }
  // the menu's own see-through slider and the player's colour theme count here too
  function alpha() { var v = 100; try { v = parseInt(localStorage.getItem("gv_menu_alpha") || "100", 10) || 100; } catch (e) {} document.documentElement.style.setProperty("--ma", (v / 100).toFixed(2)); }
  addEventListener("storage", alpha);
  fit(); addEventListener("resize", function () { fit(); built = ""; build(); place(); });
  var ready = load("en").then(function (d) { en = d; return lang === "en" ? {} : load(lang); }).then(function (d) { dict = d; });
  ready.then(function () { setInterval(poll, 200); setInterval(watchModes, 300); ask(); });
})();
