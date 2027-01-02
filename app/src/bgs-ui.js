"use strict";
/* BGS Watch, part 8: the chart pages. One store (the saved snapshots from bgs_snapshots), one model (bgs-calc.js), one pane per tab.
   Panes redraw only while they are on the screen and only when the snapshots or the settings changed. Times: UTC on the page, this PC's time in tips. */
(function () {
  var T = window.__TAURI__ || {}, invoke = T.core && T.core.invoke, BG = window.BG = window.BG || {}, S = BG.svg, V = BG.views, C = BG.calc, esc = S.esc;
  var t = function (k, v) { return BG.tr(k, v); };
  var ui = BG.ui = { res: "auto", tmode: "top", base: "24h", minor: 0.1, tickPct: 20, days: 0, msort: "drop", rfilter: "all", tsort: "low", hsort: "low", hmode: "chg", q: "", sel: null, faction: "", rep: { att: true, drops: true, gains: true, cross: true, tick: true } };
  var store = BG.store = { sig: "", data: null, M: null, rev: 0, last: 0, busy: false, g: null };
  var panes = [];

  // snapshots (newest first, from the backend) -> the shape bgs-calc.js wants
  function toData(list, sel) {
    // oldest first, by the snapshot time = when the screenshots were taken (then the time they were taken, then the id): the order never depends on the order the backend sent them in
    var tms = function (x) { return Date.parse(x) || 0; };
    var a = list.slice().sort(function (x, y) { return (tms(x.data_utc) - tms(y.data_utc)) || (tms(x.taken_utc) - tms(y.taken_utc)) || (x.id < y.id ? -1 : x.id > y.id ? 1 : 0); }), by = {}, order = [], N = 0;
    a.forEach(function (sn) { N = Math.max(N, sn.rows.length); });
    var snaps = a.map(function (sn, i) {
      var got = 0;
      sn.rows.forEach(function (r) { var o = by[r.system]; if (!o) { o = by[r.system] = { n: r.system, v: [], f: [] }; order.push(o); } if (r.inf_x10 != null) got++; });
      return { t: Date.parse(sn.data_utc || sn.taken_utc), tk: Date.parse(sn.taken_utc || sn.data_utc), complete: !!sn.complete, missing: Math.max(0, N - got), id: sn.id, carry: !!sel && String(sn.data_utc || sn.taken_utc).slice(0, 7) !== sel };
    });
    a.forEach(function (sn, i) {
      order.forEach(function (o) { o.v[i] = null; o.f[i] = ""; });
      sn.rows.forEach(function (r) { var o = by[r.system]; if (r.inf_x10 != null) { o.v[i] = r.inf_x10 / 10; o.f[i] = r.accepted_unchecked ? "w" : "";   /* (only a row that was in doubt and not looked at: `conf` is about 0.3 for a clean reading, feedback 28) */ } });
    });
    return { squad: "", snaps: snaps, sys: order };
  }
  // Daily view: one column per UTC day, its value is the day's LAST snapshot. Every raw snapshot stays stored; the steps inside a day (with the two readings
  // between which each change happened) are kept for the tips, so the tick can still be followed.
  function daily(d) {
    var days = [], idx = {};
    d.snaps.forEach(function (sn, i) { var k = new Date(sn.t).toISOString().slice(0, 10); if (!(k in idx)) { idx[k] = days.length; days.push({ k: k, last: i, n: 0 }); } var g = days[idx[k]]; g.last = i; g.n++; });
    var dayOf = d.snaps.map(function (sn) { return idx[new Date(sn.t).toISOString().slice(0, 10)]; });
    var snaps = days.map(function (g) { var sn = d.snaps[g.last]; return { t: sn.t, tk: sn.tk, complete: sn.complete, missing: sn.missing, id: sn.id, n: g.n, day: g.k }; });
    var sys = d.sys.map(function (o) {
      var v = [], f = [], steps = [], pv = null, pt = null, i;
      days.forEach(function (g, di) { v[di] = null; f[di] = ""; steps[di] = []; });
      for (i = 0; i < d.snaps.length; i++) {
        if (o.v[i] == null) continue;
        var di = dayOf[i];
        if (pv != null && o.v[i] !== pv) steps[di].push({ a: pt, b: d.snaps[i].t, d: Math.round((o.v[i] - pv) * 10) / 10 });
        pv = o.v[i]; pt = d.snaps[i].t; v[di] = o.v[i]; f[di] = o.f[i];
      }
      return { n: o.n, v: v, f: f, steps: steps };
    });
    return { squad: d.squad, snaps: snaps, sys: sys };
  }
  // 0.9.52: what the player left in the bar (compare with, view, show, sorting...) is saved and comes back as it was
  var UI_KEYS = ["res", "tmode", "base", "days", "msort", "rfilter", "tsort", "hsort", "hmode", "tmore", "rep", "faction"], uiSaved = {}, facT = 0;
  function uiNow(k) { return k === "rep" ? JSON.stringify(ui.rep) : ui[k]; }   // (rep is one object that changes in place: compared as text)
  // the Faction Name as it is kept: what was typed, without what the saved value may not hold (bgs/settings.rs ui_ok): control characters, the backtick (it would end
  // the report's block in Discord) and half an emoji (a lone surrogate: the save would be refused as broken JSON)
  function facText(v) { return Array.from(String(v).replace(/[\u0000-\u001f\u007f-\u009f`]/g, "")).filter(function (c) { return c.length > 1 || c < "\ud800" || c > "\udfff"; }).slice(0, 60).join(""); }
  function restoreUi(saved) {
    saved = saved || {};
    UI_KEYS.forEach(function (k) {
      var v = saved[k];
      if (k === "rep") Object.keys(ui.rep).forEach(function (s) { if (v && typeof v[s] === "boolean") ui.rep[s] = v[s]; });   // (a section the file does not know stays ticked)
      else if (k === "faction") { if (typeof v === "string") ui.faction = facText(v); }
      else if (v != null) ui[k] = k === "days" ? +v : String(v);
      uiSaved[k] = uiNow(k);
    });
  }
  function persistUi() {
    if (!invoke || !ui.uiSeen) return;
    UI_KEYS.forEach(function (k) {
      var now = uiNow(k);
      // a save that failed (settings.json held by another program) is forgotten here, so the next choice or leaving the Faction Name box tries it again. Only while it is still the last one sent: a late answer never undoes a newer save
      function done(r) { if (!(r && r.ok) && uiSaved[k] === now) uiSaved[k] = undefined; }
      if (ui[k] == null || uiSaved[k] === now) return;
      uiSaved[k] = now;
      invoke("bgs_settings_set", { key: "ui." + k, value: k === "rep" ? Object.assign({}, ui.rep) : ui[k] }).then(done, done);
    });
  }
  // the Faction Name is saved after a short pause in the typing, not at every letter, and at once when the box or the window is left or Alt goes down (Alt+F4
  // can end the app before the pause is over)
  function facSoon() { clearTimeout(facT); facT = setTimeout(facNow, 400); }
  function facNow() { clearTimeout(facT); persistUi(); }   // (persistUi sends only what is not saved yet: most times nothing)
  window.addEventListener("blur", facNow); window.addEventListener("pagehide", facNow);
  document.addEventListener("visibilitychange", function () { if (document.hidden) facNow(); });
  // 0.9.59: a number typed with a point OR a comma ("62.5" or "62,5"), whatever the keyboard or the Windows region says
  function num(v) {
    var x = String(v == null ? "" : v).replace(/\s/g, "");
    if (x.indexOf(",") >= 0 && x.indexOf(".") >= 0) x = x.lastIndexOf(",") > x.lastIndexOf(".") ? x.replace(/\./g, "").replace(",", ".") : x.replace(/,/g, "");   // 1.234,5 or 1,234.5
    else x = x.replace(",", ".");
    return /^[-+]?(\d+\.?\d*|\.\d+)$/.test(x) ? parseFloat(x) : NaN;
  }
  function build() {
    var g = store.g, s = (g && g.settings) || {};
    if (!ui.uiSeen && g && g.settings) { restoreUi(s.ui); ui.uiSeen = true; }
    if (!ui.setSeen && s.minor != null) { ui.minor = Math.round(s.minor * 10) / 10; ui.tickPct = s.tick_pct == null ? 20 : Math.round(s.tick_pct); ui.setSeen = true; } // (kept from the last session)
    if (!store.data || !store.data.snaps.length) { store.M = null; return; }
    BG.chk = {}; store.data.snaps.forEach(function (x) { if (x.tk && Math.abs(x.tk - x.t) > 60000) BG.chk[x.t] = x.tk; });   // 0.9.55: data time -> the time you took the screenshots
    var nDays = {}; store.data.snaps.forEach(function (x) { nDays[new Date(x.t).toISOString().slice(0, 10)] = 1; });
    var span = store.data.snaps.length > 1 ? store.data.snaps[store.data.snaps.length - 1].t - store.data.snaps[0].t : 0;
    // Automatic: every snapshot is its own column while the data is younger than 10 days, one column per day from then on
    var useDaily = ui.res === "daily" || (ui.res === "auto" && span >= 10 * 864e5);
    var dataIn = useDaily && Object.keys(nDays).length >= 2 ? daily(store.data) : store.data;
    store.M = C.model(dataIn, { lo: s.low == null ? 50 : s.low, hi: s.high == null ? 65 : s.high, minor: ui.minor, base: ui.base, days: ui.days, tickPct: ui.tickPct });
    store.M.raw = dataIn === store.data ? store.M : C.model(store.data, { lo: s.low == null ? 50 : s.low, hi: s.high == null ? 65 : s.high, minor: ui.minor, base: ui.base, days: ui.days, tickPct: ui.tickPct });
    V.setModel(store.M); BG.M = store.M;
  }
  function load(force) {
    if (store.busy || !invoke) return Promise.resolve();
    store.busy = true;
    return invoke("bgs_get").then(function (g) {
      var sig = JSON.stringify([g.snapshots.map(function (x) { return x.id; }), g.settings && [g.settings.low, g.settings.high, g.settings.on, g.settings.population], g.pop && g.pop.updated_utc]);
      var ms = {}; g.snapshots.forEach(function (x) { ms[String(x.data_utc || x.taken_utc).slice(0, 7)] = 1; });
      store.months = Object.keys(ms).sort();
      store.sel = store.months.indexOf(ui.month) >= 0 ? ui.month : store.months[store.months.length - 1];       // the newest month opens first
      var idsKey = JSON.stringify(g.snapshots.map(function (x) { return x.id; })) + "|" + store.sel;
      var changedSnaps = idsKey !== store.snapIds;
      store.g = g;
      BG.popMap = (g.pop && g.pop.map) || {};
      if (g.settings && g.settings.population !== false && g.snapshots.length && Date.now() - (store.popAt || 0) > 20 * 60e3) {
        store.popAt = Date.now();
        invoke("bgs_pop_refresh", { force: false }).then(function (r) { if (r && r.ok && !r.off && !r.empty) { BG.dirty = true; store.popAt = Date.now(); load(true); } }, function () {});
      }
      if (!changedSnaps && !force && !BG.dirty) { if (sig !== store.sig) { store.sig = sig; build(); store.rev++; } return; }
      var dirty = BG.dirty; BG.dirty = false; store.snapIds = idsKey; store.sig = sig;
      // 0.9.81: the per-system tick estimate reads ALL snapshots (bgs_tick_windows), never the month shown. Fetched again only when a snapshot was
      // added, changed or removed (a band or month change does not touch it). The answer is small (two times per change), the estimate takes about 35 ms.
      var twKey = JSON.stringify(g.snapshots.map(function (x) { return x.id; })), twGet = Promise.resolve();
      if (!g.snapshots.length) BG.tickT = [];
      else if (twKey !== store.twKey || dirty) twGet = invoke("bgs_tick_windows").then(function (r) { store.twKey = twKey; BG.tickT = r && r.ok ? C.tickEst(r) : []; }, function () { BG.tickT = []; });
      if (!g.snapshots.length) { store.twKey = twKey; store.data = null; build(); store.rev++; return; }
      return Promise.all([twGet, invoke("bgs_snapshots", { n: 500, month: store.sel })]).then(function (x) { var r = x[1]; store.data = r && r.ok ? toData(r.snapshots, store.sel) : null; build(); store.rev++; });
    }).catch(function () {}).then(function () { store.busy = false; store.last = Date.now(); });
  }
  BG.bandChanged = function () { load(true); };

  // ---------- tips (one for the whole window), save picture, downloads ----------
  var tip;
  function tipInit() {
    if (tip) return; tip = document.createElement("div"); tip.className = "bg-tip"; document.body.appendChild(tip);
    document.addEventListener("mouseover", function (e) { var x = e.target.closest && e.target.closest("[data-tip]"); if (!x || !x.closest(".bg-wrap,.bg-drawer")) { tip.style.display = "none"; return; } tip.textContent = x.getAttribute("data-tip"); tip.style.display = "block"; });
    document.addEventListener("mousemove", function (e) { if (tip.style.display === "block") { tip.style.left = Math.max(8, Math.min(innerWidth - 350, e.clientX + 14)) + "px"; tip.style.top = Math.min(innerHeight - 60, e.clientY + 16) + "px"; } });
  }
  function dl(name, blob) { var a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = name; document.body.appendChild(a); a.click(); setTimeout(function () { URL.revokeObjectURL(a.href); a.remove(); }, 800); }
  function savePng(svgEl) {
    var cs = getComputedStyle(document.documentElement), x = new XMLSerializer().serializeToString(svgEl).replace(/var\(--([\w-]+)\)/g, function (m, k) { return cs.getPropertyValue("--" + k).trim() || "#888"; });
    var w = svgEl.viewBox.baseVal.width, h = svgEl.viewBox.baseVal.height, im = new Image();
    im.onload = function () { var c = document.createElement("canvas"); c.width = w * 2; c.height = h * 2; var g = c.getContext("2d"); g.fillStyle = cs.getPropertyValue("--tab").trim() || "#0e0920"; g.fillRect(0, 0, c.width, c.height); g.drawImage(im, 0, 0, c.width, c.height); c.toBlob(function (b) { if (!b) return; if (!invoke) { dl("bgs-chart.png", b); return; } var fr = new FileReader(); fr.onload = function () { invoke("save_png_file", { kind: "bgs-chart", b64: String(fr.result).split(",")[1] || "" }).then(function (p) { BG.toast && BG.toast(t("bgs.save.done", { p: p })); }, function () { dl("bgs-chart.png", b); }); }; fr.readAsDataURL(b); }); };
    im.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(x);
  }
  // the drawer (one for all panes)
  var drawer;
  function openSys(n) {
    if (!store.M) return; if (!drawer) { drawer = document.createElement("aside"); drawer.className = "bg-drawer"; document.body.appendChild(drawer); wire(drawer); }
    ui.sel = n; drawer.innerHTML = V.detail(store.M, n); drawer.classList.add("on");
  }
  function closeSys() { ui.sel = null; if (drawer) drawer.classList.remove("on"); }

  function bar(M) {
    var s = (store.g && store.g.settings) || {};
    function lab(tipk, txt, ctl) { return '<label data-tip="' + esc(t(tipk)) + '">' + txt + " " + ctl + "</label>"; }
    function sel(id, cur, opts) { return '<select class="bg-in" id="' + id + '">' + opts.map(function (o) { return '<option value="' + o[0] + '"' + (String(cur) === String(o[0]) ? " selected" : "") + ">" + o[1] + "</option>"; }).join("") + "</select>"; }
    return lab("tip.bgs.band", t("bgs.bar.band"), '<input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="blo" value="' + (s.low == null ? 50 : s.low) + '"> ' + t("bgs.bar.to") + ' <input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="bhi" value="' + (s.high == null ? 65 : s.high) + '">') +
      lab("tip.bgs.bar.minor", t("bgs.bar.minor"), '<input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="bmin" value="' + ui.minor + '">') +
      lab("tip.bgs.bar.tick", t("bgs.bar.tick"), '<input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="btick" value="' + ui.tickPct + '">') +
      lab("tip.bgs.bar.base", t("bgs.bar.base"), sel("bbase", ui.base, [["prev", t("bgs.base.prev")], ["6h", t("bgs.base.6h")], ["12h", t("bgs.base.12h")], ["18h", t("bgs.base.18h")], ["24h", t("bgs.base.24h")], ["eod", t("bgs.base.eod")], ["7d", t("bgs.base.7d")]])) +
      lab("tip.bgs.bar.show", t("bgs.bar.show"), sel("bdays", ui.days, [[0, t("bgs.show.all")], [3, t("bgs.show.3")], [7, t("bgs.show.7")]]));
  }
  function head(M) {
    var sn = M.snaps[M.K], fw = M.sys.reduce(function (a, s) { return a + (s.f[M.K] ? 1 : 0); }, 0), tot = M.sys.length;
    return '<span>' + t("bgs.dq.newest") + ' <b data-tip="' + esc(C.dt(sn.t) + " UTC") + '">' + C.tm(sn.t, true) + "</b></span><span>" + (sn.complete ? t("bgs.dq.complete") + " <b>" + M.fleet[M.K].n + " / " + tot + "</b>" : "<b class='w'>" + t("bgs.dq.incomplete", { n: sn.missing }) + "</b>") + "</span><span><b>" + M.nS + "</b> " + t("bgs.dq.snaps") + (M.nS > 1 ? " " + t("bgs.dq.over", { s: C.ago(sn.t - M.snaps[0].t) }) : "") + "</span>" +
      (fw ? "<span class='w'>" + t("bgs.dq.warn", { n: fw }) + "</span>" : "") + (M.nS > 1 ? "<span>" + t("bgs.dq.inc", { n: M.snaps.filter(function (x) { return !x.complete; }).length }) + "</span>" : "") + "<span class='bg-fl'>" + t("bgs.dq.utc") + "</span>";
  }
  // 0.9.66: the monthly page. One page per UTC month, the newest month opens first. The last reading of the month before is the first column, so the first reading
  // of a new month can still be compared with it.
  var MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  function monthName(m) { return MONTHS[+m.slice(5, 7) - 1] + " " + m.slice(0, 4); }
  function monthHtml() {
    var ms = store.months || [], i = ms.indexOf(store.sel);
    if (ms.length < 2 || i < 0) return "";
    return '<span class="bg-mon" data-tip="' + esc(t("tip.bgs.month")) + '"><button type="button" class="bg-mbtn" data-mon="-1"' + (i === 0 ? " disabled" : "") + ' aria-label="' + esc(t("bgs.mon.older")) + '">‹</button><b>' + esc(monthName(store.sel)) +
      '</b><button type="button" class="bg-mbtn" data-mon="1"' + (i === ms.length - 1 ? " disabled" : "") + ' aria-label="' + esc(t("bgs.mon.newer")) + '">›</button></span>';
  }
  // 0.9.66: the two readings that are compared, in their own colours (the same colours are drawn on the charts)
  function cmpChip(M) {
    if (!M.cmp || M.cmp.a < 0 || M.nS < 2) return "";
    var a = M.snaps[M.cmp.a], b = M.snaps[M.cmp.b];
    return '<span class="bg-cmp" data-tip="' + esc(t("tip.bgs.cmp")) + '"><i class="a"></i>' + esc(C.tm(a.t, true)) + ' <span class="bg-fl">→</span> <i class="b"></i>' + esc(C.tm(b.t, true)) + "</span>";
  }
  // the slim bar: one quality chip, the three filters that matter, everything else under "more"
  function pin(M) {
    var sn = M.snaps[M.K], chip = M.fleet[M.K].n + "/" + M.sys.length + " · " + t("bgs.dq.shots", { t: C.tm(sn.t, true) });
    var s = (store.g && store.g.settings) || {};
    function lab(tipk, txt, ctl) { return '<label data-tip="' + esc(t(tipk)) + '">' + txt + " " + ctl + "</label>"; }
    function sel(id, cur, opts) { return '<select class="bg-in" id="' + id + '">' + opts.map(function (o) { return '<option value="' + o[0] + '"' + (String(cur) === String(o[0]) ? " selected" : "") + ">" + o[1] + "</option>"; }).join("") + "</select>"; }
    var main = lab("tip.bgs.band", t("bgs.bar.band"), '<input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="blo" value="' + (s.low == null ? 50 : s.low) + '"> ' + t("bgs.bar.to") + ' <input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="bhi" value="' + (s.high == null ? 65 : s.high) + '">') +
      lab("tip.bgs.bar.base", t("bgs.bar.base"), sel("bbase", ui.base, [["prev", t("bgs.base.prev")], ["6h", t("bgs.base.6h")], ["12h", t("bgs.base.12h")], ["18h", t("bgs.base.18h")], ["24h", t("bgs.base.24h")], ["eod", t("bgs.base.eod")], ["7d", t("bgs.base.7d")]])) +
      lab("tip.bgs.res", t("bgs.res"), sel("bres", ui.res, [["auto", t("bgs.res.auto")], ["daily", t("bgs.res.daily")], ["snap", t("bgs.res.snap")]])) +
      lab("tip.bgs.bar.show", t("bgs.bar.show"), sel("bdays", ui.days, [[0, t("bgs.show.all")], [3, t("bgs.show.3")], [7, t("bgs.show.7")]]));
    var more = lab("tip.bgs.bar.minor", t("bgs.bar.minor"), '<input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="bmin" value="' + ui.minor + '">') +
      lab("tip.bgs.bar.tick", t("bgs.bar.tick"), '<input type="text" inputmode="decimal" class="bg-num" autocomplete="off" id="btick" value="' + ui.tickPct + '">');
    var names = M.sys.map(function (x) { return x.n; }).sort();
    var srch = '<input type="search" id="bgq" class="bg-search" list="bgnames" autocomplete="off" spellcheck="false" placeholder="' + esc(t("bgs.search.ph")) + '" value="' + esc(ui.sq || "") + '" data-tip="' + esc(t("tip.bgs.search")) + '"><datalist id="bgnames">' + names.map(function (n) { return '<option value="' + esc(n) + '">'; }).join("") + "</datalist>";
    var scan = '<button type="button" class="btn go bg-scango" data-scango="1" data-tip="' + esc(t("tip.bgs.scango")) + '">' + esc(t("bgs.scan.btn")) + "</button>";   // 0.9.81: the daily button on every tab (it opens Setup and reads there)
    return '<div class="bg-pin">' + srch + monthHtml() + '<span class="bg-qchip" data-tip="' + esc(t("tip.bgs.qchip")) + '">' + esc(chip) + "</span>" + main + cmpChip(M) + scan +
      '<details class="bg-more"><summary data-tip="' + esc(t("tip.bgs.more")) + '">' + t("bgs.more") + '</summary><div class="bg-moreb"><div class="bg-dq">' + head(M) + '</div><div class="bg-bar">' + more + "</div></div></details></div>";
  }
  function empty() {
    var g = store.g, off = g && g.settings && !g.settings.on;
    return '<div class="bg-empty">' + (g ? (off ? t("bgs.e.off") : t("bgs.e.none")) : t("bgs.e.load")) + '<div style="margin-top:12px"><button class="btn go" data-gosetup="1" data-tip="' + esc(t("tip.bgs.gosetup")) + '">' + t("bgs.e.go") + "</button></div></div>";
  }
  function renderPane(p) {
    var M = store.M; p.rev = store.rev;
    var keep = p.el.querySelector(".bg-scroll"), sx = keep ? keep.scrollLeft : 0, sy = p.sc ? p.sc.scrollTop : 0;
    if (p.tab === "pin") {   // 0.9.81: the Faction map tab has only the bar (no view under it, no second empty message: the map says it), the map's own controls dock in as its second row
      p.el.innerHTML = M ? pin(M) : ""; applyHl(p.el);
      if (BG.fmDock) BG.fmDock(M ? p.el.querySelector(".bg-pin") : null);
      return;
    }
    if (!M) { p.el.innerHTML = empty(); return; }
    p.el.innerHTML = pin(M) + '<div class="bg-view">' + (V[p.tab] || V.defend)(M, ui) + "</div>"; applyHl(p.el);
    var k2 = p.el.querySelector(".bg-scroll"); if (k2) k2.scrollLeft = sx;
    if (ui.sel && drawer && drawer.classList.contains("on")) drawer.innerHTML = V.detail(M, ui.sel);
  }
  // a redraw that nobody asked for (the population answer, a new reading) must not take the Faction Name box away from somebody who types in it, and a box
  // that was ticked, or a list one chose from, keeps the keyboard when the pane is drawn again
  function keepFac(p) {
    var a = document.activeElement, fac = !!a && a.id === "rfac", at = !a || !p.el.contains(a) ? "" : fac || a.tagName === "SELECT" && a.id ? "#" + a.id : a.dataset.rep ? '[data-rep="' + a.dataset.rep + '"]' : "";
    if (!at) return renderPane(p);
    var from = fac ? a.selectionStart : 0, to = fac ? a.selectionEnd : 0; renderPane(p);
    var b = p.el.querySelector(at); if (b) { b.focus({ preventScroll: true }); if (fac) b.setSelectionRange(from, to); }
  }
  // the report and its letter counter follow the Faction Name while it is typed, without a redraw
  function facShow() {
    var pre = document.getElementById("reptxt"); if (!pre) return;
    var txt = V.reportText(store.M, ui), c = pre.nextElementSibling; pre.textContent = txt;
    if (c && c.classList.contains("bg-cnt")) { c.textContent = t("bgs.rep.cnt", { n: txt.length }); c.classList.toggle("bg-dn", txt.length > 2000); }
  }
  function renderAll() { panes.forEach(function (p) { if (!p.el.isConnected) return; if (GVC.onScreen(p.el)) keepFac(p); else p.rev = -1; }); }
  BG.render = renderAll;

  // the search box: a name (or the start of one) opens that system. Enter does it, and so does Tab (the focus then stays in the box: it must not jump into the Band fields)
  function findSys(q) {
    q = String(q || "").trim().toLowerCase();
    var ns = store.M ? store.M.sys.map(function (s) { return s.n; }) : [];
    return q ? (ns.filter(function (n) { return n.toLowerCase() === q; })[0] || ns.filter(function (n) { return n.toLowerCase().indexOf(q) === 0; })[0] || ns.filter(function (n) { return n.toLowerCase().indexOf(q) >= 0; })[0]) : undefined;
  }
  // 0.9.60: the searched system is lit wherever it is on the page (rows, bars, cells, cards), in every tab
  function applyHl(root) {
    var q = String(ui.sq || "").trim().toLowerCase(), first = null;
    root.querySelectorAll(".bg-hl").forEach(function (e) { e.classList.remove("bg-hl"); });
    if (q.length < 2) return null;
    root.querySelectorAll("[data-sys]").forEach(function (e) {
      if ((e.getAttribute("data-sys") || "").toLowerCase().indexOf(q) < 0) return;
      var tg = e.closest("tr,.bg-row,.bg-mt,.bg-trow") || e;
      tg.classList.add("bg-hl"); if (!first) first = tg;
    });
    return first;
  }
  function searchSys(x, p) {
    var q = x.value.trim(), hit = findSys(q);
    ui.sq = x.value;
    if (q && hit) { if (p && p.tab === "pin" && BG.fmFind) { BG.fmFind(hit); p.found = hit; } else openSys(hit); ui.sq = hit; x.value = hit; if (BG.fmHl) BG.fmHl(); }   // the map tab: zoom in on it there else if (q && BG.toast) BG.toast(t("bgs.search.none", { q: x.value }));
  }

  function wire(el, p) {
    el.addEventListener("focusout", function (e) { if (e.target.id === "rfac") facNow(); });
    el.addEventListener("keydown", function (e) {
      if (e.key === "Alt") facNow();
      var x = e.target; if (!x || x.id !== "bgq") return;
      if (e.key === "Enter") { e.preventDefault(); searchSys(x, p); }
      else if (e.key === "Tab" && !e.shiftKey) { var hit = findSys(x.value); if (hit && (p && p.tab === "pin" ? hit !== p.found : hit !== ui.sel)) { e.preventDefault(); searchSys(x, p); } }
    });
    el.addEventListener("click", function (e) {
      var x = e.target, b;
      if ((b = x.closest("[data-gosetup]"))) { var tb = document.querySelector('.tabs[data-scope="bgs"] .tab[data-tab="setup"]'); if (tb) tb.click(); return; }
      if (x.closest("[data-scango]")) {   // the same as Setup > Import from screenshots: Setup opens and its own button runs, the confirm table is shown there
        // saved: back to the tab he came from, with the new data in it
        var was = document.querySelector('.tabs[data-scope="bgs"] .tab.on'), st = document.querySelector('.tabs[data-scope="bgs"] .tab[data-tab="setup"]'), sg = document.querySelector("#bgs-setup .bg-scan .btn.go");
        if (st) st.click(); if (sg) { BG.afterScan = was && was !== st ? function () { if (st.classList.contains("on")) was.click(); } : null; sg.click(); var sc = sg.closest(".bg-scan"); if (sc && sc.scrollIntoView) sc.scrollIntoView({ block: "start" }); }
        return;
      }
      if ((b = x.closest("[data-seg] button"))) { ui[b.parentNode.dataset.seg] = b.dataset.v; persistUi(); renderAll(); return; }
      if ((b = x.closest("[data-mon]"))) {
        var ms = store.months || [], j = ms.indexOf(store.sel) + (+b.dataset.mon);
        if (j >= 0 && j < ms.length) { ui.month = ms[j]; load(true).then(renderAll); }
        return;
      }
      if (x.closest("[data-close]")) { closeSys(); return; }
      if ((b = x.closest("[data-save]"))) { var sv = b.closest(".bg-card").querySelector("svg"); if (sv) savePng(sv); return; }
      if ((b = x.closest("[data-csv]"))) { if (store.M) dl("bgs-" + b.dataset.csv + ".csv", new Blob([V.csv(store.M, b.dataset.csv)], { type: "text/csv;charset=utf-8" })); return; }
      if (x.closest("[data-copy]")) { var txt = V.reportText(store.M, ui), bt = x.closest("[data-copy]"); try { navigator.clipboard.writeText(txt).then(function () { bt.textContent = t("bgs.rep.copied"); }); } catch (er) {} return; }
      if ((b = x.closest("[data-sys]"))) { openSys(b.dataset.sys); return; }
    });
    el.addEventListener("change", function (e) {
      var x = e.target, id = x.id;
      if (id === "bgq") { searchSys(x, p); return; }
      if (id === "blo" || id === "bhi") {
        var bx = x.closest(".bg-pin") || document;   // 0.9.60: every tab has its own Band boxes with the same ids: read the ones you typed in, not the first on the page
        var lo = num(bx.querySelector("#blo").value), hi = num(bx.querySelector("#bhi").value);
        if (!isFinite(lo) || !isFinite(hi)) { BG.toast && BG.toast(t("bgs.err.num")); load(true).then(renderAll); return; }   // the boxes go back to the saved band, and you are told why
        invoke("bgs_settings_set", { key: "band", value: [lo, hi] }).then(function (r) { if (!(r && r.ok)) BG.toast && BG.toast(BG.errText(r && r.error)); return load(true); }).then(renderAll);
        return;
      }
      if (id === "bmin" || id === "btick") {
        var nv = num(x.value);
        if (!isFinite(nv)) { BG.toast && BG.toast(t("bgs.err.num")); renderAll(); return; }
        if (id === "bmin") { ui.minor = Math.max(0.1, Math.min(5, Math.round(nv * 10) / 10)); invoke("bgs_settings_set", { key: "minor", value: ui.minor }); }
        else { ui.tickPct = Math.max(2, Math.min(90, nv)); invoke("bgs_settings_set", { key: "tick_pct", value: ui.tickPct }); }
      } else if (id === "bbase") ui.base = x.value; else if (id === "bdays") ui.days = +x.value; else if (id === "bres") ui.res = x.value;
      else if (x.dataset.rep) ui.rep[x.dataset.rep] = x.checked; else return;
      persistUi();
      build(); store.rev++; renderAll();
    });
    el.addEventListener("input", function (e) {
      var x = e.target;
      if (x.id === "bgq") {   // typing in the search box lights the system at once (no redraw: the box keeps the focus)
        ui.sq = x.value; var f1st = null;
        panes.forEach(function (p) { if (!p.el.isConnected) return; var f = applyHl(p.el); if (f && GVC.onScreen(p.el) && !f1st) f1st = f; });
        if (f1st && f1st.scrollIntoView) f1st.scrollIntoView({ block: "center", inline: "nearest" });
        if (BG.fmHl) BG.fmHl();   // and on the Faction map, when it is on the screen
        return;
      }
      if (x.id === "tq") { ui.q = x.value; renderAll(); var i = document.getElementById("tq"); if (i) { i.focus(); i.setSelectionRange(i.value.length, i.value.length); } }
      else if (x.id === "rfac") { ui.faction = facText(x.value); facSoon(); facShow(); }
    });
  }
  document.addEventListener("keydown", function (e) { if (e.key === "Escape" && ui.sel) closeSys(); });

  function mount(parent, tab, h) {
    tipInit(); BG.toast = h.toast; BG.lang = h.lang(); BG.loadEn();
    var el = document.createElement("div"); el.className = "bg-wrap"; parent.appendChild(el);
    var p = { el: el, tab: tab, rev: -1, sc: null }; panes.push(p); wire(el, p);
    panes = panes.filter(function (q) { return q.el.isConnected; });
    el.innerHTML = tab === "pin" ? "" : '<div class="bg-empty">' + t("bgs.e.load") + "</div>";
    function tick() { var stale = Date.now() - store.last > 6000; (stale ? load() : Promise.resolve()).then(function () { if (p.rev !== store.rev) keepFac(p); }); }
    tick(); BG.poll(el, tick, 2000);
  }
  if (window.GVC) GVC.add("bgsview", function (parent, tab) { mount(parent, tab, GVC.h); });
})();
