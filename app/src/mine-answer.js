"use strict";
// THE MINING PAGE, the answer in lines (0.9.91, feedback 23 to 26): MINE, SELL, PRICE, DEMAND, UPDATED and MERITS, a small Copy beside every system, the next best buyers and the
// compared goods as buttons. Only the price is bright. What cannot be said in lines (nothing found at all) stays a sentence of mine-say.js. Names come from outside: always as text.
(function () {
  if (!window.GVC || !window.GVMineSay) return;
  var C = window.GVMineCalc, S = window.GVMineSay, h = GVC.h, mk = h.mk;
  function tr(k, v) { return h.tr(k, v); }
  function keyed(b, k) { b.setAttribute("data-k", k); return b; }

  /** A small Copy for a system's name. body: a waypoint on that body becomes the guide too (mine-wp.js). */
  function copy(system, body, k) {
    var b = mk("button", "mn-copy", tr("mine.copy")); b.type = "button"; h.tip(b, "tip.mine.copy"); b.setAttribute("aria-label", tr("mine.copy.of", { system: system })); var was = 0;
    b.onclick = function (e) { e.stopPropagation(); GVMineWp.go(system, body || "").then(function () { b.textContent = tr("vis.btn.copied"); clearTimeout(was); was = setTimeout(function () { b.textContent = tr("mine.copy"); }, 1600); }); };
    return keyed(b, k || "copy" + system);
  }
  /** one line: its name, then its parts. A part is a text, or [class, text], or an element. Nothing in it: no line */
  function line(box, key, parts, under) {
    box.appendChild(mk("dt", null, tr("mine.k." + key))); var d = mk("dd", "mn-k" + key); box.appendChild(d);
    var first = mk("div", "mn-l1"); d.appendChild(first);
    parts.forEach(function (p) { if (!p) return; first.appendChild(p.nodeType ? p : typeof p === "string" ? mk("span", null, p) : mk(p[0] === "b" ? "b" : "span", p[0] === "b" ? null : p[0], p[1])); });
    (under || []).forEach(function (u) { if (u) d.appendChild(u.nodeType ? u : mk("small", null, u)); });
  }

  /** What stands in the place of a side that is not known (the same cases as in mine-say.js sentence) */
  function open(a, side) {
    var q = a.q; if (a.busy) return tr("mine.x.wait." + side);
    if (a.err === "down" && !(q.dir === "sell" && side === "sell")) return tr("mine.x.down");
    if (a.err === "newsys") return tr("mine.x.new");
    var p = window.GVMineAsk.part(a, side), all = p && p.skip && p.n >= p.of;
    if (q.dir === "sell" && side === "sell") return tr("mine.x.nobuy", { from: a.sys.name });
    if (p && !all) return tr("mine.x.part", { n: S.num(p.n), of: S.num(p.of) });
    return tr(all && side === "mine" ? "mine.x.skip" : "mine.x.none." + side);
  }
  /** Can this answer stand in lines? */
  function can(a) { var b = a.best; return !!(b && (b.place || b.sale)); }

  function lines(a, here) {
    var q = a.q, b = a.best, p = b.place, s = b.sale, box = mk("dl", "mn-lines"), good = (p && p.good) || a.good || q.good;
    line(box, "mine", [["b", good], p && ["b", p.key], p && (p.kind === "ring" ? (p.n ? ["mn-pt", "×" + S.num(p.n)] : null) : p.share ? ["mn-pt", tr("mine.x.likely", { p: p.share })] : null), p && copy(p.sys.name, p.kind === "body" ? p.key : "", "go")],
      [p ? (p.key.indexOf(p.sys.name) === 0 ? "" : p.sys.name) : open(a, "mine")]);
    if (!s) { line(box, "sell", [["mn-pt", open(a, "sell")]]); return box; }
    var same = p && p.sys.name === s.sys.name, far = s.ls != null && s.ls > C.FAR_LS, w = [];
    if (same) w.push(tr("mine.x.same")); else if (p) w.push(tr("mine.x.from", { ly: S.ly(C.dist(p.sys, s.sys)) }));
    w.push(s.ls == null ? tr("mine.ls.no") : tr("mine.x.star", { ls: S.ls(s.ls) })); if (s.st.surface) w.push(tr("mine.x.ground"));
    line(box, "sell", [["b", s.st.name], ["mn-pt", s.pad ? tr("mine.pad." + s.pad) : tr("mine.pad.no")], ["b", s.sys.name], copy(s.sys.name, "", "gosell")], [w.join(", "), far && mk("small", "warn", tr("mine.x.far")), s.st.fc && mk("small", "warn", tr("mine.note.fc"))]);
    // the price, the usual one beside it, and what the cargo on board makes of it
    var us = C.usual(window.GVMineAsk.table(), good), hi = C.high(window.GVMineAsk.table(), good, s.price), t = a.tons ? a.tons(good) : 0, r = t ? C.real(s, t) : null;
    line(box, "price", [["mn-price", tr("mine.cr", { n: S.num(s.price) })], us && !hi ? ["mn-pt", tr("mine.x.usual", { n: S.num(us) })] : null],
      [t ? (r ? tr("mine.x.load", { t: S.num(t), n: S.num(C.about(r)) }) : mk("small", "warn", tr("mine.x.small", { t: S.num(t) }))) : "",
      hi ? mk("small", "warn", tr("mine.note.high", { n: S.num(us), x: hi.toLocaleString(h.lang(), { maximumFractionDigits: 1 }) })) : null]);
    line(box, "demand", [tr("mine.t", { n: S.num(s.demand) })]);
    line(box, "updated", [S.day(s.time)], [s.old && mk("small", "warn", tr("mine.note.old"))]);
    if (q.reason !== "credits" && p) {
      // what a sale of one tonne gave here counts more than any formula (feedback 26)
      var sold = here && here.sale, mine = sold && s.st.id != null && String(sold.id) === String(s.st.id) && codeIs(sold.code, good) && sold.price === s.price && sold.merits != null && sold.n > 0;
      line(box, "merits", [mine ? tr("mine.x.gave", { n: S.num(Math.round(sold.merits / sold.n)) }) : q.reason === "acquire" ? tr("mine.x.acquire", { n: S.num(C.merits(s.price)) }) : ["mn-pt", tr("mine.x.try")]], [q.reason === "acquire" && !mine ? tr("mine.note.untested") : ""]);
    }
    return box;
  }
  function codeIs(code, good) { return String(window.GVMineAsk.table().codeOf(good)).toLowerCase() === code; }

  /** The next best buyers, one line each */
  function next(a) {
    var b = a.best || {}; if (!b.sale) return null;
    var l = (a.sales || []).filter(function (x) { return x.st !== b.sale.st && !x.old; }).slice(0, 3); if (!l.length) return null;
    var w = mk("div", "mn-next"); w.appendChild(mk("h3", null, tr("mine.next"))); var ul = mk("ul"); w.appendChild(ul);
    l.forEach(function (x, i) { var li = mk("li"); li.appendChild(mk("span", "mn-price2", tr("mine.cr", { n: S.num(x.price) }))); li.appendChild(mk("span", "mn-who", x.st.name)); li.appendChild(mk("span", "mn-pt", x.sys.name + ", " + tr("mine.t", { n: S.num(x.demand) }) + (a.best.place ? ", " + S.ly(C.dist(a.best.place.sys, x.sys)) : ""))); li.appendChild(copy(x.sys.name, "", "next" + i)); ul.appendChild(li); });
    return w;
  }

  /** The goods that were compared, as buttons: one press shows the answer for that one, nothing is asked. The first of them is the best here. */
  function goods(a, press) {
    if (!a.alts || a.alts.length < 2 || a.busy) return null;
    var w = mk("div", "mn-alts"); w.setAttribute("role", "group"); w.setAttribute("aria-label", tr("mine.alts")); w.appendChild(mk("span", "mn-pt", tr("mine.alts")));
    a.alts.forEach(function (x, i) {
      var b = mk("button", "mn-alt"); b.type = "button"; b.setAttribute("aria-pressed", String(x.good === a.good)); h.tip(b, i ? "tip.mine.alt" : "tip.mine.alt.best");
      if (!i) b.appendChild(mk("small", null, tr("mine.best"))); b.appendChild(mk("span", null, x.good)); b.appendChild(mk("small", null, x.price ? tr("mine.cr", { n: S.num(x.price) }) : tr("mine.alt.no")));
      b.onclick = function () { press(x.good); }; w.appendChild(keyed(b, "alt" + x.good));
    });
    return w;
  }

  /** The sale of a moment ago, while the ship stands at that station: what a tonne gave and what the rest will give. null: nothing to say. */
  function sold(T, here, now) {
    var s = here && here.sale; if (!s || !here.power || !here.dock || String(here.dock.id) !== String(s.id)) return null;
    var name = C.nameOf(T, s.code); if (!name) return null;
    var rest = (here.hold || {})[s.code] || 0, w = mk("div", "card mn-sold"), say = function (k, v, cls) { w.appendChild(mk("p", cls || null, tr(k, v))); };
    w.setAttribute("aria-live", "polite"); w.appendChild(mk("h3", null, tr("mine.sold", { good: name, st: here.dock.name })));
    if (s.merits != null) {
      say(s.n === 1 ? "mine.sold.one" : "mine.sold.n", { t: S.num(s.n), n: S.num(s.merits) }, "mn-big");
      if (rest) say("mine.sold.rest", { t: S.num(rest), n: S.num(C.about(s.merits / s.n * rest)) }, "mn-big");
    } else if (now - s.ms < WAIT) { say("mine.sold.wait"); w.wait = WAIT - (now - s.ms); }
    else say(rest ? "mine.sold.none.rest" : "mine.sold.none", { t: S.num(rest) }, "warn mn-big");
    return w;
  }
  var WAIT = 15000;       // (the merits stand in the Journal 1 to 9 seconds after the sale)
  window.GVMineAnswer = { can: can, lines: lines, next: next, goods: goods, sold: sold, copy: copy };
})();
