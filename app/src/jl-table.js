"use strict";
// GRAVITAS Detailed Logbook, the shared table: one list for the page's own list (jl-history.js), the figures of merits, and whatever comes next.
// It draws only the rows that are seen, so four million rows cost as much as forty. Two kinds of content:
//   a list the page has    t.rows([...])            the table sorts it (a click on a heading) and filters it (t.filter(fn))
//   a list Rust has        source { get, need }     the page says how long it is (t.count) and hands over rows when they arrive (t.redraw). A row that may have
//                                                   changed gets `old: true`: it is asked for again and stays on the screen until the new one is there
// New rows come on top. A reader who has scrolled down, or whose mouse is over the list, keeps the row he is looking at in the same place; a note says how many
// came. Without that the list stays at its top and the new rows are simply there.
// How to use it: atlas/GRAVITAS_LogbookPages.md. Nothing here runs by itself: no timer, no request. The page shows, hides and feeds it.
(function () {
  var D = window.JLD, U = D.U, T = D.T, X = window.JLTABLE = {};
  // A browser cannot make a page as tall as four million rows. Up to TALL the list is as tall as its rows. A longer one is TALL high: its first and last EDGE pixels are
  // still one to one, only the middle is squeezed, and there a small move (wheel, finger) goes by rows and only the scroll bar jumps.
  var TALL = 6e6, EDGE = 1e6, SMALL = 2000, MORE = 8;

  X.make = function (host, o) {
    var t = {}, RH = o.row || 34, all = null, list = [], n = 0, src = o.source || null, fil = null, sort = null, rev = false, sel = -1, selKey = null, fresh = 0, held = false, over = false, dead = false;
    var V = 0, off = 0, mute = -1, lastS = 0, calm = 0, raf = 0, W = 0, HH = 0, put1 = [], pool = new Map(), cols = o.cols, vis = [];
    host.classList.add("jt");
    host.innerHTML = '<div class="jt-head" role="row"></div><button type="button" class="jt-new" hidden></button><div class="jt-view" tabindex="0" role="grid"><div class="jt-in"></div></div><div class="jt-none" hidden></div>';
    var head = host.children[0], pill = host.children[1], view = host.children[2], box = view.firstChild, none = host.children[3];

    /* ---------- where the list stands: V = pixels of rows above the window's edge, whatever the scroll bar says ---------- */
    function full() { return n * RH; }
    function tall() { return Math.min(full(), TALL); }
    function maxV() { return Math.max(0, full() - HH); }
    function toV(s) {   // scroll bar -> rows
      var A = tall(), F = full(); if (F <= TALL) return s;
      var a = A - HH, b = F - HH; if (s <= EDGE) return s; if (s >= a - EDGE) return b - (a - s);
      return EDGE + (s - EDGE) * (b - 2 * EDGE) / (a - 2 * EDGE);
    }
    function toS(v) {   // rows -> scroll bar
      var A = tall(), F = full(); if (F <= TALL) return v;
      var a = A - HH, b = F - HH; if (v <= EDGE) return v; if (v >= b - EDGE) return a - (b - v);
      return EDGE + (v - EDGE) * (a - 2 * EDGE) / (b - 2 * EDGE);
    }
    function put(v, keepBar) {   // the list stands at v
      V = Math.max(0, Math.min(maxV(), v));
      if (!keepBar) { var s = Math.round(toS(V)); if (Math.abs(view.scrollTop - s) >= 1) { view.scrollTop = s; } lastS = view.scrollTop; mute = lastS; }
      off = lastS - V; if (full() <= TALL) off = 0;
    }
    function onScroll() {
      var s = view.scrollTop, ds = s - lastS; if (s === mute) { mute = -1; if (!ds) { frame(); return; } }
      mute = -1; lastS = s;
      var squeezed = full() > TALL && s > EDGE && s < tall() - HH - EDGE;
      if (squeezed && Math.abs(ds) < SMALL) { V = Math.max(0, Math.min(maxV(), V + ds)); clearTimeout(calm); calm = setTimeout(function () { if (!dead) { put(V); frame(); } }, 180); }
      else V = Math.max(0, Math.min(maxV(), toV(s)));
      off = full() <= TALL ? 0 : s - V;
      if (held && V > RH / 2) held = held && Math.abs(ds) < 1;   // (the reader has scrolled himself)
      if (V < RH / 2 && fresh) { fresh = 0; note(); }
      frame();
    }
    function frame() { if (!raf) raf = requestAnimationFrame(function () { raf = 0; draw(); }); }

    /* ---------- rows ---------- */
    function at(i) { return rev && src ? n - 1 - i : i; }   // (place in the list on the screen -> place in the source, whose first row is the newest)
    function row(i) { return src ? src.get(at(i)) : list[i]; }
    function cells(r, i) {
      var h = "", k; for (k = 0; k < vis.length; k++) h += '<span class="jt-c ' + (vis[k].cls || "") + (vis[k].num ? " num" : "") + '" role="gridcell">' + vis[k].html(r, i) + '</span>';
      return h;
    }
    function fill(e, i) {
      var r = row(i); e._i = i; e._r = r;
      e.setAttribute("aria-rowindex", i + 2);
      if (!r) { if (e._w !== 1) { e._w = 1; e.className = "jt-row wait"; e.removeAttribute("title"); e.style.removeProperty("--rc"); e.innerHTML = '<i class="jt-w"></i>'; } }
      else {
        e._w = 0; e.className = "jt-row" + (o.rowCls ? " " + o.rowCls(r, i) : ""); e.innerHTML = cells(r, i);
        var c = o.colour ? o.colour(r) : ""; if (c) e.style.setProperty("--rc", c); else e.style.removeProperty("--rc");
        e.title = o.rowTip ? o.rowTip(r) : "";
        if (o.filled) put1.push(e);
      }
      if (i === sel) e.classList.add("cur");
    }
    function draw(again) {
      if (dead || !HH) return;
      if (view.scrollTop !== lastS && full() <= TALL) { lastS = view.scrollTop; V = lastS; }
      var a = Math.max(0, Math.floor(V / RH) - MORE), b = Math.min(n, Math.ceil((V + HH) / RH) + MORE), i, e, lack0 = -1, lack1 = -1, spare = [];
      pool.forEach(function (el, k) { if (k < a || k >= b) { spare.push(el); pool.delete(k); } });
      for (i = a; i < b; i++) {
        e = pool.get(i);
        if (!e) { e = spare.pop(); if (!e) { e = document.createElement("div"); e.setAttribute("role", "row"); box.appendChild(e); } pool.set(i, e); fill(e, i); }
        else if (again || e._i !== i || e._r !== row(i)) fill(e, i);   // (the row under it can be another one now, or gone)
        var y = i * RH + off; if (e._y !== y) { e._y = y; e.style.transform = "translateY(" + y + "px)"; }
        if (!e._r || src && e._r.old) { if (lack0 < 0) lack0 = i; lack1 = i; }   // (`old`: it stays as it is until the source has the new one)
      }
      spare.forEach(function (el) { el.remove(); });
      if (put1.length) { var done = put1; put1 = []; o.filled(done); }   // (the rows written just now, before they are painted: what has to be measured is measured once for all of them)
      if (src && lack0 >= 0) { var p = at(lack0), q = at(lack1); src.need(Math.min(p, q), Math.abs(q - p) + 1); }
    }
    // every row the list has moved by d places (rows came above it)
    function shift(d) {
      if (!d) return; var m = new Map(); pool.forEach(function (e, k) { e._i = k + d; m.set(k + d, e); }); pool = m;
      if (sel >= 0) sel += d;
    }
    function size() {
      box.style.height = tall() + "px"; view.setAttribute("aria-rowcount", n + 1);
      var e = n === 0; if (none.hidden !== !e) none.hidden = !e;
      if (e) { var h = o.empty ? o.empty() : ""; if (none._h !== h) { none._h = h; none.innerHTML = h; } }
      view.classList.toggle("nil", e);
    }
    function note() {
      var on = fresh > 0; if (pill.hidden === on) pill.hidden = !on;
      if (on) { var x = T(fresh === 1 ? "jt.new1" : "jt.new", { n: U.n(fresh) }); if (pill.textContent !== x) pill.textContent = x; pill.title = T("tip.jt.new"); }
    }
    // the list became `total` long with `front` new rows on top (what is on the screen moves down by them, or stays, see the head of this file)
    function grown(total, front) {
      var up = rev && src ? total - n - front : front, top = V < RH / 2 && !held, was = n; n = total; size();
      if (up) shift(up);
      if (up > 0 && was > 0 && (!top || over)) { if (top) held = true; put(V + up * RH); if (front > 0) { fresh += rev && src ? 0 : front; } }
      else if (up < 0) put(V + up * RH);
      else put(top ? 0 : V);
      note(); draw();
    }

    /* ---------- a list of the page's own: sorted, filtered ---------- */
    function key(r) { return o.key ? o.key(r) : r; }
    function order(a) {
      if (!sort) return a; var c = cols.filter(function (x) { return x.id === sort.id; })[0]; if (!c) return a;
      var f = c.val, d = sort.desc ? -1 : 1;
      return a.map(function (r, i) { return [f(r), i, r]; }).sort(function (x, y) {
        var p = x[0], q = y[0]; if (p == null || q == null) return p == null ? (q == null ? x[1] - y[1] : 1) : -1;   // (what is not known stands last, whichever way)
        var v = typeof p === "string" ? p.localeCompare(q) : p - q; return v ? v * d : x[1] - y[1];
      }).map(function (x) { return x[2]; });
    }
    function relist(top) {
      var first = Math.floor(V / RH), k = !top && list[first] ? key(list[first]) : null, sk = selKey, i, was = V, part = V - first * RH, hold = k != null && (V >= RH / 2 || over);
      list = order(fil ? all.filter(fil) : all.slice()); n = list.length; size(); sel = -1; pool.forEach(function (e) { e._i = -1; });
      var to = -1; for (i = 0; i < n; i++) { var x = key(list[i]); if (x === k) to = i; if (x === sk) sel = i; }
      if (hold && to >= 0) { if (was < RH / 2 && to > 0) held = true; if (to > first) fresh += to - first; put(to * RH + part); } else { put(top ? 0 : was); if (V < RH / 2) fresh = 0; }
      note(); draw(true);
    }

    /* ---------- the headings and the columns that fit ---------- */
    function heads() {
      vis = cols.filter(function (c) { return !c.min || W >= c.min; });
      host.style.setProperty("--jt-cols", vis.map(function (c) { return typeof c.w === "function" ? c.w(W) : c.w || "minmax(0,1fr)"; }).join(" "));
      head.innerHTML = vis.map(function (c) {
        var can = src ? !!c.time : !!c.val, on = src ? c.time : sort && sort.id === c.id, down = src ? !rev : on && sort.desc, tx = c.label ? T(c.label) : "";
        var tip = c.tip ? T(c.tip) : ""; if (can) tip += (tip ? " " : "") + T(src ? (rev ? "tip.jt.newest" : "tip.jt.oldest") : "tip.jt.sort");
        var ar = on ? '<i aria-hidden="true">' + (down ? "↓" : "↑") + '</i>' : "";
        return can ? '<button type="button" class="jt-h' + (c.num ? " num" : "") + (on ? " on" : "") + '" data-col="' + c.id + '" title="' + U.esc(tip) + '" aria-sort="' + (on ? down ? "descending" : "ascending" : "none") + '">' + U.esc(tx) + ar + '</button>'
          : '<span class="jt-h' + (c.num ? " num" : "") + '" title="' + U.esc(tip) + '">' + U.esc(tx) + '</span>';
      }).join("");
    }
    head.addEventListener("click", function (e) {
      var b = e.target.closest("button[data-col]"); if (!b) return; var id = b.dataset.col;
      if (src) { rev = !rev; pool.forEach(function (x) { x._i = -1; }); if (sel >= 0) sel = n - 1 - sel; fresh = 0; held = false; note(); heads(); put(0); draw(true); return; }
      var c = cols.filter(function (x) { return x.id === id; })[0];
      sort = { id: id, desc: sort && sort.id === id ? !sort.desc : !!(c.num || c.desc) }; heads(); fresh = 0; held = false; relist(true);
      var nb = head.querySelector('[data-col="' + id + '"]'); if (nb) nb.focus({ preventScroll: true });
    });

    /* ---------- mouse and keyboard ---------- */
    function open(i) { var r = row(i); if (r && o.open) { mark(i); o.open(r, at(i)); } }
    function mark(i) {
      var e = pool.get(sel); if (e) e.classList.remove("cur"); sel = i; e = pool.get(i); if (e) e.classList.add("cur");
      var r = i >= 0 ? row(i) : null; selKey = r && !src ? key(r) : null; view.setAttribute("aria-activedescendant", ""); view.removeAttribute("aria-activedescendant");
    }
    view.addEventListener("scroll", onScroll, { passive: true });
    view.addEventListener("click", function (e) { var r = e.target.closest(".jt-row"); if (r && r._i >= 0 && !(window.getSelection && String(getSelection()).length > 0 && getSelection().anchorNode && r.contains(getSelection().anchorNode))) open(r._i); });
    view.addEventListener("pointerenter", function (e) { over = e.pointerType !== "touch"; });
    view.addEventListener("pointerleave", function () { over = false; if (held) { held = false; t.top(); } });   // (the list had only waited for the mouse)
    pill.addEventListener("click", function () { t.top(); view.focus({ preventScroll: true }); });
    view.addEventListener("keydown", function (e) {
      if (e.ctrlKey || e.altKey || e.metaKey || !n) return;
      var page = Math.max(1, Math.floor(HH / RH) - 1), i = sel < 0 ? Math.ceil(V / RH) - 1 : sel, k = e.key;
      if (k === "ArrowDown") i++; else if (k === "ArrowUp") i--; else if (k === "PageDown") i += page; else if (k === "PageUp") i -= page; else if (k === "Home") i = 0; else if (k === "End") i = n - 1;
      else if (k === "Enter" || k === " ") { if (sel >= 0) open(sel); e.preventDefault(); return; } else return;
      e.preventDefault(); i = Math.max(0, Math.min(n - 1, i)); mark(i); show(i);
    });
    function show(i) { var y = i * RH; if (y < V) put(y); else if (y + RH > V + HH) put(y + RH - HH); if (V < RH / 2) { fresh = 0; held = false; note(); } draw(); }

    /* ---------- the size: the list ends where the window ends ---------- */
    function fit() {
      if (dead || !host.offsetParent) return;
      var w = host.clientWidth, bar = view.offsetWidth - view.clientWidth;
      if (bar >= 0 && head._bar !== bar) { head._bar = bar; host.style.setProperty("--jt-bar", bar + "px"); }
      if (w !== W) { W = w; host.classList.toggle("slim", W < 620); heads(); pool.forEach(function (e) { e._i = -1; }); }
      if (o.fit !== false) {
        var sc = scroller(), top = view.getBoundingClientRect().top + (sc ? sc.scrollTop : 0), base = sc ? sc.getBoundingClientRect().top : 0, room = (sc ? sc.clientHeight : innerHeight) - (top - base) - 22;
        var h = Math.max(o.min || 300, Math.floor(room)) + "px"; if (view.style.height !== h) view.style.height = h;
      }
      var hh = view.clientHeight; if (hh !== HH) { HH = hh; put(V); }
      draw(true);
    }
    var sc0; function scroller() { if (sc0 !== undefined) return sc0; var e = host.parentElement; while (e && e !== document.body) { var y = getComputedStyle(e).overflowY; if (y === "auto" || y === "scroll") break; e = e.parentElement; } return (sc0 = e && e !== document.body ? e : null); }
    // (in the next frame: fit changes the height of what is watched here)
    var rz = 0, ro = new ResizeObserver(function () { if (!rz) rz = requestAnimationFrame(function () { rz = 0; fit(); }); }); ro.observe(host); addEventListener("resize", fit);

    /* ---------- what a page uses ---------- */
    // the page's own list (kept in place by o.key when it is given again)
    t.rows = function (a) { var first = all === null; all = a || []; relist(first); return t; };
    t.filter = function (f) { fil = f || null; if (all) relist(true); };
    t.sortBy = function (id, desc) { sort = id ? { id: id, desc: !!desc } : null; heads(); if (all) relist(true); };
    // a list Rust has: its length, and how many of the new rows came on top. back = true: it is another list, shown from its top
    t.count = function (total, front, back) {
      if (back) { n = total; sel = -1; fresh = 0; held = false; size(); pool.forEach(function (e) { e._i = -1; }); note(); put(0); draw(true); return; }
      grown(total, front || 0);
    };
    t.redraw = function (again) { draw(!!again); };
    t.top = function () { fresh = 0; held = false; note(); put(0); draw(); };
    t.first = function () { return n ? at(Math.min(n - 1, Math.floor(V / RH))) : -1; };   // (the first row seen, as the source counts)
    t.length = function () { return n; };
    t.empty = function () { if (!n) { none._h = null; size(); } };   // (the reason for an empty list has changed)
    t.newestFirst = function () { return !rev; };
    t.fit = fit;
    t.focus = function () { view.focus({ preventScroll: true }); };
    t.select = function (i) { if (i >= 0 && i < n) { mark(i); show(i); } };
    t.relang = function () { heads(); note(); none._h = null; size(); draw(true); };
    t.drop = function () { dead = true; ro.disconnect(); cancelAnimationFrame(rz); removeEventListener("resize", fit); clearTimeout(calm); host.textContent = ""; };
    t.debug = function () { return { V: V, off: off, n: n, HH: HH, pool: pool.size, fresh: fresh, held: held, over: over, sel: sel, rev: rev, full: full(), tall: tall(), s: view.scrollTop }; };
    heads(); size(); fit();
    return t;
  };
})();
