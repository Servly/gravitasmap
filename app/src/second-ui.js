"use strict";
// SECOND SCREEN (app/src-tauri/src/second/): the page, its card on the home screen and on the Sync page, and the line on top of every page of a second screen
// ("showing your gaming PC", "no connection, what you see is from ..."). The other pages know nothing of it: Rust turns their questions to the gaming PC.
// Rust is asked once a second while the page shows, every 5 seconds while a card shows and something is switched on, and otherwise not at all.
(function () {
  var t = null, invoke = null, go = null, toast = null, V = null, st = null, app = null, role = "", turned = true, hand = false, typed = "", keep = "", armed = 0, timer = 0, busy = false, sig = "", onPage = false, cur = "", since = 0, held = false, late = false, saidAt = 0, removing = false, due = false, words = null;
  var NEAR = ["li.info2", "map.open.note", "prefs.data.note", "past.note", "th.past.note", "db.past.note", "db.privacy", "menu.th.rec", "pvp.privacy", "vis.empty.p", "tip.vis.keep", "page.bgs.sub", "jl.start.p", "mine.log.off", "hub.legal", "hub.sync.note"];
  var HINT = 20000;   // so long nobody met at the address: the other device may have the same role
  function $(id) { return document.getElementById(id); }
  function mk(tag, cls, text) { var e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; }
  function btn(key, cls, fn) { var b = mk("button", "btn " + (cls || ""), t("ss." + key)); b.type = "button"; b.title = t("tip.ss." + key); b.setAttribute("data-k", key); b.onclick = fn; return b; }
  // the time in the window's own way: 21:14, with the date when it is not today
  function clock(sec) {
    var d = new Date(sec * 1000), p = function (n) { return ("0" + n).slice(-2); }, h = p(d.getHours()) + ":" + p(d.getMinutes());
    return d.toDateString() === new Date().toDateString() ? h : d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) + " " + h;
  }
  function call(cmd, args, then, end) {
    if (!invoke) return;
    busy = true;
    invoke(cmd, args || {}).then(function (r) { if (r) take(r); if (then) then(r); }).catch(function () { }).then(function () { busy = false; if (end) end(); });
  }
  function take(r) {
    if (cmdAlive(r)) st = r;
    if (!st) return;
    var near = !!(st.on && st.paired && st.role === "game"); if (near !== V.near) { V.near = near; words(); }   // (see `more`)
    if (!st.pairing || st.phase === "digits" || st.phase === "pressed") since = 0; else if (!since) since = Date.now();
    // the page is built anew only when something else than a time or a number changed, and never between press and release of a button
    var s = JSON.stringify([Object.assign({}, st, { seen: 0 }), role, turned, hand, armed > 0, keep, hintDue()]);
    if (s !== sig) { if (held) late = true; else { sig = s; draw(); } }
    seen(); cards();
  }
  function hintDue() { return since > 0 && Date.now() - since > HINT; }
  function seen() {
    var e = $("ssSeen"); if (!e || !st) return;
    var x = st.seen > 0 ? t("ss.seen", { time: clock(st.seen) }) : "";
    if (e.textContent !== x) e.textContent = x;
    e.hidden = !x;
  }
  function cmdAlive(r) { return r && typeof r === "object" && "phase" in r; }
  function ask() { if (!busy && !document.hidden) call("second_state", { full: onPage }); }
  function beat() {
    clearTimeout(timer); timer = 0;
    var card = cur === "hub" || cur === "sync";
    if (!onPage && !(card && st && (st.on || st.pairing))) return;
    timer = setTimeout(function () { ask(); beat(); }, onPage ? 1000 : 5000);
  }

  // ---- the page ----
  function step(p, h, d) { var c = mk("div", "card ss-step"); c.appendChild(mk("h2", null, h)); if (d) c.appendChild(mk("p", "ss-p", d)); p.appendChild(c); return c; }
  function warn(p, text) { var w = mk("p", "ss-warn", text); w.setAttribute("role", "alert"); p.appendChild(w); }
  function acts(p, list) { var a = mk("div", "ss-acts"); list.forEach(function (b) { if (b) a.appendChild(b); }); p.appendChild(a); return a; }
  function whyText() { return st.no ? t("ss.no." + st.no, { own: st.own || "?" }) : st.why ? t("ss.why." + st.why) : ""; }
  function listens() { return (role === "screen") !== turned; }
  function field(p, val, press, key) {
    var l = mk("label", "ss-f"); l.appendChild(mk("small", null, t("ss.at")));
    var i = mk("input", "txt ss-in"); i.id = "ssAt"; i.type = "text"; i.inputMode = "decimal"; i.autocomplete = "off"; i.spellcheck = false; i.maxLength = 80; i.placeholder = "192.168.1.20"; i.value = val; i.title = t("tip.ss.at");
    i.oninput = function () { typed = i.value; b.disabled = !i.value.trim(); };
    i.onkeydown = function (e) { if (e.key === "Enter" && i.value.trim()) { e.preventDefault(); press(i.value); } };
    l.appendChild(i); p.appendChild(l);
    var b = btn(key, key === "connect" ? "go map" : "", function () { press(i.value); }); b.disabled = !val.trim();
    return b;
  }
  // the addresses this device has: a press makes it wait there
  function addresses(p, list) {
    var r = mk("div", "ss-acts"); p.appendChild(r);
    list.slice(0, 6).forEach(function (x) {
      var b = mk("button", "btn", x); b.type = "button"; b.title = t("tip.ss.pick"); b.setAttribute("data-k", "at-" + x);
      b.onclick = function () { if (st.pairing) pair(x); else call("second_way", { turned: st.turned, at: st.at, own: x }); };
      r.appendChild(b);
    });
  }
  function pair(own) { call("second_pair", { role: role, turned: turned, at: listens() ? "" : typed, own: own || "" }); }
  function digits(p, d) {
    var c = step(p, t("ss.s3"), t("ss.s3.d")), o = mk("output", "ss-big ss-dig", d.slice(0, 3) + " " + d.slice(3)); o.setAttribute("aria-live", "assertive"); c.appendChild(o);
    if (st.phase === "pressed") { c.appendChild(mk("p", "ss-p", t("ss.pressed"))); acts(c, [btn("cancel", "", function () { call("second_cancel"); })]); return; }
    acts(c, [btn("yes", "go map", function () { call("second_press", { digits: d, yes: true }); }), btn("nope", "", function () { call("second_press", { digits: d, yes: false }); })]);
  }
  // ---- the picture guide: four small pictures, no words in them. `now`: the one that is this moment's turn ----
  var PC = '<rect x="8" y="16" width="42" height="29" rx="3"/><path d="M22 53h14M29 45v8"/><rect x="55" y="16" width="13" height="37" rx="3"/><path d="M59 22h5"/>', TAB = '<rect x="92" y="20" width="40" height="29" rx="4"/><path d="M107 45h10"/>',
    HANDP = '<path d="M0 0v13l3.4-3 2.6 6 3-1.3-2.6-5.9 4.6-.3z"/>', OK = '<path d="M0 5l4 4 8-9"/>';
  var PICS = [
    PC + TAB + '<g class="a"><path d="M72 14q8-7 16 0M75 19q5-4 10 0"/><circle class="f" cx="80" cy="24" r="1.6"/></g>',
    PC + TAB + '<g class="a"><rect x="15" y="25" width="28" height="11" rx="5.5"/><rect x="98" y="28" width="28" height="11" rx="5.5"/></g><g class="h" transform="translate(33 31)">' + HANDP + '</g><g class="h" transform="translate(116 34)">' + HANDP + '</g>',
    '<rect x="22" y="10" width="96" height="46" rx="4"/><path d="M22 20h96M32 28h50M32 34h34"/><g class="a"><rect x="76" y="41" width="33" height="10" rx="3"/></g><rect x="40" y="41" width="30" height="10" rx="3"/><g class="h" transform="translate(96 46)">' + HANDP + '</g>',
    PC + TAB + '<g class="t"><text x="29" y="34">482 913</text><text x="112" y="36">482 913</text></g><g class="g" transform="translate(23 4)">' + OK + '</g><g class="g" transform="translate(106 7)">' + OK + '</g>'
  ];
  function pic(i) { var d = mk("div", "ss-pic"); d.innerHTML = '<svg viewBox="0 0 140 62" aria-hidden="true">' + PICS[i] + "</svg>"; return d; }
  function guide(p, now) {
    var o = mk("ol", "ss-guide"); o.setAttribute("aria-label", t("ss.g.h"));
    PICS.forEach(function (x, i) { var li = mk("li", i === now ? "now" : ""); if (i === now) li.setAttribute("aria-current", "step"); li.appendChild(pic(i)); li.appendChild(mk("b", null, String(i + 1))); li.appendChild(mk("span", null, t("ss.g." + (i + 1)))); o.appendChild(li); });
    p.appendChild(o);
  }
  // what to look at when nobody is found, in the order in which it mostly is the reason
  function help(p) {
    var c = mk("div", "ss-help"); c.appendChild(mk("b", null, t("ss.help.h"))); var l = mk("ul"); c.appendChild(l);
    [1, 2, 3, 4, 5].forEach(function (i) { l.appendChild(mk("li", null, t("ss.help." + i))); }); p.appendChild(c);
  }
  function handBtn() { var b = btn("hand", "", function () { hand = !hand; take(st); }); b.setAttribute("aria-expanded", String(hand)); if (hand) b.textContent = t("ss.hand.hide"); return b; }
  function turnBtn(way, fn) { var b = btn("turn", "", fn); if (!way) { b.textContent = t("ss.turn.back"); b.title = t("tip.ss.turn.back"); } return b; }
  // by hand: the one that waits shows its address, the other one types it
  function byHand(p, waits, go2, key) {
    var c = mk("div", "ss-hand"); p.appendChild(c);
    if (waits) {
      c.appendChild(mk("p", "ss-p", t("ss.addr"))); var a = mk("output", "ss-big"); a.textContent = st.here || "?"; c.appendChild(a);
      var more = (st.list || []).filter(function (x) { return x !== st.here && x.indexOf(":") < 0; });
      if (!more.length) return;
      c.appendChild(mk("p", "note", t("ss.addr.other")));
      if (st.turned) c.appendChild(mk("p", "ss-more", more.slice(0, 6).join("   "))); else addresses(c, more);
    } else { c.appendChild(mk("p", "ss-p", t("ss.hand.type"))); acts(c, [field(c, typed || st.at || "", go2, key)]); }
  }
  function setup(p) {
    if (st.pairing) { role = st.role; turned = st.turned; }
    if (st.pairing && (st.phase === "digits" || st.phase === "pressed") && st.digits) { digits(p, st.digits); guide(p, 3); return; }
    if (!role) {
      var c = step(p, t("ss.s1"), t("ss.s1.d")), g = mk("div", "ss-roles"); c.appendChild(g);
      ["game", "screen"].forEach(function (x) {
        var b = mk("button", "ss-role"); b.type = "button"; b.title = t("tip.ss.role." + x); b.setAttribute("data-k", "role-" + x);
        var i = mk("div", "ss-pic"); i.innerHTML = '<svg viewBox="' + (x === "game" ? "0 8 76 50" : "74 8 76 50") + '" aria-hidden="true">' + (x === "game" ? PC : TAB) + "</svg>"; b.appendChild(i);
        b.appendChild(mk("b", null, t("ss.role." + x))); b.appendChild(mk("span", null, t("ss.role." + x + ".d")));
        // one press: the gaming PC waits, the other one looks for it
        b.onclick = function () { role = x; turned = true; hand = false; typed = ""; pair(""); }; g.appendChild(b);
      });
      if (st.why === "keys") { warn(c, whyText()); acts(c, [removeBtn()]); }
      guide(p, -1);
      return;
    }
    var w = listens(), s = step(p, t("ss.w." + role), t("ss.w." + role + ".d")), auto = turned && !typed;
    var bad = !st.pairing && (st.failed || st.no) ? whyText() : "";
    var back = btn("back", "", function () { role = ""; typed = ""; hand = false; turned = true; if (st.pairing || st.failed || st.no) call("second_cancel"); else take(st); });
    if (st.pairing) {
      if (w) s.appendChild(mk("p", "ss-win", t("ss.win")));
      var line = mk("p", "ss-line"); line.setAttribute("role", "status"); line.appendChild(mk("span", "dot")); line.appendChild(mk("span", null, t((w ? "ss.st.wait." : "ss.st.call.") + role))); s.appendChild(line);
      if (!w && st.at) s.appendChild(mk("p", "note", st.at));
    }
    if (st.pairing && st.why === "samerole") warn(s, t("ss.why.samerole")); else if (bad) warn(s, bad);
    if (hintDue() || (bad && st.why === "notfound")) help(s);
    acts(s, [!st.pairing ? btn("again", "go map", function () { if (auto || w) typed = ""; pair(""); }) : null, back, handBtn()]);
    if (hand) {
      byHand(s, w, function (v) { typed = v; if (st.pairing) call("second_cancel", {}, function () { pair(""); }); else pair(""); }, "connect");
      s.appendChild(mk("p", "note", t("ss.turn.d")));
      acts(s, [turnBtn(turned, function () { turned = !turned; typed = ""; var on = listens(), f = function () { if (on || turned) pair(""); }; if (st.pairing || st.failed) call("second_cancel", {}, f); else { take(st); f(); } })]);
    }
    guide(p, role === "screen" ? 1 : st.pairing ? 2 : 1);
  }
  // gaming PC: may the second screen change things here?
  function actsRow(c) {
    var o = mk("div", "ss-on ss-act"), x = mk("div"); x.appendChild(mk("h2", null, t("ss.act"))); x.appendChild(mk("small", null, t("ss.act.d"))); o.appendChild(x);
    var sw = mk("button", "sw"); sw.type = "button"; sw.id = "ssAct"; sw.setAttribute("role", "switch"); sw.setAttribute("aria-checked", String(st.acts !== false)); sw.setAttribute("aria-label", t("ss.act")); sw.title = t("tip.ss.act");
    sw.onclick = function () { call("second_act", { on: st.acts === false }); }; o.appendChild(sw); c.appendChild(o);
  }
  function removeBtn() {
    var sure = armed > Date.now(), b = mk("button", "btn" + (sure ? " warn" : ""), t(sure ? "ss.remove.sure" : "ss.remove")); b.type = "button"; b.title = t("tip.ss.remove"); b.id = "ssRemove"; b.setAttribute("data-k", "remove");
    b.onclick = function () {
      if (armed > Date.now()) { armed = 0; role = ""; turned = true; hand = false; typed = ""; keep = ""; removing = true; call("second_remove", {}, function (r) { if (r && r.left) keep = t("ss.left"); else say(t("ss.removed")); sig = ""; take(r); }, function () { removing = false; if (due) anew(); }); return; }
      armed = Date.now() + 4000; setTimeout(function () { if (armed && armed <= Date.now()) { armed = 0; take(st); } }, 4100); take(st);
    };
    return b;
  }
  function statusText() {
    if (!st.paired) return t("ss.st.none");
    if (!st.on) return t("ss.st.off");
    return st.phase === "connected" ? t("ss.st.up." + st.role) : st.phase === "waiting" ? t("ss.st.wait." + st.role) : st.phase === "calling" ? t("ss.st.call." + st.role) : t("ss.st.stop");
  }
  function paired(p) {
    var c = mk("div", "card ss-step"); p.appendChild(c);
    var o = mk("div", "ss-on"), x = mk("div"); x.appendChild(mk("h2", null, t("ss.on"))); if (!st.on) x.appendChild(mk("small", null, t("ss.on.d"))); o.appendChild(x);
    var sw = mk("button", "sw"); sw.type = "button"; sw.id = "ssOn"; sw.setAttribute("role", "switch"); sw.setAttribute("aria-checked", String(!!st.on)); sw.setAttribute("aria-label", t("ss.on")); sw.title = t("tip.ss.on");
    sw.onclick = function () { call("second_on", { on: !st.on }); }; o.appendChild(sw); c.appendChild(o);
    var up = st.phase === "connected", gone = st.why === "removed", line = mk("p", "ss-line"); line.setAttribute("role", "status");
    line.appendChild(mk("span", "dot" + (up ? " on" : ""))); line.appendChild(mk("span", null, statusText() + (up ? " " + t(st.running ? "status.running" : "status.idle") + "." : ""))); c.appendChild(line);
    if (up && st.version) c.appendChild(mk("p", "note", t("ss.version", { v: st.version })));
    if (up && st.other) warn(c, t("ss.err.version"));
    if (st.on && !up) {
      if (st.role === "screen") { var sn = mk("p", "note"); sn.id = "ssSeen"; c.appendChild(sn); }
      if (whyText()) warn(c, whyText());
      if (st.no === "gone" && (st.list || []).length) addresses(c, st.list.filter(function (x) { return x.indexOf(":") < 0; }));
      if (!st.no && !gone) {   // (removed on the other device: no address helps, only Remove Device)
        if (st.why === "notfound" || (st.listens && !st.why)) help(c);
        var old = !st.turned;   // (paired before the gaming PC was the one that waits: its address stays in sight)
        if (!old) acts(c, [handBtn()]);
        if (hand || old) {
          byHand(c, st.listens, function (v) { typed = v; call("second_way", { turned: st.turned, at: v, own: st.own }); }, "change");
          c.appendChild(mk("p", "note", t(old ? "ss.turn.back.d" : "ss.turn.d")));
          acts(c, [turnBtn(!old, function () { typed = ""; call("second_way", { turned: old, at: "", own: old ? "" : st.own }); })]);
        }
      }
    }
    if (st.role === "game") actsRow(c); else c.appendChild(mk("p", "note", t("ss.map.own")));
    acts(c, [removeBtn()]);
  }
  function draw() {
    var box = $("second-main"); if (!box || !st || !onPage) return;
    var a = document.activeElement, inside = !!a && a !== box && box.contains(a), id = inside ? a.id : "", k = inside ? a.getAttribute("data-k") : "", sel = id === "ssAt" ? a.selectionStart : 0;
    box.textContent = "";
    if (st.paired) paired(box); else setup(box);
    if (keep) { var c = mk("div", "card"); warn(c, keep); box.appendChild(c); }
    box.appendChild(mk("p", "note ss-what", t("ss.what")));
    if (!inside) return;
    // the keyboard stays where it was: the same field or button, else the first one of the new step
    var to = (id && $(id)) || (k && box.querySelector('[data-k="' + (window.CSS && CSS.escape ? CSS.escape(k) : k) + '"]:not(:disabled)')) || box.querySelector("input,button:not(:disabled)");
    if (!to) return;
    to.focus({ preventScroll: true });
    if (id === "ssAt" && to.id === "ssAt") try { to.setSelectionRange(sel, sel); } catch (e) { }
  }

  // ---- the card on the home screen and on the Sync page ----
  function put(e, x) { if (e.textContent !== x) e.textContent = x; }
  function cards() {
    [["hub-sync", "ssHub"], ["sync-main", "ssSync"]].forEach(function (x) {
      var p = $(x[0]); if (!p || !p._built) return;
      var c = $(x[1]);
      if (!c) {   // built once, then only its words change: the button keeps the keyboard
        c = mk("div", "card rise ss-card"); c.id = x[1]; c.style.setProperty("--i", 18);
        var b = mk("div", "ss-ct"); b.appendChild(mk("h2")); b.appendChild(mk("p", "note"));
        var l = mk("p", "ss-line"); l.appendChild(mk("span", "dot")); l.appendChild(mk("span")); b.appendChild(l);
        c.appendChild(b); c.appendChild(btn("open", "", function () { go("second"); }));
        if (x[0] === "sync-main") p.insertBefore(c, p.firstChild); else p.appendChild(c);
      }
      var up = !!st && st.phase === "connected", bt = c.querySelector("button"), ln = c.querySelector(".ss-line");
      put(c.querySelector("h2"), t("nav.second")); put(c.querySelector(".note"), t("ss.card.d")); put(ln.lastChild, st ? statusText() : t("ss.st.none"));
      ln.firstChild.classList.toggle("on", up); put(bt, t("ss.open")); bt.title = t("tip.ss.open");
    });
  }

  // ---- the line on top of a page, only on a second screen ----
  function link() { return (app && app.link) || 0; }
  function bar() {
    document.documentElement.classList.toggle("ss-far", link() > 0);   // (the Live button is there only on a second screen)
    var b = $("ssBar"), k = link(), view = $("v-" + cur), text = "", bad = k === 2 || (k === 1 && !!app.link_other);
    document.documentElement.classList.toggle("ss-old", bad);   // (what stands on the pages is old: it is dimmed)
    if (k === 2) text = app.link_t > 0 ? t("ss.bar.cut", { time: clock(app.link_t) }) : t("ss.bar.none");
    else if (bad) text = t("ss.err.version") + " " + t("ss.version", { v: app.link_other });
    else if (k) text = t(cur === "prefs" || cur === "about" ? "ss.bar.here" : "ss.bar.on");
    if (cur === "second" || !text || !view) { if (b) b.remove(); return; }
    if (!b) { b = mk("div", "ss-bar"); b.id = "ssBar"; b.setAttribute("role", "status"); }
    if (view.firstChild !== b) view.insertBefore(b, view.firstChild);
    b.classList.toggle("cut", bad);
    if (b._t === text) return; b._t = text;
    b.textContent = ""; b.appendChild(mk("span", null, text));
    if (bad) b.appendChild(btn("open", "sm", function () { go("second"); }));
  }

  // ---- another PC's pages: the whole window begins again ----
  // Each page keeps what it once read. When the window begins or ends to show the gaming PC, and when the gaming PC is back, nothing of before may stay.
  function mem(k, v) { try { if (v === undefined) { v = sessionStorage.getItem(k); sessionStorage.removeItem(k); return v || ""; } sessionStorage.setItem(k, v); } catch (e) { } return ""; }
  function anew() { if (removing) { due = true; return; } due = false; mem("gv_ss_view", cur); if (keep) mem("gv_ss_keep", keep); location.reload(); }
  // (removing a device makes the window begin again: the word about it is said after that)
  function say(x) { if (link() || due) mem("gv_ss_say", x); else toast(x); }
  function good(s) { return s.link === 1 && !s.link_other; }

  V = window.GVSecond = {
    near: false,
    // the gaming PC while a second screen is set up and on: a text that says what stays on this PC gets one more sentence, so that it is true
    more: function (key) { return V.near && NEAR.indexOf(key) >= 0 ? " " + t("ss.near") : ""; },
    // the sentence a page got instead of an answer (second/gate.rs, acts.rs), else "": such a page says that and not its own guess
    said: function (e) { return V.far && ["cut", "much", "there", "fault", "version", "off", "big", "places"].some(function (k) { return t("ss.err." + k) === e; }) ? e : ""; },
    far: false,   // app.js t(): the texts of a second screen ("far.<key>")
    start: function (o) {
      if (window.GVLive) GVLive.start(o);
      t = o.t; words = o.words; invoke = o.invoke; go = o.go; toast = o.toast;
      var T = window.__TAURI__;
      // something that only works on the gaming PC was pressed (a page that asks by itself says nothing)
      if (T && T.event && T.event.listen) T.event.listen("second-no", function (e) {
        var u = navigator.userActivation; if ((u && !u.isActive) || document.hidden || Date.now() - saidAt < 3000) return;
        saidAt = Date.now(); toast(t(e && e.payload && e.payload.why === "off" ? "ss.err.off" : "ss.err.there"));   // (a switch goes back by itself: the page asks for its settings twice a second)
      });
    },
    // the page this window showed before it began again
    first: function () { keep = mem("gv_ss_keep"); var x = mem("gv_ss_say"); if (x) toast(x); x = mem("gv_ss_view"); return x === "live" && app && !app.link ? "hub" : x || "hub"; },
    // app.js go(): which page shows now
    view: function (v) {
      cur = v; if (window.GVLive) GVLive.view(v); var was = onPage; onPage = v === "second";
      if (was && !onPage) { keep = ""; armed = 0; }
      if (onPage) sig = "";
      if (onPage || v === "hub" || v === "sync") ask();
      beat(); bar();
    },
    // journal-state: the connection is in it (link, link_t, link_other)
    state: function (s) {
      var old = app, was = link(); app = s;
      if (!old && s.link) { V.far = true; words(); }   // (from none to one or back the window begins again, so this happens once)
      if (old && (!was !== !s.link || (s.link && good(s) && !good(old)))) { anew(); return; }
      if (!s.link && cur === "live") go("hub");   // (Live is a page of a second screen)
      bar(); if (was !== s.link && (onPage || cur === "hub" || cur === "sync")) ask();
    },
    cards: function () { if (t) cards(); },
    relang: function () { if (window.GVLive) GVLive.relang(); sig = ""; var b = $("ssBar"); if (b) b._t = ""; if (st) { draw(); cards(); } bar(); },
    // the text for "is the game running" while nobody answers (the header chip and the Sync cards)
    cut: function (s) { return s && s.link === 2 ? (s.link_t > 0 ? t("ss.bar.cut", { time: clock(s.link_t) }) : t("ss.bar.none")) : ""; }
  };
  document.addEventListener("pointerdown", function (e) { held = !!(e.target.closest && e.target.closest("#second-main")); }, true);
  ["pointerup", "pointercancel", "blur"].forEach(function (n) { window.addEventListener(n, function (e) { if (n === "blur" && e.target !== window) return; if (held) setTimeout(function () { held = false; if (late) { late = false; if (st) take(st); } }, 0); }, true); });
  document.addEventListener("visibilitychange", function () { if (!document.hidden) { if (onPage || cur === "hub" || cur === "sync") ask(); beat(); } });
})();
