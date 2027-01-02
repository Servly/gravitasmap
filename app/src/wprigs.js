"use strict";
// WAYPOINTS / MINING: how many rigs fit in a drawn area and where they go (feedback row 22, Jan 2027): the distance, one button, the count and up to five ways to
// put them. The chosen way is kept with the place (`spots`), so the page's map (wpring.js) and the in-game Waypoint Map draw it. The arithmetic is rigfit.js.
(function () {
  if (!window.GVC) return;
  var h = GVC.h, mk = h.mk, tr = function (k, v) { return h.tr(k, v); }, KEY = "gv_rig_d", STD = 79;
  function kept() { var v = 0; try { v = parseFloat(localStorage.getItem(KEY)); } catch (e) { } return v >= 10 && v <= 500 ? v : STD; }

  /** k: { shape(place, pts) -> promise (saves another line and draws it), save(text) -> promise of true, toast(text), radius(place) metres or 0, from(place) [lat, lon] or null } */
  window.GVWpRigs = function (k) {
    var root = mk("div", "wr"), cur = null, res = null, at = 0, sig = "", run = 0;
    var top = mk("div", "wr-top"), lab = mk("label", "wr-d"), d = mk("input", "txt"); d.type = "text"; d.inputMode = "decimal"; d.autocomplete = "off"; d.value = String(kept()); h.tip(d, "tip.wr.d"); d.setAttribute("aria-label", tr("wr.d"));
    lab.appendChild(mk("span", null, tr("wr.d"))); lab.appendChild(d); lab.appendChild(mk("em", null, "m"));
    var go = mk("button", "btn sm go map", tr("wr.go")); go.type = "button"; h.tip(go, "tip.wr.go"); go.onclick = find;
    top.appendChild(go); top.appendChild(lab); root.appendChild(top);
    var say = mk("div", "wr-say"), ways = mk("div", "wr-ways"); var more = mk("div", "wr-more"); say.setAttribute("role", "status"); ways.setAttribute("role", "radiogroup"); ways.setAttribute("aria-label", tr("wr.ways")); root.appendChild(say); root.appendChild(more); root.appendChild(ways);
    // the newest screenshot from above corrects the line (waypoints/pink.rs), then the rigs are counted again. The line of before is one press away
    var pic = mk("div", "wr-pic"), ph = mk("span", null, tr("wr.pic.how")), pb = mk("button", "btn sm", tr("wr.pic")), pu = mk("button", "btn sm", tr("wr.pic.undo")), old = null, busy = false; pb.type = pu.type = "button"; h.tip(pb, "tip.wr.pic"); h.tip(pu, "tip.wr.pic.undo");
    pic.appendChild(ph); pic.appendChild(pb); pic.appendChild(pu); root.appendChild(pic);
    function put(w, pts) { return k.shape(w, pts).then(function () { res = null; if (cur && cur.id === w.id) find(); }); }
    pb.onclick = function () {
      var w = cur; if (!w || !w.shape || busy) return; busy = true; pb.disabled = true; pb.textContent = tr("wr.pic.run");
      h.invoke("wp_picture", { id: w.id }).then(function (r) {
        if (!r || !r.ok) { k.toast(tr("wr.pic.e." + (r && /^(none|folder|line|fit|size)$/.test(r.why) ? r.why : "line"))); return; }
        var was = { id: w.id, pts: w.shape.pts }; return put(w, r.pts).then(function () { old = was; draw(); k.toast(tr("wr.pic.ok", { p: r.common })); });
      }).catch(function () { k.toast(tr("wr.pic.e.line")); }).then(function () { busy = false; pb.disabled = false; pb.textContent = tr("wr.pic"); });
    };
    pu.onclick = function () { var w = cur, o = old; if (!w || !o || o.id !== w.id) return; put(w, o.pts).then(function () { old = null; draw(); }).catch(function () { }); };
    d.onkeydown = function (e) { if (e.key === "Enter") { e.preventDefault(); find(); } if (e.key !== "Escape") e.stopPropagation(); };
    d.addEventListener("change", function (e) { e.stopPropagation(); if (res || (cur && cur.spots)) find(); });
    function val() { var v = parseFloat(d.value.trim().replace(",", ".")); return v >= 10 && v <= 500 ? v : 0; }
    function find() {
      var w = cur, v = val(), R = w ? k.radius(w) : 0; d.classList.toggle("bad", !v);
      if (!w || !w.shape) return; if (!v) { k.toast(tr("wr.bad")); return; } if (!R) { k.toast(tr("wq.nosize")); return; }
      try { localStorage.setItem(KEY, String(v)); } catch (e) { }
      say.textContent = tr("wr.run"); go.disabled = true; var me = ++run;
      // (a moment later, so the words are on the screen first: it may take half a second)
      setTimeout(function () {
        go.disabled = false; if (me !== run || !cur || cur.id !== w.id || !cur.shape) { draw(); return; }
        w = cur;   // (the list may have been read again in between: the same place, another object)
        var r = GVRigFit.onBody(w.shape.pts, R, { d: v, want: 5, from: k.from(w) });
        res = { id: w.id, shape: w.shape, d: v, n: r.n, most: r.most, sets: r.sets }; at = 0;
        if (!r.n) { draw(); return; }
        take(0); if (r.n > 1 && r.n <= 20) room(w, R, me, r.sets[0].gap);
      }, 30);
    }
    /** the room that is left: a little at a time after the answer stands, never while another search runs */
    function room(w, R, me, g) {
      var s = GVRigFit.sheet(w.shape.pts[0], R), next = GVRigFit.room(w.shape.pts.map(s.to), res.n, g), mine = res;
      (function step() { setTimeout(function () {
        if (me !== run || res !== mine || !cur || cur.id !== w.id) return; if (!h.onScreen || GVC.onScreen(root)) { var r = next(); if (r) { mine.room = r; draw(); return; } } step(); }, 40); })();
    }
    function take(i) { var s = res.sets[i]; at = i; draw(); return k.save(JSON.stringify({ d: res.d, pts: s.at.map(function (p) { return [+p[0].toFixed(6), +p[1].toFixed(6)]; }) })); }
    function draw() {
      var w = cur; root.hidden = !w || !w.shape; if (root.hidden) return;
      var mine = res && res.id === w.id && JSON.stringify(res.shape.pts) === JSON.stringify(w.shape.pts) ? res : null, n = mine ? mine.n : w.spots ? w.spots.pts.length : 0;
      say.textContent = mine && !n ? tr("wr.big") : !n ? tr("wr.ask") : tr(mine ? (n >= mine.most ? "wr.most" : "wr.found") : "wr.kept", { n: n, d: mine ? mine.d : w.spots.d });
      var rm = mine && mine.room, m1 = function (x) { return x.toLocaleString(h.lang(), { maximumFractionDigits: 1 }); }; more.hidden = !rm;
      more.textContent = rm ? tr("wr.room", { n: n, d: m1(Math.floor(rm.gap * 10) / 10) }) + (rm.then.n < n && rm.then.n > 0 ? " " + tr("wr.room.then", { n: rm.then.n, d: rm.then.d }) : "") : "";
      say.classList.toggle("on", n > 0); pu.hidden = !(old && old.id === w.id);
      var foc = ways.contains(document.activeElement); ways.textContent = "";
      if (mine && mine.sets.length > 1) {
        ways.appendChild(mk("span", null, tr("wr.ways")));
        mine.sets.forEach(function (s, i) { var b = mk("button", "btn sm" + (i === at ? " on" : ""), String(i + 1)); b.type = "button"; b.setAttribute("role", "radio"); b.setAttribute("aria-checked", String(i === at)); h.tip(b, "tip.wr.way"); b.onclick = function () { take(i); }; ways.appendChild(b); if (foc && i === at) b.focus(); });
      }
      if (w.spots) { var x = mk("button", "btn sm", tr("wr.off")); x.type = "button"; h.tip(x, "tip.wr.off"); x.onclick = function () { res = null; k.save(""); }; ways.appendChild(x); }
    }
    return { root: root, show: function (w) {
      if (!w || !cur || w.id !== cur.id) { res = res && w && res.id === w.id ? res : null; }
      cur = w; var s = w ? JSON.stringify([w.id, w.shape && w.shape.pts, w.spots, at, !!res]) : ""; if (s === sig) return; sig = s; draw();
    } };
  };
})();
