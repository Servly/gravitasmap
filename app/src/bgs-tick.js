"use strict";
/* BGS Watch, part 5: Tick (each system's usual tick time from ALL snapshots, 0.9.81, and the share of systems that changed per interval), Report (Discord block, always English) and the CSV files. */
(function () {
  var BG = window.BG, S = BG.svg, C = BG.calc, COL = S.COL, V = BG.views, card = V.card, need = V.need, esc = S.esc, t = function (k, v) { return BG.tr(k, v); };
  var LV = ["none", "low", "medium", "higher"];
  function lvName(n) { return t("bgs.lv." + LV[n]); }

  // 0.9.81: the small card speaks of the per-system estimate (the old one tick for all systems did not fit real data: every system ticks at its own time)
  V.tickMini = function () {
    var all = BG.tickT || [], T = all.filter(function (x) { return x.mid != null && x.level >= 2; });
    if (!T.length) return '<div class="bg-mt-t">' + esc(t("bgs.tick.mini0")) + '</div><div class="bg-note">' + t("bgs.tick.mini") + "</div>";
    var ord = C.tickOrder(all); T.sort(function (a, b) { return ord(a.mid) - ord(b.mid); });
    return '<div class="bg-mt-t">' + esc(t("bgs.tick.mini2", { n: T.length, a: loc(T[0].win[0]), b: loc(T[T.length - 1].win[1]) })) + '</div><div class="bg-note">' + t("bgs.tick.mini") + "</div>";
  };
  V.tickCharts = function (M) {
    var k = M.ticks;
    if (M.nS < 2) return card(t("bgs.tick.h2"), need(esc(k.text) + " " + t("bgs.tick.one")), { q: t("bgs.tick.q2") });
    var iv = k.iv, n = iv.length;
    var FONT = "Segoe UI,system-ui,sans-serif";
    // ---- chart 1: the share of systems that changed in every interval. Wide when there are many bars, one vertical label per bar (every nth when dense): the end of the interval on the player's clock and its length
    var pitch = n > 24 ? 20 : 34, w = Math.max(640, 56 + n * pitch), h = 280, PB = h - 116, bw = Math.max(8, Math.min(40, (w - 56) / n - 6)), o = "";
    var X = function (i) { return 40 + i * ((w - 56) / n); }, Yp = function (p) { return 12 + (1 - p / 100) * (PB - 12); }, step = Math.max(1, Math.ceil(13 / ((w - 56) / n)));
    [0, 20, 50, 100].forEach(function (g) { o += S.T(34, Yp(g) + 3, g + "%", { anchor: "end", size: 9.5, fill: COL.faint }) + S.L(38, Yp(g), w - 10, Yp(g), g === M.st.tickPct ? COL.accA(.6) : COL.grid, { dash: g === M.st.tickPct ? "4 3" : null }); });
    iv.forEach(function (x, i) {
      var col = x.kind === "tick" ? COL.vio : x.kind === "quiet" ? COL.faint : x.kind === "unclear" ? COL.warn : COL.line, yt = Yp(Math.max(x.pct, 1.5));
      o += S.R(X(i), yt, bw, PB - yt, col, { rx: 2, extra: ' data-tip="' + esc(C.tm(x.a) + " - " + C.tm(x.b) + ", " + x.hrs.toFixed(1) + " " + t("bgs.u.h") + " | " + t("bgs.tick.chgd", { c: x.c, n: x.n, p: x.pct.toFixed(0) }) + (x.multi ? " | " + t("bgs.tick.multi") : "")) + '"' });
      if (i % step === 0 || i === n - 1) {
        var cx = X(i) + bw / 2, lab = C.dl(x.b) + " \u00b7 " + (x.hrs < 36 ? Math.round(x.hrs) + t("bgs.u.hs") : (x.hrs / 24).toFixed(0) + t("bgs.u.ds"));
        o += '<text transform="rotate(-90 ' + cx.toFixed(1) + " " + (h - 6) + ')" x="' + cx.toFixed(1) + '" y="' + (h - 6) + '" fill="' + (x.multi ? COL.warn : COL.dim) + '" font-size="9.5" font-family="' + FONT + '">' + esc(lab) + "</text>";
      }
    });
    // the line's own label comes last, with a halo, so that no bar can hide it
    o += '<text x="44" y="' + (Yp(M.st.tickPct) - 4).toFixed(1) + '" fill="' + COL.acc + '" font-size="10" font-family="' + FONT + '" stroke="var(--tab)" stroke-width="3" paint-order="stroke">' + esc(t("bgs.tick.line", { p: M.st.tickPct })) + "</text>";
    function sw(bg, lab, dash) { return '<span><i class="bg-sw" style="background:' + bg + (dash ? ";border:1.5px dashed var(--warn)" : "") + '"></i>' + lab + "</span>"; }
    var c1 = card(t("bgs.tick.h3"), S.svg(w, h, o, 'id="tsvg"') + '<div class="bg-legend">' + sw(COL.vio, t("bgs.tick.l1")) + sw(COL.faint, t("bgs.tick.l2")) + sw(COL.warn, t("bgs.tick.l3")) + '<span class="bg-fl">' + t("bgs.tick.l4") + "</span></div>", { save: 1, q: t("bgs.tick.q3"), note: t("bgs.tick.note1") });
    return c1;
  };

  function mod(m) { return ((Math.round(m) % 1440) + 1440) % 1440; }
  function loc(m) { var d = new Date(); d.setUTCHours(0, 0, 0, 0); d = new Date(d.getTime() + mod(m) * 6e4); return ("0" + d.getHours()).slice(-2) + ":" + ("0" + d.getMinutes()).slice(-2); }
  // one system's usual tick: only the range it usually falls in, "between 01:10 and 03:40 (22:10 - 00:40 UTC)". Never one exact time (Burak, 8 Dec).
  V.tickTxt = function (x) {
    if (!x || !x.win) return t(x && x.wide ? "bgs.tick.sys.wide" : "bgs.tick.sys.none");
    return t("bgs.tick.sys.btw", { a: loc(x.win[0]), b: loc(x.win[1]), u: C.hhmm(x.win[0]) + " - " + C.hhmm(x.win[1]) });
  };
  V.lvName = lvName;
  V.tickOf = function (name) { var k = String(name).trim().toUpperCase(); return (BG.tickT || []).filter(function (x) { return String(x.n).trim().toUpperCase() === k; })[0] || null; };
  V.tick = function (M) {
    var T = BG.tickT || [], ord = C.tickOrder(T), lv = [0, 0, 0, 0];
    T.forEach(function (x) { lv[x.level]++; });
    var rows = T.slice().sort(function (a, b) { return (a.mid == null) - (b.mid == null) || (a.mid == null ? 0 : ord(a.mid) - ord(b.mid)) || (b.level - a.level) || (a.n < b.n ? -1 : 1); });   // the order the ticks come in the day
    var head = '<div class="bg-note">' + esc(t("bgs.tick.sys.sum", { a: lv[3], b: lv[2], c: lv[1], d: lv[0] })) + "</div>";
    head += '<div class="bg-note">' + esc(t("bgs.tick.sys.how")) + '</div><div class="bg-note">' + esc(t("bgs.tick.sys.lv")) + "</div>";
    var tb = '<div class="bg-rows"><div class="bg-trow bg-th"><span>' + esc(t("bgs.tick.sys.c1")) + "</span><span>" + esc(t("bgs.tick.sys.c2")) + "</span><span>" + esc(t("bgs.tick.sys.c3")) + "</span></div>" + rows.map(function (x) {
      var txt = x.win ? esc(V.tickTxt(x)) : '<span class="bg-fl">' + esc(V.tickTxt(x)) + "</span>";
      var tip = x.win || x.wide ? t("bgs.tick.sys.tip", { n: x.used, c: x.changes }) + (x.jit && x.jitN >= 3 ? " " + t("bgs.tick.sys.jit", { j: x.jit }) : "") + (x.wide ? " " + t("bgs.tick.sys.wide") : "") : t("bgs.tick.sys.none");
      return '<div class="bg-trow" data-sys="' + esc(x.n) + '" data-tip="' + esc(tip) + '"><span>' + esc(x.n) + BG.popHtml(x.n) + "</span><span>" + txt + '</span><span class="bg-fl">' + (x.win ? esc(lvName(x.level)) + " (" + x.used + ")" : x.wide ? esc(lvName(x.level)) : "") + "</span></div>";
    }).join("") + "</div>";
    return card(t("bgs.tick.sys.h"), head + tb, { q: t("bgs.tick.sys.q"), note: t("bgs.tick.sys.note") }) + V.tickCharts(M);
  };

  // ---------- Report: always English, a fixed-width Discord block under 2,000 characters ----------
  V.reportText = function (M, ui) {
    var o = ui.rep, st = M.st, L = [], k = M.nS > 1, K = M.K, sn = M.snaps[K], f1 = S.f1, sgn = S.sg;
    var d0 = M.sys.filter(function (s) { return s.bi >= 0; })[0], bi = d0 ? d0.bi : -1, z = M.fleet[K].z;
    var ds = M.sys.filter(function (s) { return s.d != null; }), up = ds.filter(function (s) { return s.dir > 0; }).length, dn = ds.filter(function (s) { return s.dir < 0; }).length, fl = ds.length - up - dn;
    var dstr = function (x) { return new Date(x).toISOString().slice(0, 10); }, tstr = function (x) { return dstr(x) + " " + C.hhmm(C.tod(x)); };
    L.push("BGS DAILY" + (ui.faction ? " | " + ui.faction : "") + " | " + dstr(sn.t));
    L.push("Snapshot " + tstr(sn.t) + " UTC (" + C.dl(sn.t) + " local)" + (k && bi >= 0 ? ", compared with " + tstr(M.snaps[bi].t) + " (" + Math.round((sn.t - M.snaps[bi].t) / 36e5) + " h earlier)" : ""));
    L.push(M.sys.length + " systems read" + (k ? " | up " + up + " | down " + dn + " | same " + fl : "") + " | median " + f1(M.fleet[K].med));
    L.push("Band " + st.lo + "-" + st.hi + ": below " + z.low + " | in " + z.in + " | above " + z.high);
    function row(s, extra) { return f1(s.last).padStart(5) + (s.d == null ? "      " : sgn(s.d).padStart(6)) + "  " + s.n + (extra ? "  " + extra : ""); }
    var list = M.sys.filter(function (s) { return s.score > 0; }).sort(function (a, b) { return b.score - a.score; });
    var dl = list.filter(function (s) { return s.side !== "high"; }).slice(0, 8), th = list.filter(function (s) { return s.side === "high"; }).slice(0, 5);
    function plain(s) { return s.whyK[0] ? BG.trEn(s.whyK[0][0], s.whyK[0][1]).replace(/[<>]/g, "") : ""; }
    if (o.att && dl.length) { L.push(""); L.push("BOOST FIRST (value, change, system)"); dl.forEach(function (s) { L.push(row(s, plain(s))); }); }
    if (o.att && th.length) { L.push(""); L.push("ABOVE TARGET RANGE (value, change, system)"); th.forEach(function (s) { L.push(row(s, plain(s))); }); }
    if (k && o.drops) { L.push(""); L.push("LARGEST LOSSES"); ds.filter(function (s) { return s.d < 0 && s.tier === "big"; }).sort(function (a, b) { return a.d - b.d; }).slice(0, 5).forEach(function (s) { L.push(row(s)); }); }
    if (k && o.gains) { L.push(""); L.push("LARGEST GAINS"); ds.filter(function (s) { return s.d > 0 && s.tier === "big"; }).sort(function (a, b) { return b.d - a.d; }).slice(0, 5).forEach(function (s) { L.push(row(s)); }); }
    if (k && o.cross) {
      var mv = function (a) { return a.map(function (s) { return s.n + " " + f1(s.base) + ">" + f1(s.last); }).join(", "); };
      var e1 = ds.filter(function (s) { return s.base >= st.lo && s.last < st.lo; }), r1 = ds.filter(function (s) { return s.base < st.lo && s.last >= st.lo; }),
        e2 = ds.filter(function (s) { return s.base <= st.hi && s.last > st.hi; }), r2 = ds.filter(function (s) { return s.base > st.hi && s.last <= st.hi; });
      if (e1.length || r1.length || e2.length || r2.length) { L.push(""); if (e1.length) L.push("FELL BELOW " + st.lo + ": " + mv(e1)); if (r1.length) L.push("BACK ABOVE " + st.lo + ": " + mv(r1)); if (e2.length) L.push("ROSE ABOVE " + st.hi + ": " + mv(e2)); if (r2.length) L.push("BACK UNDER " + st.hi + ": " + mv(r2)); }
    }
    if (o.tick) {                                     // 0.9.81: every system ticks at its own time, the surest ones in the order of the day
      var TA = BG.tickT || [], TT = TA.filter(function (x) { return x.level === 3; }), ordR = C.tickOrder(TA);
      L.push("");
      if (!TT.length) L.push("TICK (est.): every system ticks at its own time, more snapshots needed");
      else { TT.sort(function (a, b) { return ordR(a.mid) - ordR(b.mid); }); L.push("TICK RANGES (est., UTC, each system has its own)"); TT.slice(0, 10).forEach(function (x) { L.push("  " + C.hhmm(x.win[0]) + "-" + C.hhmm(x.win[1]) + "  " + x.n); }); }
    }
    // (only a list with rows missing says so, a whole one says nothing: feedback 28. This line stays when a long report is shortened)
    var end = sn.complete ? "" : "\n\nINCOMPLETE: " + (sn.missing ? sn.missing + " rows missing" : "a page is missing") + ".", txt = L.join("\n") + end;
    while (txt.length > 1900 && L.length > 6) { L.pop(); txt = L.join("\n").trimEnd() + end; }
    return "```\n" + txt + "\n```";
  };
  V.report = function (M, ui) {
    var o = ui.rep, txt = V.reportText(M, ui), ck = function (k) { return '<label class="bg-ck" data-tip="' + esc(t("tip.bgs.rep." + k)) + '"><input type="checkbox" data-rep="' + k + '"' + (o[k] ? " checked" : "") + "> " + t("bgs.rep." + k) + "</label>"; };
    var ex = '<div class="bg-btns"><button class="btn go" data-copy="1" data-tip="' + esc(t("tip.bgs.copy")) + '">' + t("bgs.rep.copy") + '</button><button class="btn" data-csv="long" data-tip="' + esc(t("tip.bgs.csvlong")) + '">' + t("bgs.rep.csvl") + '</button><button class="btn" data-csv="wide" data-tip="' + esc(t("tip.bgs.csvwide")) + '">' + t("bgs.rep.csvw") + "</button></div>";
    var fac = '<label class="bg-ck" data-tip="' + esc(t("tip.bgs.faction")) + '">' + t("bgs.rep.faction") + ' <input class="bg-in" id="rfac" maxlength="60" value="' + esc(ui.faction || "") + '"></label>';
    var fields = [["hdr"], ["snap"], ["cnt"], ["band"], ["def"], ["thi"], ["dg"], ["cross"], ["tick"], ["foot"]];
    return '<div class="bg-split"><div>' + card(t("bgs.rep.h"), ck("att") + ck("drops") + ck("gains") + ck("cross") + ck("tick") + " " + fac + '<pre class="bg-rep" id="reptxt">' + esc(txt) + '</pre><div class="bg-cnt ' + (txt.length > 2000 ? "bg-dn" : "") + '">' + t("bgs.rep.cnt", { n: txt.length }) + "</div>" + ex, { q: t("bgs.rep.q"), note: t("bgs.rep.note") }) +
      "</div><div>" + card(t("bgs.rep.fields"), '<table class="bg-t wr"><tbody>' + fields.map(function (r) { return "<tr><td><b>" + t("bgs.fd." + r[0]) + '</b></td><td class="bg-fl">' + t("bgs.fd." + r[0] + ".d", { m: M.st.minor }) + "</td></tr>"; }).join("") + "</tbody></table>") + "</div></div>";
  };
  V.csv = function (M, kind) {
    var q = function (s) { return '"' + String(s).replace(/"/g, '""') + '"'; }, L = [];
    if (kind === "wide") {
      L.push(["system"].concat(M.snaps.map(function (s) { return new Date(s.t).toISOString(); })).join(","));
      M.sys.forEach(function (s) { L.push([q(s.n)].concat(s.v.map(function (v) { return v == null ? "" : v.toFixed(1); })).join(",")); });
    } else {
      L.push("snapshot_utc,system,influence,change_vs_previous_reading,flag");
      M.sys.forEach(function (s) { var p = null; s.v.forEach(function (v, i) { if (v == null) return; L.push([new Date(M.snaps[i].t).toISOString(), q(s.n), v.toFixed(1), p == null ? "" : (v - p).toFixed(1), s.f[i] === "w" ? "accepted_after_warning" : s.f[i] === "e" ? "typed" : ""].join(",")); p = v; }); });
    }
    return "﻿" + L.join("\r\n");
  };
})();
