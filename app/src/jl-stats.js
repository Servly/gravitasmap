"use strict";
// GRAVITAS Detailed Logbook, the STATISTICS on the page while the question is about them (jl-pages.js): every figure the game counts for the commander, from the newest
// `Statistics` line of the Journals (the game writes one each time he enters the game). Rust (jlib/fig_stats.rs) finds the line and sends it as it stands, this file
// gives the names and the units. Groups and figures keep the game's order. What the game adds one day and this file has no name for stands there under its own name.
// Nothing is worked out here: a figure the game does not give is not shown. While the block is shown it asks every two seconds for a newer line, else nothing.
(function () {
  var D = window.JLD, U = D.U, T = D.T, S = D.say, P = D.page, X = D.stats = {};
  var EVERY = 2000, BUSY = 300;
  // the five figures that are always seen
  var TOP = [["Bank_Account", "Current_Wealth"], ["Exploration", "Time_Played"], ["Exploration", "Total_Hyperspace_Distance"], ["Exploration", "Systems_Visited"], ["Combat", "Bounties_Claimed"]];
  // the figures in credits
  var CR = "Assassination_Profits|Average_Profit|Black_Markets_Profits|Bounty_Hunting_Profit|CQC_Credits_Earned|Combat_Bond_Profits|Current_Wealth|Exploration_Profits|" +
    "FLEETCARRIER_OUTFITTING_PROFIT|FLEETCARRIER_REFUEL_PROFIT|FLEETCARRIER_SHIPYARD_PROFIT|FLEETCARRIER_STOLENPROFIT_TOTAL|FLEETCARRIER_STOLENSPEND_TOTAL|" +
    "FLEETCARRIER_TRADEPROFIT_TOTAL|FLEETCARRIER_TRADESPEND_TOTAL|FLEETCARRIER_VOUCHERS_PROFIT|First_Logged_Profits|Highest_Bounty|Highest_Payout|Highest_Single_Reward|" +
    "Highest_Single_Transaction|Market_Profits|Mining_Profits|Multicrew_Credits_Total|Multicrew_Fines_Total|NpcCrew_TotalWages|OnFoot_Combat_Bonds_Profits|Organic_Data_Profits|" +
    "PP2_Highest_Bounty|PP2_Total_Bounties|PP2_Total_Fines|Payoff_contact_Total|Payoff_shipscan_Total|Payoff_underworld_Total|Salvage_Illegal_POI|Salvage_Illegal_Settlements|" +
    "Salvage_Legal_POI|Salvage_Legal_Settlements|SearchRescue_Profit|Spent_On_Ammo_Consumables|Spent_On_Fuel|Spent_On_Insurance|Spent_On_Outfitting|Spent_On_Premium_Stock|" +
    "Spent_On_Repairs|Spent_On_Ships|Spent_On_Shuttles|Spent_On_Suit_Consumables|Spent_On_Suits|Spent_On_Weapons|Squadron_Bank_Commodities_Deposited_Value|" +
    "Squadron_Bank_Commodities_Withdrawn_Value|Squadron_Bank_Credits_Deposited|Squadron_Bank_Credits_Withdrawn|Squadron_Bank_PersonalAssets_Deposited_Value|" +
    "Squadron_Bank_PersonalAssets_Withdrawn_Value|Squadron_Bank_Ships_Deposited_Value|Total_Bounties|Total_Cleared_Unclaimed_Bounties|Total_Fines|Value_Stolen_StateChange|" +
    "illegalGoods_Average_Profit|illegalGoods_Highest_ProfitPerItem|illegalGoods_Highest_Single_Transaction|illegalGoods_Profits|pfb_highest|pfb_total|" +
    "stolenGoods_Average_Profit|stolenGoods_Highest_ProfitPerItem|stolenGoods_Highest_Single_Transaction|stolenGoods_Profits";
  // one of the game's names has a word this app does not write: its figure stands in the language files under another name, and a new one with that word gets a plain name
  function plain(f) { return /mal.are/i.test(f); }
  // units: what the game writes is the bare number. A figure that is not named here has none
  var UNIT = {
    s: /^(Time_Played|CQC_Time_Played|Multicrew_(Gunner_|Fighter_)?Time_Total)$/, ly: /^(Total_Hyperspace_Distance|Greatest_Distance_From_Start|Shuttle_Distance_Travelled|FLEETCARRIER_DISTANCE_TRAVELLED)$/,
    m: /^OnFoot_Distance_Travelled$/, mc: /^MercCoins_/,
    cr: new RegExp("^(" + CR + ")$")
  };
  var el = {}, on = false, timer = 0, asking = false, stamp = 0, had = null, R = {}, V = null, open = false, NF = null, nl = "", err = "";

  function $(x) { return document.getElementById(x); }
  function txt(n, v) { if (n.textContent !== v) n.textContent = v; }
  function vis(n, x) { if (n.hidden === x) n.hidden = !x; }
  function build() {
    if (el.box) return; el.box = $("jlStatistics");
    el.box.innerHTML = '<div class="dl-stats jm-stats">' + TOP.map(function (x, i) { return '<div class="stat" id="st2T' + i + '"><b></b><span></span></div>'; }).join("") +
      '<div class="jm-more"><button type="button" class="btn ghost sm" id="st2Open" aria-expanded="false" aria-controls="st2Part"></button><small id="st2When" aria-live="polite"></small></div></div>' +
      '<section class="card st2-all" id="st2Part" hidden><div class="st2-top"><span id="st2Of"></span><button type="button" class="btn ghost sm" id="st2Line"></button></div><div class="st2-cols" id="st2Cols"></div></section>';
    ["Open", "When", "Part", "Of", "Line", "Cols"].forEach(function (k) { el[k] = $("st2" + k); });
    el.Open.addEventListener("click", function () { open = !open; fill(); D.history.fit(); });
    el.Line.addEventListener("click", function () { if (R.line) P.openLine(R.line.file, R.line.n, { onClose: function () { if (on && !el.Part.hidden) el.Line.focus(); } }); });
  }
  function word(k, own) { var s = T(k); return s === k ? own : s; }
  X.group = function (g) { return word("jl.st2.g." + g, plain(g) ? T("jl.st2.another") : S.title(g)); };
  X.name = function (g, f) { return word("jl.st2." + g + "." + (plain(f) ? f.replace(/^mal.are/i, "Sabotage") : f), plain(f) ? T("jl.st2.another") : S.title(f)); };
  function frac(x, n) { if (nl !== U.loc()) { nl = U.loc(); NF = {}; } return (NF[n] || (NF[n] = new Intl.NumberFormat(nl, { maximumFractionDigits: n }))).format(x); }
  // a figure with its unit. The game gives numbers, a few texts, and maybe one day something else
  X.value = function (f, v) {
    if (typeof v !== "number") return v == null ? "-" : typeof v === "object" ? JSON.stringify(v) : String(v).replace(/^\$|;$/g, "");
    if (UNIT.s.test(f)) { var m = Math.floor(v / 60); return T("jl.u.hm", { h: U.n(Math.floor(m / 60)), m: m % 60 }); }
    if (UNIT.cr.test(f)) return T("logbook.u.cr", { n: U.n(v) });
    var n = frac(v, 2); return UNIT.ly.test(f) ? T("logbook.u.ly", { n: n }) : UNIT.m.test(f) ? T("jl.st2.u.m", { n: n }) : UNIT.mc.test(f) ? T("jl.st2.u.mc", { n: n }) : n;
  };
  // [group, [[field, value], ...]], in the game's order. A figure that stands in no group gets one of its own
  X.groups = function (v) {
    var out = [], rest = []; if (!v) return out;
    for (var g in v) { if (g === "timestamp" || g === "event") continue; var x = v[g]; if (x && typeof x === "object" && !Array.isArray(x)) out.push([g, Object.keys(x).map(function (f) { return [f, x[f]]; })]); else rest.push([g, x]); }
    if (rest.length) out.push(["other", rest]); return out;
  };
  // (the game's own name of a figure, so it can be typed in the box)
  function tip(f) { return plain(f) ? "" : T("tip.jl.st2.fig", { f: f }); }

  function texts() {
    if (!el.box) return; var n = X.groups(V).reduce(function (a, g) { return a + g[1].length; }, 0);
    txt(el.Open, T(open ? "jl.st2.shut" : "jl.st2.open", { n: U.n(n) })); el.Open.title = T("tip.jl.st2.open"); el.Open.setAttribute("aria-expanded", open ? "true" : "false"); el.Open.classList.toggle("on", open); vis(el.Open, !!V);
    txt(el.Line, T("jl.st2.line")); el.Line.title = T("tip.jl.st2.line");
  }
  function fill() {
    if (!el.box) return; texts(); vis(el.Part, open && !!V);
    TOP.forEach(function (x, i) { var e = $("st2T" + i), v = V && V[x[0]] ? V[x[0]][x[1]] : undefined; txt(e.children[0], v === undefined ? "-" : X.value(x[1], v)); txt(e.children[1], X.name(x[0], x[1])); e.title = tip(x[1]); });
    if (open && V) {
      el.Cols.innerHTML = X.groups(V).map(function (g) {
        return '<section class="st2-g"><h4>' + U.esc(X.group(g[0])) + "</h4>" + g[1].map(function (f) {
          return '<div class="st2-r' + (f[1] === 0 ? " z" : "") + '" title="' + U.esc(tip(f[0])) + '"><span>' + U.esc(X.name(g[0], f[0])) + "</span><i></i><b>" + U.esc(X.value(f[0], f[1])) + "</b></div>";
        }).join("") + "</section>";
      }).join("");
    }
    state();
  }
  // whose figures: said beside the time when it is not plain (Legacy, a test version, more than one commander)
  function whose(l) { return T("jl.st2.cmdr", { c: l.realm ? T("jl.cr.realm." + l.realm, { c: l.cmdr }) : l.cmdr }); }
  function state() {
    if (!el.box) return; var l = R.line, t = l ? T("jl.st2.asof", { d: U.date(new Date(l.t * 1000)), h: U.hms(l.t) }) : "";
    var days = R.days ? " " + T("jh.days", { d: T("jl.range." + R.days) }) : "";
    txt(el.When, err ? T("jl.empty.err") : V ? t + (l.cmdr && (l.realm || D.whose || R.many) ? ", " + whose(l) : "") : R.scanning || !stamp ? T("jh.wait") : T("jl.st2.none")); el.When.title = l ? T("tip.jl.st2.asof") + "\n" + U.when(l.t) + (l.cmdr ? "\n" + whose(l) : "") : "";
    txt(el.Of, l ? [t, l.cmdr ? whose(l) : ""].filter(Boolean).join(", ") + "." + days : "");
  }

  function look() {
    if (!on || asking) return; asking = true; clearTimeout(timer); var w = D.whose || null; if (w !== had) { had = w; stamp = 0; }   // (the commander chosen in the Credits)
    D.invoke("jlib_stats_look", { a: { stamp: stamp, who: w ? [w.id, w.realm, w.name] : null } }).then(function (r) {
      asking = false; if (!r || r.enabled === false) return plan(EVERY); if (!r.ok) throw r.error; err = ""; if (w !== (D.whose || null)) return look();
      var was = R.line; R = r;
      if (r.line === undefined) { R.line = was; state(); }
      else { stamp = r.stamp; V = null; if (r.line) try { V = JSON.parse(r.line.text); } catch (e) { V = null; } fill(); }
      plan(r.scanning && !V ? BUSY : EVERY);
    }).catch(function (e) { asking = false; err = String(e && e.message || e || "?"); state(); plan(3000); });
  }
  function plan(ms) { clearTimeout(timer); timer = on ? setTimeout(look, ms) : 0; }

  X.look = look;
  X.debug = function () { return { R: R, V: V, on: on, timer: timer, UNIT: UNIT }; };
  P.add({ id: "statistics", box: "jlStatistics", words: "jl.fig.words.statistics", en: "statistics", kinds: ["Statistics"],
    show: function () { build(); on = true; fill(); look(); },
    hide: function () { on = false; clearTimeout(timer); timer = 0; },
    relang: fill
  });
})();
