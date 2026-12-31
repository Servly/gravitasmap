"use strict";
// GRAVITAS Detailed Logbook, the block COMBAT (jl-figlog.js): every fight as one row. A kill of a commander and its pay, a loss and its rebuy, an attack and the crime it
// was stand in one row each. A bounty or a bond is a claim until it is handed in: what was paid out has rows of its own and is never added to the claims.
(function () {
  var D = window.JLD, U = D.U, T = D.T, F = D.figlog, f = F.f;
  // kinds of rows (fig_log_row.rs)
  var BOUNTY = 1, BOND = 2, CAPITAL = 3, PVP = 4, DIED = 5, SELF = 6, HELD = 7, ESCAPED = 8, HOLDS = 9, SRV = 10, FIGHTER = 11, REBUY = 12, VICTIM = 13, CRIME = 14, PAIDB = 15, PAIDC = 16;
  function is() { var a = [].slice.call(arguments); return function (r) { return a.indexOf(r.k) >= 0; }; }
  function claim(r) { return r.k === BOUNTY || r.k === BOND || r.k === CAPITAL || r.k === PVP && !!(r.f & f.PAY); }

  function what(r) {
    if (r.k === DIED) return r.f & f.SELF && r.mode === 1 && r.veh ? T("jl.fl.c.5.self.veh", { x: F.ship(r.veh) }) : T("jl.fl.c.5" + (r.f & f.SELF ? ".self" : r.mode === 2 ? ".foot" : r.mode === 1 && r.veh ? ".veh" : ""));
    if (r.k === HELD) return T(r.f & f.SUBMITTED ? "jl.fl.c.7.sub" : "jl.fl.c.7"); if (r.k === HOLDS) return T(r.f & f.SUCCESS ? "jl.fl.c.9" : "jl.fl.c.9.no");
    if (r.k === VICTIM || r.k === CRIME) return T("jl.fl.c." + r.k) + (r.d ? ": " + F.code(r.d) : ""); return T("jl.fl.c." + r.k);
  }
  // CMDR stands before players alone: in a wing (both sorts can fly together) each of them has a mark
  function names(r) { return !r.a ? "" : r.a.indexOf("\u0002") >= 0 ? r.a.split(", ").map(function (n) { return n[0] === "\u0002" ? "CMDR " + n.slice(1) : n; }).join(", ") : r.f & f.PLAYER ? "CMDR " + r.a : F.ship(r.a); }
  // whom it was against. A loss the game names nobody for says so
  function foe(r) { return names(r) || (r.k === DIED && !(r.f & f.SELF) ? T("jl.fl.c.nobody") : r.k === BOND || r.k === CAPITAL || r.k === PAIDB || r.k === PAIDC || r.k === CRIME ? r.c : ""); }
  function craft(r) { return r.k === BOUNTY || r.k === PVP || r.k === DIED || r.k === SRV || r.k === FIGHTER ? F.ship(r.b) : ""; }
  // the credits of a row: what was paid out, what it cost (minus), or a claim
  function money(r) { return r.k === PAIDB || r.k === PAIDC ? r.n : r.k === DIED || r.k === REBUY ? r.f & f.COST ? 0 - r.n : null : r.k === CRIME ? 0 - r.n - r.m || null : claim(r) ? r.n : null; }
  function cash(r) { var n = money(r); return n === null ? "" : claim(r) ? U.n(n) + " <i>" + U.esc(T("jl.fl.c.claim")) + "</i>" : n > 0 ? "<b>" + U.n(n) + "</b>" : U.n(n); }

  F.make({
    id: "combat", block: "combat", box: "jlCombat", en: "combat,kills,deaths,interdictions", kinds: ["Bounty", "FactionKillBond", "PVPKill", "Died", "Interdicted", "EscapeInterdiction"],
    views: [["fight", is(CAPITAL, PVP, DIED, SELF, HELD, ESCAPED, HOLDS, SRV, FIGHTER, REBUY, VICTIM)], ["cmdr", function (r) { return !!(r.f & f.PLAYER); }], ["bounty", function (r) { return r.k === BOUNTY || r.k === PVP && !(r.f & f.BOND); }], ["bond", function (r) { return r.k === BOND || r.k === CAPITAL || r.k === PVP && !!(r.f & f.BOND); }], ["paid", is(PAIDB, PAIDC)], ["crime", is(CRIME)], ["all", function () { return true; }]],
    what: what, more: function (r) { return [names(r)].concat(r.a && r.a.indexOf(", ") > 0 ? r.a.replace(/\u0002/g, "").split(", ") : []); },
    colour: function (r) { return r.k === DIED || r.k === SRV || r.k === FIGHTER ? "var(--bad, #ff6b6b)" : r.k === PVP ? "var(--good)" : r.k === HELD || r.k === VICTIM || r.k === CRIME ? "var(--warn)" : r.k === PAIDB || r.k === PAIDC ? "var(--cyan)" : ""; },
    tip: function (r) {
      var a = [foe(r) + (craft(r) ? (foe(r) ? ", " : "") + craft(r) : "")];
      if (r.k === DIED && r.c) a.push(T("jl.fl.t.rank", { x: r.c })); if ((r.k === PVP || r.k === HELD) && r.m) a.push(T("jl.fl.t.rank", { x: F.rank(0, r.m - 1) }));
      if (r.c && r.k !== DIED && r.c !== foe(r)) a.push(T("jl.fl.t.fac", { x: r.c })); if ((r.k === BOND || r.k === PVP) && r.d) a.push(T("jl.fl.t.gives", { x: r.d })); if ((r.k === HELD || r.k === ESCAPED) && r.d) a.push(T("jl.fl.t.power", { x: r.d }));
      if (r.f & f.THARGOID) a.push(T("jl.fl.t.thargoid")); if (r.f & f.CRIME) a.push(T("jl.fl.t.crime")); if (r.k === SELF) a.push(T("jl.fl.t.self"));
      if (claim(r)) a.push(T("jl.fl.t.claim", { n: F.cr(r.n) })); if (r.k === BOUNTY && r.m) a.push(T("jl.fl.t.shared", { n: U.n(r.m) }));
      if (r.k === DIED) a.push(r.f & f.COST ? T(r.d === "rebuy" ? "jl.fl.t.rebuy" : "jl.fl.t.back", { n: F.cr(r.n) }) : T("jl.fl.t.nocost"));
      if (r.k === CRIME) { if (r.n) a.push(T("jl.fl.t.bounty", { n: F.cr(r.n) })); if (r.m) a.push(T("jl.fl.t.fine", { n: F.cr(r.m) })); } if (r.k === PAIDB || r.k === PAIDC) { a.push(T("jl.fl.t.paid", { n: F.cr(r.n) })); if (r.m) a.push(T("jl.fl.t.broker", { p: F.dec(r.m / 100, r.m % 100 ? 1 : 0) })); }
      return a.concat([r.sys, r.place && r.place !== r.sys ? F.ship(r.place) : "", F.ownTip(r)]);
    },
    cols: function (v) {
      var c = [F.when(), { id: "k", label: "jl.fl.col.what", tip: "tip.jl.fl.col.what", w: "minmax(0,1fr)", val: what, html: function (r) { return U.esc(what(r)); } },
        { id: "a", label: v === "paid" ? "jl.fl.col.payer" : "jl.fl.col.foe", tip: "tip.jl.fl.col.foe", w: "minmax(0,1.1fr)", val: function (r) { return foe(r) || null; }, html: function (r) { return names(r) ? F.bold(names(r)) : U.esc(foe(r)); } }];
      if (v !== "paid" && v !== "crime" && v !== "bond") c.push({ id: "b", min: 860, label: "jl.fl.col.craft", tip: "tip.jl.fl.col.craft", w: "minmax(0,.8fr)", val: function (r) { return craft(r) || null; }, html: function (r) { return U.esc(craft(r)); } });
      c.push(F.where(620), F.ships(1040), { id: "n", num: true, min: 480, cls: "fl-cr", label: "jl.fl.col.cr", tip: "tip.jl.fl.col.cr", w: "128px", val: money, html: cash }); return c;
    },
    note: function (v) { return T(v === "crime" ? "jl.fl.c.note.crime" : v === "fight" ? "jl.fl.c.note.fight" : "jl.fl.c.note"); },
    tiles: function (rows) {
      var kills = 0, last = null, dead = 0, byP = 0, cost = 0, held = 0, away = 0, heldP = 0, cl = 0, cn = 0, pb = 0, pc = 0;
      rows.forEach(function (r) {
        if (r.k === PVP) { kills++; if (!last || r.t > last.t) last = r; } if (r.k === DIED) { dead++; if (r.f & f.PLAYER) byP++; if (r.f & f.COST) cost += r.n; } if (r.k === REBUY) cost += r.n;
        if (r.k === HELD || r.k === ESCAPED) { held++; if (r.k === ESCAPED) away++; if (r.f & f.PLAYER) heldP++; } if (claim(r)) { cl += r.n; cn++; } if (r.k === PAIDB) pb += r.n; if (r.k === PAIDC) pc += r.n;
      });
      return [[U.n(kills), T("jl.fl.c.t.kills"), last ? T("jl.fl.last", { x: names(last) + ", " + F.dt(last.t) }) : "", T("tip.jl.fl.c.t.kills")],
        [U.n(dead), T("jl.fl.c.t.dead"), T("jl.fl.c.t.dead.s", { p: U.n(byP), c: F.short(cost) }), T("tip.jl.fl.c.t.dead", { c: F.cr(cost) })],
        [U.n(held), T("jl.fl.c.t.held"), T("jl.fl.c.t.held.s", { e: U.n(away), p: U.n(heldP) }), T("tip.jl.fl.c.t.held")],
        [F.short(cl), T("jl.fl.c.t.claims"), T("jl.fl.c.t.claims.s", { n: U.n(cn) }), T("tip.jl.fl.c.t.claims", { c: F.cr(cl) })],
        [F.short(pb + pc), T("jl.fl.c.t.paid"), T("jl.fl.c.t.paid.s", { b: F.short(pb), c: F.short(pc) }), T("tip.jl.fl.c.t.paid", { c: F.cr(pb + pc) })]];
    }
  });
})();
