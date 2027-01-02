"use strict";
// THE MINING PAGE (0.9.89): Surface, Laser and Core Mining. One press of a button asks (mine-ask.js), the answer stands in lines (mine-answer.js), the sphere and two short lists (mine-say.js,
// mine-sphere.js). Opening the page asks Spansh nothing. While it shows, the newest Journal is looked at every 3 seconds (mine_here): where you are, your power, a ring you
// probed just now. When the page is left nothing runs.
(function () {
  if (!window.GVC || !window.GVMineCalc) return;
  var C = window.GVMineCalc, S = window.GVMineSay, h = GVC.h, mk = h.mk, T = null, el = null, here = null, hereRev = 0, polling = 0, tick = 0;
  var POWERS = ["A. Lavigny-Duval", "Aisling Duval", "Archon Delaine", "Denton Patreus", "Edmund Mahon", "Felicia Winters", "Jerome Archer", "Li Yong-Rui", "Nakato Kaine", "Pranav Antal", "Yuri Grom", "Zemina Torval"];
  var KINDS = ["surface", "laser", "core"], REASONS = ["credits", "acquire", "reinforce", "undermine"], RANGES = [15, 30, 60, 100];
  var F = { kind: "surface", reason: "credits", power: "", range: 30, least: 500, large: false, carriers: false, more: false, tons: 0 };   // what the player chose last (kept)
  var form = { system: "", id: 0, typed: false, good: { surface: "", laser: "", core: "" } }, ans = {}, sel = {}, around = {}, sort = "best";
  try { var kept = JSON.parse(localStorage.getItem("gv_mine") || "{}"); Object.keys(F).forEach(function (k) { if (typeof kept[k] === typeof F[k]) F[k] = kept[k]; }); if (KINDS.indexOf(F.kind) < 0) F.kind = "surface"; if (REASONS.indexOf(F.reason) < 0) F.reason = "credits"; if (RANGES.indexOf(F.range) < 0) F.range = 30; } catch (e) { }
  function keep() { try { localStorage.setItem("gv_mine", JSON.stringify(F)); } catch (e) { } }
  function tr(k, v) { return h.tr(k, v); }
  function call(n, a) { return h.invoke(n, a); }
  function btn(key, cls, fn) { var b = mk("button", "btn " + (cls || ""), tr("mine." + key)); b.type = "button"; h.tip(b, "tip.mine." + key); b.onclick = fn; return b; }
  function power() { return F.power || (here && here.power) || ""; }
  function shows() { return !!el && GVC.onScreen(el.root) && document.visibilityState === "visible"; }
  function A() { return ans[F.kind]; }

  // ---- the form ----
  function field(key, ctl, cls) { var l = mk("label", "mn-f " + (cls || "")); l.appendChild(mk("small", null, tr("mine.f." + key))); l.appendChild(ctl); h.tip(ctl, "tip.mine.f." + key); return l; }
  function option(s, v, t) { var o = mk("option", null, t); o.value = v; s.appendChild(o); }
  function build(p) {
    var root = mk("div", "mn"); el = { root: root }; p.appendChild(root);
    var tabs = mk("div", "tabs mn-tabs"); tabs.setAttribute("role", "tablist"); root.appendChild(tabs);
    el.tabs = KINDS.map(function (k) {
      var b = mk("button", "tab", tr("mine.tab." + k)); b.type = "button"; b.setAttribute("role", "tab"); h.tip(b, "tip.mine.tab." + k); b.onclick = function () { F.kind = k; keep(); goods(); draw(); }; tabs.appendChild(b); return [k, b];
    });
    tabs.onkeydown = function (e) { var d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0; if (!d) return; var i = (KINDS.indexOf(F.kind) + d + 3) % 3; el.tabs[i][1].click(); el.tabs[i][1].focus(); };

    var c = h.card("", root); c.classList.add("mn-ask"); var g = mk("div", "mn-form"); c.appendChild(g);
    // the system, with names offered while typing
    var sw = mk("div", "mn-f mn-sys"); sw.appendChild(mk("small", null, tr("mine.f.system"))); var line = mk("div", "mn-line"); sw.appendChild(line);
    el.sys = mk("input", "txt"); el.sys.type = "text"; el.sys.autocomplete = "off"; el.sys.spellcheck = false; el.sys.maxLength = 80; el.sys.value = form.system; el.sys.setAttribute("aria-label", tr("mine.f.system")); h.tip(el.sys, "tip.mine.f.system"); line.appendChild(el.sys);
    el.me = btn("here", "sm ghost", function () { if (here && here.sys) { form.typed = false; setSystem(here.sys.name, here.sys.id); draw(); } }); line.appendChild(el.me); g.appendChild(sw);
    names(el.sys, sw);
    el.good = mk("select", "sel"); el.good.onchange = function () { form.good[F.kind] = el.good.value; }; g.appendChild(field("good", el.good));
    // the reason
    var rw = mk("div", "mn-f"); rw.appendChild(mk("small", null, tr("mine.f.reason"))); var seg = mk("div", "mn-seg"); seg.setAttribute("role", "radiogroup"); seg.setAttribute("aria-label", tr("mine.f.reason")); rw.appendChild(seg); g.appendChild(rw);
    el.reason = REASONS.map(function (r) { var b = mk("button", null, tr("mine.r." + r)); b.type = "button"; b.setAttribute("role", "radio"); h.tip(b, "tip.mine.r." + r); b.onclick = function () { F.reason = r; keep(); draw(); }; seg.appendChild(b); return [r, b]; });
    seg.onkeydown = function (e) { var d = /Right|Down/.test(e.key) ? 1 : /Left|Up/.test(e.key) ? -1 : 0; if (!d) return; e.preventDefault(); var i = (REASONS.indexOf(F.reason) + d + 4) % 4; el.reason[i][1].click(); el.reason[i][1].focus(); };
    el.power = mk("select", "sel"); option(el.power, "", ""); POWERS.forEach(function (x) { option(el.power, x, x); }); el.power.onchange = function () { F.power = el.power.value; keep(); draw(); }; el.powerF = field("power", el.power); g.appendChild(el.powerF);
    el.state = mk("p", "note mn-state"); c.appendChild(el.state);

    el.acts = mk("div", "mn-acts"); c.appendChild(el.acts);
    var more = mk("button", "btn sm ghost", ""); more.type = "button"; h.tip(more, "tip.mine.more"); el.more = more; more.onclick = function () { F.more = !F.more; keep(); draw(); };
    el.opts = mk("div", "mn-form mn-opts"); c.appendChild(more); c.appendChild(el.opts);
    var ra = mk("select", "sel"); RANGES.forEach(function (n) { option(ra, String(n), tr("mine.ly", { n: n })); }); ra.value = String(F.range); ra.onchange = function () { F.range = +ra.value; keep(); }; el.range = ra; el.opts.appendChild(field("range", ra));
    var le = mk("select", "sel"); [2, 100, 500, 1000, 5000].forEach(function (n) { option(le, String(n), n < 3 ? tr("mine.f.any") : tr("mine.t", { n: S.num(n) })); }); le.value = String(F.least); if (!le.value) le.value = "500"; le.onchange = function () { F.least = +le.value; keep(); }; el.opts.appendChild(field("least", le));
    [["large", "mine.f.large"], ["carriers", "mine.f.carriers"]].forEach(function (o) {
      var b = mk("button", "sw"); b.type = "button"; b.setAttribute("role", "switch"); b.setAttribute("aria-checked", String(!!F[o[0]])); b.setAttribute("aria-label", tr(o[1])); h.tip(b, "tip." + o[1]);
      b.onclick = function () { F[o[0]] = !F[o[0]]; b.setAttribute("aria-checked", String(F[o[0]])); keep(); };
      var l = mk("div", "mn-f mn-swf"); l.appendChild(mk("small", null, tr(o[1]))); l.appendChild(b); el.opts.appendChild(l);
    });

    // the tonnes on board: the game's own file says them, a number typed here goes before it
    var to = mk("input", "txt"); to.type = "text"; to.inputMode = "numeric"; to.autocomplete = "off"; to.maxLength = 5; to.value = F.tons ? String(F.tons) : ""; to.placeholder = tr("mine.f.tons.auto"); to.setAttribute("aria-label", tr("mine.f.tons")); to.oninput = function () { F.tons = Math.min(99999, parseInt(to.value.replace(/\D/g, ""), 10) || 0); keep(); again(); }; el.opts.appendChild(field("tons", to));
    el.sold = mk("div", "mn-soldbox"); root.appendChild(el.sold);
    el.out = mk("div", "mn-out"); root.appendChild(el.out);
    el.sphere = window.GVMineSphere({ pick: function (s) { sel[F.kind] = s.name; answer(); }, centre: centre });
    el.log = window.GVMineLog ? window.GVMineLog(root, { shows: shows, table: function () { return T; } }) : null;
    var foot = mk("p", "note", tr("mine.source")); root.appendChild(foot);
    goods(); draw();
  }

  /** The goods of this kind of mining, the usually dearest first */
  function goods() {
    if (!el || !T) return;
    el.good.textContent = ""; option(el.good, "", tr("mine.best"));
    C.goods(T, F.kind).forEach(function (g) { option(el.good, g, g); });
    el.good.value = form.good[F.kind];
  }
  /** The tonnes of a good to sell: typed, or what the ship's hold has */
  function tons(good) { return F.tons || (here && here.hold && good && T && here.hold[T.codeOf(good).toLowerCase()]) || 0; }
  /** The same answers with other tonnes: worked out again, nothing is asked */
  function again() { KINDS.forEach(function (k) { var a = ans[k]; if (a && !a.busy && !a.stopped && a.again && a.sys && a.good && a.rule && a.rule.ok) a.re(); }); if (el) answer(); }
  var soldT = 0;
  function sold() {
    if (!el || !T) return; clearTimeout(soldT); var w = window.GVMineAnswer.sold(T, here, Date.now()); el.sold.textContent = ""; if (!w) return;
    el.sold.appendChild(w); if (w.wait) soldT = setTimeout(function () { if (shows()) sold(); }, w.wait + 200);
  }
  function setSystem(n, id) { form.system = n || ""; form.id = id || 0; if (el && el.sys.value !== form.system) el.sys.value = form.system; }

  // ---- names offered in the system box: this computer's own at once, then with Spansh's (from 3 letters, after a pause) ----
  function names(inp, wrap) {
    var ul = mk("ul", "mn-names"), list = [], at = -1, sq = 0, timer = 0; ul.id = "mn-names"; ul.setAttribute("role", "listbox"); ul.setAttribute("aria-label", tr("mine.f.system")); ul.hidden = true; wrap.appendChild(ul);
    inp.setAttribute("role", "combobox"); inp.setAttribute("aria-autocomplete", "list"); inp.setAttribute("aria-controls", ul.id); inp.setAttribute("aria-expanded", "false");
    function offer(l) {
      if (l.length === 1 && l[0].v.toLowerCase() === inp.value.trim().toLowerCase()) { if (l[0].id) form.id = l[0].id; l = []; }
      var was = at >= 0 && list[at] ? list[at].v : ""; list = l; at = -1; ul.textContent = "";
      l.forEach(function (n, i) { var li = mk("li", null, n.v); li.id = "mn-n" + i; li.setAttribute("role", "option"); li.setAttribute("data-i", i); if (n.v === was) at = i; ul.appendChild(li); });
      ul.hidden = !l.length; inp.setAttribute("aria-expanded", l.length ? "true" : "false"); mark();
    }
    function mark() { [].forEach.call(ul.children, function (li, i) { li.setAttribute("aria-selected", i === at ? "true" : "false"); if (i === at && li.scrollIntoView) li.scrollIntoView({ block: "nearest" }); }); if (at >= 0) inp.setAttribute("aria-activedescendant", "mn-n" + at); else inp.removeAttribute("aria-activedescendant"); }
    function close() { clearTimeout(timer); sq++; offer([]); }
    function pick(i) { var n = list[i]; if (!n) return; setSystem(n.v, n.id); form.typed = true; close(); draw(); }
    inp.oninput = function () {
      form.typed = true; form.system = inp.value; form.id = 0; clearTimeout(timer); state();
      var q = inp.value.replace(/\s+/g, " ").trim(), me = ++sq; if (!q) { offer([]); return; }
      call("mine_names", { text: q, online: false, no: 0 }).then(function (l) { if (me === sq) offer(l || []); }).catch(function () { });
      if (q.length >= 3) timer = setTimeout(function () { if (!shows()) return; call("mine_names", { text: q, online: true, no: window.GVMineAsk.next() }).then(function (l) { if (me === sq && document.activeElement === inp) offer(l || []); }).catch(function () { }); }, 350);
    };
    inp.onkeydown = function (e) {
      if (!ul.hidden && (e.key === "ArrowDown" || e.key === "ArrowUp")) { e.preventDefault(); at = (at + (e.key === "ArrowDown" ? 1 : at < 0 ? 0 : -1) + list.length) % list.length; mark(); }
      else if (e.key === "Escape" && !ul.hidden) { e.preventDefault(); e.stopPropagation(); close(); }
      else if (e.key === "Enter") { e.preventDefault(); if (at >= 0) pick(at); else { close(); var b = el.acts.querySelector("button"); if (b) b.click(); } }
    };
    inp.onblur = close;
    ul.onmousedown = function (e) { var li = e.target.closest("li"); e.preventDefault(); if (li) pick(+li.getAttribute("data-i")); };
  }

  // ---- asking ----
  function ask(dir, force) {
    var from = form.system.replace(/\s+/g, " ").trim(), k = F.kind;
    if (!T) { h.toast(tr("mine.err.table")); return; }
    halt();                                                // (a new question ends one that still runs, an empty box too)
    if (!from) { ans[k] = { q: { dir: dir, reason: F.reason }, err: "name", busy: false, places: [], sales: [], notes: [] }; answer(); el.sys.focus(); return; }
    if (F.reason !== "credits" && !power() && dir !== "look") { ans[k] = { q: { dir: dir, reason: F.reason }, err: "power", busy: false, places: [], sales: [], notes: [] }; answer(); el.power.focus(); return; }
    var q = { kind: k, dir: dir, reason: F.reason, power: power(), from: from, id: form.id, good: form.good[k], range: F.range, least: F.least, large: F.large, carriers: F.carriers, tons: tons };
    delete sel[k];
    window.GVMineAsk.run(T, q, function () { return here; }, !!force, function (a) { ans[k] = a; if (a.sys && form.system === from && a.sys.name !== from) setSystem(a.sys.name, a.sys.id); state(); if (el && k === F.kind) answer(); });
  }
  /** The question that runs is stopped: nothing more is asked, and its tab says so (half an answer must not read as "none") */
  function halt() { window.GVMineAsk.stop(); KINDS.forEach(function (o) { if (ans[o] && ans[o].busy) { ans[o].busy = false; ans[o].stopped = true; } }); }
  function centre(s) { form.typed = true; setSystem(s.name, s.id); var a = A(), d = a && a.q ? a.q.dir : "mine"; draw(); ask(F.reason === "acquire" ? (s.state === "Unoccupied" ? "sell" : "mine") : d === "look" ? "look" : d); }

  // ---- drawing ----
  function draw() {
    if (!el) return;
    el.tabs.forEach(function (t) { var on = t[0] === F.kind; t[1].classList.toggle("on", on); t[1].setAttribute("aria-selected", String(on)); t[1].tabIndex = on ? 0 : -1; });
    el.reason.forEach(function (r) { var on = r[0] === F.reason; r[1].setAttribute("aria-checked", String(on)); r[1].tabIndex = on ? 0 : -1; });
    el.powerF.hidden = F.reason === "credits"; el.power.options[0].textContent = here && here.power ? tr("mine.f.power.mine", { p: here.power }) : tr("mine.f.power.none"); el.power.value = F.power;
    el.opts.hidden = !F.more; el.more.textContent = tr(F.more ? "mine.less" : "mine.more"); el.more.setAttribute("aria-expanded", String(F.more)); el.range.disabled = F.reason === "acquire";
    el.me.disabled = !(here && here.sys && here.sys.name);
    el.acts.textContent = "";
    var both = F.reason === "reinforce" || F.reason === "undermine";
    (both ? [["one", "mine"], ["onenear", "near"]] : [["do", "mine"], ["dosell", "sell"]].concat(F.reason === "credits" ? [["near", "near"]] : [])).forEach(function (b, i) { el.acts.appendChild(btn(b[0], i < 2 ? "go map" : "", function () { ask(b[1]); })); });
    if (F.kind !== "surface") el.acts.appendChild(btn("look", "", function () { ask("look"); })); else el.acts.appendChild(btn("lookb", "", function () { ask("look"); }));
    state(); answer();
  }
  /** what is known about the system in the box, without asking anything */
  function state() {
    var n = form.system.trim().toLowerCase(), s = null, me = here && here.sys && here.sys.name && here.sys.name.toLowerCase() === n;
    // (an answer knows Spansh and the Journal, the newer of both)
    KINDS.forEach(function (k) { var a = ans[k]; if (!s && a && a.sys && a.sys.name.toLowerCase() === n) s = a.sys; }); if (!s && me && here.sys.state) s = here.sys;
    el.state.textContent = !n ? tr("mine.state.empty") : (me ? tr("mine.state.me") + " " : "") + (s ? tr("mine.state.is", { s: S.whose(s) }) : tr("mine.state.ask"));
  }
  function para(key, v, cls) { return mk("p", "note " + (cls || ""), tr(key, v)); }
  var ERR = { down: 1, unknown: 1, name: 1, power: 1, nogood: 1, nomarket: 1, newsys: 1 };

  function answer() {
    if (!el) return;
    var a = A(), W = window.GVMineAnswer, out = el.out, k = F.kind, foc = document.activeElement && out.contains(document.activeElement) ? document.activeElement.getAttribute("data-k") : null;
    out.textContent = ""; if (!a) { out.appendChild(para("mine.start." + k, null, "mn-start")); return; }
    var c = h.card("", out), q = a.q, b = a.best || {}; c.classList.add("mn-ans"); c.setAttribute("aria-live", "polite"); c.setAttribute("aria-busy", String(!!a.busy));
    if (a.stopped) { c.appendChild(mk("p", "mn-say", tr("mine.stopped"))); var sa = mk("div", "mn-acts"); sa.appendChild(keyed(btn("again", "sm", function () { setSystem(q.from, q.id); form.typed = true; ask(q.dir); }), "again")); c.appendChild(sa); return; }
    if (a.err === "rule") c.appendChild(mk("p", "mn-say", tr("mine.why." + a.rule.why, { sys: a.sys.name, power: q.power })));
    else if (a.err && !((a.err === "down" || a.err === "newsys") && (b.place || b.sale || a.places.length))) c.appendChild(mk("p", "mn-say", tr("mine.err." + (ERR[a.err] ? a.err : "down"), { sys: q.from })));
    else if (q.dir === "look") c.appendChild(mk("p", "mn-say", a.busy ? tr("mine.busy") : tr("mine.look." + (k === "surface" ? "bodies" : "rings"), { sys: a.sys.name })));
    else if (W.can(a)) c.appendChild(W.lines(a, here)); else c.appendChild(S.sentence(a));
    if (b.place && a.err !== "rule") c.appendChild(mk("p", "mn-sure", S.sure(T, b.place)));
    if (q.dir !== "look") { var nx = W.next(a); if (nx) c.appendChild(nx); }
    var al = W.goods(a, function (g) { if (a.show(g)) { delete sel[k]; answer(); } });
    if (al) c.appendChild(al); else if ((a.compared || []).length) c.appendChild(para(a.busy ? "mine.cmp.busy" : a.compared.length > 1 ? "mine.cmp" : "mine.cmp.one", { list: a.compared.join(", ") }));
    (a.notes || []).forEach(function (n) { c.appendChild(para("mine.note." + n, null, "warn")); });
    if (a.power) nearest(c, a.power);
    if (a.err !== "rule" && b.place && b.place.kind === "body") { var acts = mk("div", "mn-acts"); c.appendChild(acts); acts.appendChild(keyed(btn("wp", "sm", function (e) { wp(b.place, e.currentTarget); }), "wp")); }
    if (a.t) { var f = mk("p", "note mn-age", (a.old ? tr("mine.stale", { ago: S.ago(a.t) }) : tr("mine.asked", { ago: S.ago(a.t) })) + " "); if (a.old) f.classList.add("warn"); if (!a.busy) { var r = btn("again", "sm ghost", function () { ask(q.dir, true); }); f.appendChild(keyed(r, "again")); } c.appendChild(f); }
    if (a.sys && a.err !== "rule" && !(q.dir === "look" && k !== "surface")) lists(out, a);   // (what is in the rings of one system stands ring by ring below)
    if (a.power && a.err === "rule") map(out, a);
    if (a.sys && k !== "surface" && (q.dir === "look" || q.dir === "mine")) { var rc = h.card("mine.ringsof", out); rc.appendChild(mk("p", "note", a.sys.name)); rc.appendChild(S.rings(T, a.sys)); }
    if (foc) { var fe = out.querySelector('[data-k="' + (window.CSS && CSS.escape ? CSS.escape(foc) : foc) + '"]'); if (fe) fe.focus({ preventScroll: true }); }
  }
  function keyed(b, k) { b.setAttribute("data-k", k); return b; }
  function wp(p, back) { GVMineWp.add({ system: p.sys.name, body: p.key, mined: p.good }, back); }

  /** the nearest Fortified and Stronghold of the player's power, and whether they reach this system */
  function nearest(c, P) {
    var ul = mk("ul", "mn-near"); ["Fortified", "Stronghold"].forEach(function (st) {
      if (!(st in P)) return; var x = P[st], li = mk("li");
      if (!x) li.textContent = tr("mine.near.none", { st: S.state(st) });
      else { li.appendChild(mk("span", null, tr(x.reaches ? "mine.near.yes" : "mine.near.no", { st: S.state(st), sys: x.sys.name, ly: S.ly(x.ly), n: C.REACH[st] }) + " ")); li.appendChild(keyed(btn("centre", "sm ghost", function () { centre(x.sys); }), "near" + st)); }
      ul.appendChild(li);
    });
    c.appendChild(ul);
  }
  /** all systems of the answer as points of the sphere */
  function points(a) {
    var m = {}, l = [], b = a.best || {};
    function at(s) { if (!m[s.name]) { m[s.name] = { sys: s, centre: s.name === a.sys.name, mine: 0, sale: 0 }; l.push(m[s.name]); } return m[s.name]; }
    at(a.sys); a.places.forEach(function (p) { at(p.sys).mine++; }); a.sales.forEach(function (s) { at(s.sys).sale++; });
    if (a.power) ["Fortified", "Stronghold"].forEach(function (st) { if (a.power[st]) at(a.power[st].sys).base = true; });
    if (b.place) at(b.place.sys).top = true; if (b.sale) at(b.sale.sys).top = true;
    return l;
  }
  function map(out, a) {
    var pts = points(a); if (pts.length < 2 || a.sys.x == null) return null;
    var w = mk("div", "card mn-map"); out.appendChild(w); w.appendChild(el.sphere.root);
    el.sphere.show(a.sys, pts, a.q.reason === "acquire" ? [20, 30] : [Math.min(20, F.range), F.range].filter(function (x, i, l) { return l.indexOf(x) === i; }), tr("mine.sphere", { n: pts.length, sys: a.sys.name })); el.sphere.select(sel[a.q.kind] || "");
    var side = mk("div", "mn-side"); w.appendChild(side); system(side, a, pts); return w;
  }
  /** the card of the chosen system (nothing is asked for it) */
  function system(side, a, pts) {
    var n = sel[a.q.kind], p = pts.filter(function (x) { return x.sys.name === n; })[0];
    var leg = mk("div", "mn-leg"); [["m", "mine.leg.mine"], ["s", "mine.leg.sell"], ["b", "mine.leg.both"]].concat(a.power ? [["p", "mine.leg.base"]] : []).forEach(function (x) { var i = mk("span", "mn-l" + x[0], tr(x[1])); leg.appendChild(i); });
    if (!p) { side.appendChild(para("mine.pick")); side.appendChild(leg); return; }
    side.appendChild(mk("h3", null, p.sys.name)); side.appendChild(mk("p", "note", S.whose(p.sys) + (p.centre ? "" : " · " + S.ly(C.dist(a.sys, p.sys)))));
    a.places.filter(function (x) { return x.sys.name === n; }).slice(0, 4).forEach(function (x, i) { side.appendChild(mk("p", "mn-one", x.good + ": " + x.key + (x.kind === "ring" ? (x.n ? " ×" + S.num(x.n) : "") : x.share ? " " + x.share + "%" : ""))); if (x.kind === "body" && !i) side.appendChild(keyed(btn("wp", "sm ghost", function (e) { wp(x, e.currentTarget); }), "wp" + x.key + x.good)); });
    a.sales.filter(function (x) { return x.sys.name === n; }).slice(0, 3).forEach(function (x) { side.appendChild(mk("p", "mn-one", x.st.name + ": " + tr("mine.cr", { n: S.num(x.price) }) + ", " + tr("mine.t", { n: S.num(x.demand) }))); });
    var b = mk("div", "mn-acts"); b.appendChild(keyed(btn("go", "sm", function () { GVMineWp.go(p.sys.name, ""); }), "sgo")); if (!p.centre) b.appendChild(keyed(btn("centre", "sm", function () { centre(p.sys); }), "scentre")); side.appendChild(b);
    // (asked for any system, whatever the reason of the question was)
    var w = power(), id = w + "|" + n, got = around[id];
    if (w && got) nearest(side, got); else if (w) side.appendChild(keyed(btn("reach", "sm ghost", function () { got = around[id] = {}; var t = function () { if (el) answer(); }; t(); window.GVMineAsk.near(p.sys, w, got, t).catch(function (e) { delete around[id]; if (e !== "stop") { h.toast(tr("mine.err.down")); t(); } }); }), "reach"));
    side.appendChild(leg);
  }
  function lists(out, a) {
    map(out, a); var k = a.q.kind, two = mk("div", "mn-two"); out.appendChild(two);
    function list(key, rows, total) {
      if (!rows.length) return; var c = h.card(key, two), ul = mk("div", "mn-list"); c.appendChild(ul); rows.forEach(function (r) { ul.appendChild(r); });
      if (total > rows.length) c.appendChild(para("mine.more.n", { n: S.num(total - rows.length) })); return c;
    }
    // (a row is a button, so its Copy stands beside it)
    function row(r, name, k) { var w = mk("div", "mn-rw"); w.appendChild(r); w.appendChild(window.GVMineAnswer.copy(name, "", k)); return w; }
    function press(name, id) { return function () { sel[k] = sel[k] === name ? "" : name; answer(); }; }
    var pl = a.places.slice(); if (sort === "near") pl.sort(function (x, y) { return (C.dist(a.sys, x.sys) || 0) - (C.dist(a.sys, y.sys) || 0) || (x.ls || 0) - (y.ls || 0); });
    var look = a.q.dir === "look", max = look ? 40 : 12;
    var c = list(look ? "mine.l.all" : "mine.l.mine", pl.slice(0, max).map(function (p, i) { var r = keyed(S.placeRow(p, a.sys, sel[k] === p.sys.name, look), "p" + i); if (look) r.querySelector("b").textContent = p.good + ": " + p.key; r.addEventListener("click", press(p.sys.name)); return look ? r : row(r, p.sys.name, "pc" + i); }), pl.length);
    if (c && !look) said(c, "mine");
    if (c && pl.length > 1 && !look) { var o = mk("select", "sel mn-sort"); [["best", "mine.o.best"], ["near", "mine.o.near"]].forEach(function (x) { option(o, x[0], tr(x[1])); }); o.value = sort; h.tip(o, "tip.mine.sort"); o.setAttribute("aria-label", tr("mine.sort")); o.onchange = function () { sort = o.value; answer(); }; c.insertBefore(keyed(o, "sort"), c.children[1]); }
    var d = look ? null : list("mine.l.sell", a.sales.slice(0, 12).map(function (s, i) { var r = keyed(S.saleRow(s, a.sys, a.q.reason === "acquire", sel[k] === s.sys.name, a.tons ? a.tons(a.good) : 0), "s" + i); r.addEventListener("click", press(s.sys.name)); return row(r, s.sys.name, "sc" + i); }), a.sales.length); if (d) said(d, "sell");
    function said(c, side) { var t = S.seen(a, side); if (t) c.appendChild(mk("p", "note", t)); }
    if (!two.children.length) two.remove(); else if (!look) out.appendChild(para("mine.from", { sys: a.sys.name }, "mn-start"));
  }

  // ---- the newest Journal, while the page shows ----
  var hold;
  function look() {
    if (polling || !shows()) return; polling = Date.now();
    call("mine_here", { rev: hereRev }).then(function (r) {
      polling = 0; if (!r || r.same) return;
      var first = !here, was = here && here.power; here = r; hereRev = r.rev; C.means(r.means); if (JSON.stringify(r.hold) !== hold) { hold = JSON.stringify(r.hold); if (!F.tons) again(); } sold();
      if (!form.typed && r.sys && r.sys.name && r.sys.name !== form.system) { setSystem(r.sys.name, r.sys.id); }
      var ch = false; KINDS.forEach(function (k) { var a = ans[k]; if (a && a.sys && !a.stopped && C.live(a.sys, (a.rows || []).map(function (x) { return x.body; }), r)) { ch = ch || k === F.kind; if (a.q.dir === "look") a.places = C.placesIn(T, k, a.sys, a.sys.bodies, ""); else if (a.again && a.rule && a.rule.ok && a.good) a.again(); } });
      if (first || was !== r.power) draw(); else { state(); el.me.disabled = !(r.sys && r.sys.name); if (ch) answer(); }
    }).catch(function () { polling = 0; });
  }
  /** the page was opened (app.js go) */
  function show() {
    open = true; start(); clearInterval(tick); tick = setInterval(look, 3000);
    look(); if (el && el.log) el.log.show();
  }
  function left() {
    if (!open) return; open = false; clearInterval(tick); tick = 0; var was = A() && A().busy; halt();
    if (el) { if (was) answer(); if (el.log) el.log.left(); }
  }
  document.addEventListener("visibilitychange", function () { if (!open) return; if (document.visibilityState === "visible") show(); else { clearInterval(tick); tick = 0; } });
  // The page is built, and the tables are read, at the first opening: the start of the app has nothing of it. A new language builds it again.
  var pane = null, open = false;
  function start() {
    if (!pane || el && el.pane === pane && pane.contains(el.root)) return;
    build(pane); el.pane = pane;
    if (!T) import("./minetable.js").then(function (m) { T = m; if (el) { goods(); draw(); } }, function () { if (el) el.out.appendChild(para("mine.err.table", null, "warn")); });
  }
  GVC.add("mining", function (p) { pane = p; if (open || el) start(); });
  window.GVMine = { show: show, left: left, state: function () { return { F: F, form: form, ans: ans, here: here, sphere: el && el.sphere.state() }; } };
})();
