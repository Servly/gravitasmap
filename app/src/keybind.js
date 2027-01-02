"use strict";
// Key Bindings: every shortcut of GRAVITAS in one place, in the app's window and in the menu over the game.
// Each job offers its default (and, for the menu, an alternative), a Custom choice built from two modifiers and one key, and None.
(function () {
  var H = function () { return GVC.h; };
  // the plugin's own keys (the default choice of each combat job)
  var PLUGIN = { flip: "Ctrl+Shift+F7", report: "Ctrl+Shift+F8", reset: "Ctrl+Shift+F9", clear: "Ctrl+Shift+F10", hide: "Ctrl+Shift+F11", claims: "Ctrl+Shift+F12",
    // (not the plugin's: the next free one in its row, offered like the others, bound only when chosen; the game's own use of it is shown by the conflict note)
    report_clear: "Ctrl+Shift+F6" };
  var DEFAULTS = { menu: "Ctrl+Shift+K", app: "", map_up: "Ctrl+Shift+Num8", map_left: "Ctrl+Shift+Num4", map_down: "Ctrl+Shift+Num5", map_right: "Ctrl+Shift+Num6", map_zin: "Ctrl+Shift+NumAdd", map_zout: "Ctrl+Shift+NumSub", map_fit: "Ctrl+Shift+Num0", map_show: "", map_site: "", wp_save: "Ctrl+Shift+Num1", wp_next: "Ctrl+Shift+Num2", wp_zin: "Ctrl+Shift+Num9", wp_zout: "Ctrl+Shift+Num7", wp_zauto: "Ctrl+Shift+NumMul", wp_scan: "Ctrl+Shift+NumDiv", wp_scanback: "Ctrl+Shift+NumDec", wp_clear: "Ctrl+Shift+Num3" };
  var ALTS = {};
  var current = {};

  function split(text) {
    var m = ["", ""], key = "";
    (text || "").split("+").forEach(function (p) {
      p = p.trim(); var l = p.toLowerCase();
      var hit = l === "ctrl" || l === "control" ? "Ctrl" : l === "shift" ? "Shift" : l === "alt" ? "Alt" : (l === "win" || l === "windows" || l === "meta" || l === "super") ? "Win" : "";
      if (hit) { if (!m[0]) m[0] = hit; else if (!m[1]) m[1] = hit; } else key = p;
    });
    return { m1: m[0], m2: m[1], key: key };
  }

  function control(job, hostRow) {
    var h = H(), tr = h.tr, mk = h.mk;
    var def = job in PLUGIN ? PLUGIN[job] : DEFAULTS[job] || "", alt = ALTS[job] || "";
    var sel = mk("select", "sel"), customOpt = null, shown = "none", nowText = "";
    function build() {
      sel.innerHTML = "";
      var opts = [["none", tr("kb.p.none")]];
      if (def) opts.push(["def", tr("kb.p.def", { k: def })]);
      if (alt) opts.push(["alt", tr("kb.p.alt", { k: alt })]);
      var isCustom = nowText && nowText !== def && nowText !== alt;
      opts.push(["custom", isCustom ? tr("kb.p.customnow", { k: nowText }) : tr("kb.p.custom")]);
      opts.forEach(function (o) { var e = mk("option", null, o[1]); e.value = o[0]; sel.appendChild(e); if (o[0] === "custom") customOpt = e; });
    }
    build();
    h.tip(sel, "tip.kb.job");
    // Custom: a small window asks for the key press (the modifiers held and one key) and applies it at once
    var change = h.tip(mk("button", "btn sm", tr("kb.change")), "tip.kb.change"); change.hidden = true;
    function send(text) { h.op("hotkey", { job: job, text: text }); current[job] = text; nowText = text; }
    function ask() {
      wrap._open = true;
      try { h.invoke("hotkeys_capture", { on: true }); } catch (e) {}
      var done = function () { wrap._open = false; try { h.invoke("hotkeys_capture", { on: false }); } catch (e) {} };
      window.GVCapture({
        name: tr("menu.act." + job),
        done: function (t) { done(); send(t); build(); sel.value = "custom"; shown = "custom"; change.hidden = false; hostRow.dataset.saved = "1"; },
        cancel: function () { done(); sel.value = shown; }
      });
    }
    sel.onchange = function () {
      if (sel.value === "custom") { ask(); return; }
      shown = sel.value; change.hidden = true;
      if (sel.value === "none") send(""); else if (sel.value === "def") send(def); else if (sel.value === "alt") send(alt);
      build(); sel.value = shown;
    };
    change.onclick = ask;
    function show(textNow) {
      if (wrap._open) return; // (the "press a key" window is open: the 2.5 s refresh must not change anything under it)
      var t = textNow || "";
      nowText = t;
      if (!t) shown = "none"; else if (t === def) shown = "def"; else if (t === alt) shown = "alt"; else shown = "custom";
      build(); sel.value = shown; change.hidden = shown !== "custom";
    }
    var wrap = mk("div", "kbctl"); wrap._open = false;
    var line = mk("div", "kbline"); line.appendChild(sel); line.appendChild(change);
    wrap.appendChild(line);
    wrap._show = show;
    return wrap;
  }

  // ONE timer for every Key Bindings card (the window's tabs and the menu over the game). A card asks only while it is on the screen (GVC.onScreen):
  // the keys (settings.json) every 2.5 s, the game's Bindings file (hotkey_conflicts, about 20 ms) only when the card comes into view or a key changed.
  // (until 0.9.81 each card had its own 2.5 s timer that ran on every page, and each language change added three more)
  var cards = [], timer = 0;
  // coming back (the window was hidden or the player was in the game) counts as coming into view: the player may have changed the game's
  // own bindings meanwhile, so the next look reads the game's file again (one scan, not one every 2.5 s)
  function unsee() { cards.forEach(function (k) { k.seen = false; }); }
  window.addEventListener("focus", unsee);
  function poll() {
    if (document.visibilityState === "hidden") { unsee(); return; }
    cards = cards.filter(function (k) { return k.c.isConnected; });   // (a card built again for a new language leaves the old one behind)
    if (!cards.length) { clearInterval(timer); timer = 0; return; }
    var now = Date.now();
    cards.forEach(function (k) {
      if (!GVC.onScreen(k.c)) { k.seen = false; return; }
      if (k.c.contains(document.activeElement)) return;   // (a list of this card is open: nothing changes under it)
      if (!k.seen || now - k.at >= 2500) { var scan = !k.seen; k.seen = true; k.at = now; k.load(scan ? 2 : 1); }
    });
  }
  // the menu shows its three cards at once: they share one scan of the game's file when they ask with the same keys within 2 s
  var scan = { p: null, sig: "", at: 0 };
  function conflicts(sig) {
    if (!scan.p || scan.sig !== sig || Date.now() - scan.at > 2000) { scan.sig = sig; scan.at = Date.now(); scan.p = GVC.h.invoke("hotkey_conflicts"); }
    return scan.p;
  }
  function watch(c, load) { cards.push({ c: c, load: load, at: 0, seen: false }); if (!timer) timer = setInterval(poll, 500); }

  function section(jobs, titleKey, extra) {
    return function (p) {
      var h = H(), tr = h.tr, mk = h.mk, c = h.card(titleKey, p);
      c.appendChild(mk("p", "note", tr("menu.keys.note")));
      if (extra) c.appendChild(h.row(tr("menu.keys.on"), h.sw(function () { return h.S().keys; }, function (n) { h.set("keys", n); }), undefined, "tip.kb.on"));
      var rows = {};
      jobs.forEach(function (job) {
        var r = h.tip(mk("div", "opt"), "tip.kb.job"), l = mk("div"); l.appendChild(mk("div", null, tr("menu.act." + job))); r.appendChild(l);
        var ctl = control(job, r); r.appendChild(ctl); c.appendChild(r); rows[job] = { r: r, l: l, ctl: ctl };
      });
      c.appendChild(mk("p", "note", tr("kb.note")));
      // what each key is now (and the game's own use of it). mode 0: the keys only (at build, so the lists are right before the card is shown),
      // 1: and the game's uses if a key changed since the last look, 2: and the game's uses always (the card came into view: the game's file may have changed)
      var sig = "";
      function load(mode) {
        h.invoke("hotkeys_get").then(function (a) {
          a = a || [];
          a.forEach(function (k) { current[k[0]] = k[1]; if (rows[k[0]]) rows[k[0]].ctl._show(k[1]); });
          var s = JSON.stringify(a);
          if (mode === 0 || (mode === 1 && s === sig)) return;
          sig = s;
          conflicts(s).then(function (cf) {
            cf = cf || {};
            jobs.forEach(function (job) {
              var old = rows[job].l.querySelector(".warn"); if (old) old.remove();
              if (cf[job]) rows[job].l.appendChild(mk("small", "warn", tr("menu.keys.conflict", { what: cf[job] })));
            });
          }).catch(function () {});
        }).catch(function () {});
      }
      load(0); watch(c, load);
    };
  }

  GVC.add("kbmain", section(["menu", "app"], "kb.main.h", true));
  GVC.add("kbcombat", section(["reset", "clear", "report", "report_clear", "hide", "claims", "claims_restore", "claims_show", "flip"], "kb.combat.h", false));
  GVC.add("kbwp", section(["wp_save", "wp_next", "wp_clear", "wp_zin", "wp_zout", "wp_zauto", "wp_scan", "wp_scanback"], "kb.wp.h", false));   // (WAYPOINTS: on its own page)
  GVC.add("kbmap", section(["map_up", "map_left", "map_down", "map_right", "map_zin", "map_zout", "map_fit", "map_show", "map_site"], "kb.map.h", false));
})();
