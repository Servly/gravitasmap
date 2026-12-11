"use strict";
// GRAVITAS Detailed Logbook (the Journal library), part 1: the data side in the window and the small helpers every part shares.
// The directory comes from Rust (jlib/, the `jlib_dir` command): one record per Journal file. Here it becomes typed arrays, one slot per file, in time
// order, and a sparse table of event counts. Nothing of a Journal line is kept here: the lines stay in the game's files and are asked for one page at a time.
(function () {
  var D = window.JLD = {}, U = D.U = {}, H = null, loc = "en";

  /* ---------- the host (app.js gives t, lang, invoke) and the texts ---------- */
  D.start = function (h) { H = h; U.setLoc(); };
  D.host = function () { return H; };
  var T = D.T = function (k, v) { return H ? H.t(k, v) : k; };
  D.invoke = function (cmd, args) { return H && H.invoke ? H.invoke(cmd, args || {}) : Promise.reject(new Error("no host")); };

  /* ---------- numbers, dates, names in the app's language (never the PC's) ---------- */
  var NF = null, MON = [], MONL = [], WDN = [];
  U.setLoc = function () {
    var c = String(H && H.lang ? H.lang() : "en").toLowerCase();
    loc = c === "pt-br" || c === "pt" ? "pt-BR" : ["de", "es", "fr", "ru"].indexOf(c.slice(0, 2)) >= 0 ? c.slice(0, 2) : "en";
    NF = new Intl.NumberFormat(loc);
    var m = new Intl.DateTimeFormat(loc, { month: "short", timeZone: "UTC" }), ml = new Intl.DateTimeFormat(loc, { month: "long", timeZone: "UTC" }), w = new Intl.DateTimeFormat(loc, { weekday: "short", timeZone: "UTC" }), i;
    MON = []; MONL = []; WDN = [];
    for (i = 0; i < 12; i++) { MON.push(m.format(Date.UTC(2024, i, 15)).replace(/\.$/, "")); MONL.push(ml.format(Date.UTC(2024, i, 15))); }
    for (i = 0; i < 7; i++) WDN.push(w.format(Date.UTC(2024, 0, 1 + i)).replace(/\.$/, ""));   // 1 Jan 2024 was a Monday
    U.mon = MON; U.monL = MONL; U.wdn = WDN;
  };
  U.mon = MON; U.monL = MONL; U.wdn = WDN;
  U.n = function (x) { return (NF || (NF = new Intl.NumberFormat(loc))).format(Math.round(x)); };
  U.esc = function (s) { return String(s).replace(/[&<>"]/g, function (c) { return c === "&" ? "&amp;" : c === "<" ? "&lt;" : c === ">" ? "&gt;" : "&quot;"; }); };
  U.bytes = function (b) { return b < 1024 ? Math.round(b) + " B" : b < 1048576 ? (b / 1024).toFixed(b < 10240 ? 1 : 0) + " KB" : b < 1073741824 ? (b / 1048576).toFixed(b < 1.05e7 ? 2 : 1) + " MB" : (b / 1073741824).toFixed(2) + " GB"; };
  U.ms = function (x) { return x < 10 ? x.toFixed(2) : x < 100 ? x.toFixed(1) : String(Math.round(x)); };
  U.p2 = function (x) { return (x < 10 ? "0" : "") + x; };
  U.clock = function (s) { s = Math.max(0, Math.round(s)); return U.p2((s / 3600) | 0) + ":" + U.p2(((s % 3600) / 60) | 0) + ":" + U.p2(s % 60); };
  U.dur = function (min) { min = Math.round(min); return min >= 60 ? T("jl.u.hm", { h: (min / 60) | 0, m: min % 60 }) : T("jl.u.min", { m: min }); };
  U.date = function (d) { return d.getUTCDate() + " " + MON[d.getUTCMonth()] + " " + d.getUTCFullYear(); };
  U.hhmm = function (d) { return U.p2(d.getUTCHours()) + ":" + U.p2(d.getUTCMinutes()); };
  // the colours of the kinds of play, from the theme (read again when the theme changes)
  U.pal = function () {
    var cs = getComputedStyle(document.documentElement);
    function g(n, f) { return (cs.getPropertyValue(n) || "").trim() || f; }
    return [g("--cyan", "#6ae8ff"), g("--warn", "#ffcc66"), g("--accent", "#ff6ad5"), "#ff9a5c", g("--violet", "#a77bff"), g("--good", "#7dff9b"), "#9fb4d6", "#6f7a99"];
  };
  U.svg = function (ev) { return window.GVL ? GVL.svg(ev) : ""; };
  U.say = function (j) { try { return window.GVL ? GVL.line(j) || "" : ""; } catch (e) { return ""; } };
  U.famName = function (f) { return T("jl.fam." + f); };

  /* ---------- kinds of play (the colour of a file) and lenses ---------- */
  D.PLAY = [{ id: "explore" }, { id: "trade" }, { id: "fight" }, { id: "mine" }, { id: "mission" }, { id: "build" }, { id: "hangar" }, { id: "other" }];
  D.playName = function (p) { return T("jl.play." + D.PLAY[p].id); };
  var FAM2PLAY = { scan: 0, planet: 0, foot: 0, srv: 0, trade: 1, carrier: 1, combat: 2, danger: 2, law: 2, mining: 3, mission: 4, colony: 5, ship: 6, engineer: 6, service: 6 };
  var KIND2PLAY = { RedeemVoucher: 2, SellExplorationData: 0, MultiSellExplorationData: 0, SellOrganicData: 0, BuyExplorationData: 0, FuelScoop: 0, MarketBuy: 1, MarketSell: 1 };
  // the lens: how strong each day is for one kind of play. The kinds are names (the ones this library has are used).
  D.LENS = [
    { id: "all", kinds: null },
    { id: "combat", kinds: ["ShipTargeted", "UnderAttack", "ShieldState", "Bounty", "FactionKillBond", "CapShipBond", "Interdicted", "Interdiction", "HullDamage", "HeatWarning", "Died"] },
    { id: "money", kinds: ["MarketSell", "RedeemVoucher", "SellExplorationData", "MultiSellExplorationData", "SellOrganicData", "MissionCompleted", "Bounty"] },
    { id: "travel", kinds: ["FSDJump", "StartJump", "FSDTarget", "NavRoute", "SupercruiseEntry", "SupercruiseExit", "CarrierJump"] },
    { id: "law", kinds: ["CommitCrime", "CrimeBountyPayoff", "PayFines", "PayBounties", "Bounty"] },
    { id: "explore", kinds: ["Scan", "FSSDiscoveryScan", "SAASignalsFound", "CodexEntry", "ScanOrganic", "SellExplorationData"] }
  ];
  // events the game writes once at the top or the end of a file, and events that repeat all the time and say little
  var HEADER = {}, NOISE = {};
  ["Fileheader", "Commander", "Materials", "Rank", "Progress", "Reputation", "Statistics", "LoadGame", "Loadout", "Missions", "Powerplay", "ShipLocker", "Backpack", "EngineerProgress", "SquadronStartup",
    "StoredShips", "StoredModules", "Continued", "Shutdown", "NewCommander", "ClearSavedGame", "ReservedNewContactDetails", "FCMaterials"].forEach(function (k) { HEADER[k] = 1; });
  ["Music", "FSSSignalDiscovered", "ShipLocker"].forEach(function (k) { NOISE[k] = 1; });
  D.isHeaderName = function (nm) { return !!HEADER[nm]; };
  D.isNoiseName = function (nm) { return !!NOISE[nm]; };
  D.isNoise = function (k) { return D.kNoise ? D.kNoise[k] === 1 : false; };

  /* ---------- the directory ---------- */
  var MIN = 60, DAYMS = 86400000;
  // a Journal's name carries its start (local time), used only when the file has no time inside
  function nameTime(nm) {
    var m = /^Journal\.(\d{4})-(\d{2})-(\d{2})T(\d{2})(\d{2})(\d{2})/.exec(nm) || /^Journal\.(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})(\d{2})/.exec(nm);
    if (!m) return 0;
    var y = +m[1]; if (y < 100) y += 2000;
    return Date.UTC(y, +m[2] - 1, +m[3], +m[4], +m[5], +m[6]) / 1000;
  }
  D.n = 0;
  D.apply = function (L) {
    var t00 = performance.now(), n0 = L.n.length, i, j, idx = new Array(n0), t0s0 = new Float64Array(n0);
    for (i = 0; i < n0; i++) { idx[i] = i; t0s0[i] = L.t0[i] || nameTime(L.n[i]); }
    idx.sort(function (a, b) { return t0s0[a] - t0s0[b] || a - b; });      // time order (the Journals are named by local start time; the lines carry UTC)
    var n = n0, K = L.kinds.length;
    D.n = n; D.names = new Array(n); D.byName = {}; D.kinds = L.kinds; D.vers = L.vers; D.K = K; D.V = L.vers.length;
    D.KI = {}; D.kNoise = new Uint8Array(K); D.kHead = new Uint8Array(K); D.kPlay = new Int8Array(K); D.kFam = new Uint8Array(K); D.FAMS = []; var famIdx = {};
    for (i = 0; i < K; i++) {
      var nm = L.kinds[i], fam = window.GVL ? GVL.fam(nm) : "other", p;
      D.KI[nm] = i; D.kNoise[i] = NOISE[nm] ? 1 : 0; D.kHead[i] = HEADER[nm] ? 1 : 0;
      p = KIND2PLAY[nm] != null ? KIND2PLAY[nm] : FAM2PLAY[fam] != null ? FAM2PLAY[fam] : -1; D.kPlay[i] = NOISE[nm] || HEADER[nm] ? -1 : p;
      if (famIdx[fam] == null) { famIdx[fam] = D.FAMS.length; D.FAMS.push(fam); } D.kFam[i] = famIdx[fam];
    }
    D.t0 = new Float64Array(n); D.t1 = new Float64Array(n); D.dur = new Float32Array(n); D.sz = new Float64Array(n); D.lines = new Uint32Array(n); D.ver = new Uint16Array(n); D.odyssey = new Uint8Array(n); D.cmdr = new Uint16Array(n);
    D.yr = new Uint16Array(n); D.mo = new Uint8Array(n); D.dom = new Uint8Array(n); D.wd = new Uint8Array(n); D.doy = new Uint16Array(n); D.prof = new Uint8Array(n);
    D.kOff = new Uint32Array(n + 1);
    var nnz = 0; for (i = 0; i < n0; i++) nnz += L.k[i].length / 2;
    D.kK = new Uint16Array(nnz); D.kC = new Uint32Array(nnz);
    var at = 0, tl = 0, tb = 0, ymin = 9999, ymax = 0, pw = new Float64Array(8);
    for (j = 0; j < n; j++) {
      i = idx[j]; D.names[j] = L.n[i]; D.byName[L.n[i]] = j;
      var t0 = t0s0[i], t1 = L.t1[i] || t0, d = new Date(t0 * 1000);
      D.t0[j] = t0; D.t1[j] = t1; D.dur[j] = Math.max(0, Math.round((t1 - t0) / MIN)); D.sz[j] = L.sz[i]; D.lines[j] = L.ln[i]; D.ver[j] = L.v[i]; D.odyssey[j] = L.od[i]; D.cmdr[j] = L.cm[i];
      D.yr[j] = d.getUTCFullYear(); D.mo[j] = d.getUTCMonth(); D.dom[j] = d.getUTCDate(); D.wd[j] = (d.getUTCDay() + 6) % 7;
      D.doy[j] = Math.round((Date.UTC(D.yr[j], D.mo[j], D.dom[j]) - Date.UTC(D.yr[j], 0, 1)) / DAYMS);
      if (D.yr[j] < ymin) ymin = D.yr[j]; if (D.yr[j] > ymax) ymax = D.yr[j];
      tl += L.ln[i]; tb += L.sz[i];
      var row = L.k[i], b = 0, bv = -1; pw.fill(0);
      D.kOff[j] = at;
      for (var q = 0; q < row.length; q += 2) {
        D.kK[at] = row[q]; D.kC[at] = row[q + 1]; at++;
        var pl = D.kPlay[row[q]]; if (pl >= 0) pw[pl] += row[q + 1];
      }
      for (q = 0; q < 7; q++) if (pw[q] > bv) { bv = pw[q]; b = q; }
      D.prof[j] = bv > 0 ? b : 7;
    }
    D.kOff[n] = at;
    D.totLines = tl; D.totBytes = tb; D.yMin = n ? ymin : new Date().getUTCFullYear(); D.yMax = n ? ymax : D.yMin;
    D._rates = null; D.ms = performance.now() - t00;
    D.jsBytes = [D.t0, D.t1, D.dur, D.sz, D.lines, D.ver, D.odyssey, D.cmdr, D.yr, D.mo, D.dom, D.wd, D.doy, D.prof, D.kOff, D.kK, D.kC].reduce(function (s2, a2) { return s2 + a2.byteLength; }, 0) + D.names.reduce(function (s2, x) { return s2 + x.length + 24; }, 0);
    // the versions, in the order they first show up in time
    var seen = {}, order = []; for (i = 0; i < n; i++) { var v = D.ver[i]; if (!seen[v]) { seen[v] = 1; order.push(v); } }
    D.verOrder = order;
  };
  // the library was closed: the directory leaves the page too (the arrays are replaced by empty ones)
  D.reset = function () { D.apply({ n: [], t0: [], t1: [], sz: [], ln: [], v: [], od: [], cm: [], k: [], kinds: [], vers: [""] }); D.ms = 0; D.jsBytes = 0; };
  // the game's version text ("4.5.0.0", "4.0.0.1500", "r121645/r0 ") as numbers; text with no number in front counts as old
  function verNums(s) { var m = /^\s*(\d+)(?:\.(\d+))?(?:\.(\d+))?(?:\.(\d+))?/.exec(String(s || "")); return m ? [+m[1], +(m[2] || 0), +(m[3] || 0), +(m[4] || 0)] : null; }
  D.verAtLeast = function (s, min) {
    var a = verNums(s), b = verNums(min), i; if (!a || !b) return false;
    for (i = 0; i < 4; i++) if (a[i] !== b[i]) return a[i] > b[i];
    return true;
  };
  D.verName = function (v) { return v === 0 || !D.vers[v] ? T("jl.ver.unknown") : D.vers[v]; };
  D.dateOf = function (i) { return new Date(D.t0[i] * 1000); };
  D.countOf = function (i, k) {
    var a = D.kOff[i], b = D.kOff[i + 1] - 1, K = D.kK;
    while (a <= b) { var m = (a + b) >> 1; if (K[m] === k) return D.kC[m]; if (K[m] < k) a = m + 1; else b = m - 1; }
    return 0;
  };
  // lines per kind per game version, for the patch comparison
  D.rates = function () {
    if (D._rates) return D._rates;
    var V = D.vers.length, K = D.K, sums = new Float64Array(V * K), ln = new Float64Array(V), fl = new Uint32Array(V), i, a;
    for (i = 0; i < D.n; i++) { var v = D.ver[i]; fl[v]++; ln[v] += D.lines[i]; for (a = D.kOff[i]; a < D.kOff[i + 1]; a++) sums[v * K + D.kK[a]] += D.kC[a]; }
    return (D._rates = { sums: sums, lines: ln, files: fl });
  };
  // the question's kinds as the flags the lens and the directory use
  D.kindsOf = function (names) { var f = new Uint8Array(D.K || 1); (names || []).forEach(function (x) { if (D.KI[x] != null) f[D.KI[x]] = 1; }); return f; };

  /* ---------- the real notes of the 4.5.0.0 comparison (notes/journal-4.5.0.0.md, 11 Dec 2026): the keys are jl.patch.<Event> ---------- */
  D.PATCH_EVENTS = ["ShipTargeted", "CommitCrime", "CrimeBountyPayoff", "Bounty", "FSDJump"];
  D.PATCH_VERSION = "4.5.0.0";
})();
