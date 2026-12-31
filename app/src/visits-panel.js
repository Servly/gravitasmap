"use strict";
// GRAVITAS Visits, part 3 of 4: everything made of text and buttons around the map: the numbers line, the chips, the pager label,
// the search list, the hover card and the details panel (a stop, or the summary of the page). Every visible word goes through s.tr("vis.*"),
// every name that comes from the game goes through esc() (never HTML).
(function () {
  var G = window.GVV, esc = G.esc, clamp = G.clamp, KIND = G.KIND, KCOL = G.KCOL;
  var FSVG = '<svg class="vs-fi" viewBox="0 0 20 20" aria-hidden="true"><path d="M3 5h14M6 10h8M8.5 15h3"/></svg>';
  var STAR = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"/></svg>';

  /** "3 stops" with the number in bold: the number is wrapped after the text is escaped */
  function bold(s, key, num, extra) {
    var v = { n: "\u0001" + num + "\u0002" }; if (extra) for (var k in extra) v[k] = extra[k];
    return esc(s.tr(key, v)).replace("\u0001", "<b>").replace("\u0002", "</b>");
  }
  function kv(l, v) { return "<div><small>" + esc(l) + "</small><b>" + esc(v) + "</b></div>"; }
  function setTip(s, el, key, vars) { var t = s.tr(key, vars); if (t !== key) el.title = t; return el; }

  G.attachPanel = function (s) {
    var e = s.e, f = s.f, tr = s.tr, ui = s.ui = s.ui || {};

    ui.stats = function () {
      var D = s.D, ix = s.idx; if (!D || !ix) { e.stats.textContent = ""; return; }
      var older = G.store.hasOlder(s), all = G.store.months(s).active >= ix.months.filter(function (mo) { return G.store.isActive(ix, mo); }).length && !older;
      var sysTxt = ix.sysExact || !all ? (ix.sysExact ? bold(s, "vis.stat.systems", f.n(ix.sysTot)) : bold(s, "vis.stat.systems.est", f.n(ix.sysTot))) : bold(s, "vis.stat.systems", f.n(D.systems));
      var h = "<span>" + bold(s, "vis.stat.stops", f.n(ix.nTot)) + "</span><span>" + sysTxt + "</span><span>" + bold(s, "vis.stat.ly", f.n(ix.lyTot)) + "</span><span>" + bold(s, "vis.stat.cr", f.c(ix.crTot)) + "</span>";
      h += "<span>" + esc(f.dy(ix.lo)) + " &ndash; " + esc(f.dy(ix.hi)) + "</span>";
      if (older && !s.arch) h += "<span>" + esc(tr("vis.stat.detail")) + "</span>";
      e.stats.innerHTML = h;
    };
    /* the chips (0.9.81): the Filters button that opens the menu with every filter, the starred filters, and any other filter that is on */
    ui.chips = function () {
      var D = s.D; if (!D) return; var c = G.filtCounts(s), nOn = 0, ids = s.fav.slice();
      G.FILT.forEach(function (o) { if (s.mask >>> o.b & 1) { nOn++; if (ids.indexOf(o.id) < 0) ids.push(o.id); } });
      var h = '<button class="vs-fbtn' + (nOn ? " has" : "") + '" data-fm="1" aria-haspopup="true" aria-expanded="' + (s.fmOpen ? "true" : "false") + '" title="' + esc(tr("tip.vis.f.btn")) + '">' + FSVG + "<span>" + esc(tr("vis.f.btn")) + "</span>" + (nOn ? "<small>" + nOn + "</small>" : "") + '<svg class="cv" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4"/></svg></button>';
      ids.forEach(function (id) {
        var o = G.FILT[G.FIDX[id]], on = s.mask >>> o.b & 1, nm = tr("vis.k." + id);
        h += '<button class="vs-fc' + (on ? " on" : "") + (c[o.b] ? "" : " zero") + '" data-f="' + id + '" style="--c:' + o.c + '" aria-pressed="' + (on ? "true" : "false") + '" title="' + esc(tr("tip.vis.chip", { name: nm })) + '">' + G.icon(id) + esc(nm) + "<small>" + esc(f.k(c[o.b])) + "</small></button>";
      });
      if (nOn) h += '<button class="vs-fclr" data-fclr="1" title="' + esc(tr("tip.vis.f.clear")) + '" aria-label="' + esc(tr("vis.f.clear")) + '">&times;</button>';
      e.chips.innerHTML = h;
      if (s.fmOpen) ui.fmSync();
      if (s.x) s.x.layout(s);
    };
    /* the filter menu: built once when it first opens, then only its counts, on and starred states change (in place, so a click never loses its row) */
    ui.fmBuild = function () {
      var h = "";
      G.FGROUPS.forEach(function (g) {
        h += '<div class="vs-fg">' + esc(tr("vis.f.g." + g)) + "</div>";
        G.FILT.forEach(function (o) {
          if (o.g !== g) return; var nm = tr("vis.k." + o.id);
          h += '<div class="vs-fr" data-id="' + o.id + '" style="--c:' + o.c + '"><button class="vs-fo" data-fo="' + o.id + '" aria-pressed="false" title="' + esc(tr("tip.vis.chip", { name: nm })) + '">' + G.icon(o.id) + "<span>" + esc(nm) + "</span><small></small></button>" +
            '<button class="vs-fs" data-fs="' + o.id + '" aria-pressed="false" title="' + esc(tr("tip.vis.f.star", { name: nm })) + '" aria-label="' + esc(tr("tip.vis.f.star", { name: nm })) + '">' + STAR + "</button></div>";
        });
      });
      h += '<div class="vs-ff"><span class="vs-fn" aria-live="polite"></span><button class="vs-btn" data-fclr="1" title="' + esc(tr("tip.vis.f.clear")) + '">' + esc(tr("vis.f.clear")) + "</button></div>";
      e.fm.innerHTML = h; s.fmBuilt = true;
    };
    ui.fmSync = function () {
      var c = G.filtCounts(s), rows = e.fm.querySelectorAll(".vs-fr");
      for (var i = 0; i < rows.length; i++) {
        var r = rows[i], o = G.FILT[G.FIDX[r.dataset.id]], on = !!(s.mask >>> o.b & 1), st = s.fav.indexOf(o.id) >= 0, bo = r.firstChild, bs = r.lastChild;
        r.classList.toggle("on", on); r.classList.toggle("zero", !c[o.b]); bo.setAttribute("aria-pressed", on ? "true" : "false"); bo.lastChild.textContent = f.k(c[o.b]);
        bs.classList.toggle("on", st); bs.setAttribute("aria-pressed", st ? "true" : "false");
      }
      var n = e.fm.querySelector(".vs-fn"); n.classList.toggle("warn", !!s.fmWarn); n.textContent = s.fmWarn ? tr("vis.f.max", { max: G.FAV_MAX }) : tr("vis.f.note", { n: s.fav.length, max: G.FAV_MAX });
      e.fm.querySelector(".vs-ff .vs-btn").disabled = !s.mask;
    };
    ui.fmOpen = function (open) {
      if (!open === !s.fmOpen) return; s.fmOpen = !!open;
      if (open) {
        if (!s.fmBuilt) ui.fmBuild();
        var top = e.tl.offsetTop + e.tl.offsetHeight + 6, mh = s.H - top - 118; e.fm.style.maxHeight = (mh >= 260 ? mh : Math.max(150, s.H - top - 12)) + "px";   // (a low window: the menu may lie over the timeline while it is open)
        e.fm.hidden = false; ui.fmSync();
      } else { e.fm.hidden = true; s.fmWarn = false; clearTimeout(s.fmWarnT); }
      ui.chips();
    };
    /** a star on or off; a sixth star is refused with a note in the menu */
    ui.star = function (id) {
      var at = s.fav.indexOf(id);
      if (at >= 0) s.fav.splice(at, 1);
      else if (s.fav.length >= G.FAV_MAX) { s.fmWarn = true; clearTimeout(s.fmWarnT); s.fmWarnT = setTimeout(function () { if (s.dead) return; s.fmWarn = false; if (s.fmOpen) ui.fmSync(); }, 3200); ui.fmSync(); return; }
      else { s.fav.push(id); s.fav.sort(function (a, b) { return G.FIDX[a] - G.FIDX[b]; }); }
      G.setFavs(s.fav); ui.chips();
    };
    s.clearTimers.push(function () { clearTimeout(s.fmWarnT); });
    ui.unit = function () {
      var D = s.D, R = s.R; if (!D) return;
      Array.prototype.forEach.call(e.unitSeg.querySelectorAll("button"), function (b) { var on = b.dataset.u === R.unit; b.classList.toggle("on", on); b.setAttribute("aria-pressed", on ? "true" : "false"); });
      var n = R.i1 - R.i0, lab;
      if (R.unit === "all") lab = f.dy(R.ta) + " – " + f.dy(R.tb - 1);
      else if (R.unit === "session") lab = tr("vis.pg.session", { a: f.n(G.sessionOf(D, R.i0) + 1), b: f.n(D.ses.length), d: f.full(D.T[R.i0]) });
      else if (R.unit === "last") lab = R.i1 >= D.n ? tr("vis.pg.last", { n: f.n(n) }) : f.d(R.ta) + " – " + f.d(R.tb);
      else if (R.unit === "day") lab = f.dy(R.ta);
      else if (R.unit === "week") lab = tr("vis.pg.week", { d: f.d(R.ta) });
      else if (R.unit === "month") lab = f.month(R.ta);
      else if (R.unit === "year") lab = f.yr(R.ta);
      else lab = f.d(R.ta) + " – " + f.d(R.tb);
      e.pgl.innerHTML = esc(lab) + "<small>" + esc(tr(R.unit === "all" && G.store.hasOlder(s) ? "vis.pg.alldetail" : "vis.pg.stops", { n: f.n(n) })) + "</small>";
      if (R.unit === "last") { e.lastIn.value = String(s.lastN); } else if (document.activeElement !== e.lastIn) e.lastIn.value = "";
      e.lastBox.classList.toggle("on", R.unit === "last");
      if (R.unit === "last") G.lsSet("gvVisitsLast", String(s.lastN)); else if (!s.restoring) { try { localStorage.removeItem("gvVisitsLast"); } catch (_) { } }
      e.pOld.disabled = !G.canStep(s, -1); e.pNew.disabled = !G.canStep(s, 1);
      ui.chips();
    };
    ui.caption = function (i) { var D = s.D; e.pgl.innerHTML = esc(tr("vis.pg.replay", { d: f.full(D.T[i]) })) + "<small>" + esc(D.v[i].sys) + "</small>"; };
    ui.perf = function () {
      var p = s.perf, a = Array.prototype.slice.call(p.ring, 0, Math.min(p.n, 240)).sort(function (x, y) { return x - y; });
      e.perf.textContent = "draw " + (a[a.length >> 1] || 0).toFixed(1) + " ms med  " + (a[Math.floor(a.length * .95)] || 0).toFixed(1) + " p95\ngroups " + p.nodes + "  segments " + p.segs + "  renders " + p.renders + "  rAF " + G.raf;
    };

    /* ---------- hover card ---------- */
    ui.hover = function (q, tx, ty) {
      var tip = e.tip, lv = s.lvCur, D = s.D, R = s.R; if (q < 0 || !lv) { tip.classList.remove("on"); return; }
      var n = lv.n[q], h = "";
      function legend() { var out = ""; for (var k = 0; k < 6; k++) { var v = lv.kc[q * 6 + k]; if (v) out += '<span style="--c:' + KCOL[KIND[k]] + '"><i></i>' + esc(tr("vis.k." + KIND[k])) + " " + esc(f.n(v)) + "</span>"; } return out ? '<div class="l">' + out + "</div>" : ""; }
      if (n === 1) {
        var i = R.i0 + lv.first[q];
        h = "<b>" + esc(D.v[i].sys) + '</b><div class="s">' + esc(f.full(D.T[i])) + " · " + esc(f.ago(D.T[i])) + "</div>" + legend() + (lv.earn[q] ? '<div class="s" style="margin-top:5px">' + esc(tr("vis.h.earned", { cr: f.c(lv.earn[q]) })) + "</div>" : "");
      } else {
        var a = R.i0 + lv.first[q], b = R.i0 + lv.last[q];
        h = "<b>" + esc(tr("vis.h.grouped", { n: f.n(n) })) + '</b><div class="s">' + esc(f.d(D.T[a])) + " – " + esc(f.d(D.T[b])) + (lv.m[q] !== n ? " · " + esc(tr("vis.h.match", { n: f.n(lv.m[q]) })) : "") + "</div>" + legend() + '<div class="s" style="margin-top:5px">' + esc(tr("vis.h.zoom")) + "</div>";
      }
      tip.innerHTML = h; var w = tip.offsetWidth, hh = tip.offsetHeight, x = tx + 16, y = ty + 16;
      if (x + w > s.W - 8) x = tx - w - 14; if (y + hh > s.H - 8) y = ty - hh - 14; tip.style.transform = "translate(" + (x | 0) + "px," + (y | 0) + "px)"; tip.classList.add("on");
    };

    /* ---------- details panel ---------- */
    var sumT = 0;
    ui.summaryLater = function () { clearTimeout(sumT); sumT = setTimeout(function () { if (s.sel < 0 && !s.dead && s.on) ui.panel(); }, 120); };
    s.clearTimers.push(function () { clearTimeout(sumT); });
    ui.panel = function () {
      var D = s.D, R = s.R, el = e.pbody; if (!D) return;
      if (s.sel >= 0) {
        var i = s.sel, v = D.v[i], how = D.how[i] === 2 ? tr("vis.how.carrier") : D.how[i] === 1 ? tr("vis.how.start") : tr("vis.how.jump"), d0 = Math.hypot(D.X[i], D.Y[i], D.Z[i]), acts = "", earn = 0, spend = 0, list = v.acts || [];
        for (var j = 0; j < list.length; j++) {
          var a = list[j], fb = G.fbit(a), fo = fb >= 0 ? G.FILT[fb] : null, col = fo ? fo.c : KCOL[a.k] || "#fff", ttl = "", sub = a.st ? esc(a.st) : "", cr = "";
          if (a.k === "dock") ttl = "<b>" + esc(tr("vis.a.dock")) + "</b>";
          else if (a.k === "sell") { ttl = esc(tr("vis.a.sold")) + " <b>" + esc(f.n(a.n || 0)) + "× " + esc(a.what || "") + "</b>"; cr = "+" + f.c(a.cr || 0); earn += a.cr || 0; }
          else if (a.k === "buy") { ttl = esc(tr("vis.a.bought")) + " <b>" + esc(f.n(a.n || 0)) + "× " + esc(a.what || "") + "</b>"; cr = "−" + f.c(a.cr || 0); spend += a.cr || 0; }
          else if (a.k === "explore") { ttl = esc(tr(a.org ? "vis.a.explore.org" : "vis.a.explore")); cr = "+" + f.c(a.cr || 0); earn += a.cr || 0; }
          else if (a.k === "voucher") { ttl = esc(tr("vis.a.voucher")); cr = "+" + f.c(a.cr || 0); earn += a.cr || 0; }
          else if (a.k === "mission") { ttl = esc(a.n > 1 ? tr("vis.a.missions", { n: f.n(a.n) }) : tr("vis.a.mission")); cr = a.cr ? "+" + f.c(a.cr) : ""; earn += a.cr || 0; }
          // 0.9.81, the counters: the name and how many. Bounties and combat bonds are paid later with the vouchers, so their credits are only shown, never added
          else if (fo) { ttl = "<b>" + esc(tr("vis.k." + a.k)) + "</b>"; cr = a.k === "all" ? "" : "×" + f.n(a.n || 1); if (a.cr && (a.k === "bounty" || a.k === "bond")) sub = esc(tr("vis.a.worth", { cr: f.c(a.cr) })); }
          else continue;
          acts += '<div class="vs-act" style="--c:' + col + '"><span class="ic">' + (fo ? G.icon(fo.id) : "<i></i>") + '</span><div class="m">' + ttl + "<small>" + sub + '</small></div><span class="cr">' + esc(cr) + "</span></div>";
        }
        var pv = i > 0 ? D.v[i - 1] : null, nx = i < D.n - 1 ? D.v[i + 1] : null, net = earn - spend;
        el.innerHTML = '<div class="vs-badges"><span class="vs-badge' + (D.how[i] === 2 ? " hot" : "") + '">' + esc(how) + '</span><span class="vs-badge">' + esc(tr("vis.stopn", { i: f.n(i + 1), n: f.n(D.n) })) + "</span>" + (v.fl === "taxi" || v.fl === "crew" ? '<span class="vs-badge">' + esc(tr("vis.fl." + v.fl)) + "</span>" : "") + "</div>" +
          "<h3>" + esc(v.sys) + '</h3><div class="vs-sub">' + esc(f.full(D.T[i])) + " · " + esc(f.ago(D.T[i])) + "</div>" +
          '<div class="vs-kv">' + kv(tr("vis.kv.sol"), tr("vis.ly", { n: f.n(d0) })) + kv(tr("vis.kv.jump"), D.DIST[i] ? tr("vis.ly", { n: f.n(Math.round(D.DIST[i] * 10) / 10) }) : "–") + kv(tr("vis.kv.net"), (net >= 0 ? "+" : "−") + f.c(net)) + "</div>" +
          '<div class="vs-row2" style="margin:0 0 4px"><button class="vs-btn go" data-do="show">' + esc(tr("vis.btn.show")) + '</button><button class="vs-btn" data-do="copy">' + esc(tr("vis.btn.copy")) + '</button><button class="vs-btn" data-do="back">' + esc(tr("vis.btn.summary")) + "</button></div>" +
          '<div class="vs-sec"><span>' + esc(tr("vis.sec.did")) + "</span><span>" + list.length + "</span></div>" + (acts || '<div class="vs-empty">' + esc(tr("vis.act.none")) + "</div>") +
          '<div class="vs-sec"><span>' + esc(tr("vis.sec.route")) + "</span></div>" +
          (pv ? '<button class="vs-lnk" data-visit="' + (i - 1) + '" title="' + esc(tr("tip.vis.route")) + '"><span>' + esc(tr("vis.route.from")) + "</span><b>" + esc(pv.sys) + "</b><span>" + (D.DIST[i] ? esc(tr("vis.ly", { n: f.n(D.DIST[i]) })) : "") + "</span></button>" : "") +
          (nx ? '<button class="vs-lnk" data-visit="' + (i + 1) + '" title="' + esc(tr("tip.vis.route")) + '"><span>' + esc(tr("vis.route.to")) + "</span><b>" + esc(nx.sys) + "</b><span>" + (D.DIST[i + 1] ? esc(tr("vis.ly", { n: f.n(D.DIST[i + 1]) })) : "") + "</span></button>" : "");
        var bs = el.querySelectorAll("[data-do]"); setTip(s, bs[0], "tip.vis.show"); setTip(s, bs[1], "tip.vis.copy"); setTip(s, bs[2], "tip.vis.summary");
        return;
      }
      var n = R.i1 - R.i0, sold = new Map(), bought = new Map(), st = new Map(), systems = new Set(), x, y, wide = null, ix = s.idx;
      if (ix) { var wm = G.store.monthsFor(ix, R.ta, R.tb); if (wm.some(function (mo) { return !G.store.loaded(s, mo.m); })) wide = wm; }
      if (wide) {                  // the page is wider than what is held: add up the month summaries (the top lists are approximate)
        n = 0; var wsys = 0, wly = 0, wcr = 0;
        wide.forEach(function (mo) {
          n += mo.n; wsys += mo.sys; wly += mo.ly; wcr += mo.cr;
          mo.sell.forEach(function (p) { var o = sold.get(p[0]) || { cr: 0, n: 0 }; o.cr += p[1] || 0; sold.set(p[0], o); });
          mo.buy.forEach(function (p) { var o = bought.get(p[0]) || { cr: 0, n: 0 }; o.cr += p[1] || 0; bought.set(p[0], o); });
          mo.dock.forEach(function (p) { st.set(p[0], (st.get(p[0]) || 0) + (p[1] || 0)); });
        });
        wide = { sys: wsys, ly: wly, cr: wcr };
      }
      for (x = wide ? R.i1 : R.i0; x < R.i1; x++) {
        systems.add(D.v[x].sys); var as = D.v[x].acts || [];
        for (y = 0; y < as.length; y++) { var c = as[y];
          if (c.k === "sell" || c.k === "buy") { var m = c.k === "sell" ? sold : bought, o = m.get(c.what) || { cr: 0, n: 0 }; o.cr += c.cr || 0; o.n += c.n || 0; m.set(c.what, o); }
          if (c.k === "dock" && c.st) st.set(c.st, (st.get(c.st) || 0) + 1); }
      }
      function top(m) { return Array.from(m.entries()).sort(function (a, b) { return b[1].cr - a[1].cr; }).slice(0, 5); }
      function chip(arr, col) { return arr.length ? '<div class="vs-tags" style="--c:' + col + '">' + arr.map(function (p) { return '<button data-q="' + esc(p[0]) + '" title="' + esc(tr("tip.vis.tag", { name: p[0] })) + '">' + esc(p[0]) + ' <span style="color:' + col + '">' + esc(f.c(p[1].cr)) + "</span></button>"; }).join("") + "</div>" : '<div class="vs-empty">' + esc(tr("vis.none.page")) + "</div>"; }
      var sts = Array.from(st.entries()).sort(function (a, b) { return b[1] - a[1]; }).slice(0, 4), sh = "", s1 = G.sessionOf(D, Math.max(R.i0, 0)), s2 = G.sessionOf(D, Math.max(R.i1 - 1, 0)), cnt = 0;
      for (var k = s2; k >= s1 && cnt < 6; k--, cnt++) {
        var ia = Math.max(D.ses[k], R.i0), ib = Math.min(D.ses[k + 1] != null ? D.ses[k + 1] : D.n, R.i1); if (ib <= ia) continue;
        sh += '<button class="vs-ses" data-ses="' + D.ses[k] + '" title="' + esc(tr("tip.vis.ses")) + '">' + esc(f.full(D.T[D.ses[k]])) + "<span>" + esc(tr("vis.ses.row", { n: f.n(ib - ia), cr: f.c(D.PE[ib] - D.PE[ia]) })) + "</span></button>";
      }
      var dist = D.PD[R.i1] - D.PD[R.i0] - (R.i0 < D.n ? D.DIST[R.i0] : 0);
      // 0.9.81: what was done on this page, one icon chip per filter that has stops (a click shows only those). Held stops only, like the chips
      function actv() {
        if (wide) return "";
        var c = G.filtCounts(s), out = "";
        G.FILT.forEach(function (o) { if (!c[o.b]) return; var on = s.mask >>> o.b & 1, nm = tr("vis.k." + o.id);
          out += '<button class="vs-ac' + (on ? " on" : "") + '" data-f="' + o.id + '" style="--c:' + o.c + '" aria-pressed="' + (on ? "true" : "false") + '" title="' + esc(tr("tip.vis.chip", { name: nm })) + '">' + G.icon(o.id) + "<span>" + esc(nm) + "</span><b>" + esc(f.k(c[o.b])) + "</b></button>"; });
        return '<div class="vs-sec"><span>' + esc(tr("vis.sec.act")) + "</span></div>" + (out ? '<div class="vs-acts">' + out + "</div>" : '<div class="vs-empty">' + esc(tr("vis.none.page")) + "</div>");
      }
      var back = s.lastSel >= 0 && s.lastSel < D.n ? '<div class="vs-row2" style="margin:0 0 8px"><button class="vs-btn go" data-do="resume" title="' + esc(tr("tip.vis.backstop")) + '">' + esc(tr("vis.btn.backstop", { name: D.v[s.lastSel].sys })) + "</button></div>" : "";
      el.innerHTML = back + "<h2>" + esc(tr("vis.sum.h")) + "</h2><h3>" + esc(tr("vis.pg.stops", { n: f.n(n) })) + '</h3><div class="vs-sub">' + esc(f.dy(R.ta)) + " – " + esc(f.dy(Math.max(R.ta, R.tb - 1))) + "</div>" +
        '<div class="vs-kv">' + kv(tr("vis.kv.systems"), f.n(wide ? wide.sys : systems.size)) + kv(tr("vis.kv.flown"), tr("vis.ly", { n: f.ly(wide ? wide.ly : Math.max(0, dist)) })) + kv(tr("vis.kv.earned"), f.c(wide ? wide.cr : D.PE[R.i1] - D.PE[R.i0])) + "</div>" + (wide ? '<div class="vs-empty">' + esc(tr("vis.sum.months")) + "</div>" : "") +
        actv() +
        '<div class="vs-sec"><span>' + esc(tr("vis.sec.sold")) + "</span></div>" + chip(top(sold), KCOL.sell) +
        '<div class="vs-sec"><span>' + esc(tr("vis.sec.bought")) + "</span></div>" + chip(top(bought), KCOL.buy) +
        '<div class="vs-sec"><span>' + esc(tr("vis.sec.docked")) + "</span></div>" + (sts.length ? sts.map(function (p) { return '<div class="vs-act thin" style="--c:' + KCOL.dock + '"><span class="m"><b>' + esc(p[0]) + '</b></span><span class="cr">' + esc(tr("vis.dockx", { n: f.n(p[1]) })) + "</span></div>"; }).join("") : '<div class="vs-empty">' + esc(tr("vis.none.dock")) + "</div>") +
        '<div class="vs-sec"><span>' + esc(tr("vis.sec.sessions")) + "</span><span>" + esc(tr("vis.sec.sessions.h")) + "</span></div>" + (sh || '<div class="vs-empty">' + esc(tr("vis.none.ses")) + "</div>");
    };
  };
})();
