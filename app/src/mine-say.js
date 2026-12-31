"use strict";
// THE MINING PAGE, its words: the answer in one sentence, what is not sure about it, and one line for each place and each buyer. Names come from outside: always as text.
(function () {
  if (!window.GVC || !window.GVMineCalc) return;
  var C = window.GVMineCalc, h = GVC.h, mk = h.mk;
  function tr(k, v) { return h.tr(k, v); }
  function loc() { var l = String(h.lang() || "en"); return l === "pt-br" ? "pt-BR" : l; }
  function num(n, d) { if (n == null || isNaN(n)) return "?"; try { return Number(n).toLocaleString(loc(), { maximumFractionDigits: d || 0 }); } catch (e) { return String(Math.round(n)); } }
  function ly(n) { return n == null ? tr("mine.ly.no") : tr("mine.ly", { n: num(n, n < 100 ? 1 : 0) }); }
  function ls(n) { return n == null ? tr("mine.ls.no") : tr("mine.ls", { n: num(n) }); }
  /** "today", "3 days ago" in the page's language */
  function day(t) {
    if (!t) return tr("mine.day.no");
    var d = Math.round((new Date().setHours(12, 0, 0, 0) - new Date(t).setHours(12, 0, 0, 0)) / 864e5), F;
    d = Math.max(0, d);
    try { F = new Intl.RelativeTimeFormat(loc(), { numeric: "auto" }); } catch (e) { return new Date(t).toLocaleDateString(); }
    return d < 60 ? F.format(-d, "day") : d < 700 ? F.format(-Math.round(d / 30.4), "month") : F.format(-Math.round(d / 365), "year");
  }
  function ago(s) { var m = Math.max(0, Math.round((Date.now() / 1000 - s) / 60)); try { var F = new Intl.RelativeTimeFormat(loc(), { numeric: "auto" }); return m < 1 ? tr("mine.now") : m < 90 ? F.format(-m, "minute") : m < 2880 ? F.format(-Math.round(m / 60), "hour") : F.format(-Math.round(m / 1440), "day"); } catch (e) { return m + " min"; } }

  /** A sentence with the values in bold. The template is ours, the values are text. */
  function rich(key, v, cls) {
    var p = mk("p", cls || "mn-say"), s = tr(key), re = /\{(\w+)\}/g, at = 0, m;
    while ((m = re.exec(s))) { if (m.index > at) p.appendChild(document.createTextNode(s.slice(at, m.index))); p.appendChild(mk("b", null, v[m[1]] == null ? "" : String(v[m[1]]))); at = m.index + m[0].length; }
    if (at < s.length) p.appendChild(document.createTextNode(s.slice(at)));
    return p;
  }

  function state(s) { return s ? tr("mine.st." + s) : tr("mine.st.no"); }
  function whose(sys) { return state(sys.state) + (sys.power ? ", " + sys.power : ""); }

  /** The answer: one sentence. */
  function sentence(A) {
    var q = A.q, b = A.best || {}, p = b.place, s = b.sale;
    var v = { good: A.good, place: p && p.key, psys: p && p.sys.name, station: s && s.st.name, system: s && s.sys.name, price: s && num(s.price), demand: s && num(s.demand), seen: s && day(s.time), from: A.sys && A.sys.name };
    var kind = p ? (p.kind === "ring" ? "ring" : "body") : "";
    var P = window.GVMineAsk, un;
    if (p && s) {
      var d = C.dist(p.sys, s.sys); v.ly = ly(d);
      return where(rich("mine.say." + kind + (p.sys.name === s.sys.name ? ".same" : ".sell"), v), s);
    }
    if (A.busy) return p ? rich("mine.say." + kind + ".wait", v) : s ? where(rich("mine.say.sell.wait", v), s) : mk("p", "mn-say", tr("mine.busy"));
    if (A.err === "down" && (p || s) && !(q.dir === "sell" && !s)) return p ? rich("mine.say." + kind + ".down", v) : where(rich("mine.say.sell.down", v), s);
    if (A.err === "newsys" && p) return rich("mine.say." + kind + ".new", v);
    // ("not known within this distance" only when Spansh had no more than what was looked at)
    un = P.part(A, p ? "sell" : "mine"); if (un) { v.n = num(un.n); v.of = num(un.of); if (un.skip && un.n >= un.of) un = null, v.skip = 1; }
    if (q.dir === "sell" && !s) return rich("mine.say.nobuy", v);        // (only this system was asked about: nothing is said of others)
    if (p) return rich("mine.say." + kind + (un ? ".part" : ".only"), v);
    if (s) return where(rich(un ? "mine.say.sell.part" : v.skip ? "mine.say.sell.skip" : "mine.say.sell.only", v), s);
    return rich(un ? "mine.say.none.part" : v.skip ? "mine.say.none.skip" : "mine.say.none", v);
  }
  /** ... and how far the station is from its star, on the ground or not, its largest pad */
  function where(el, s) { el.appendChild(document.createTextNode(" " + tr(s.st.surface ? "mine.at.surface" : "mine.at", { ls: ls(s.ls), pad: s.pad ? tr("mine.pad." + s.pad) : tr("mine.pad.no") }))); return el; }
  /** How much of what there is was looked at, for the head of a list. "" when it was all */
  function seen(A, side) { var l = window.GVMineAsk.part(A, side); return !l ? "" : (l.of > l.n ? tr("mine.seen", { n: num(l.n), of: num(l.of) }) + " " : "") + (l.skip ? tr("mine.seen.skip") : ""); }
  /** What is not sure about a place, in one line. */
  function sure(T, p) {
    var a = [];
    if (p.kind === "body") {
      a.push(p.share ? tr("mine.sure.share", { p: p.share, good: p.good, kind: tr("mine.kind." + p.group) }) : tr(p.weak ? "mine.sure.weak" : "mine.sure.seen", { good: p.good, kind: tr("mine.kind." + p.group) }));
      a.push(p.n != null ? tr(p.n === 1 ? "mine.sure.n1" : "mine.sure.n", { n: num(p.n) }) : tr("mine.sure.nno"));
      if (p.unk) a.push(tr("mine.sure.unk"));
    } else {
      a.push(p.n && p.live ? tr("mine.sure.live", { n: num(p.n), good: p.good }) : p.n ? tr(p.n === 1 ? "mine.sure.spot1" : "mine.sure.spot", { n: num(p.n), good: p.good, day: day(p.t) }) : tr("mine.sure.type", { good: p.good, type: tr("mine.ring." + p.type) }));
      a.push(p.reserve ? tr("mine.sure.res", { r: tr("mine.res." + p.reserve) }) : tr("mine.sure.resno"));
      if (p.n && !p.live) a.push(tr("mine.sure.where"));
    }
    return a.join(" ");
  }

  function cell(cls, text, tipKey) { var c = mk("span", cls, text); if (tipKey) h.tip(c, tipKey); return c; }
  /** One place as a row of the list. own: all of them are in the system that was asked about, so no light years */
  function placeRow(p, from, on, own) {
    var b = mk("button", "mn-row" + (on ? " on" : "") + (own ? " own" : "")); b.type = "button"; h.tip(b, "tip.mine.row"); b.setAttribute("aria-pressed", on ? "true" : "false");
    var t = mk("span", "mn-nm"); t.appendChild(mk("b", null, p.key)); var sub = [];
    if (p.kind === "ring") {
      sub.push(tr("mine.ring." + p.type) || p.type); if (p.reserve) sub.push(tr("mine.res." + p.reserve)); sub.push(p.n ? (p.live ? tr("mine.live") : day(p.t)) : tr("mine.r.type"));
    } else { sub.push(tr("mine.kind1." + p.group)); sub.push(p.n != null ? tr(p.n === 1 ? "mine.r.loc1" : "mine.r.loc", { n: num(p.n) }) : tr("mine.r.locno")); if (p.body.gravity != null) sub.push(num(p.body.gravity, 2) + " g"); }
    t.appendChild(mk("small", null, sub.join(" · "))); b.appendChild(t);
    b.appendChild(cell("mn-v", p.kind === "ring" ? (p.n ? "×" + num(p.n) : "?") : p.share ? p.share + "%" : tr("mine.r.found"), p.kind === "ring" ? (p.n ? "tip.mine.spots" : "tip.mine.spotsno") : p.share ? "tip.mine.share" : "tip.mine.found"));
    if (!own) b.appendChild(cell("mn-d", ly(C.dist(from, p.sys)), "tip.mine.ly")); b.appendChild(cell("mn-d", ls(p.ls), "tip.mine.ls"));
    return b;
  }
  function saleRow(s, from, acquire, on) {
    var b = mk("button", "mn-row" + (on ? " on" : "") + (s.old ? " old" : "")); b.type = "button"; h.tip(b, "tip.mine.row"); b.setAttribute("aria-pressed", on ? "true" : "false");
    var t = mk("span", "mn-nm"); t.appendChild(mk("b", null, s.st.name));
    var sub = [s.sys.name, s.pad ? tr("mine.pad." + s.pad) : tr("mine.pad.no"), (s.old ? tr("mine.oldrep") + " " : "") + day(s.time)]; if (s.st.fc) sub.splice(1, 0, tr("mine.fc")); if (acquire) sub.push(tr("mine.merits", { n: num(C.merits(s.price)) }));
    t.appendChild(mk("small", null, sub.join(" · "))); b.appendChild(t);
    b.appendChild(cell("mn-v", tr("mine.cr", { n: num(s.price) }), "tip.mine.price")); b.appendChild(cell("mn-d", tr("mine.t", { n: num(s.demand) }), "tip.mine.demand"));
    b.appendChild(cell("mn-d", ly(C.dist(from, s.sys)), "tip.mine.ly")); b.appendChild(cell("mn-d mn-ls", ls(s.ls), "tip.mine.ls"));
    return b;
  }
  /** Every ring of one system: its type, reserves, hotspots with their day. A ring nobody probed says so. */
  function rings(T, sys) {
    var box = mk("div", "mn-rings"), n = 0;
    (sys.bodies || []).forEach(function (b) {
      (b.rings || []).forEach(function (r) {
        n++; var g = T.ringGoods(r), may = T.RINGS[g.type], d = mk("div", "mn-ring"), res = b.reserveLevel || "";
        d.appendChild(mk("b", null, r.name));
        d.appendChild(mk("small", null, [g.type ? tr("mine.ring." + g.type) : tr("mine.ring.no"), (res ? tr("mine.sure.res", { r: tr("mine.res." + res) }) : tr("mine.sure.resno")).replace(/\.$/, ""), ls(b.distanceToArrival)].join(" · ")));
        if (g.spots) {
          var l = mk("div", "mn-chips"); g.spots.forEach(function (s) { l.appendChild(mk("span", "mn-chip", s.name + " ×" + num(s.count))); }); d.appendChild(l);
          d.appendChild(mk("small", null, r.live ? tr("mine.live") : tr("mine.ring.day", { day: day(C.ms(r.signals.updateTime)) })));
        } else {
          d.appendChild(mk("small", "mn-dim", tr(r.live && r.signals ? "mine.ring.empty" : "mine.ring.unknown")));
          // (all goods of this type of ring, the plain metals too: the lists above offer them)
          if (may) d.appendChild(mk("small", null, tr("mine.ring.may", { laser: may[0].concat(may[1]).join(", "), core: may[2].concat(may[3]).join(", ") })));
        }
        box.appendChild(d);
      });
    });
    if (!n) box.appendChild(mk("p", "note", tr("mine.ring.none")));
    return box;
  }
  window.GVMineSay = { num: num, ly: ly, ls: ls, day: day, ago: ago, rich: rich, state: state, whose: whose, sentence: sentence, seen: seen, sure: sure, placeRow: placeRow, saleRow: saleRow, rings: rings };
})();
