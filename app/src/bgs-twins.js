"use strict";
/* BGS Watch: two systems whose names differ by one character (c12-6 and c12-8).
   ask()  = the question over the confirm table: both pictures side by side, one click settles both rows. The values never move, only the two names (and what belongs to a name).
   hist() = the box over the Edit table: two such systems that swapped values exactly in the saved snapshots and came back (bgs_twins), put right by one click (bgs_twins_fix), with Undo.
   Names are shown as text, never as HTML. Nothing here runs by itself. */
(function () {
  var T = window.__TAURI__ || {}, invoke = T.core && T.core.invoke, BG = window.BG = window.BG || {};
  function pct(x10) { return x10 == null ? "-" : (x10 / 10).toFixed(1) + "%"; }
  // the word in which the two names differ, and what stands around it: ["Col 285 Sector AG-E …", "c12-6", "c12-8"]
  function parts(a, b) {
    var x = String(a).split(" "), y = String(b).split(" "), k = -1, i;
    if (x.length === y.length) for (i = 0; i < x.length; i++) if (x[i].toUpperCase() !== y[i].toUpperCase()) k = k < 0 ? i : -2;
    if (k < 0) return ["", a, b];
    return [x.map(function (w, j) { return j === k ? "…" : w; }).join(" "), x[k], y[k]];
  }
  function rowAt(rows, pos) { return rows.filter(function (r) { return r.pos === pos; })[0]; }

  function pairs(rows) {
    var out = [];
    rows.forEach(function (r) { (r.twins || []).forEach(function (p) { var o = rowAt(rows, p); if (o && r.pos < o.pos) out.push({ a: r, b: o, n: null, done: false }); }); });
    return out;
  }
  // A value of the row is in doubt too: the answer about the name must not confirm it. A jump to exactly the other system's last value is no doubt of its own:
  // that is the question that was just answered (the last snapshot held the two the wrong way round).
  function valueOpen(list, r, jump) {
    var came = list.some(function (p) { return (p.a === r && p.b.prev === r.x10) || (p.b === r && p.a.prev === r.x10); });
    return !r.vfix && (r.iunsure || r.x10 == null || r.state === "order" || (r.state === "jump" && !came && r.prev != null && Math.abs(r.x10 - r.prev) > jump));
  }
  function settle(list, r, jump) {
    if (list.some(function (p) { return (p.a === r || p.b === r) && !p.done; })) return;
    r.nameOk = true; r.nbad = false; if (!valueOpen(list, r, jump)) r.ok = true;
  }
  // change = the two names change rows. The names and what belongs to a name (its last value) change rows, the values stay.
  function choose(list, p, change, jump) {
    if (change) {
      ["name", "prev"].forEach(function (f) { var v = p.a[f]; p.a[f] = p.b[f]; p.b[f] = v; }); p.a.nfix = p.b.nfix = true;
      // three names alike: an answer given before about one of these rows was about another name, it is asked again
      list.forEach(function (q) { if (q !== p && q.done && [q.a, q.b].some(function (r) { return r === p.a || r === p.b; })) { q.done = false; [q.a, q.b].forEach(function (r) { r.nameOk = false; r.nbad = true; r.nfix = false; if (!r.vfix) r.ok = false; }); } });
    }
    p.done = true; [p.a, p.b].forEach(function (r) { r.ok = false; settle(list, r, jump); });
  }
  // A name typed by hand into a row of a question. The other row's name = the answer "they change places" (true). Any other name: these two are no pair any more,
  // the other row goes on as an ordinary unsure row.
  function typed(list, r, name, jump) {
    var same = function (x) { return String(x).trim().toUpperCase() === name.toUpperCase(); };
    var p = list.filter(function (q) { return (q.a === r && same(q.b.name)) || (q.b === r && same(q.a.name)); })[0];
    if (p) { choose(list, p, true, jump); return true; }
    for (var i = list.length - 1; i >= 0; i--) if (list[i].a === r || list[i].b === r) list.splice(i, 1);
    return false;
  }
  function ask(h, rows, list, jump, redraw) {
    if (!list.length) return null;
    var mk = h.mk, tr = h.tr, box = mk("div", "bg-twins");
    box.appendChild(mk("h4", null, tr("bgs.tw.h"))); box.appendChild(mk("p", "note", tr("bgs.tw.q")));
    list.forEach(function (p) {
      if (!p.n || [p.a.name, p.b.name].slice().sort().join("\n") !== p.n.slice().sort().join("\n")) p.n = [p.a.name, p.b.name];
      var w = parts(p.n[0], p.n[1]), one = mk("div", "bg-twin" + (p.done ? " done" : "")), pics = mk("div", "bg-twpics"), pick = mk("div", "bg-btns");
      // the question itself can hold the keyboard focus (goOn in bgs-confirm.js), its name is what it asks
      one.setAttribute("role", "group"); one.setAttribute("aria-label", tr("bgs.tw.h") + ": " + p.n[0] + ", " + p.n[1]);
      if (w[0]) one.appendChild(mk("b", null, w[0]));
      [p.a, p.b].forEach(function (r) {
        var f = mk("span", "bg-twpic");
        if (typeof r.tcrop === "string" && r.tcrop.indexOf("data:image/") === 0) { var im = document.createElement("img"); im.src = r.tcrop; im.alt = ""; h.tip(im, "tip.bgs.cf.crop"); f.appendChild(im); }
        else f.appendChild(mk("i", null, tr("bgs.tw.nopic", { r: r.page + "." + r.pos })));
        f.appendChild(mk("span", null, pct(r.x10))); pics.appendChild(f);
      });
      one.appendChild(pics);
      // what the last snapshot says, by name
      var prev = {}; prev[p.a.name] = p.a.prev; prev[p.b.name] = p.b.prev;
      if (prev[p.n[0]] != null && prev[p.n[1]] != null) one.appendChild(mk("p", "bg-fl", tr("bgs.tw.prev", { a: w[1] + " " + pct(prev[p.n[0]]), b: w[2] + " " + pct(prev[p.n[1]]) })));
      [0, 1].forEach(function (k) {
        var on = p.done && p.a.name === p.n[k];
        var b = h.tip(mk("button", "btn" + (on ? " go" : ""), (k ? w[2] : w[1]) + ": " + pct(p.a.x10) + ", " + (k ? w[1] : w[2]) + ": " + pct(p.b.x10)), "tip.bgs.tw.pick");
        b.type = "button"; b.setAttribute("aria-pressed", on ? "true" : "false");
        b.onclick = function (e) {
          choose(list, p, p.a.name !== p.n[k], jump); redraw(e.detail === 0);
        };
        pick.appendChild(b);
      });
      one.appendChild(pick); box.appendChild(one);
    });
    return box;
  }

  /* busy() = the Edit table holds unsaved typing: nothing is changed under it. changed() = load the table and every chart again.
     One finding = one stretch of the history with its own answer. Undo comes from the copies on disk (r.last), so it is still there after a restart. */
  function hist(h, busy, changed) {
    var mk = h.mk, tr = h.tr, el = mk("div"), found = [], last = null, msg = "", kind = "", wait = false, focus = false, asked = null;
    if (BG.noRepeat) BG.noRepeat(el);
    function when(iso) { var ms = Date.parse(iso); return BG.calc && !isNaN(ms) ? BG.calc.tm(ms) : iso; }
    function errOf(r) { var k = "bgs.tw.err." + (r && r.code), s = tr(k); return s !== k ? s : (BG.errText && BG.errText(r && r.error)) || tr("bgs.ed.fail"); }
    function leftText(l) { return tr("bgs.tw.left", { n: l.length, t: l.map(when).join(", ") }); }
    function call(cmd, arg, then) {
      if (wait) return;
      asked = arg.at || null;
      if (busy()) { msg = tr("bgs.tw.pending"); kind = "err"; draw(); return; }
      wait = true; focus = true; draw();
      invoke(cmd, arg).then(function (r) { wait = false; if (r && r.ok) { then(r); changed(); } else { msg = errOf(r); kind = "err"; } load(); })
        .catch(function () { wait = false; msg = tr("bgs.ed.fail"); kind = "err"; draw(); });
    }
    function one(f) {
      var w = parts(f.a, f.b), d = mk("div", "bg-twin"), ul = mk("ul", "bg-twruns"), pick = mk("div", "bg-btns");
      d.setAttribute("role", "group"); d.setAttribute("aria-label", tr("bgs.tw.hist.h") + ": " + f.a + ", " + f.b + ", " + when(f.from)); d.setAttribute("data-at", f.at);
      // two values 0.1 or 0.2 apart may really cross and come back
      d.appendChild(mk("p", "note", tr("bgs.tw.hist.d", { a: f.a, b: f.b }) + " " + tr(f.gap_x10 <= 2 ? "bgs.tw.hist.near" : "bgs.tw.hist.mix")));
      f.runs.forEach(function (r) { ul.appendChild(mk("li", null, tr(r.closed ? "bgs.tw.hist.run" : "bgs.tw.hist.open", { from: when(r.from), to: when(r.to), n: r.n }))); });
      d.appendChild(ul);
      if (f.left && f.left.length) d.appendChild(mk("p", "note", leftText(f.left)));
      // only the newest stretch can be compared with the game
      d.appendChild(mk("p", "note", tr(f.newest ? "bgs.tw.hist.now" : "bgs.tw.hist.then", { from: when(f.from), to: when(f.to) })));
      ["first", "second"].forEach(function (k) {
        var o = f[k], b = h.tip(mk("button", "btn"), "tip.bgs.tw.fix"); b.type = "button"; b.disabled = wait;
        b.appendChild(mk("b", null, w[1] + ": " + pct(o.a_x10) + ", " + w[2] + ": " + pct(o.b_x10))); b.appendChild(mk("small", null, " " + tr("bgs.tw.hist.n", { n: o.n })));
        b.onclick = function () { call("bgs_twins_fix", { at: f.at, a: f.a, b: f.b, to: f.to, n: o.n, first: k === "first" }, function (r) { msg = tr("bgs.tw.done", { n: r.snapshots }) + (r.left && r.left.length ? " " + leftText(r.left) : ""); kind = "ok"; }); };
        pick.appendChild(b);
      });
      d.appendChild(pick);
      return d;
    }
    function draw() {
      var had = focus || el.contains(document.activeElement);
      el.textContent = "";
      if (!found.length && !msg && !last) return;
      var box = mk("div", "bg-twins" + (found.length ? "" : " calm"));
      if (found.length) box.appendChild(mk("h4", null, tr("bgs.tw.hist.h")));
      found.forEach(function (f) { box.appendChild(one(f)); });
      if (msg) { var m = mk("p", "bg-msg " + kind, msg); m.setAttribute("role", kind === "err" ? "alert" : "status"); box.appendChild(m); }
      if (last) {
        var p = mk("div", "bg-btns"), w = parts(last.a, last.b);
        p.appendChild(mk("span", "bg-fl", tr("bgs.tw.last", { a: last.a, b: w[2], t: last.at ? when(last.at) : "" }).replace(/[,\s]+$/, "")));
        var u = h.tip(mk("button", "btn", tr("bgs.tw.undo")), "tip.bgs.tw.undo"); u.type = "button"; u.disabled = wait;
        u.onclick = function () {
          call("bgs_twins_undo", { a: last.a, b: last.b, stamp: last.stamp }, function (r) { msg = tr("bgs.tw.undone", { n: r.snapshots }) + (r.kept ? " " + tr("bgs.tw.kept", { n: r.kept }) : ""); kind = "ok"; });
        };
        p.appendChild(u); box.appendChild(p);
      }
      el.appendChild(box);
      /* The box is drawn again after a click. The keyboard focus stays in it, on the question itself (the one that could not be put right, else the next one) or on the
         message, NEVER on a button: the next Enter would repair or undo something nobody has read. */
      if (had && !wait) {
        focus = false;
        var all = [].slice.call(box.querySelectorAll(".bg-twin")), g = all.filter(function (x) { return x.getAttribute("data-at") === asked; })[0] || box.querySelector(".bg-msg.err") || all[0] || box.querySelector(".bg-msg") || box;
        g.tabIndex = -1; g.focus({ preventScroll: true });
        // (what has the keyboard is on the screen: the box above the table can be longer than the window, and the row of tabs lies over the top of the page)
        var at = g.getBoundingClientRect(), v = g.closest(".view"), bar = v && v.querySelector(".tabs"), w = v && v.getBoundingClientRect(), top = w && Math.max(w.top, bar ? bar.getBoundingClientRect().bottom : 0);
        if (v && (at.top < top || at.top > w.bottom - 60)) v.scrollBy({ top: at.top - top - 12 });
      }
    }
    function load() {
      if (!invoke) return;
      invoke("bgs_twins").then(function (r) { found = (r && r.ok && r.found) || []; last = (r && r.ok && r.last) || null; draw(); }).catch(function () { found = []; last = null; draw(); });
    }
    return { el: el, load: load };
  }
  BG.twins = { pairs: pairs, typed: typed, ask: ask, hist: hist, parts: parts };
})();
