"use strict";
// GRAVITAS Detailed Logbook, the block MISSIONS (jl-figlog.js): every mission once, from the line it was taken with and the line that ended it, also when those stand in
// two Journals. A line that says a mission failed or was given up has only its name: whose it was and where to comes from its start. What no Journal says is said here.
(function () {
  var D = window.JLD, U = D.U, T = D.T, F = D.figlog;
  // one mission as Rust gives it (fig_log_fold.rs missions) -> a row. a = what was promised, e = what it brought
  function row(m, fn) {
    var a = m.a || {}, e = m.e || {}, r = { id: "m" + m.id + m.w, m: m, w: m.w, a: a, e: e, name: a.name || e.name || (m.to && m.to.name) || m.name || "", fac: a.fac || e.fac || "", t: m.t0 || m.tl || m.t1 || 0, fn: fn, line: m.l, sys: m.sys || (m.t0 ? "" : m.sys1) || "", place: m.st || (m.t0 ? "" : m.st1) || "" };
    if (!m.t0 && !m.tl && m.to && !m.t1) r.t = m.lt || 0; over(r); r.gave = e.gave != null ? e.gave : m.s === "done" && e.don != null ? e.don : null; return r;
  }
  // "open" is what the last list said. Once its time is over it is not open any more, although no line says so
  function over(r) { var t = r.a.end || r.m.runs || 0; Object.defineProperty(r, "s", { get: function () { return r.m.s === "open" && t && t < Date.now() / 1000 ? "over" : r.m.s; } }); }
  function state(r) { return T("jl.fl.m.s." + r.s); }
  // (sent on to another system: the old station is not there)
  function dest(r) { var o = r.m.to || {}, a = r.a.sys || r.a.st ? r.a : r.e; return o.sys ? [o.sys, o.st || ""] : [a.sys || "", o.st || a.st || ""]; }
  // where it was taken and, behind an arrow, where it sent you
  function from(r) { return r.m.t0 ? [r.sys, r.place].filter(Boolean).join(", ") : ""; }
  function where(r) { var d = dest(r).filter(Boolean).join(", "), o = from(r); return (r.m.t0 && r.sys ? F.bold(r.sys) + (r.place ? ", " + U.esc(r.place) : "") : U.esc(o)) + (d ? (o ? " " : "") + "\u2192 " + U.esc(d) : ""); }
  function pay(r) { return r.s === "done" ? r.gave ? -r.gave : r.e.pay != null ? r.e.pay : null : r.e.fine ? 0 - r.e.fine : r.a.pay != null ? r.a.pay : null; }
  // (the promised pay of a mission that brought nothing is no income: it is dim)
  function paid(r) { var n = pay(r); return n === null ? "" : r.s === "done" && n > 0 ? "<b>" + U.n(n) + "</b>" : n < 0 ? U.n(n) : "<i>" + U.n(n) + "</i>"; }
  function inf(r) { return (r.e.fx || []).map(function (x) { var i = x[1].map(function (y) { return y[0]; }).filter(function (y, k, z) { return z.indexOf(y) === k; }).join(" "); return [x[0], i, x[2], x[1]]; }); }
  function infl(r) { var g = inf(r), a = g.filter(function (x) { return x[0] === r.fac; })[0]; return a ? a[1] || "" : r.s === "done" ? "" : r.a.inf || ""; }
  var is = function (s) { return function (r) { return r.s === s; }; };

  F.make({
    id: "missions", block: "missions", box: "jlMissions", en: "missions", kinds: ["MissionAccepted", "MissionCompleted", "MissionFailed", "MissionAbandoned", "MissionRedirected"], row: row,
    views: [["all", function (r) { return r.s !== "op"; }], ["done", is("done")], ["failed", is("failed")], ["given", is("given")], ["open", is("open")], ["gone", function (r) { return r.s === "gone" || r.s === "over"; }], ["op", is("op")]],
    what: function (r) { return (r.name || T("jl.fl.m.noname")) + ": " + state(r); },
    text: function (r) { return [r.name, state(r), r.fac, r.a.tfac, r.a.target, r.a.good, r.sys, r.place, r.m.sys1, r.m.st1].concat(dest(r), inf(r).map(function (x) { return x[0]; })).join("\n"); },
    colour: function (r) { return r.s === "done" ? "var(--good)" : r.s === "failed" ? "var(--bad, #ff6b6b)" : r.s === "given" ? "var(--warn)" : r.s === "open" ? "var(--cyan)" : ""; },
    tip: function (r) {
      var a = [], m = r.m, d = dest(r), x = r.a;
      if (!m.t0) a.push(T(r.s === "op" ? "jl.fl.m.t.op" : F.missions.debug().R.days || F.missions.debug().R.run ? "jl.fl.m.t.nostart.read" : "jl.fl.m.t.nostart"));
      if (r.fac) a.push(T("jl.fl.m.t.fac", { x: r.fac })); if (r.sys && m.t0) a.push(T("jl.fl.m.t.from", { x: [r.sys, r.place].filter(Boolean).join(", ") })); if (d[0] || d[1]) a.push(T(m.to ? "jl.fl.m.t.moved" : "jl.fl.m.t.to", { x: d.filter(Boolean).join(", ") }));
      if (x.good) a.push(T("jl.fl.m.t.good", { x: (x.count ? U.n(x.count) + " " : "") + x.good })); if (x.target || x.tfac) a.push(T("jl.fl.m.t.target", { x: [x.target, x.kills ? U.n(x.kills) : "", x.tfac].filter(Boolean).join(", ") })); if (x.pass) a.push(T("jl.fl.m.t.pass", { x: (x.npass ? U.n(x.npass) + " " : "") + x.pass }));
      if (x.pay) a.push(T("jl.fl.m.t.promised", { n: F.cr(x.pay) })); if (x.inf || x.rep) a.push(T("jl.fl.m.t.inf", { i: x.inf || "-", r: x.rep || "-" }));
      if (r.s === "done" && r.e.pay) a.push(T("jl.fl.m.t.paid", { n: F.cr(r.e.pay) })); if (r.gave) a.push(T("jl.fl.m.t.gave", { n: F.cr(r.gave) })); if (r.e.fine) a.push(T("jl.fl.t.fine", { n: F.cr(r.e.fine) }));
      inf(r).forEach(function (g) { a.push(T("jl.fl.m.t.fx", { x: g[0] || "?", i: g[3].map(function (y) { return y[0] + (y[1] ? " (" + y[1] + ")" : ""); }).join(", ") || "-", r: g[2] || "-" })); });
      if (r.e.got) a.push(T("jl.fl.m.t.got", { x: r.e.got.map(function (g) { return (g[0] ? U.n(g[0]) + " " : "") + g[1]; }).join(", ") })); if (r.e.permit) a.push(T("jl.fl.m.t.permit", { x: r.e.permit.join(", ") }));
      if (m.t1) a.push(T("jl.fl.m.t.end", { x: F.dt(m.t1) + ", " + F.hm(m.t1) + (m.sys1 ? ", " + m.sys1 : "") })); else if (x.end || m.runs) a.push(T(r.s === "open" ? "jl.fl.m.t.runs" : "jl.fl.m.t.ran", { x: F.dt(x.end || m.runs) + ", " + F.hm(x.end || m.runs) }));
      if (r.s === "gone") a.push(T("jl.fl.m.t.gone")); if (r.s === "over") a.push(T("jl.fl.m.t.over")); if (x.wing) a.push(T("jl.fl.m.t.wing")); return a;
    },
    cols: function (v) {
      var w = F.when(); w.label = "jl.fl.m.col.taken"; w.tip = "tip.jl.fl.m.col.taken";
      if (v === "op") return [w, { id: "k", label: "jl.fl.m.col.name", tip: "tip.jl.fl.m.col.name", w: "minmax(0,1.2fr)", val: function (r) { return r.name; }, html: function (r) { return F.bold(r.name || T("jl.fl.m.noname")); } }, F.where(480)];
      return [w, { id: "k", label: "jl.fl.m.col.name", tip: "tip.jl.fl.m.col.name", w: "minmax(0,1.7fr)", val: function (r) { return r.name; }, html: function (r) { return F.bold(r.name || T("jl.fl.m.noname")); } },
        { id: "s", label: "jl.fl.m.col.state", tip: "tip.jl.fl.m.col.state", w: function (x) { return x < 620 ? "84px" : "116px"; }, val: state, html: function (r) { return U.esc(state(r)); } },
        { id: "at", min: 760, label: "jl.fl.m.col.at", tip: "tip.jl.fl.m.col.at", w: "minmax(0,1.6fr)", val: function (r) { return from(r) + dest(r).join(" ").trim() || null; }, html: where },
        { id: "fac", min: 940, label: "jl.fl.m.col.fac", tip: "tip.jl.fl.m.col.fac", w: "minmax(0,1.1fr)", val: function (r) { return r.fac || null; }, html: function (r) { return U.esc(r.fac); } },
        { id: "i", min: 1080, label: "jl.fl.m.col.inf", tip: "tip.jl.fl.m.col.inf", w: "76px", val: function (r) { return infl(r).length || null; }, html: function (r) { return U.esc(infl(r)); } },
        { id: "n", num: true, min: 520, cls: "fl-cr", label: "jl.fl.m.col.pay", tip: "tip.jl.fl.m.col.pay", w: "104px", val: pay, html: paid },
        { id: "t1", min: 860, desc: true, label: "jl.fl.m.col.end", tip: "tip.jl.fl.m.col.end", cls: "jh-time", w: "146px", val: function (r) { return r.m.t1 || null; }, html: function (r) { return r.m.t1 ? '<i class="jh-d">' + U.esc(F.dt(r.m.t1)) + '</i><i class="jh-t">' + F.hm(r.m.t1) + "</i>" : ""; } }];
    },
    // when the next open one runs out: then the numbers are made anew
    due: function (rows) { return rows.reduce(function (d, r) { var e = r.s === "open" && (r.a.end || r.m.runs) || 0; return e && (!d || e < d) ? e : d; }, 0); },
    note: function (v, R, rows) { var n = 0; if (v === "all") rows.forEach(function (r) { if (r.s === "op") n++; }); return T(v === "op" ? "jl.fl.m.note.op" : v === "gone" ? "jl.fl.m.note.gone" : "jl.fl.m.note") + (n ? " " + T("jl.fl.m.note.ops", { n: U.n(n) }) : ""); },
    tiles: function (rows) {
      var c = { done: 0, failed: 0, given: 0, open: 0, gone: 0 }, cr = 0, gave = 0, gn = 0, pn = 0, next = 0, now = Date.now() / 1000;
      rows.forEach(function (r) { var s = r.s === "over" ? "gone" : r.s; if (s in c) c[s]++; if (r.s === "done") { if (r.e.pay) { cr += r.e.pay; pn++; } if (r.gave) { gave += r.gave; gn++; } } var e = r.a.end || r.m.runs || 0; if (r.s === "open" && e > now && (!next || e < next)) next = e; });
      var all = c.done + c.failed + c.given;
      return [[U.n(c.done), T("jl.fl.m.t.done"), all ? T("jl.fl.m.t.done.s", { p: F.dec(c.done / all * 100, 0) }) : "", T("tip.jl.fl.m.t.done")],
        [U.n(c.failed), T("jl.fl.m.t.failed"), T("jl.fl.m.t.failed.s", { n: U.n(c.given) }), T("tip.jl.fl.m.t.failed")],
        [U.n(c.open), T("jl.fl.m.t.open"), next ? T("jl.fl.m.t.open.s", { x: F.dt(next) }) : c.gone ? T("jl.fl.m.t.gone.s", { n: U.n(c.gone) }) : "", T("tip.jl.fl.m.t.open")],
        [F.short(cr), T("jl.fl.m.t.cr"), T("jl.fl.m.t.cr.s", { n: U.n(pn) }), T("tip.jl.fl.m.t.cr", { c: F.cr(cr) })],
        [F.short(gave), T("jl.fl.m.t.don"), T("jl.fl.m.t.don.s", { n: U.n(gn) }), T("tip.jl.fl.m.t.don", { c: F.cr(gave) })]];
    }
  });
})();
