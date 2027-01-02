"use strict";
// THE MINING PAGE, the questions: what one press of a button asks (Rust: mining/ask.rs, Spansh only, one request at a time) and the answer put together with mine-calc.js.
// The system's page first, then as many searches as the question needs, MOST at the most. Every answer is kept in Rust for half an hour.
// What was looked at is counted (A.look), so that the page says "not known within this distance" only when Spansh had no more rows than we saw.
(function () {
  if (!window.GVC || !window.GVMineCalc) return;
  var C = window.GVMineCalc, tab = null, seq = 0, gen = 0, no = Date.now(), MOST = 6, BETTER = ["Pristine", "Major"];
  function call(n, a) { return GVC.h.invoke(n, a); }
  // (every question has a number: after `stop` Rust starts none of its requests that still wait their turn. It begins at the clock, a page loaded again never counts from 0.)

  /** The nearest Fortified and the nearest Stronghold system of a power, wherever they are, and whether they reach `sys`: into P, one after the other */
  function nearest(sys, power, P, search, tell) {
    return ["Fortified", "Stronghold"].reduce(function (pr, st) {
      return pr.then(function () { return search({ kind: "power", from: sys.name, power: power, states: [st] }); }).then(function (v) {
        var r = v.rows.filter(function (r) { return r.sys !== sys.name && r.power === power && r.state === st; })[0];
        P[st] = r ? { sys: C.sysOf(r), ly: r.ly, reaches: C.reaches(st, r.ly) } : null; tell();
      });
    }, Promise.resolve());
  }

  /** q: { kind, dir, reason, power, from, id, good ("": best here), range, least, large, carriers }. say(answer) is called whenever there is more to show.
   *  The answer: { q, sys, good, places, sales, best: { place, sale }, power: { Fortified, Stronghold }, notes: [keys], busy, err, t (oldest request), old } */
  function run(T, q, here0, force, say) {
    var here = typeof here0 === "function" ? here0 : function () { return here0; };       // (what the Journal says now: a ring may be probed while the question runs)
    tab = T; var me = ++seq, my = ++no, A = { q: q, sys: null, good: q.good, places: [], sales: [], best: null, power: null, notes: [], busy: true, err: "", t: null, old: false, rows: [], stations: [], asked: 0, got: 0, compared: [], done: [], tons: q.tons || function () { return 0; }, days: {}, look: { mine: {}, sell: {} } };
    function stop() { return me !== seq; }
    function tell() { if (!stop()) say(A); }
    function note(k) { if (A.notes.indexOf(k) < 0) A.notes.push(k); }
    function took(r) { if (A.t == null || r.t < A.t) A.t = r.t; if (r.old) A.old = true; return r.v; }
    function end(err) { A.busy = false; A.err = err || ""; tell(); return A; }
    function left() { return MOST - A.asked; }
    function search(p) { A.asked++; return call("mine_search", { q: p, force: force, no: my }).then(function (r) { if (stop()) throw "stop"; if (!r || !r.ok) throw (r && r.err) || "down"; A.got++; return took(r); }); }
    /** rows of a search that are what was asked for (Spansh is not trusted with it) */
    function right(v, p) { return v.rows.filter(function (r) { return C.fitsRow(r, p, A.sys); }); }
    function looked(side, good) { return A.look[side][good] || (A.look[side][good] = { n: 0, of: 0, skip: false }); }

    /** the systems of bodies found, one object for each system, so that a live ring reaches them all */
    function placeRows(rows, good) {
      var by = {}, have = {}; A.rows.forEach(function (x) { by[x.sys.name] = x.sys; have[x.body.name] = 1; });
      rows.forEach(function (r) {
        if (have[r.name]) return; have[r.name] = 1;
        var s = r.sys === A.sys.name ? A.sys : by[r.sys] || (by[r.sys] = C.sysOf(r));
        if (s === A.sys && A.sys.bodies.length) return;      // (the system's own page knows more)
        A.rows.push({ sys: s, body: r });
      });
      C.live(A.sys, A.rows.map(function (x) { return x.body; }), here());       // (a ring the player probed himself beats an older report in the rows too)
      fill(good);
    }
    /** the places of the chosen good, from the system's own page and from the rows */
    function fill(good) {
      var l = [];
      if (A.own) l = C.placesIn(T, q.kind, A.sys, A.sys.bodies, good);
      A.rows.forEach(function (r) { l = l.concat(C.placesIn(T, q.kind, r.sys, [r.body], good)); });
      if (q.reason === "acquire" && q.dir === "sell") l = l.filter(function (p) { return C.reaches(p.sys.state, C.dist(p.sys, A.sys)); });
      A.places = l.sort(C.better(A.sys));
    }
    function saleRows(rows) { rows.forEach(function (r) { A.stations.push(C.station(r, r.sys === A.sys.name ? A.sys : C.sysOf(r))); }); }
    function sell(good) {
      var l = q.reason === "acquire" && q.dir === "mine" ? A.stations.filter(function (s) { return C.reaches(A.sys.state, C.dist(s.sys, A.sys)); }) : A.stations;
      A.map = C.buyers(T, l, q, Date.now());
      A.sales = C.sales(T, A.map, good, A.sys, A.tons(good));
    }
    /** half: the search for buyers failed, so a place alone is said too */
    function best(one) { A.best = C.join(A.places, A.sales, one, A.sys) || (A.half && A.places[0] ? { place: A.places[0], sale: null } : null); }
    function probed() { C.live(A.sys, A.rows.map(function (x) { return x.body; }), here()); }
    function again() { probed(); fill(A.good); sell(A.good); best(A.one); }
    A.again = again;
    // ---- the compared goods stay: what was found for each, so that one press shows it and nothing is asked again ----
    var had = {};
    function save(g) { had[g] = { rows: A.rows, stations: A.stations, one: A.one }; }
    function show(g) { var s = had[g]; if (!s) return false; A.good = g; A.rows = s.rows; A.stations = s.stations; again(); return true; }
    function alts() {
      if (q.good || A.done.length < 2 || !A.good || A.done.indexOf(A.good) < 0) return;
      var top = A.top = A.top || A.good, on = A.good, l = A.done.filter(function (g, i, d) { return d.indexOf(g) === i; }).map(function (g) { show(g); return { good: g, price: A.best && A.best.sale ? A.best.sale.price : 0, mine: !!(A.best && A.best.place) }; });
      // (the shown one is the best, then by what a tonne brings. Nothing known at all of a good: no button)
      A.alts = l.filter(function (x) { return x.price || x.mine; }).sort(function (a, b) { return (b.good === top) - (a.good === top) || b.price - a.price; });
      show(on);
    }
    A.re = function () { again(); if (A.alts) alts(); };       // (other tonnes on board: the prices on the buttons too)
    A.show = function (g) { return !A.busy && show(g); };

    /** keep: searches that must stay for what comes after */
    function mines(good, rule, keep) {
      var base = { from: A.sys.name, max: rule.max, states: rule.states, power: rule.whose ? q.power : "", others: rule.whose === "others" }, L = looked("mine", good), names = {}, rings = q.kind !== "surface";
      function some() { return left() > (keep || 0); }
      /** more: rows that were partly seen already (a narrower search), so only the new ones count */
      function one(x, more) {
        var p = { kind: rings ? "rings" : "bodies" }; [base, x].forEach(function (o) { Object.keys(o).forEach(function (k) { p[k] = o[k]; }); }); if (rings) p.good = good;
        return search(p).then(function (v) {
          var got = v.got == null ? v.rows.length : v.got, twice = v.rows.filter(function (r) { return names[r.name]; }).length; v.rows.forEach(function (r) { names[r.name] = 1; });
          if (!more) L.of += Math.max(v.count || 0, got) - twice; L.n += (more ? v.rows.length : got) - twice;      // (a body with two of the types is in both answers)
          placeRows(right(v, p), good); tell(); return (v.count || 0) > got;
        });
      }
      function chain(l, fn) { return l.reduce(function (pr, x) { return pr.then(function () { return fn(x); }); }, Promise.resolve()); }
      var cut = [];                                          // (the searches Spansh had more rows for than we saw)
      function ask(x) { if (!some()) { L.skip = true; return null; } return one(x).then(function (m) { if (m) cut.push(x); }); }
      function narrower(x, y) { var p = {}; [x, y].forEach(function (o) { Object.keys(o).forEach(function (k) { p[k] = o[k]; }); }); return some() ? one(p, true) : null; }
      var asks = rings ? C.ringAsks(T, q.kind, good) : C.bodyAsks(T, good), go;
      if (!asks.length) return Promise.resolve();
      if (rings) go = chain(asks, ask).then(function () {
        // (the nearest rows are not all: the better reserves of the same rings have their own search, unless a pristine one was among the nearest)
        return chain(cut.slice(), function (x) { return A.places[0] && A.places[0].reserve === "Pristine" ? null : narrower(x, { reserves: BETTER }); });
      });
      else go = ask({ subs: asks[0].subs, volc: asks[0].volc }).then(function () {
        // (the second kind of body only when the first is not found)
        if (!A.places.length && asks[1]) return ask({ subs: asks[1].subs, volc: asks[1].volc });
      }).then(function () {
        // (more bodies than we saw, and none of the type with the best share among them: that type alone)
        var x = cut[0], top = x && x.subs.length > 1 && T.SURVEY[good] ? x.subs[0] : "";
        if (top && !A.places.some(function (p) { return p.body.subType === top; })) return narrower(x, { subs: [top] });
      });
      return go.then(function () {
        // (Acquire: many Fortified systems farther than their 20 ly can hide a Stronghold that reaches)
        if (cut.length && !A.places.length && q.reason === "acquire" && q.dir === "sell") return narrower(cut[0], { states: ["Stronghold"] });
      });
    }
    /** Every ring round here in one search, for all goods (one system for both ends, Best Near Here). Rings whose reserves nobody knows are not in it. */
    function allRings(rule) {
      var p = { kind: "rings", all: true, from: A.sys.name, max: rule.max, states: rule.states, power: q.power, others: rule.whose === "others" };
      return search(p).then(function (v) { A.look.all = { n: v.got, of: Math.max(v.count || 0, v.got), skip: false }; placeRows(right(v, p), ""); });
    }
    function sysNames() { var l = []; A.places.forEach(function (p) { if (l.indexOf(p.sys.name) < 0) l.push(p.sys.name); }); return l; }
    /** Best Near Here for rings, both ends in one system. Asked the other way round (buyers first) the dearest stations sit in few systems, often without any ring: measured
     *  31 Dec, HIP 5700 and Cubeo, none in the systems of the 20 dearest. So: every ring once, then the buyers in just those systems, good after good. */
    function together(rule) {
      return allRings(rule).then(function () {
        function gain(g) { fill(g); sell(g); var j = C.join(A.places, A.sales, true, A.sys); return j ? j.x : 0; }
        function turn() {
          // (three goods are compared. None of them bought here: on, as long as there are searches)
          // (and a fourth when the stations seen pay more for it than the best so far)
          var top = Math.max.apply(null, [0].concat(A.done.map(gain))), some = top > 0, g = ""; fill("");
          if (left() > 0) g = C.next(T, A.places, A.map, A.done);
          if (g && some && A.done.length > 2 && gain(g) <= top) g = "";
          if (!g) { if (!some) A.look.all.skip = true; return null; }
          A.good = g; A.compared.push(g); fill(g);
          return buys(g, rule, sysNames().slice(0, 40), true).then(function () { A.done.push(g); save(g); settle(); tell(); return turn(); });
        }
        A.settle = function () { var w = -1, top = A.done[0] || A.good; A.done.forEach(function (g) { var x = gain(g); if (x > w) { w = x; top = g; } }); A.good = top; };
        if (A.own) sell(""); return turn();
      });
    }
    /** After a good's searches: the best of the goods whose searches are FINISHED. A failure in the middle never takes a finished answer away. */
    function settle() { if (A.settle) A.settle(); again(); }
    function buys(good, rule, systems, freshOnly) {
      var p = { kind: "buyers", from: A.sys.name, good: good, max: rule.max, least: q.least, days: 30, carriers: !!q.carriers, large: !!q.large, states: rule.states, power: rule.whose ? q.power : "", others: rule.whose === "others" };
      if (systems) { p.systems = systems; p.states = []; p.power = ""; }
      function one() {
        return search(p).then(function (v) { var got = v.got == null ? v.rows.length : v.got; A.look.sell[good] = { n: got, of: Math.max(v.count || 0, got), skip: false }; A.days[good] = p.days; saleRows(right(v, p)); sell(good); });
      }
      return one().then(function () {
        if (A.sales.length || freshOnly || left() < 1) return;
        p.days = 0; return one();                           // (nobody reported it lately: the old reports, said to be old)
      });
    }
    function near() { return nearest(A.sys, q.power, A.power = {}, search, tell); }

    tell();
    return call("mine_system", { name: q.from, id: q.id || 0, force: force, no: my }).then(function (r) {
      if (stop()) return A;
      var hr = here(), known = hr && hr.sys && hr.sys.name && hr.sys.name.toLowerCase() === q.from.toLowerCase();
      if (r && r.ok) A.sys = took(r);
      else if (known) { A.sys = C.fromHere(hr); note(r && r.err === "unknown" ? "newsys" : "down"); }
      else return end((r && r.err) || "down");
      A.stations = (A.sys.stations || []).map(function (s) { return C.station(s, A.sys); });
      C.live(A.sys, [], hr);
      var rule = C.rule(q, A.sys), own = C.placesIn(T, q.kind, A.sys, A.sys.bodies, "");
      A.rule = rule; A.here = own; A.one = q.reason === "reinforce" || q.reason === "undermine";
      if (q.dir === "look") { A.own = true; A.places = own; return end(); }
      if (!rule.ok) {
        if (q.reason === "acquire" && q.power) return near().then(function () { return end("rule"); });
        return end("rule");
      }
      // (does this system itself count? to undermine: only when it belongs to another power)
      A.own = A.one && q.dir === "near" ? C.rule({ reason: q.reason, power: q.power, dir: "mine" }, A.sys).ok : q.dir !== "sell" || q.reason === "credits";
      var home = C.buyers(T, A.stations, q, Date.now()), pick;
      if (A.one && q.dir !== "near") {
        // one system for both: its own page has everything, nothing more is asked
        var both = own.filter(function (p) { return home.has(T.codeOf(p.good).toLowerCase()); });
        A.good = q.good || C.choose(T, both, home, both.map(function (p) { return p.good; }));
        fill(A.good); sell(A.good); best(true);
        return end(own.length || A.good ? "" : "nogood");
      }
      pick = q.good || (q.dir === "sell" ? C.pick(T, q.kind, null, home) : q.dir === "mine" ? C.pick(T, q.kind, own, null) : C.tries(T, q.kind)[0]);
      A.good = pick;
      if (!pick) return end(q.dir === "sell" ? "nomarket" : "nogood");
      tell();
      var go;
      if (q.dir === "mine") {
        fill(pick); best(false); tell();
        if (q.reason === "acquire") A.stations = [];
        // Best Here: the buyers of up to three goods are asked for, one after the other, then what they really bring decides, each by how likely it is here
        if (!q.good) A.settle = function () { A.good = A.done.length ? C.choose(T, own, A.map, A.done) : pick; };
        var turn = function (g, last) {
          if (!q.good) A.compared.push(g);
          return buys(g, rule, null, !last).then(function () {
            A.done.push(g); save(g); settle();
            var more = q.good || A.done.length > 2 ? "" : C.next(T, own, A.map, A.done);
            if (!more) return; tell();
            return turn(more, false);
          });
        };
        go = turn(pick, !!q.good).then(function () {
          if (A.sales.length || q.good) return;              // (no fresh report of any of them: the old ones of the first)
          return buys(pick, rule).then(function () { A.settle = null; A.good = pick; });
        });
      } else if (q.dir === "sell") {
        sell(pick); best(false); tell();
        go = mines(pick, rule, q.reason === "acquire" ? 2 : 0);
        if (q.reason === "acquire") go = go.then(function () { again(); tell(); return near(); });
      } else if (A.one && q.kind !== "surface" && !q.good) go = together(rule);
      else {
        // both ends open. The rarer side first: where it can be mined, then who buys it (in just those systems when it must be one system).
        // Best Here: up to three goods of different kinds of body are tried until one can be mined and sold.
        var list = q.good ? [q.good] : C.tries(T, q.kind), home2 = A.stations;
        // A good with no known share here is only taken when no other good works.
        // kept: the best of the goods whose searches are finished (2: mined and sold, 1: only where it can be mined). A failure falls back to it.
        var kept = null, found = function () { return !!(A.best && A.best.place && A.best.sale); }, sure = function () { return found() && (A.best.place.kind === "ring" || !!A.best.place.share); };
        var back = function () { A.good = kept.good; A.rows = kept.rows; A.stations = kept.stations; };
        A.settle = function () { if (kept && (kept.n > 1 || !A.places.length)) back(); };
        go = list.reduce(function (pr, g, i) {
          return pr.then(function () {
            if (sure() || i && left() < 2) return null;
            A.good = g; A.rows = []; A.best = null; A.stations = home2.filter(function () { return A.own; }); if (!q.good) A.compared.push(g);
            return mines(g, rule, 1).then(function () {
              var names = sysNames();
              sell(g); best(A.one); tell();
              if (!names.length || left() < 1) return null;
              return buys(g, rule, A.one ? names.slice(0, 20) : null, i < list.length - 1);
            }).then(function () { best(A.one); A.done.push(g); save(g); var n = found() ? 2 : A.places.length ? 1 : 0; if (n && (!kept || n > kept.n)) kept = { n: n, good: g, rows: A.rows, stations: A.stations }; });
          });
        }, Promise.resolve()).then(function () { if (!found() && kept) back(); A.settle = null; });
      }
      return go.then(function () { settle(); alts(); fresh(); return end(); });
    }).catch(function (e) {
      if (e === "stop" || stop()) return A;
      if (!q.good) A.compared = A.done.slice();
      var isNew = e === "unknown" && A.sys && A.sys.here && !A.got;          // (Spansh does not know the system the search starts from: an answer, not a failure)
      A.half = true; again0();
      if (isNew) { note("newsys"); return end("newsys"); }
      if (e === "unknown") e = "down";                                       // (it knows the system: this one search was not answered)
      if (A.sys && e === "down") note(A.got ? "part" : "only");
      return end(String(e && e.message || e));
    });
    function again0() { if (A.sys && A.good && A.rule && A.rule.ok) { try { settle(); } catch (e) { } } }
    /** nobody buys it, and the reports older than 30 days were not asked for: said */
    function fresh() { if (A.days[A.good] && !A.sales.length) note("fresh"); }
  }
  /** Was everything within the distance looked at? side: "mine" | "sell". -> null (yes) or { n, of, skip } */
  function part(A, side) { var l = A.look && (A.look[side][A.good] || side === "mine" && A.look.all); return l && (l.skip || l.of > l.n) ? l : null; }
  function near(sys, power, P, tell) {
    var me = gen, my = ++no;
    return nearest(sys, power, P, function (p) {
      if (me !== gen) return Promise.reject("stop");
      return call("mine_search", { q: p, force: false, no: my }).then(function (r) { if (me !== gen) throw "stop"; if (!r || !r.ok) throw "down"; return r.v; });
    }, tell);
  }
  /** stop: nothing more is asked, the question that runs says no more */
  window.GVMineAsk = { table: function () { return tab; }, run: run, near: near, part: part, MOST: MOST, stop: function () { seq++; gen++; try { call("mine_stop", { no: no }).catch(function () { }); } catch (e) { } }, next: function () { return ++no; } };
})();
