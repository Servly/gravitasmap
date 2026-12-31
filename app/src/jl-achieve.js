"use strict";
// GRAVITAS Detailed Logbook, the block ACHIEVEMENTS (jl-figlog.js): ranks, engineers, Powerplay, ships, suits and weapons, the carrier, colonisation and the squadron.
// The game lists ranks and engineers at every start; a change that only stands between two such lists is shown once, at the start that shows it, and says so.
(function () {
  var D = window.JLD, U = D.U, T = D.T, F = D.figlog, f = F.f;
  var RANK = 1, ENGINEER = 2, JOIN = 3, LEAVE = 4, DEFECT = 5, POWER = 6, SHIP = 7, SOLD = 8, REDEEMED = 9, NEWSHIP = 10, SUIT = 11, SUITUP = 12, SUITSOLD = 13, GUN = 14, GUNUP = 15, GUNSOLD = 16, CBUY = 17, CEND = 18, CKEEP = 19, CNAME = 20, CLAIM = 21, UNCLAIM = 22, BEACON = 23, BUILT = 24, SQ = 25, SQSEEN = 26, NEWCMDR = 27, CLEARED = 28, GOAL = 29;
  // what the game calls its ranks (it writes only their number into the Journal). Names of the game: the same in every language, the number stands beside them
  var EL = ["Elite", "Elite I", "Elite II", "Elite III", "Elite IV", "Elite V"], NAMES = [
    ["Harmless", "Mostly Harmless", "Novice", "Competent", "Expert", "Master", "Dangerous", "Deadly"].concat(EL), ["Penniless", "Mostly Penniless", "Peddler", "Dealer", "Merchant", "Broker", "Entrepreneur", "Tycoon"].concat(EL),
    ["Aimless", "Mostly Aimless", "Scout", "Surveyor", "Trailblazer", "Pathfinder", "Ranger", "Pioneer"].concat(EL), ["Defenceless", "Mostly Defenceless", "Rookie", "Soldier", "Gunslinger", "Warrior", "Gladiator", "Deadeye"].concat(EL),
    ["Directionless", "Mostly Directionless", "Compiler", "Collector", "Cataloguer", "Taxonomist", "Ecologist", "Geneticist"].concat(EL), ["None", "Outsider", "Serf", "Master", "Squire", "Knight", "Lord", "Baron", "Viscount", "Count", "Earl", "Marquis", "Duke", "Prince", "King"],
    ["None", "Recruit", "Cadet", "Midshipman", "Petty Officer", "Chief Petty Officer", "Warrant Officer", "Ensign", "Lieutenant", "Lieutenant Commander", "Post Commander", "Post Captain", "Rear Admiral", "Vice Admiral", "Admiral"],
    ["Helpless", "Mostly Helpless", "Amateur", "Semi Professional", "Professional", "Champion", "Hero", "Legend"].concat(EL)];
  F.rank = function (i, n) { return (NAMES[i] && NAMES[i][n] || "?") + " (" + n + ")"; };
  function is(a, b, c) { return function (r) { return r.k >= a && r.k <= b || r.k === c; }; }

  function what(r) { return r.k === RANK ? T("jl.fl.a.1", { x: T("jl.fl.rk." + r.m) }) : r.k === SQ && r.d ? T("jl.fl.a.25." + r.d) : T("jl.fl.a." + r.k); }
  function which(r) { return r.k === RANK ? F.rank(r.m, r.n) : r.k === CNAME ? [r.a, r.b].filter(Boolean).join(", ") : r.k === CBUY ? [r.a, r.b ? F.code(r.b) : ""].filter(Boolean).join(", ") : r.k === CEND || r.k === CKEEP ? r.b ? F.code(r.b) : "" : r.k === BEACON || r.k === BUILT ? r.place || r.sys : F.ship(r.a); }
  function how(r) {
    if (r.k === ENGINEER) return [r.d ? T("jl.fl.a.e." + r.d) : "", r.n > 0 ? T("jl.fl.a.grade", { n: r.n }) : ""].filter(Boolean).join(", "); if (r.k === POWER || r.k === JOIN) return r.f & f.HAS_N ? T("jl.fl.a.prank", { n: r.n }) : ""; if (r.k === DEFECT) return T("jl.fl.f.from", { x: r.b });
    if ((r.k >= SUIT && r.k <= GUNSOLD) && r.m) return T("jl.fl.a.class", { n: r.m }); if (r.k === SHIP && r.b) return T("jl.fl.a.traded", { x: F.ship(r.b) }); if (r.k === CBUY) return r.c; if (r.k === SQ || r.k === SQSEEN) return [r.b, r.k === SQ && r.c ? T("jl.fl.f.from", { x: r.c }) : ""].filter(Boolean).join(", "); return "";
  }
  // (sold, refunded or won: he gets it. Bought or improved: it cost him)
  function money(r) { return !(r.f & f.HAS_N) || [POWER, JOIN, LEAVE].indexOf(r.k) >= 0 ? null : [SOLD, SUITSOLD, GUNSOLD, CEND, GOAL].indexOf(r.k) >= 0 ? r.n : 0 - r.n; }

  F.make({
    id: "achievements", block: "reached", box: "jlAchieve", en: "achievements,ranks,engineers,promotions", kinds: ["Promotion", "EngineerProgress", "PowerplayRank"],
    views: [["all", function () { return true; }], ["rank", is(RANK, RANK)], ["eng", is(ENGINEER, ENGINEER)], ["power", is(JOIN, POWER)], ["ship", is(SHIP, NEWSHIP)], ["foot", is(SUIT, GUNSOLD)], ["col", is(CBUY, BUILT)], ["sq", is(SQ, GOAL)]],
    what: what, more: function (r) { return [which(r), how(r)]; },
    colour: function (r) { return r.k === RANK ? "var(--warn)" : r.k === ENGINEER ? "var(--good)" : r.k <= POWER ? "var(--violet)" : r.k <= NEWSHIP ? "var(--cyan)" : r.k <= GUNSOLD ? "var(--accent)" : ""; },
    tip: function (r) {
      var a = [which(r), how(r)], n = money(r); if (r.f & f.SEEN) a.push(T("jl.fl.a.t.seen", { x: F.dt(r.t) })); if (n) a.push(T(n < 0 ? "jl.fl.a.t.cost" : "jl.fl.a.t.got", { n: F.cr(Math.abs(n)) })); if (r.k === SHIP && r.f & f.HAS_M) a.push(T("jl.fl.a.t.trade", { n: F.cr(r.m), x: F.ship(r.b) }));
      return a.concat([r.sys, r.place && r.place !== r.sys ? F.ship(r.place) : ""]);
    },
    cols: function () {
      return [F.when(), { id: "k", label: "jl.fl.col.what", tip: "tip.jl.fl.col.what", w: "minmax(0,1fr)", val: what, html: function (r) { return U.esc(what(r)); } },
        { id: "a", label: "jl.fl.a.col.which", tip: "tip.jl.fl.a.col.which", w: "minmax(0,1.1fr)", val: function (r) { return which(r) || null; }, html: function (r) { return F.bold(which(r)); } },
        { id: "d", min: 560, label: "jl.fl.col.more", tip: "tip.jl.fl.a.col.more", w: "minmax(0,1.1fr)", val: function (r) { return how(r) || null; }, html: function (r) { return U.esc(how(r)) + (r.f & f.SEEN ? (how(r) ? ", " : "") + "<i>" + U.esc(T("jl.fl.a.seen")) + "</i>" : ""); } },
        F.where(820), { id: "n", num: true, min: 700, cls: "fl-cr", label: "jl.fl.col.cr", tip: "tip.jl.fl.a.col.cr", w: "118px", val: money, html: function (r) { var n = money(r); return n === null ? "" : n > 0 ? "<b>" + U.n(n) + "</b>" : U.n(n); } }];
    },
    note: function () { return T("jl.fl.a.note"); },
    tiles: function (rows) {
      function last(k) { var x = null, n = 0; rows.forEach(function (r) { if (k(r)) { n++; if (!x || r.t > x.t || r.t === x.t && r.line > x.line) x = r; } }); return [x, n]; }
      var r = last(is(RANK, RANK)), e = last(is(ENGINEER, ENGINEER)), p = last(is(POWER, POWER)), s = last(is(SHIP, SHIP, REDEEMED)), g = last(function (x) { return x.k === SUITUP || x.k === GUNUP; }), c = 0;
      rows.forEach(function (x) { if (x.k === SHIP) c += x.n; });
      function l(x, t) { return x[0] ? t + ", " + F.dt(x[0].t) : ""; }
      return [[U.n(r[1]), T("jl.fl.a.t.rank"), l(r, r[0] && T("jl.fl.rk." + r[0].m) + " " + F.rank(r[0].m, r[0].n)), T("tip.jl.fl.a.t.rank")],
        [U.n(e[1]), T("jl.fl.a.t.eng"), l(e, e[0] && which(e[0]) + (how(e[0]) ? ": " + how(e[0]) : "")), T("tip.jl.fl.a.t.eng")],
        [p[0] ? U.n(p[0].n) : "-", T("jl.fl.a.t.power"), l(p, p[0] && p[0].a), T("tip.jl.fl.a.t.power")],
        [U.n(s[1]), T("jl.fl.a.t.ship"), l(s, s[0] && which(s[0])), T("tip.jl.fl.a.t.ship", { c: F.cr(c) })],
        [U.n(g[1]), T("jl.fl.a.t.foot"), l(g, g[0] && which(g[0])), T("tip.jl.fl.a.t.foot")]];
    }
  });
})();
