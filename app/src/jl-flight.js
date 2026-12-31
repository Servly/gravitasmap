"use strict";
// GRAVITAS Detailed Logbook, the block FLIGHT (jl-figlog.js): jumps, dockings, landings, drops, taxis and carrier jumps. A distance or fuel stands only where the game
// gives it, or where it can be worked out from the two systems (a carrier jump, marked with the sign ≈). The ship is the one he flew at that moment, or nothing when no line says it.
(function () {
  var D = window.JLD, U = D.U, T = D.T, F = D.figlog, f = F.f;
  var JUMP = 1, CARRIER = 2, DOCKED = 3, UNDOCKED = 4, LANDED = 5, LIFTED = 6, REFUSED = 7, CANCELLED = 8, TIMEOUT = 9, DROP = 10, TAXI = 11, DROPSHIP = 12, DEPLOY = 13, NOTAXI = 14, NODROP = 15;
  function is() { var a = [].slice.call(arguments); return function (r) { return a.indexOf(r.k) >= 0; }; }
  function what(r) { return T("jl.fl.f." + r.k + ((r.k === LANDED || r.k === LIFTED) && !(r.f & f.PILOT) ? ".self" : "")); }
  function ly(r) { return (r.k === JUMP || r.k === CARRIER) && r.f & f.HAS_N ? r.n / 1000 : null; }
  function dist(r) { var n = ly(r); return n === null ? "" : r.f & f.CALC ? n ? "≈ " + F.dec(n, 1) : T("jl.fl.f.same") : F.dec(n, 1); }
  function fuel(r) { return r.k === JUMP && r.f & f.HAS_M ? r.m / 1000 : null; }
  // what else there is to say of it, in the column beside the system
  function detail(r) {
    if (r.k === JUMP || r.k === CARRIER) return r.a && r.a !== r.sys ? T("jl.fl.f.from", { x: r.a }) : r.k === CARRIER ? r.place : "";
    if (r.k === DROP) return [r.a, r.m > 1 ? T("jl.fl.f.threat", { n: r.m - 1 }) : ""].filter(Boolean).join(", ") || F.body(r.place, r.sys); if (r.k === REFUSED) return [r.place, r.d ? F.code(r.d) : ""].filter(Boolean).join(": ");
    if (r.k === LANDED || r.k === LIFTED) return [F.body(r.place, r.sys), r.a].filter(Boolean).join(", "); if (r.k === TAXI || r.k === DROPSHIP) return r.f & f.RETREAT ? T("jl.fl.f.retreat") : r.a || r.c ? T("jl.fl.f.to", { x: [r.a, r.c].filter(Boolean).join(", ") }) : "";
    return r.place && r.place !== r.sys ? F.body(r.place, r.sys) : "";
  }
  function deg(n) { return F.dec(n / 1e6, 4) + "°"; }

  F.make({
    id: "flight", block: "flight", box: "jlFlight", en: "flights,jumps", kinds: ["FSDJump", "CarrierJump", "Docked", "Undocked", "Touchdown", "Liftoff", "BookTaxi", "BookDropship"],
    views: [["all", function () { return true; }], ["jump", is(JUMP)], ["dock", is(DOCKED, UNDOCKED, REFUSED, CANCELLED, TIMEOUT)], ["land", is(LANDED, LIFTED)], ["drop", is(DROP)], ["carrier", is(CARRIER)], ["taxi", function (r) { return r.k >= TAXI && r.k <= NODROP || !!(r.f & f.TAXI); }]],
    what: what, more: function (r) { return [detail(r)]; },
    colour: function (r) { return r.k === JUMP ? "var(--cyan)" : r.k === CARRIER ? "var(--violet)" : r.k === REFUSED || r.k === TIMEOUT ? "var(--warn)" : r.k === DOCKED || r.k === LANDED ? "var(--good)" : ""; },
    tip: function (r) {
      var a = [r.sys, detail(r)], b = r.f >> 20, n = ly(r); if (r.place && r.place !== r.sys && detail(r).indexOf(F.body(r.place, r.sys)) < 0) a.push(r.place);
      if (n !== null) a.push(r.f & f.CALC ? n ? T("jl.fl.f.t.calc", { n: F.dec(n, 1) }) : T("jl.fl.f.t.same") : T("logbook.u.ly", { n: F.dec(n, 2) })); if (fuel(r) !== null) a.push(T("jl.fl.f.t.fuel", { n: F.dec(fuel(r), 2) })); if (b) a.push(T(b > 0 && b < 5 ? "jl.fl.f.t.boost" + b : "jl.fl.f.t.boost"));
      if (r.b && r.k !== JUMP) a.push(T("jl.fl.f.t.type", { x: F.code(r.b) })); if (r.f & f.POS) a.push(T("jl.fl.f.t.pos", { a: deg(r.n), o: deg(r.m) })); if (r.k >= TAXI && r.f & f.HAS_N) a.push(T("jl.fl.f.t.cost", { n: F.cr(r.n) })); if (r.k === CARRIER && r.f & f.ON_FOOT) a.push(T("jl.fl.in.foot"));
      return a.concat(r.k >= TAXI ? [] : F.ownTip(r));
    },
    cols: function () {
      return [F.when(), { id: "k", label: "jl.fl.col.what", tip: "tip.jl.fl.col.what", w: function (w) { return w < 620 ? "minmax(0,.8fr)" : "minmax(0,.9fr)"; }, val: what, html: function (r) { return U.esc(what(r)); } },
        { id: "sys", label: "jm.col.sys", tip: "tip.jl.fl.col.where", w: "minmax(0,1fr)", val: function (r) { return r.sys || null; }, html: function (r) { return F.bold(r.sys); } },
        { id: "d", min: 600, label: "jl.fl.col.more", tip: "tip.jl.fl.f.col.more", w: "minmax(0,1.3fr)", val: function (r) { return detail(r) || null; }, html: function (r) { return U.esc(detail(r)); } },
        { id: "n", num: true, min: 480, label: "jl.fl.f.col.ly", tip: "tip.jl.fl.f.col.ly", w: "92px", val: ly, html: function (r) { return U.esc(dist(r)); } },
        { id: "m", num: true, min: 1000, label: "jl.fl.f.col.fuel", tip: "tip.jl.fl.f.col.fuel", w: "78px", val: fuel, html: function (r) { return fuel(r) === null ? "" : F.dec(fuel(r), 2); } }, F.ships(820)];
    },
    note: function (v) { return T(v === "carrier" ? "jl.fl.f.note.carrier" : "jl.fl.f.note"); },
    tiles: function (rows) {
      var j = 0, s = 0, tx = 0, far = null, dk = 0, un = 0, ld = 0, self = 0, cj = 0, cs = 0, fu = 0;
      rows.forEach(function (r) {
        // (a ride in a taxi or in the ship of another commander is no flight of his own)
        if (r.k === JUMP) { if (r.f & (f.TAXI | f.CREW)) tx++; else { j++; s += r.f & f.HAS_N ? r.n : 0; fu += r.f & f.HAS_M ? r.m : 0; if (r.f & f.HAS_N && (!far || r.n > far.n)) far = r; } }
        if (r.k === DOCKED) { dk++; } if (r.k === REFUSED) un++; if (r.k === LANDED) { if (r.f & f.PILOT) ld++; else self++; } if (r.k === CARRIER) { cj++; cs += r.f & f.HAS_N ? r.n : 0; }
      });
      return [[U.n(j), T("jl.fl.f.t.jumps"), tx ? T("jl.fl.f.t.jumps.s", { n: U.n(tx) }) : T("jl.fl.f.t.jumps.f", { n: F.dec(fu / 1000, 0) }), T("tip.jl.fl.f.t.jumps", { n: F.dec(fu / 1000, 1) })],
        [F.dec(s / 1000, 0), T("jl.fl.f.t.ly"), far ? T("jl.fl.f.t.ly.s", { n: F.dec(far.n / 1000, 1) }) : "", T("tip.jl.fl.f.t.ly", { x: far ? far.sys + ", " + F.dt(far.t) : "-" })],
        [U.n(dk), T("jl.fl.f.t.dock"), T("jl.fl.f.t.dock.s", { n: U.n(un) }), T("tip.jl.fl.f.t.dock")],
        [U.n(ld), T("jl.fl.f.t.land"), T("jl.fl.f.t.land.s", { n: U.n(self) }), T("tip.jl.fl.f.t.land")],
        [U.n(cj), T("jl.fl.f.t.carrier"), T("jl.fl.f.t.carrier.s", { n: F.dec(cs / 1000, 0) }), T("tip.jl.fl.f.t.carrier")]];
    }
  });
})();
