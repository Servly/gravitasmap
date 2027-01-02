"use strict";
// THE MINING PAGE, the thinking part: which questions one press of a button needs, and what the answers say together. No page, no network, no clock of its own: plain
// data in, plain data out (tools/mine_calc_test.mjs runs it with node). What may be mined where: minetable.js (the players' tables, the site's file), given as `T`.
(function (root) {
  var REACH = { Fortified: 20, Stronghold: 30 }, OWNED = ["Exploited", "Fortified", "Stronghold"];
  var RESERVES = ["Pristine", "Major", "Common", "Low", "Depleted"];
  // How dear a good usually is. To choose which good is looked at first when the player says "Best Here", and as the usual price (said with "about") while the game's own average is not known (see `usual`). Any other price on the page is a
  // market report. Averages of notes/mining.md table A (21 Sep 2026); the goods that table does not have (Painite and the ones after it) from the markets of 31 Dec 2026.
  var RANK = { "Helium": 105, "Helium-3": 99, "Tritium": 53, "Water": 0.5, "Iridium": 216, "Platinum": 70, "Palladium": 52, "Gold": 48, "Osmium": 56, "Silver": 38, "Samarium": 29, "Tantalum": 14, "Thorium": 12, "Uranium": 7.6, "Titanium": 4.8, "Lithium": 2.1, "Copper": 0.8, "Thortveitite": 208, "Periclase Dunite": 209, "Monazite": 220, "Rhodplumsite": 186, "Diamond": 138, "Alexandrite": 229, "Sapphire": 131, "Ruby": 113, "Grandidierite": 211, "Serendibite": 187, "Bastnasite": 82, "Low Temperature Diamonds": 132, "Quartz Pyroxenite": 49, "Deuterium": 43, "Magnesite": 40, "Olivine": 33, "Jadeite": 43, "Uraninite": 3, "Haematite": 2.9, "Methanol Monohydrate Crystals": 2.5,
    "Painite": 53, "Void Opals": 126, "Musgravite": 177, "Benitoite": 132, "Bromellite": 31, "Hydrogen Peroxide": 3, "Liquid Oxygen": 2, "Lithium Hydroxide": 5.6, "Methane Clathrate": 1.5, "Bertrandite": 21, "Indite": 13, "Praseodymium": 8, "Coltan": 7, "Gallite": 14, "Lepidolite": 1, "Bauxite": 1.5, "Cobalt": 5.5, "Rutile": 2.9 };
  // THE ONE LIST of goods with no hotspot reports (31 Dec 2026): the first four are not in Spansh's list of hotspots at all, the others had none within 100 ly of Sol.
  // They are looked for by the type of ring. A hotspot of one that is reported all the same is shown like any other.
  var NO_SPOTS = ["Osmium", "Gold", "Palladium", "Silver", "Bauxite", "Bertrandite", "Cobalt", "Coltan", "Gallite", "Hydrogen Peroxide", "Indite", "Lepidolite", "Liquid Oxygen", "Lithium Hydroxide", "Methane Clathrate", "Methanol Monohydrate Crystals", "Praseodymium", "Rutile", "Samarium", "Uraninite", "Water"];
  var SUBTYPE = { HMC: "High metal content world", MR: "Metal-rich body", R: "Rocky body", RI: "Rocky Ice world", I: "Icy body" };

  function dist(a, b) { return a && b && a.x != null && b.x != null ? Math.sqrt(Math.pow(a.x - b.x, 2) + Math.pow(a.y - b.y, 2) + Math.pow(a.z - b.z, 2)) : null; }
  function ms(t) { if (!t) return null; var s = String(t).replace(" ", "T").replace(/\+00$/, "Z"); if (!/[zZ]|[+-]\d\d:?\d\d$/.test(s)) s += s.length > 10 ? "Z" : "T00:00:00Z"; var v = Date.parse(s); return isNaN(v) ? null : v; }

  /** The goods one can choose, the dearest first. kind: "surface" | "laser" | "core" */
  function goods(T, kind) {
    var a = [];
    if (kind === "surface") a = Object.keys(T.SEEN);
    else Object.keys(T.RINGS).forEach(function (r) { var l = kind === "laser" ? [0, 1] : [2, 3]; l.forEach(function (i) { T.RINGS[r][i].forEach(function (g) { if (a.indexOf(g) < 0) a.push(g); }); }); });
    return a.sort(function (x, y) { return (RANK[y] || 0) - (RANK[x] || 0) || x.localeCompare(y); });
  }
  function fits(kind, method) { return kind === "laser" ? /laser/i.test(method) : /core/i.test(method); }
  /** The types of ring a good is mined in this way */
  function ringTypes(T, kind, good) { return Object.keys(T.RINGS).filter(function (r) { return fits(kind, T.methodOf(r, good)); }); }

  /** The searches for bodies that may hold a good, the best share first: [{ subs, volc }]. Two at most: a filter with both kinds would mix them up. */
  function bodyAsks(T, good) {
    var row = T.SURVEY[good], g = row ? Object.keys(row).sort(function (a, b) { return row[b] - row[a]; }) : (T.SEEN[good] || "").split(" ").filter(Boolean).map(function (t) { return t === "R" ? "rocky" : t; });
    var out = [], plain = null;
    g.forEach(function (k) {
      if (k === "magma" || k === "silicate") { out.push({ subs: [SUBTYPE.R], volc: k }); return; }
      var s = SUBTYPE[k === "rocky" ? "R" : k];
      if (plain) plain.subs.push(s); else { plain = { subs: [s], volc: "" }; out.push(plain); }
    });
    return out.slice(0, 2);
  }
  /** The searches for rings that may hold a good, ONE type each: two types in one filter mean a body that has both. spots: with a known hotspot of it. */
  function ringAsks(T, kind, good) { var s = NO_SPOTS.indexOf(good) < 0; return ringTypes(T, kind, good).map(function (t) { return { types: [t], spots: s }; }); }
  /** Is this row what was asked for? p: the question ({ states, power, others, max, systems }). Spansh leaves out a filter it does not know without a word. */
  function fitsRow(r, p, from) {
    if (p.systems && p.systems.length) return p.systems.indexOf(r.sys) >= 0;
    var d = dist(from, r); if (d == null) d = r.ly;
    if (p.max != null && d != null && d > p.max + 0.05) return false;
    if (p.states && p.states.length && p.states.indexOf(r.state) < 0) return false;
    if (p.power && r.state !== "Unoccupied" && (p.others ? !r.power || r.power === p.power : r.power !== p.power)) return false;
    return true;
  }

  // ---- is a price too good to last? (feedback 19, Jan 2027: 433,725 cr promised, 3 days old, 214,425 paid, the galactic average was 195,083) ----
  var MEAN = {}, HIGH = 1.7, FRESH = 86400000;
  /** the galactic averages of the game's own Market.json: { code in small letters: credits } */
  function means(m) { MEAN = m || {}; }
  function usual(T, good) { return MEAN[T.codeOf(good).toLowerCase()] || (RANK[good] ? Math.round(RANK[good] * 1000) : 0); }
  /** how many times the usual price, when that is unusually much; else 0 */
  function high(T, good, price) { var u = usual(T, good); return u && price >= u * HIGH ? price / u : 0; }
  /** What a report is worth in the choice: an unusually high price older than a day counts as the usual price only, it has mostly gone by then */
  function trust(T, good, s, now) { var h = high(T, good, s.price); return h && !(s.time && now - s.time < FRESH) ? s.worth / h : s.worth; }

  // ---- one shape for all: a system { name, id, x, y, z, state, power, bodies, stations }, a place { kind, sys, body, ring, good ... }, a sale { sys, st, price ... } ----
  function sysOf(r) { return { name: r.sys, id: r.sysId, x: r.x, y: r.y, z: r.z, state: r.state, power: r.power }; }
  /** A station as minetable.js reads it. A carrier comes only when the player asked for carriers, so it counts as a buyer here. */
  function station(s, sys, body) {
    var fc = /carrier/i.test(s.type || "");
    return { name: s.name, id: s.id, type: fc ? "" : s.type, fc: fc, surface: s.surface === true && !/carrier|mega ?ship/i.test(s.name + " " + s.type), body: s.body || body || null, distanceToArrival: s.ls, landingPads: { large: s.pad === "L" ? 1 : 0, medium: s.pad === "M" ? 1 : 0, small: s.pad === "S" ? 1 : 0 },
      market: s.goods ? { updateTime: s.t, commodities: s.goods.map(function (g) { return { symbol: g[0], sellPrice: g[1], demand: g[2], supply: g[3] || 0 }; }) } : null, sys: sys };
  }
  /** o: { carriers, large (large pads only), least, old (reports older than 30 days too) } */
  function buyers(T, list, o, now) {
    var l = list.filter(function (s) { return (o.carriers || !s.fc) && (!o.large || s.landingPads.large); }), m = T.buyersOf(l, now), least = Math.max(2, o.least || 0);
    m.forEach(function (v, k) { var f = v.filter(function (b) { return b.demand >= least; }); if (f.length) m.set(k, f); else m.delete(k); });
    return m;
  }
  // a long way from the star: a sale for at most a tenth less at less than NEAR_LS goes before one farther out. From FAR_LS on the page warns (feedback 23: 10,000 is near).
  var NEAR_LS = 5000, FAR_LS = 50000;
  function sooner(a, b) { return a.ls != null && a.ls < NEAR_LS && !(b.ls != null && b.ls < NEAR_LS) && a.old <= b.old && a.price >= b.price * 0.9 && a.worth >= b.worth * 0.9; }
  /** l: the best first. The first one near its star that is nearly as good comes to the front, the dearest is then the second */
  /** What a tonne brings with `t` tonnes on board: the game pays less for a load that is large against the demand (four stations, 1 Jan 2027, notes/mining.md). null: more than they want, not known */
  function real(s, t) { return t > 0 && s.demand > 0 && t <= s.demand ? s.price * (1 - 0.36 * t / s.demand) : null; }
  /** A number that is only known roughly: three figures of it */
  function about(n) { if (!(n > 0)) return 0; var p = Math.pow(10, Math.max(0, Math.floor(Math.log10(n)) - 2)); return Math.round(n / p) * p; }
  /** what the whole load brings at one buyer (more than it wants: only what it wants, at the lowest price known) */
  function takes(b, t) { var r = real(b, t); return r ? r * t : b.price * 0.64 * b.demand; }
  /** nearly the same money: the report that is a day or more newer goes first */
  function freshFirst(l) { for (var i = 1; i < l.length && i < 4; i++) if (l[i].old === l[0].old && l[i].worth >= l[0].worth * 0.98 && l[i].price >= l[0].price * 0.98 && (l[i].time || 0) - (l[0].time || 0) > FRESH && !sooner(l[0], l[i])) { l.unshift(l.splice(i, 1)[0]); break; } return l; }
  function nearFirst(l) { for (var i = 1; i < l.length; i++) if (sooner(l[i], l[0])) { l.unshift(l.splice(i, 1)[0]); break; } return l; }
  function sale(b, from) { return b && { sys: b.st.sys, st: b.st, price: b.price, demand: b.demand, time: b.time, old: b.old, pad: b.pad, worth: b.worth, ls: b.st.distanceToArrival, ly: dist(from, b.st.sys) }; }
  /** The best sale of each system, the best first. t: the tonnes on board (then the order is by what they really bring there) */
  function sales(T, map, good, from, t) {
    var l = map.get(T.codeOf(good).toLowerCase()) || [], by = {}, out = [];
    if (t > 0) l = l.map(function (b) { var o = {}; Object.keys(b).forEach(function (k) { o[k] = b[k]; }); o.worth = takes(b, t); return o; }).sort(function (a, b) { return b.worth - a.worth || b.price - a.price; });
    l.forEach(function (b) { var k = b.st.sys.name; if (!by[k]) { by[k] = []; out.push(k); } by[k].push(b); });
    return nearFirst(freshFirst(out.map(function (k) {
      var b = T.bestBuyer(new Map([["x", by[k]]]), "x"); if (!b) return null;
      return nearFirst([sale(b.best, from)].concat(by[k].filter(function (x) { return x !== b.best; }).map(function (x) { return sale(x, from); })))[0];
    }).filter(Boolean).sort(function (a, b) { return a.old - b.old || trust(T, good, b, Date.now()) - trust(T, good, a, Date.now()) || (a.ly || 0) - (b.ly || 0); })));
  }

  /** Where a good may be mined in one system (good "": everything of this kind). A ring nobody probed is a place only for goods that have no hotspots. */
  function placesIn(T, kind, sys, bodies, good) {
    var out = [];
    (bodies || []).forEach(function (b) {
      if (kind === "surface") {
        T.surfaceGoods(b).forEach(function (g) {
          if (good && g.name !== good) return;
          var k = T.kindOf(b);
          out.push({ kind: "body", key: b.name, sys: sys, body: b, good: g.name, share: g.share, weak: g.weak, group: k.group, unk: k.type === "R" && k.volcanism === "unknown", n: T.locationsOf(b), t: ms(b.signals && b.signals.updateTime), ls: b.distanceToArrival });
        });
        return;
      }
      (b.rings || []).forEach(function (r) {
        var g = T.ringGoods(r), got = {};
        var add = function (name, n, method) { if (good && name !== good) return; out.push({ kind: "ring", key: r.name, sys: sys, body: b, ring: r, type: g.type, reserve: b.reserveLevel || r.reserve || "", good: name, n: n, method: method, live: !!r.live, t: ms(r.signals && r.signals.updateTime), ls: b.distanceToArrival }); };
        (g.spots || []).forEach(function (s) { got[s.name] = 1; if (fits(kind, s.method)) add(s.name, s.count, s.method); });
        NO_SPOTS.forEach(function (n) { var m = T.methodOf(g.type, n); if (!got[n] && fits(kind, m)) add(n, null, m); });
      });
    });
    return out;
  }
  function reserve(p) { var i = RESERVES.indexOf(p.reserve); return i < 0 ? 2.5 : i; }
  /** The best place first: the largest share (surface), the better reserves and more hotspots (rings), then the nearest */
  function better(from) {
    return function (a, b) {
      var c = a.kind === "body" ? (b.share || 0) - (a.share || 0) || a.weak - b.weak || (b.n || 0) - (a.n || 0) : reserve(a) - reserve(b) || (b.n || 0) - (a.n || 0);
      return c || (dist(from, a.sys) || 0) - (dist(from, b.sys) || 0) || (a.ls || 0) - (b.ls || 0);
    };
  }

  /** "Best Here": the good to ask for first. places: what this system has (then the dearest likely one), map: what its markets pay (then what brings the most). */
  function pick(T, kind, places, map) {
    var top = "", w = 0;
    if (map) goods(T, kind).forEach(function (g) { var b = T.bestBuyer(map, T.codeOf(g)), x = b ? b.best.worth * (b.best.old ? 0.25 : 1) * likely(T, kind, g) : 0; if (x > w) { w = x; top = g; } });
    else places.forEach(function (p) { var x = (RANK[p.good] || 0) * (p.kind === "body" ? (p.share || 1) / 100 : p.n ? 1 : 0.6); if (x > w) { w = x; top = p.good; } });
    return top;
  }
  function likely(T, kind, good) { if (kind !== "surface") return NO_SPOTS.indexOf(good) >= 0 ? 0.6 : 1; var r = T.SURVEY[good]; return r ? Math.max.apply(null, Object.keys(r).map(function (k) { return r[k]; })) / 100 : 0.01; }
  /** "Best Here" with both ends open: the goods to try, usually the most worth first, one for each kind of body (or, in rings, simply the first), three at most */
  function tries(T, kind) {
    var seen = {}, l = goods(T, kind).map(function (g) { return [g, RANK[g] * likely(T, kind, g)]; }).sort(function (a, b) { return b[1] - a[1]; });
    return l.filter(function (g) { var a = kind === "surface" ? bodyAsks(T, g[0])[0] : { g: g[0] }, k = a.g || a.subs.slice().sort().join() + a.volc; if (seen[k]) return false; seen[k] = 1; return true; }).slice(0, 3).map(function (g) { return g[0]; });
  }
  function chance(p) { return p.kind === "body" ? (p.share || 1) / 100 : p.n ? 1 : 0.6; }
  function pays(T, map, good) { var b = map && T.bestBuyer(map, T.codeOf(good)); return b ? b.best.worth * (b.best.old ? 0.25 : 1) : 0; }
  /** "Best Here": the good whose buyers are asked for next: how likely it is here x its usual price, or what a station already seen pays for it when that is more. */
  function next(T, places, map, asked) {
    var top = "", w = 0;
    places.forEach(function (p) { if (asked.indexOf(p.good) >= 0) return; var x = chance(p) * Math.max(pays(T, map, p.good), (RANK[p.good] || 0) * 1000 * T.LOAD_T); if (x > w) { w = x; top = p.good; } });
    return top;
  }
  /** The best of the goods asked for: how likely it is here x what it really brings. Nobody buys any of them: the first. */
  function choose(T, places, map, asked) {
    var top = asked[0] || "", w = 0;
    places.forEach(function (p) { if (asked.indexOf(p.good) < 0) return; var x = chance(p) * pays(T, map, p.good); if (x > w) { w = x; top = p.good; } });
    return top;
  }

  /** What may be asked round this system for a reason. -> { ok, why, states, whose ("" | "mine" | "others"), max } ; dir: "mine" | "sell" | "near" ("near": both ends open) */
  function rule(q, sys) {
    var own = !!q.power && sys.power === q.power, st = sys.state || "";
    if (q.reason === "acquire") {
      if (!q.power) return { ok: false, why: "power" };
      if (q.dir === "sell") return st === "Unoccupied" ? { ok: true, states: ["Fortified", "Stronghold"], whose: "mine", max: 30 } : { ok: false, why: st ? "occupied" : "nostate" };
      return own && REACH[st] ? { ok: true, states: ["Unoccupied"], whose: "", max: REACH[st] } : { ok: false, why: "noreach" };
    }
    if (q.reason === "reinforce" || q.reason === "undermine") {
      if (!q.power) return { ok: false, why: "power" };
      var mine = q.reason === "reinforce";
      if (q.dir === "near") return { ok: true, states: OWNED, whose: mine ? "mine" : "others", max: q.range || 30 };
      return OWNED.indexOf(st) >= 0 && (mine ? own : !!sys.power && !own) ? { ok: true, states: [], whose: "", max: 0 } : { ok: false, why: mine ? "notyours" : "notothers" };
    }
    return { ok: true, states: [], whose: "", max: q.range || 30 };
  }
  /** Acquire: a mine in this system counts when its sphere reaches the place of sale */
  function reaches(state, ly) { return ly != null && !!REACH[state] && ly <= REACH[state] + 1e-6; }

  /** Mines and sales joined. one: both must be in the same system (Reinforce, Undermine), `x` = what that brings, to compare goods. -> { place, sale } or null */
  function join(places, sold, one, from) {
    var l = places.slice().sort(better(from));
    if (!one) return l.length || sold.length ? { place: l[0] || null, sale: sold[0] || null } : null;
    var two = sold.map(function (s) { var p = l.filter(function (p) { return p.sys.name === s.sys.name; })[0]; return p && { place: p, sale: s, x: s.worth * (s.old ? 0.25 : 1) * chance(p) }; }).filter(Boolean).sort(function (a, b) { return b.x - a.x; });
    return two.filter(function (t) { return t !== two[0] && t.x >= two[0].x * 0.9 && sooner(t.sale, two[0].sale); })[0] || two[0] || null;
  }
  /** Merits of a tonne when an Unoccupied system is won over: the sale's value / 1,330 (two sales to the unit, 1 Jan 2027, and 23 before, notes/mining.md). Always said with "about". */
  function merits(price) { return Math.round(price / 1330); }

  // ---- what the newest Journal knows goes over Spansh's page of the system ----
  function sameName(a, b) { return String(a).toLowerCase() === String(b).toLowerCase(); }
  /** Whose is the system? The newer report counts, the Journal's or Spansh's. Without one of the two dates: Spansh's, unless the Journal's line is of today. */
  function newer(sys, h, now) {
    if (sys.here) return true;
    var a = ms(h.t), b = ms(sys.t); if (a != null && b != null) return a >= b;
    return a != null && new Date(a).toDateString() === new Date(now || Date.now()).toDateString();
  }
  /** here: the answer of mine_here. Changes `sys` and the systems of `rows` (bodies with rings) in place; true when something changed. */
  function live(sys, rows, here, now) {
    if (!here || !here.sys) return false;
    var ch = false, here1 = sys && here.sys.id && sys.id === here.sys.id;
    if (here1) {
      if (newer(sys, here.sys, now)) ["state", "power"].forEach(function (k) { var v = here.sys[k] == null ? (here.sys.state ? null : sys[k]) : here.sys[k]; if (sys[k] !== v) { sys[k] = v; ch = true; } });
      (here.bodies || []).forEach(function (b) {
        if (!b.PlanetClass && !b.signals) return;
        var o = sys.bodies.filter(function (x) { return sameName(x.name, b.name); })[0];
        if (!o) { if (!b.PlanetClass) return; o = { name: b.name, type: b.type }; sys.bodies.push(o); ch = true; }
        ["PlanetClass", "Volcanism", "Landable", "bodyId", "distanceToArrival", "gravity", "reserveLevel"].forEach(function (k) {
          var to = { PlanetClass: "subType", Volcanism: "volcanismType", Landable: "isLandable" }[k] || k;
          if (b[k] != null && o[to] == null) { o[to] = b[k]; ch = true; }
        });
        if (b.signals && (!o.signals || (ms(b.signals.updateTime) || 0) > (ms(o.signals.updateTime) || 0))) { o.signals = b.signals; ch = true; }
      });
    }
    var all = (sys ? sys.bodies : []).concat(rows || []);
    (here.rings || []).forEach(function (r) {
      all.forEach(function (b) {
        var o = (b.rings || []).filter(function (x) { return sameName(x.name, r.name); })[0];
        if (!o) { if (!here1 || r.sysId !== sys.id || !r.type || !r.body || !sameName(b.name, r.body)) return; o = { name: r.name, type: r.type }; (b.rings = b.rings || []).push(o); ch = true; }
        if (r.reserve && !b.reserveLevel) { b.reserveLevel = r.reserve; ch = true; }
        if (r.signals && (!o.signals || (ms(r.signals.updateTime) || 0) > (ms(o.signals.updateTime) || 0))) { o.signals = r.signals; o.live = true; ch = true; }
      });
    });
    return ch;
  }
  /** A system Spansh does not know, from the Journal alone */
  function fromHere(here) { var s = here.sys; return { name: s.name, id: s.id, x: s.x, y: s.y, z: s.z, state: s.state, power: s.power, bodies: [], stations: [], here: true }; }

  /** the page's name of a code of the Journal ("" when it is no mined good) */
  function nameOf(T, code) { var l = ["surface", "laser", "core"], i, g; for (i = 0; i < 3; i++) { g = goods(T, l[i]).filter(function (x) { return T.codeOf(x).toLowerCase() === code; })[0]; if (g) return g; } return ""; }

  root.GVMineCalc = { real: real, about: about, nameOf: nameOf, REACH: REACH, RESERVES: RESERVES, RANK: RANK, NO_SPOTS: NO_SPOTS, goods: goods, ringTypes: ringTypes, bodyAsks: bodyAsks, ringAsks: ringAsks, fitsRow: fitsRow, FAR_LS: FAR_LS, sysOf: sysOf, station: station, buyers: buyers, sales: sales, placesIn: placesIn, better: better, pick: pick, next: next, choose: choose, tries: tries, rule: rule, reaches: reaches, join: join, means: means, usual: usual, high: high, merits: merits, live: live, fromHere: fromHere, dist: dist, ms: ms };
})(typeof window !== "undefined" ? window : globalThis);
