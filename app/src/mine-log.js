"use strict";
// THE MINING PAGE, "From Your Journals" (feedback row 9): where you mined what, how much of it, and where you sold it. Closed at first. Only while it is open and the page shows,
// Rust is asked once a second (mine_past): it reads the Journals that have such lines through the Journal library, each once, at low priority.
(function () {
  if (!window.GVC || !window.GVMineSay) return;
  var S = window.GVMineSay, h = GVC.h, mk = h.mk, open = false, V = null, stamp = 0;
  function tr(k, v) { return h.tr(k, v); }
  /** k: { shows(), table() } */
  window.GVMineLog = function (root, k) {
    var c = mk("div", "card mn-log"), hd = mk("button", "mn-fold"), box = mk("div", "mn-lbox"), busy = false, timer = 0, all = false, last = null, sig = "";
    hd.type = "button"; hd.appendChild(mk("h2", null, tr("mine.log"))); hd.appendChild(mk("i", "mn-ar", "▾")); h.tip(hd, "tip.mine.log"); c.appendChild(hd); c.appendChild(box); root.appendChild(c);
    var st = mk("p", "note"); st.setAttribute("role", "status"); var list = mk("div", "mn-list"); box.appendChild(st); box.appendChild(list);
    hd.onclick = function () { open = !open; fold(); if (open) ask(); };
    function fold() { box.hidden = !open; hd.setAttribute("aria-expanded", String(open)); }
    function live() { return open && c.isConnected && k.shows(); }
    function ask() {
      clearTimeout(timer); if (!live() || busy) return; busy = true;
      h.invoke("mine_past", { stamp: V ? stamp : 0 }).then(function (r) {
        busy = false; last = r; if (r.v) { V = r.v; stamp = r.stamp; } draw();
        // (while something is read: every second. After that a look every 5: the game may be running)
        if (r.enabled) timer = setTimeout(ask, r.run || r.scanning ? 1000 : 5000);
      }).catch(function () { busy = false; st.textContent = tr("mine.log.no"); });
    }
    function name(code) { var T = k.table(); return T ? T.nameOf(code) : code; }
    function when(a, b) { var f = function (t) { return new Date(t).toLocaleDateString(String(h.lang()) === "pt-br" ? "pt-BR" : h.lang(), { day: "numeric", month: "short", year: "numeric" }); }; return f(a) === f(b) ? f(b) : f(a) + " - " + f(b); }
    function draw() {
      var r = last; if (!r) return;
      if (!r.enabled) {
        if (sig === "off") return; sig = "off"; V = null; list.textContent = ""; st.textContent = tr("mine.log.off");
        var b = mk("button", "btn", tr("mine.log.on")); b.type = "button"; h.tip(b, "tip.mine.log.on"); b.onclick = function () { b.disabled = true; h.invoke("jlib_start", {}).then(function () { sig = ""; ask(); }).catch(function () { b.disabled = false; }); }; list.appendChild(b); return;
      }
      var rows = V ? V.rows : [], own = r.read < r.of && (r.run || r.scanning), lib = !rows.length && !own && r.scanning && r.done < r.todo, going = own || lib;
      st.textContent = (going ? tr("mine.log.read", { n: S.num(lib ? r.done : r.read), of: S.num(lib ? r.todo : r.of) }) + " " : "") + (rows.length ? tr("mine.log.sum", { n: S.num(V.total) }) : going ? "" : tr("mine.log.none")) + (V && V.others ? " " + tr("mine.log.others") : "") + (r.days ? " " + tr("mine.log.days", { n: S.num(r.days) }) : "");
      var s = stamp + "|" + all + "|" + !!k.table(); if (s === sig) return; sig = s;
      list.textContent = "";
      // (every place whose position the Journals tell, saved with one press; those that are there already stay as they are)
      var known = []; rows.forEach(function (x) { if (!x.ring && x.at) x.spots.forEach(function (p) { known.push({ system: x.sys, body: x.at, mined: name(x.good), location_no: p[0], lat: p[1], lon: p[2], rigs: p[3] || undefined }); }); });
      if (known.length) { var sv = mk("button", "btn sm", tr("mine.log.save", { n: S.num(known.length) })); sv.type = "button"; h.tip(sv, "tip.mine.log.save"); sv.onclick = function () { sv.disabled = true; GVMineWp.addAll(known).then(function () { sv.disabled = false; }); }; list.appendChild(sv); }
      (all ? rows : rows.slice(0, 12)).forEach(function (x) {
        var d = mk("div", "mn-past"), t = mk("div", "mn-nm"), g = name(x.good); d.appendChild(t);
        t.appendChild(mk("b", null, tr("mine.log.row", { n: S.num(x.n), good: g, place: x.at || tr("mine.log.somewhere", { sys: x.sys }) })));
        t.appendChild(mk("small", null, [when(x.t0, x.t1)].concat(x.rigs ? [tr(x.rigs === 1 ? "mine.log.rig1" : "mine.log.rigs", { n: S.num(x.rigs) })] : []).concat(x.outings ? [tr(x.outings === 1 ? "mine.log.out1" : "mine.log.out", { n: S.num(x.outings) })] : [], x.core ? [tr("mine.log.core")] : []).join(" · ")));
        x.sold.forEach(function (y) { t.appendChild(mk("small", "mn-sold", tr("mine.log.sold", { n: S.num(y.n), st: y.st || tr("mine.log.station"), sys: y.sys, cr: S.num(y.cr), each: S.num(y.cr / y.n) }))); });
        if (x.left) t.appendChild(mk("small", "mn-dim", tr("mine.log.left", { n: S.num(x.left) })));
        if (!x.ring && x.at) {
          var sp = x.spots.length ? x.spots : [[0]];
          sp.forEach(function (p) { var b = mk("button", "btn sm ghost", p[0] ? tr("mine.log.wp", { n: p[0] }) : tr("mine.wp")); b.type = "button"; h.tip(b, p[0] ? "tip.mine.log.wp" : "tip.mine.wp"); b.onclick = function () { GVMineWp.add(p[0] ? { system: x.sys, body: x.at, mined: g, location_no: p[0], lat: p[1], lon: p[2], rigs: p[3] || undefined } : { system: x.sys, body: x.at, mined: g }, b); }; d.appendChild(b); });
        }
        list.appendChild(d);
      });
      if (V) V.loose.forEach(function (y) { list.appendChild(mk("p", "note", tr("mine.log.loose", { n: S.num(y.n), good: name(y.good), st: y.st || tr("mine.log.station"), sys: y.sys, cr: S.num(y.cr) }))); });
      if (V && V.places > rows.length) list.appendChild(mk("p", "note", tr("mine.log.cut", { n: S.num(rows.length), of: S.num(V.places) })));
      if (rows.length > 12) { var m = mk("button", "btn sm ghost", tr(all ? "mine.log.less" : "mine.log.all", { n: S.num(rows.length) })); m.type = "button"; h.tip(m, "tip.mine.log.all"); m.onclick = function () { all = !all; draw(); }; list.appendChild(m); }
    }
    fold();
    if (open) { sig = ""; ask(); }
    // left for two minutes: the opened Journals are let go (32 MB at most), unless the Logbook page shows, which does that by itself
    var idle = 0;
    function letGo() { idle = 0; var l = document.getElementById("v-logbook"); if (V && !k.shows() && !(l && l.classList.contains("on"))) h.invoke("jlib_idle", {}).catch(function () {}); }
    return { show: function () { clearTimeout(idle); idle = 0; if (open) ask(); }, left: function () { clearTimeout(timer); clearTimeout(idle); idle = open ? setTimeout(letGo, 120000) : 0; } };
  };
})();
