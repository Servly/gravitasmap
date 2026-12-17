"use strict";
// SLINGSHOT's page (0.9.83): the neutron route helper. Rust plans, follows, copies and times every route (slingshot/); this page
// shows it and sends what the player asks. It redraws when Rust says something changed (the "slingshot" event). Timers: the route's
// clock, while it runs and the page is in view; a short wait before names are asked for what is typed.
(function () {
  if (!window.GVC) return;
  var T = window.__TAURI__ || {};
  var h = GVC.h;
  var V = null, el = null, listening = false, busy = false, listSig = "", typed = { range: false, mult: false }, form = { dest: "", range: "", mult: 0 };
  var ticking = 0, runSig = "", told = "";
  var sugg = { list: [], at: -1, seq: 0, timer: 0, cache: {} };

  function tr(k, v) { return h.tr(k, v); }
  function call(n, a) { return h.invoke(n, a); }
  function loc() { var l = String(h.lang() || "en"); return l === "pt-br" ? "pt-BR" : l; }
  function num(n) { try { return Math.round(n).toLocaleString(loc()); } catch (e) { return String(Math.round(n)); } }
  function jumps(n) { return tr(n === 1 ? "sl.jumps1" : "sl.jumps", { n: num(n) }); }
  function btn(text, tipKey, cls, fn) { var b = h.mk("button", "btn " + (cls || ""), text); b.type = "button"; h.tip(b, tipKey); b.onclick = fn; return b; }

  function refresh() {
    call("sling_view").then(function (v) { V = v || {}; draw(); }).catch(function () {});
  }
  function listen() {
    if (listening || !T.event) return;
    listening = true;
    T.event.listen("slingshot", function () { if (el && el.root.isConnected) refresh(); });
  }

  function act(what) { call("sling_action", { what: what }).then(refresh).catch(function () {}); }

  function plan() {
    if (busy) return;
    var dest = el.dest.value.trim(), range = parseFloat(String(el.range.value).replace(",", "."));
    el.err.textContent = ""; closeNames();
    if (!dest) { el.err.textContent = tr("sl.err.name"); el.dest.focus(); return; }
    if (!(range >= 5 && range <= 500)) { el.err.textContent = tr("sl.err.range"); el.range.focus(); return; }
    busy = true; draw();
    call("sling_plan", { dest: dest, range: range, mult: form.mult || 4 }).then(function () {
      busy = false; refresh();
    }).catch(function (e) {
      busy = false; el.err.textContent = tr(String(e)); draw();
    });
  }

  // ---- names offered for what is typed into the destination box (Rust asks Spansh; from 3 letters, after a short wait) ----
  function suggest() {
    clearTimeout(sugg.timer);
    var q = el.dest.value.replace(/\s+/g, " ").trim(), key = q.toLowerCase(), seq = ++sugg.seq;
    if (q.length < 3) { offer([]); return; }
    if (sugg.cache[key]) { offer(sugg.cache[key]); return; }
    sugg.timer = setTimeout(function () {
      call("sling_names", { text: q }).then(function (names) {
        if (names && names.length) sugg.cache[key] = names;
        if (seq === sugg.seq && el && document.activeElement === el.dest) offer(names || []);
      }).catch(function () {});
    }, 300);
  }
  function offer(names) {
    if (names.length === 1 && names[0] === el.dest.value) names = []; // (the box holds it already)
    sugg.list = names; sugg.at = -1;
    el.names.textContent = "";
    names.forEach(function (n, i) {
      var li = h.mk("li", null, n); li.id = "sl-name-" + i; li.setAttribute("role", "option"); li.setAttribute("data-i", i); el.names.appendChild(li);
    });
    el.names.hidden = !names.length;
    el.dest.setAttribute("aria-expanded", names.length ? "true" : "false");
    el.dest.removeAttribute("aria-activedescendant");
  }
  function closeNames() { if (!el || !el.names) return; clearTimeout(sugg.timer); sugg.seq++; offer([]); }
  function pick(i) {
    if (!sugg.list[i]) return;
    el.dest.value = form.dest = sugg.list[i];
    closeNames();
  }
  function destKey(e) {
    var n = sugg.list.length;
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && n) {
      e.preventDefault();
      sugg.at = e.key === "ArrowDown" ? (sugg.at + 1) % n : (sugg.at <= 0 ? n : sugg.at) - 1;
      var rows = el.names.children;
      for (var i = 0; i < rows.length; i++) rows[i].setAttribute("aria-selected", i === sugg.at ? "true" : "false");
      el.dest.setAttribute("aria-activedescendant", "sl-name-" + sugg.at);
      rows[sugg.at].scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter") {
      if (sugg.at >= 0) { e.preventDefault(); pick(sugg.at); } else plan();
    } else if (e.key === "Escape" && n) {
      e.preventDefault(); e.stopPropagation(); closeNames();
    }
  }

  function openFile() {
    var f = el.file.files && el.file.files[0]; el.file.value = "";
    if (!f) return;
    el.err.textContent = "";
    if (f.size > 8000000) { el.err.textContent = tr("sl.err.file"); return; }
    var rd = new FileReader();
    rd.onload = function () { call("sling_import", { text: String(rd.result || "") }).then(refresh).catch(function (e) { el.err.textContent = tr(String(e)); }); };
    rd.readAsText(f);
  }

  function build(p) {
    el = {};
    var root = h.mk("div", "sl"); el.root = root; p.appendChild(root);
    listSig = "";

    // the switch comes first, like on every page of the app
    var top = h.card(null, root); top.classList.add("sl-mode");
    top.appendChild(h.row(tr("sl.ui.on"), h.sw(function () { return V ? V.card !== false : true; }, function (n) {
      if (V) V.card = n;
      call("mode_set", { name: "slingshot", on: n }).then(refresh).catch(function () {});
      h.set("win.slingshot.on", n);
    }), tr("sl.ui.on.d"), "tip.sl.on"));
    // the fuel: where the warning starts, and whether a fuel star may be looked for
    top.appendChild(h.row(tr("sl.ui.findfuel"), h.sw(function () { return V ? V.find_fuel !== false : true; }, function (n) {
      if (V) V.find_fuel = n;
      call("sling_setting", { key: "find_fuel", value: n ? 1 : 0 }).then(refresh).catch(function () {});
    }), tr("sl.ui.findfuel.d"), "tip.sl.findfuel"));
    el.pct = h.mk("input", "txt sl-pct"); el.pct.type = "number"; el.pct.min = 5; el.pct.max = 50; el.pct.step = 1; h.tip(el.pct, "tip.sl.fuel");
    el.pct.onchange = function () {
      var n = Math.round(parseFloat(el.pct.value));
      if (!(n >= 5)) n = 5; if (n > 50) n = 50;
      el.pct.value = n; if (V) V.fuel_pct = n;
      call("sling_setting", { key: "fuel_pct", value: n }).then(refresh).catch(function () {});
    };
    var pr = h.mk("label", "sl-row"); pr.appendChild(h.mk("span", null, tr("sl.ui.fuel"))); pr.appendChild(el.pct); top.appendChild(pr);

    // the route being flown
    el.route = h.card("sl.ui.route", root); el.route.hidden = true;
    // every route is flown against the clock: the time first, and what starts it
    el.clock = h.mk("p", "sl-clock"); el.route.appendChild(el.clock);
    el.runinfo = h.mk("p", "sl-sum"); el.route.appendChild(el.runinfo);
    el.sum = h.mk("p", "sl-sum"); el.route.appendChild(el.sum);
    el.now = h.mk("div", "sl-now"); el.route.appendChild(el.now);
    var bar = h.mk("div", "sl-btns"); el.route.appendChild(bar);
    bar.appendChild(btn(tr("sl.ui.copy"), "tip.sl.copy", "sm", function () { act("copy"); }));
    el.map = btn(tr("sl.ui.map"), "tip.sl.map", "sm", function () { call("sling_map").then(function () { return call("map_open_site", { mode: null }); }).catch(function () {}); });
    bar.appendChild(el.map);
    bar.appendChild(btn(tr("sl.ui.back"), "tip.sl.back", "sm ghost", function () { act("back"); }));
    bar.appendChild(btn(tr("sl.ui.skip"), "tip.sl.skip", "sm ghost", function () { act("skip"); }));
    var clearArm = 0;
    el.clear = btn(tr("sl.ui.clear"), "tip.sl.clear", "sm ghost", function () {
      if (clearArm > Date.now()) { clearArm = 0; el.clear.textContent = tr("sl.ui.clear"); act("clear"); return; }
      clearArm = Date.now() + 4000; el.clear.textContent = tr("sl.ui.clear.sure");
      setTimeout(function () { if (clearArm && clearArm <= Date.now()) { clearArm = 0; el.clear.textContent = tr("sl.ui.clear"); } }, 4100);
    });
    bar.appendChild(el.clear);
    el.list = h.mk("ol", "sl-list"); el.route.appendChild(el.list);

    // planning
    el.plan = h.card("sl.ui.plan", root); el.plan.classList.add("sl-plan"); // (the names list hangs over the cards below)
    el.from = h.mk("p", "note"); el.plan.appendChild(el.from);
    el.live = h.mk("p", "note"); el.plan.appendChild(el.live);
    el.plan.appendChild(h.mk("p", "note", tr("sl.ui.timed")));
    var g = h.mk("div", "sl-form"); el.plan.appendChild(g);
    var a = h.mk("div", "sl-f sl-dest"); a.appendChild(h.mk("small", null, tr("sl.ui.dest")));
    el.dest = h.mk("input", "txt"); el.dest.type = "text"; el.dest.autocomplete = "off"; el.dest.spellcheck = false; el.dest.maxLength = 60; el.dest.value = form.dest; h.tip(el.dest, "tip.sl.dest");
    el.dest.setAttribute("aria-label", tr("sl.ui.dest")); el.dest.setAttribute("role", "combobox");
    el.dest.setAttribute("aria-autocomplete", "list"); el.dest.setAttribute("aria-controls", "sl-names"); el.dest.setAttribute("aria-expanded", "false");
    el.dest.oninput = function () { form.dest = el.dest.value; suggest(); };
    el.dest.onkeydown = destKey;
    el.dest.onblur = closeNames;
    a.appendChild(el.dest);
    el.names = h.mk("ul", "sl-names"); el.names.id = "sl-names"; el.names.setAttribute("role", "listbox"); el.names.setAttribute("aria-label", tr("sl.ui.dest")); el.names.hidden = true;
    // (mousedown, not click: the box keeps the keyboard and the list is not closed under the pointer)
    el.names.onmousedown = function (e) { var li = e.target.closest("li"); e.preventDefault(); if (li) pick(+li.getAttribute("data-i")); };
    a.appendChild(el.names); g.appendChild(a);
    var b = h.mk("label", "sl-f"); b.appendChild(h.mk("small", null, tr("sl.ui.range")));
    el.range = h.mk("input", "txt sl-range"); el.range.type = "number"; el.range.min = 5; el.range.max = 500; el.range.step = 1; el.range.value = form.range; h.tip(el.range, "tip.sl.range");
    el.range.oninput = function () { typed.range = el.range.value !== ""; form.range = el.range.value; };
    el.range.onkeydown = function (e) { if (e.key === "Enter") plan(); };
    b.appendChild(el.range); g.appendChild(b);
    var c = h.mk("div", "sl-f"); c.appendChild(h.mk("small", null, tr("sl.ui.mult")));
    var seg = h.mk("div", "sl-seg"); seg.setAttribute("role", "radiogroup"); h.tip(seg, "tip.sl.mult"); c.appendChild(seg); g.appendChild(c);
    el.mult = [4, 6].map(function (m) {
      var s = h.mk("button", null, m + "×"); s.type = "button"; s.setAttribute("role", "radio");
      s.onclick = function () { form.mult = m; typed.mult = true; draw(); };
      seg.appendChild(s); return [m, s];
    });
    var go = h.mk("div", "sl-btns"); el.plan.appendChild(go);
    el.go = btn(tr("sl.ui.go"), "tip.sl.go", "go", plan); go.appendChild(el.go);
    el.file = h.mk("input"); el.file.type = "file"; el.file.accept = ".csv,.json,text/csv,application/json"; el.file.hidden = true; el.file.onchange = openFile;
    go.appendChild(el.file);
    go.appendChild(btn(tr("sl.ui.file"), "tip.sl.file", "ghost", function () { el.file.click(); }));
    el.err = h.mk("p", "note sl-err"); el.err.setAttribute("role", "alert"); el.plan.appendChild(el.err);

    // the finished runs, each with its card to share
    el.past = h.card("sl.run.ui.past", root); el.past.hidden = true;
    el.runs = h.mk("ol", "sl-runs"); el.past.appendChild(el.runs);
    el.past.appendChild(h.row(tr("sl.run.ui.name"), h.sw(function () { return !!(V && V.card_name); }, function (n) {
      if (V) V.card_name = n;
      call("sling_setting", { key: "card_name", value: n ? 1 : 0 }).then(refresh).catch(function () {});
    }), tr("sl.run.ui.name.d"), "tip.sl.run.name"));
    var fb = h.mk("div", "sl-btns"); el.past.appendChild(fb);
    el.folder = btn(tr("sl.run.ui.folder"), "tip.sl.run.folder", "sm ghost", function () {
      call("sling_run_folder").then(function (ok) { el.said.textContent = ok ? "" : tr("sl.run.ui.folder.none"); }).catch(function () {});
    });
    fb.appendChild(el.folder);
    el.said = h.mk("p", "note sl-said"); el.said.setAttribute("role", "status"); el.past.appendChild(el.said);

    // the star list
    el.data = h.card("sl.ui.data", root);
    el.dtext = h.mk("p", "note"); el.data.appendChild(el.dtext);
    el.prog = h.mk("div", "sl-prog"); el.prog.appendChild(h.mk("i")); el.prog.setAttribute("role", "progressbar"); el.data.appendChild(el.prog);
    var db = h.mk("div", "sl-btns"); el.data.appendChild(db);
    el.get = btn("", "tip.sl.download", "", function () { call("sling_fetch").then(refresh).catch(function () {}); });
    el.stop = btn(tr("sl.ui.stop"), "tip.sl.stop", "ghost", function () { call("sling_fetch_stop").then(refresh).catch(function () {}); });
    db.appendChild(el.get); db.appendChild(el.stop);
  }

  function draw() {
    if (!el || !V) return;
    var d = V.data || {}, ship = V.ship || {}, r = V.route;

    // the star list card: at the top while there is no list, at the bottom once there is
    var want = d.have ? null : el.route;
    if (want) { if (el.data.nextSibling !== want) el.root.insertBefore(el.data, want); }
    else if (el.root.lastChild !== el.data) el.root.appendChild(el.data);
    var working = !!d.busy;
    var pct = d.total > 0 ? Math.min(100, d.done / d.total * 100) : 0;
    el.prog.hidden = !working; el.prog.firstChild.style.width = pct.toFixed(1) + "%"; el.prog.setAttribute("aria-valuenow", Math.round(pct));
    el.dtext.textContent = working ? tr(d.busy === "pack" ? "sl.ui.packing" : "sl.ui.downloading", { p: Math.round(pct) })
      : d.error ? tr("sl.ui.failed", { e: d.error })
      : d.have ? tr("sl.ui.have", { n: num(d.stars || 0), mb: num((d.bytes || 0) / 1e6), when: d.date ? GVC.when(d.date * 1000) : "" })
      : tr("sl.ui.nodata");
    el.get.hidden = working; el.get.textContent = tr(d.have ? "sl.ui.update" : "sl.ui.download");
    el.get.className = "btn" + (d.have ? " sm ghost" : " go"); h.tip(el.get, d.have ? "tip.sl.update" : "tip.sl.download");
    el.stop.hidden = !working;

    if (document.activeElement !== el.pct) el.pct.value = V.fuel_pct || 10;
    el.live.textContent = ship.kind ? tr(ship.live ? "sl.ui.live" : "sl.ui.live.no") : "";

    // planning: the ship's numbers until the player types others
    if (!typed.range && ship.range > 0 && document.activeElement !== el.range) { el.range.value = ship.range; form.range = String(ship.range); }
    if (!typed.mult) form.mult = ship.mult === 6 ? 6 : 4;
    el.mult.forEach(function (x) { x[1].setAttribute("aria-checked", x[0] === form.mult ? "true" : "false"); });
    el.from.textContent = V.here ? tr("sl.ui.from", { system: V.here }) : tr("sl.err.where");
    el.go.textContent = tr(busy ? "sl.ui.planning" : "sl.ui.go");
    el.go.disabled = busy || !d.have || !V.here;
    drawRun();

    // the route
    el.route.hidden = !r;
    el.map.hidden = !V.on_map;   // (a CSV file gives names only: nothing to draw)
    if (!r) { listSig = ""; el.list.textContent = ""; return; }
    var stops = r.stops || [], done = r.next >= stops.length, next = done ? null : stops[r.next];
    var dest = stops.length ? stops[stops.length - 1].name : "";
    // an arrived route shows the time it took
    var last = !V.run && done && (V.runs || [])[0];
    if (last && last.to === dest) { el.clock.hidden = false; el.clock.textContent = last.time; }
    el.sum.textContent = tr("sl.ui.sum", { dest: dest, stops: num(stops.length), jumps: num(r.jumps) });
    el.now.textContent = "";
    var via = !done && V.via;   // a system to target on the way to the next stop: it is what the clipboard holds
    var name = via ? via.name : next && next.name;
    el.now.appendChild(h.mk("b", null, done ? tr("sl.arrived") : name));
    el.now.appendChild(h.mk("span", null, done ? tr("sl.arrived.note") : tr(V.copied !== name ? "sl.ui.notcopied" : via ? "sl.via.copied" : "sl.copied")));
    if (via && via.jumps) el.now.appendChild(h.mk("span", null, tr(via.jumps === 1 ? "sl.via.then1" : "sl.via.then", { n: num(via.jumps), name: via.to })));
    el.now.appendChild(h.mk("span", "sl-left", done ? "" : tr("sl.ui.left", { jumps: num(r.left_jumps), ly: num(r.left_ly) })));
    if (next && next.fill > 0 && !via) el.now.appendChild(h.mk("span", "sl-warn", tr("sl.ui.fuelstop", { t: num(next.fill) })));
    else if (V.warn) el.now.appendChild(h.mk("span", "sl-warn", tr(V.warn)));
    // (the live route changes stops on the way: the list is drawn again when any of them does)
    var sig = r.from + "|" + stops.map(function (s) { return s.name + (s.fill > 0 ? "*" : ""); }).join("|");
    if (sig !== listSig) {
      listSig = sig; el.list.textContent = ""; el.rows = [];
      var f = document.createDocumentFragment();
      stops.forEach(function (s, i) {
        var li = h.mk("li"), n = h.mk("span", "sl-n", String(i + 1)), name = h.mk("span", "sl-name", s.name), tag = h.mk("span", "sl-tag" + (s.fill > 0 ? " fuel" : s.neutron ? " on" : ""), s.fill > 0 ? "F" : s.neutron ? "N" : "");
        if (s.neutron) tag.title = tr("sl.neutron");
        if (s.fill > 0) tag.title = tr("sl.ui.fuelstop", { t: num(s.fill) });
        li.appendChild(n); li.appendChild(name); li.appendChild(tag);
        li.appendChild(h.mk("span", "sl-j", s.jumps ? jumps(s.jumps) : ""));
        li.appendChild(h.mk("span", "sl-d", s.dist ? tr("sl.ui.ly", { ly: num(s.dist) }) : ""));
        el.rows.push(li); f.appendChild(li);
      });
      el.list.appendChild(f);
      el.at = -1;
    }
    if (el.at !== r.next) {
      el.at = r.next;
      el.rows.forEach(function (li, i) { li.className = i < r.next ? "done" : i === r.next ? "next" : ""; });
      var cur = el.rows[Math.min(r.next, el.rows.length - 1)];
      if (cur) el.list.scrollTop = Math.max(0, cur.offsetTop - el.list.offsetTop - 2 * cur.offsetHeight);
    }
  }

  function clock(secs) {
    var s = Math.max(0, Math.floor(secs)), hh = Math.floor(s / 3600), mm = Math.floor(s / 60) % 60, ss = s % 60;
    var two = function (n) { return (n < 10 ? "0" : "") + n; };
    return hh ? hh + ":" + two(mm) + ":" + two(ss) : mm + ":" + two(ss);
  }

  function tick() {
    var run = V && V.run;
    if (!el || !run) return;
    el.clock.textContent = clock(run.start > 0 ? Date.now() / 1000 - run.start : 0);
  }

  // the clock on the route card, and the runs flown
  function drawRun() {
    var run = V.run, runs = V.runs || [];
    el.clock.hidden = !run; el.runinfo.hidden = !run;
    el.past.hidden = !runs.length;
    var live = run && run.start > 0 && !document.hidden;
    if (live && !ticking) ticking = setInterval(function () { if (!el.root.isConnected || !el.root.offsetParent || document.hidden) { clearInterval(ticking); ticking = 0; return; } tick(); }, 1000);
    if (!live && ticking) { clearInterval(ticking); ticking = 0; }
    if (run) {
      tick();
      el.runinfo.textContent = run.start > 0 ? tr("sl.run.ui.flown", { jumps: num(run.jumps), ly: num(run.flown) }) : tr(run.from_dock ? "sl.run.wait.dock.ui" : "sl.run.wait.jump.ui");
    }
    // the card of the run just flown was saved by itself: say where
    if (V.saved && V.saved !== told) { told = V.saved; el.said.textContent = tr("sl.run.ui.saved", { path: V.saved }); }
    var sig = runs.map(function (r) { return r.day + r.to + r.time; }).join("|");
    if (sig !== runSig || !el.runs.firstChild) {
      runSig = sig; el.runs.textContent = "";
      runs.forEach(function (r, i) {
        var li = h.mk("li");
        li.appendChild(h.mk("span", "sl-n", r.day));
        li.appendChild(h.mk("span", "sl-name", r.from + " → " + r.to));
        li.appendChild(h.mk("span", "sl-j", jumps(r.jumps)));
        li.appendChild(h.mk("b", "sl-time", r.time));
        li.appendChild(btn(tr("sl.run.ui.share"), "tip.sl.run.share", "sm ghost", function () {
          el.said.textContent = "";
          call("sling_run_picture", { index: i }).then(function (path) { el.said.textContent = tr("sl.run.ui.saved", { path: path }); }).catch(function (e) { el.said.textContent = tr(String(e)); });
        }));
        el.runs.appendChild(li);
      });
    }
  }

  // the page is opened, or the window wakes while it is open: an event sent while the window slept is not lost on the player
  window.GVSling = { show: function () { if (el && el.root.isConnected) refresh(); } };
  document.addEventListener("visibilitychange", function () { if (document.visibilityState === "visible" && el && el.root.offsetParent) refresh(); });

  GVC.add("slingshot", function (p) {
    build(p);
    listen();
    draw();
    refresh();
  });
})();
