"use strict";
// GRAVITAS Detailed Logbook, the FIGURES: blocks of numbers that stand on the one page between the search box and the list, when the question is about them.
// Typing "merits" shows the block of jl-merits.js, the lines it comes from are the list under it. There are no tabs and no pages beside the list.
// A block registers itself: D.page.add({ id, box, words, kinds, show(), hide(), state(dir), news(), relang() }).
//   box = its element in index.html (hidden at first), words = a language key: the words that bring it, separated by commas (the English ones always work too, `en`),
//   kinds = event names that bring it when they are chosen. jl.fig.<id> and tip.jl.fig.<id> = its name on the button beside the box.
//   show / hide = it comes on the screen or leaves it, whatever the reason (another question, another tab, the window minimised): it asks Rust only between the two.
//   news = the list has new lines: the block may look at once. This file only decides which blocks are shown.
(function () {
  var D = window.JLD, T = D.T, P = D.page = {}, figs = {}, order = [], want = {}, live = {}, st = null;

  P.add = function (p) { figs[p.id] = p; order.push(p.id); };
  P.list = function () { return order.slice(); };
  P.on = function (id) { return !!live[id]; };
  // the words that bring a block. A typed word brings it from its fourth letter on ("meri"), or when it goes on after it ("merits:")
  function brings(f, words, kinds) {
    if ((f.kinds || []).some(function (k) { return kinds.indexOf(k) >= 0; })) return true;
    var t = (f.words ? T(f.words) + "," : "") + (f.en || ""); t = t.toLowerCase().split(",").map(function (x) { return x.trim(); }).filter(Boolean);
    return words.some(function (w) { w = w.toLowerCase(); return w.length > 3 && t.some(function (x) { return x.indexOf(w) === 0 || w.indexOf(x) === 0; }); });
  }
  // Is this typed word the name of a block? Then it calls that block and narrows none of the others ("combat credits" shows both, whole)
  P.brings = function (word) { return order.some(function (id) { return brings(figs[id], [word], []); }); };
  // The question as the LIST reads it. The name of a block (its button's text or word, or one of its words, whole) is not looked for as text: the list shows the kinds of
  // line that block counts (D.figs, from Rust), the other words narrow it as always. Only whole names: "CombatBond" and "meri" stay words. `lit`: these words are meant as text.
  // -> words, kinds: what the list looks for. blocks: whose lines it shows, sure: their kinds are known (else the list is not narrowed). calls: the typed words that are names
  // of blocks (`text`: they are looked for as text). Events the player chose go before the kinds of a block
  function names(id) { return ("jl.fig." + id + "," + "jl.fig.word." + id + "," + (figs[id].words || "")).split(",").map(function (k) { return k ? T(k) : ""; }).concat(figs[id].en || "").join(",").toLowerCase().split(",").map(function (x) { return x.trim(); }).filter(function (x) { return x.length > 3; }); }
  P.read = function (q) {
    var o = { words: [], kinds: q.kinds, blocks: [], sure: false, calls: [], text: false }, lit = q.lit || [], own = {}, set = {};
    q.words.forEach(function (w) {
      var x = w.toLowerCase().replace(/[.,:;!?]+$/, ""), ids = order.filter(function (id) { return (own[id] || (own[id] = names(id))).indexOf(x) >= 0; });
      if (!ids.length) { o.words.push(w); return; } o.calls.push(w); ids.forEach(function (id) { if (o.blocks.indexOf(id) < 0) o.blocks.push(id); });
      if (lit.indexOf(w) >= 0) { o.words.push(w); o.text = true; }
    });
    if (!o.blocks.length || o.text) return o;
    o.sure = !q.kinds.length && o.blocks.every(function (id) { return D.figs && D.figs[id] && D.figs[id].length; });
    if (o.sure) { o.blocks.forEach(function (id) { D.figs[id].forEach(function (k) { set[k] = 1; }); }); o.kinds = Object.keys(set); }
    return o;
  };
  // the question on the page: which blocks belong to it
  P.ask = function (words, kinds) { want = {}; order.forEach(function (id) { if (brings(figs[id], words, kinds)) want[id] = 1; }); };
  // jl-ui.js says after every look and every question: is the list on the screen, and what is there to show
  P.state = function (shown, dir) {
    st = dir; var ready = shown && dir.enabled !== false && dir.got && !!dir.n;
    order.forEach(function (id) {
      var f = figs[id], on = ready && !!want[id], b = document.getElementById(f.box); if (b && shown && b.hidden === on) b.hidden = !on;
      if (live[id] && !on) { delete live[id]; if (f.hide) f.hide(); } else if (!live[id] && on) { live[id] = 1; f.show(); }
      if (live[id] && f.state) f.state(dir);
    });
  };
  P.news = function () { for (var id in live) if (figs[id].news) figs[id].news(); };
  // opens a line in the reading room. A Journal this window has not heard of yet (the game has just begun it) is asked for first
  P.openLine = function (name, line, o, tries) {
    var i = D.byName ? D.byName[name] : null, x = o || {}; x.line = line;
    if (i != null) { window.JLROOM.open(i, x); return; }
    if ((tries || 0) > 12 || !D.shown()) return; if (!tries) D.pull(); setTimeout(function () { P.openLine(name, line, o, (tries || 0) + 1); }, 250);
  };
  P.dir = function () { return st; };
  P.relang = function () { order.forEach(function (id) { if (figs[id].relang) figs[id].relang(); }); };
})();
