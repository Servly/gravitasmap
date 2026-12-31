"use strict";
// GRAVITAS Detailed Logbook: a Journal line as one sentence, in the app's language (the History page).
// The sentences stand in the language files, one key per event: jh.s.<Event>, or jh.s.<Event>.<case> when a line can mean two things. {Field} is a value of the line,
// [ ... ] is left out when a value in it is missing. An event without a sentence shows its name and its values, so no line is ever without a row.
// The same texts are searched: S.fixed(words) tells Rust which kinds of line say a typed word themselves, so what a row shows is what is found.
// Everything a line holds is escaped here before it becomes HTML.
(function () {
  var D = window.JLD, U = D.U, T = D.T, S = D.say = {}, SHIPS = Object.create(null), parts = Object.create(null);

  // two meanings of one event: [case, what the line has in it], the first that fits counts
  var CASE = {
    StartJump: [["hyper", '"JumpType":"Hyperspace"'], ["cruise", '"JumpType":"Supercruise"']],
    Touchdown: [["ship", '"PlayerControlled":false'], ["you", '"PlayerControlled":true']], Liftoff: [["ship", '"PlayerControlled":false'], ["you", '"PlayerControlled":true']],
    Location: [["dock", '"Docked":true'], ["", '"Docked":false']], Scan: [["planet", '"PlanetClass":'], ["star", '"StarType":'], ["", ""]],
    ScanOrganic: [["first", '"ScanType":"Log"'], ["next", '"ScanType":"Sample"'], ["done", '"ScanType":"Analyse"']],
    ShipTargeted: [["on", '"TargetLocked":true'], ["off", '"TargetLocked":false']], UnderAttack: [["you", '"Target":"You"'], ["", ""]],
    ShieldState: [["up", '"ShieldsUp":true'], ["down", '"ShieldsUp":false']], HullDamage: [["fighter", '"Fighter":true'], ["you", '"PlayerPilot":true'], ["", ""]],
    Interdicted: [["yes", '"Submitted":true'], ["no", '"Submitted":false']], Friends: [["on", '"Status":"Online"'], ["off", '"Status":"Offline"'], ["", ""]],
    Embark: [["srv", '"SRV":true'], ["taxi", '"Taxi":true'], ["", ""]], Disembark: [["srv", '"SRV":true'], ["taxi", '"Taxi":true'], ["", ""]],
    CarrierBankTransfer: [["in", '"Deposit":'], ["out", '"Withdraw":']],
    ReceiveText: [["ch", '"From":""'], ["", ""]], GameModeChange: [["op", '"GameMode":"Operation"'], ["main", '"GameMode":"MainGame"']]
  };
  var SAME = { MultiSellExplorationData: "SellExplorationData" };
  // how a value is written: money, light years, tons, a share. "Event.Field" goes before "Field"
  var AS = { "RefuelAll.Amount": "t1", "FuelScoop.Scooped": "t1", "FuelScoop.Total": "t1", "CarrierDepositFuel.Amount": "t", "CarrierDepositFuel.Total": "t", JumpDist: "ly", Health: "pct", BoostValue: "d1",
    BlueprintName: "code", CrimeType: "code", "RedeemVoucher.Type": "code", Reason: "code", "Scanned.ScanType": "code", GameMode: "code", "LaunchDrone.Type": "code", Ship: "ship", ShipType: "ship", StoreOldShip: "ship", KillerShip: "ship" };
  "Deposit Withdraw CarrierBalance TotalReward Reward Bounty Amount Cost TotalCost TotalSale TotalEarnings BuyPrice SellPrice ShipPrice TransferPrice TransferCost".split(" ").forEach(function (k) { AS[k] = "cr"; });

  // on foot the game writes the suit where the ship stands
  var SUITS = { FlightSuit: "Flight Suit", UtilitySuit: "Maverick Suit", ExplorationSuit: "Artemis Suit", TacticalSuit: "Dominator Suit" }, SHIPF = ["Ship", "ShipType", "StoreOldShip", "KillerShip", "Target"];
  AS["Bounty.Target"] = "ship";
  // Python_NX is how the game writes python_nx in some of its events
  function cased(id) { return id.replace(/(^|_)([a-z])/g, function (m, a, b) { return a + b.toUpperCase(); }).replace(/mk([iv]+)$/i, function (m, a) { return "Mk" + a.toUpperCase(); }).replace(/_nx$/i, "_NX").replace(/xl$/, "XL").replace("back", "Back").replace("winder", "Winder").replace("transport", "Transport").replace(/^Typex/, "TypeX"); }

  function val(d, k) { return window.GVL && GVL.val ? GVL.val(d, k) : ""; }
  // a fraction is cut, never rounded: what is shown stands in the line and is found when it is typed
  function cutn(x, k) { var m = Math.pow(10, k), v = Math.trunc(x * m + (x < 0 ? -1e-9 : 1e-9)) / m; return new Intl.NumberFormat(U.loc(), { minimumFractionDigits: k, maximumFractionDigits: k }).format(v); }
  // onFoot_detectionOfWeapon -> On foot detection of weapon
  function code(v) { var t = String(v).replace(/_/g, " ").replace(/([a-z0-9])([A-Z])/g, "$1 $2").trim().replace(/ [A-Z](?=[a-z])/g, function (m) { return m.toLowerCase(); }); return t.charAt(0).toUpperCase() + t.slice(1); }
  function sum(a, f) { return (Array.isArray(a) ? a : []).reduce(function (t, x) { return t + f(x || {}); }, 0); }
  function list(a, n) { return (Array.isArray(a) ? a : []).slice(0, 4).map(function (x) { return U.n(x[n] || 0) + " t " + (val(x, "Name") || val(x, "Type")); }).join(", ") + (a && a.length > 4 ? " …" : ""); }
  // values that are put together from more than one field
  var MADE = {
    Mission: function (d) { return val(d, "LocalisedName") || code(val(d, "Name")); },
    Owed: function (d) { var t = (Number(d.Fine) || 0) + (Number(d.Bounty) || 0) + sum(d.Jurisdictions, function (j) { return (Number(j.Fine) || 0) + (Number(j.Bounty) || 0); }); return t ? cr(t) : ""; },
    Life: function (d) { return cr(sum(d.BioData, function (b) { return (Number(b.Value) || 0) + (Number(b.Bonus) || 0); })); },
    Wealth: function (d) { var n = (d.Bank_Account || {}).Current_Wealth; return n == null ? "" : cr(n); },
    Items: function (d) { return d.Contributions ? list(d.Contributions, "Amount") : list(d.Transfers, "Count"); },
    Paid: function (d) { return d.Paid ? U.n(d.Paid.Quantity) + " " + val(d.Paid, "Material") : ""; },
    Received: function (d) { return d.Received && d.Received.Quantity != null ? U.n(d.Received.Quantity) + " " + val(d.Received, "Material") : val(d, "Received"); },
    // a body has the name of its system in it already: Sol, Earth but Achenar 3 and not Achenar, Achenar 3
    At: function (d) { var s = val(d, "StarSystem") || val(d, "System") || val(d, "SystemName"), b = val(d, "Body"); return !b || b.toLowerCase().indexOf(s.toLowerCase()) === 0 ? b || s : s ? s + ", " + b : b; },
    // what an engineer was given: goods or materials with their number, or credits
    Gift: function (d) { var n = val(d, "Commodity") || val(d, "Material"); return d.Quantity == null ? n : n ? U.n(d.Quantity) + " " + n : cr(d.Quantity); },
    Gave: function (d) { return (Array.isArray(d.Offered) ? d.Offered : []).map(function (x) { return U.n(x.Count || 0) + " " + val(x, "Name"); }).join(", "); },
    With: function (d) { return !d.ToItem || d.ToItem === "Null" ? "" : val(d, "ToItem"); },
    What: function (d) { return Object.keys(d).filter(function (k) { return k !== "event" && k !== "timestamp"; }).map(function (k) { return S.title(k) + " " + d[k]; }).join(", "); }
  };
  function cr(n) { n = Number(n); return isFinite(n) ? T("logbook.u.cr", { n: U.n(n) }) : ""; }
  function value(ev, k, d, made) {
    if (k === "Made") return made || "";
    if (MADE[k] && !(k === "Received" && typeof d.Received === "string")) return MADE[k](d);
    var v = d[k], as = AS[ev + "." + k] || AS[k]; if (v == null) return "";
    if (typeof v === "number") return as === "cr" ? cr(v) : as === "ly" ? T("logbook.u.ly", { n: cutn(v, 1) }) : as === "t1" ? T("logbook.u.t", { n: cutn(v, 1) }) : as === "t" ? T("logbook.u.t", { n: U.n(v) }) : as === "pct" ? cutn(v * 100, 0) + "%" : v % 1 ? cutn(v, 1) : U.n(v);
    var s = val(d, k); return as === "code" ? code(s) : as === "ship" && String(d[k + "_Localised"] || "$")[0] === "$" ? SHIPS[String(v).toLowerCase()] || s : s;
  }

  /* ---------- a sentence of the language file, cut into its pieces once ---------- */
  // [text] , [text, field] or [null, [pieces]] for a part that may be left out
  function cut(tpl) {
    var out = [], re = /\[([^\]]*)\]|\{(\w+)\}/g, at = 0, m;
    while ((m = re.exec(tpl))) { if (m.index > at) out.push([tpl.slice(at, m.index)]); at = re.lastIndex; if (m[2]) out.push([null, m[2]]); else out.push([null, null, cut(m[1])]); }
    if (at < tpl.length) out.push([tpl.slice(at)]);
    return out;
  }
  function piece(key) { if (key in parts) return parts[key]; var t = T(key); return (parts[key] = t === key ? null : cut(t)); }
  function keyOf(ev, raw) {
    var e = SAME[ev] || ev, c = CASE[e], i; if (!c) return "jh.s." + e;
    for (i = 0; i < c.length; i++) if (raw.indexOf(c[i][1]) >= 0) return "jh.s." + e + (c[i][0] ? "." + c[i][0] : "");
    return "jh.s." + e;
  }
  // -> [[text, is it a value], ...], or null when a value that has to be there is missing
  function fill(ps, ev, d, made) {
    var out = [], i, p, v, sub;
    for (i = 0; i < ps.length; i++) {
      p = ps[i];
      if (p[2]) { sub = fill(p[2], ev, d, made); if (sub) out = out.concat(sub); }
      else if (p[1]) { v = value(ev, p[1], d, made); if (v === "") return null; out.push([v, true]); }
      else out.push([p[0], false]);
    }
    return out;
  }
  S.title = function (ev) { return String(ev).replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2").replace(/_/g, " "); };
  // the beginning of a line that is too long to be sent whole: its plain fields, the lists in it are jumped over
  function head(tx) {
    var d = {}, re = /"((?:[^"\\]|\\.)*)"(?:\s*:\s*("(?:[^"\\]|\\.)*"|-?\d+(?:\.\d+)?(?=[,\s}])|true|false))?|[\[{\]}]/g, m, deep = 0;
    while ((m = re.exec(tx))) { if (m[0] === "[" || m[0] === "{") deep++; else if (m[0] === "]" || m[0] === "}") deep--; else if (deep === 1 && m[2]) { try { d[m[1]] = JSON.parse(m[2]); } catch (e) {} } }
    return d;
  }
  // a line -> its pieces. kind and made (the name of a Thargoid worked out from the reward) come from Rust
  // (a line nobody expected must not take the other rows with it: then the line itself is the row)
  S.say = function (kind, raw, made, short) {
    try { return say(kind, raw, made, short); } catch (e) { S.err = String(e && e.message || e); return [[S.title(kind || "") || T("jh.odd"), true], [": " + String(raw || "").slice(0, 300), false]]; }
  };
  function say(kind, raw, made, short) {
    var d = null, ps, key, out, l;
    if (raw != null) { try { d = short ? head(raw) : JSON.parse(raw); } catch (e) { d = null; } }
    // (no JSON: half written still, or the game wrote a value no JSON has, "Progress":-nan(ind). The rest of the line as it stands)
    if (!d) { l = String(raw || "").replace(/^\s*\{\s*"timestamp"\s*:\s*"[^"]*"\s*,\s*"event"\s*:\s*"[^"]*"\s*,?\s*/, "").slice(0, 300); return [[kind ? S.title(kind) : T("jh.odd"), true], [l && l !== "}" ? ": " + l : "", false]]; }
    key = keyOf(kind, raw); ps = key && piece(key); out = ps && fill(ps, kind, d, made);
    if (out) return out;
    l = U.say(d); return [[S.title(kind) || T("jh.odd"), true], [l ? ": " + l : "", false]];
  }
  S.text = function (ps) { return ps.map(function (p) { return p[0]; }).join(""); };
  S.html = function (ps, marks) {
    return ps.map(function (p) { var h = lit(p[0], marks); return p[1] ? "<b>" + h + "</b>" : h; }).join("");
  };
  function lit(tx, marks) {
    if (!marks) return U.esc(tx); var out = "", at = 0, m; marks.lastIndex = 0;
    while ((m = marks.exec(tx)) && m[0]) { out += U.esc(tx.slice(at, m.index)) + "<mark>" + U.esc(m[0]) + "</mark>"; at = m.index + m[0].length; }
    return out + U.esc(tx.slice(at));
  }
  S.lit = lit;
  S.marks = function (words) {
    var w = D.marks(words).filter(Boolean); return w.length ? new RegExp(w.map(function (x) { var r = D.anyI(x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")); return D.alone(x) ? D.aloneRe(r) : r; }).join("|"), "giu") : null;
  };

  // what of a question is lit up: its words in every way they can stand in a line, its field names, systems and stations
  S.lights = function (q) {
    var a = q.words || [], w = a.map(S.word), pct = a.filter(function (x) { return /%$/.test(x); }).map(function (x) { return x.slice(0, -1); });
    return a.concat(w.filter(function (x) { return a.indexOf(x) < 0; }), pct, q.fields || [], q.systems || [], q.stations || []);
  };
  // why a line was found, when its sentence does not show it: the field that has the typed text, and what is in it. needles: S.needles. Only the rows on the screen ask
  S.needles = function (words) { return words.map(function (w) { var m = S.marks(w === S.word(w) ? [w] : [w, S.word(w)]); if (m) m.utc = D.isUtc(w); return m; }).filter(Boolean); };
  // (a time typed with a Z is the game's clock, and no row shows that one: the reason gives it)
  function utc(raw, m) { var t = /"timestamp"\s*:\s*"([^"]*)"/.exec(String(raw || "").slice(0, 200)); m.lastIndex = 0; return m.utc && t && m.test(t[1]) ? [[" \u00b7 UTC: ", false], [t[1], true]] : null; }
  // a very long line comes with its reasons made in Rust, one [field, the piece around the word] for each word (hist.rs reasons)
  S.because = function (raw, why, needles, shown) {
    var out = [], used = {};
    needles.forEach(function (m) {
      function has(x) { m.lastIndex = 0; return m.test(x); }
      if (has(shown) || out.some(function (p) { return has(p[0]); })) return; var z = utc(raw, m); if (z) { out = out.concat(z); return; }
      var i = why.findIndex(function (r) { return has(r[1]) || has(r[0]); }), r = why[i]; if (!r || used[i]) return; used[i] = 1;
      out.push([" \u00b7 " + r[0].replace(/_Localised$/, "") + (r[0] && r[1] ? ": " : ""), false], [r[1], true]);
    });
    return out;
  };
  S.why = function (raw, needles, shown) {
    var d = null, out = [], whole = true;
    needles.forEach(function (m) {
      function has(x) { m.lastIndex = 0; return m.test(x); }
      if (has(shown) || out.some(function (p) { return has(p[0]); })) return;
      var z = utc(raw, m); if (z) { out = out.concat(z); return; }
      if (!d) { try { d = JSON.parse(raw); } catch (e) { d = { "": "" }; whole = false; } }
      var byKey = null, hit = walk(d, "", 0);
      function walk(o, key, deep) {
        if (o === null || deep > 8) return null; if (typeof o !== "object") return key !== "timestamp" && key !== "event" && has(String(o)) ? [key, String(o)] : null;
        for (var k in o) { var n = Array.isArray(o) ? key : k, r; if (n !== key && !byKey && has(n)) byKey = [n, o[k] === null || typeof o[k] === "object" ? "" : String(o[k])]; r = walk(o[k], n, deep + 1); if (r) return r; }
        return null;
      }
      // (no JSON: the piece as the game wrote it. The time at its beginning is never the reason, it is the game's clock)
      if (!whole) { var rest = String(raw || "").replace(/^\s*\{\s*"timestamp"\s*:\s*"[^"]*"\s*,?/, ""); m.lastIndex = 0; hit = m.exec(rest); hit = hit && ["", rest.slice(Math.max(0, hit.index - 30), hit.index + 60)]; }
      hit = hit || byKey; if (!hit) return; var v = hit[1]; m.lastIndex = 0; var at = m.exec(v); at = at ? at.index : 0; if (v.length > 90) v = (at > 30 ? "... " : "") + v.slice(at > 30 ? at - 30 : 0, at + 60) + "...";
      out.push([" · " + hit[0].replace(/_Localised$/, "") + (v && hit[0] ? ": " : ""), false], [v, true]);
    });
    return out;
  };

  /* ---------- what the rows say themselves, for the search ---------- */
  function unit(ev, k) { var a = k === "Owed" || k === "Life" ? "cr" : AS[ev + "." + k] || AS[k]; return a === "cr" ? T("logbook.u.cr", { n: "" }) : a === "ly" ? T("logbook.u.ly", { n: "" }) : a === "t" || a === "t1" ? T("logbook.u.t", { n: "" }) : ""; }
  var RANKS = ["Combat", "Trade", "Explore", "Soldier", "Exobiologist", "Empire", "Federation", "CQC"];
  // [what the line has in it, the words] of every sentence of a kind
  function told(kind) {
    var e = SAME[kind] || kind, out = [], c = CASE[e] || [["", ""]];
    c.forEach(function (x) {
      var ps = piece("jh.s." + e + (x[0] ? "." + x[0] : "")); if (!ps) return; var tx = [], sub = [];
      ps.forEach(function (p) { if (p[2]) { var f = p[2].filter(function (q) { return q[1]; })[0], st = p[2].map(function (q) { return q[1] ? unit(e, q[1]) : q[0]; }).join(" "); if (f && /[^\s,:;.]/.test(st)) sub.push([MADE[f[1]] || f[1] === "Made" ? x[1] : '"' + f[1] + '":', st]); } else tx.push(p[1] ? unit(e, p[1]) : p[0]); });
      out.push([x[1], tx.join(" ")]); out = out.concat(sub);
    });
    if (kind === "Promotion") RANKS.forEach(function (r) { out.push(['"' + r + '":', r]); });
    return out;
  }
  // [number of the word, kind, what the line has in it, the words] for jlib_hist_look
  S.fixed = function (words, kinds) {
    var out = [], extra = window.GVL && GVL.shown ? GVL.shown() : [];
    kinds.forEach(function (k) {
      if (!k) return; var t = told(k), none = !t.length; if (none) t = [["", S.title(k)]];
      t = t.concat(extra.filter(function (x) { return x[0] === k; }).map(function (x) { return [x[1], x[2]]; }));   // (what the row of the reading room and of the Quick View says is found too)
      t.forEach(function (x) { words.forEach(function (w, i) { if (D.inText(x[1], w)) out.push([i, k, x[0], x[1].trim()]); }); });
      if (!none) SHIPF.forEach(function (f) {
        if ((AS[k + "." + f] || AS[f]) !== "ship" || !uses(k, f)) return;
        Object.keys(SHIPS).forEach(function (id) { words.forEach(function (w, i) { if (!D.inText(SHIPS[id], w) || D.inText(id, w)) return; [id, cased(id)].forEach(function (x) { out.push([i, k, '"' + f + '":"' + x + '"', SHIPS[id]]); }); }); });
      });
    });
    return out;
  };
  function uses(kind, field) { var e = SAME[kind] || kind; return (CASE[e] || [["", ""]]).some(function (x) { var t = T("jh.s." + e + (x[0] ? "." + x[0] : "")); return t.indexOf("{" + field + "}") >= 0; }); }
  // a typed word in the way the game writes it, to light it up: 9,5 is 9.5 and 59% is 0.59 (Rust looks for both, ask.rs decimal_way)
  S.word = function (w) {
    var m = /^(\d+),(\d{1,2})$/.exec(w); if (m) return m[1] + "." + m[2];
    m = /^(\d{1,2})%$/.exec(w); return m ? "0." + U.p2(+m[1]) : w;
  };
  S.ships = function (o) { if (o) { SHIPS = Object.create(null); for (var k in o) SHIPS[k.toLowerCase()] = o[k]; for (var s in SUITS) { SHIPS[s.toLowerCase()] = SUITS[s]; for (var c = 1; c < 6; c++) SHIPS[s.toLowerCase() + "_class" + c] = SUITS[s]; } } };
  S.hasShips = function () { for (var k in SHIPS) return true; return false; };
  S.relang = function () { parts = Object.create(null); };
})();
