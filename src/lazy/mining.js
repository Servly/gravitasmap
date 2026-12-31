// GRAVITAS mining, what the player sees: the box "What May Be Here" in the body and ring panels, and the Mining panel on the left (choose a material, its bodies
// light up). Loaded only when one of them is opened (src/js/53-mining.js). The tables and every rule live in src/lazy/minetable.js, this file only words them.
// Always "likely" or "may": a player confirms on the spot. A number Spansh does not have is "not known", never "none".
let C = null, T = null, el = null;
const BUY = new WeakMap(), SYS = new WeakMap();          // per system: who buys what, and what may be where (worked out once)
const CSS = `
.mineBox .mh, #mine .mh { color:#fff; font-size:12.5px; line-height:1.5; margin:0 0 6px; } .mineBox .mh b, #mine .mh b { color:var(--cyan); font-weight:600; } .mineBox .mh i, #mine .mh i { font-style:normal; color:#8fe3a0; }
.mineBox p, #mine p { margin:0 0 6px; line-height:1.45; } .mineBox .md, #mine .md { color:var(--dim); font-size:11px; } .mineBox .mo, #mine .mo { color:#ffc855; }
.mineBox .mr, #mine .mr { display:grid; grid-template-columns:minmax(0,1fr) 74px minmax(74px,auto); gap:0 8px; align-items:center; padding:4px 0; border-top:1px solid #ffffff0d; font-variant-numeric:tabular-nums; }
#info .mineBox .mr > b, #mine .mr > b { font-weight:500; color:#fff; overflow-wrap:anywhere; } .mr .msh { position:relative; color:var(--text); text-align:right; padding:0 5px 1px 0; border-radius:3px; background:linear-gradient(90deg,#6ae8ff40 var(--w,0%),#ffffff0a 0); }
.mr .mpr { text-align:right; color:#8fe3a0; white-space:nowrap; } .mr .mpr.no { color:var(--dim); font-size:10.5px; }
.mr .mst { all:unset; grid-column:1 / -1; color:var(--dim); font-size:10.5px; line-height:1.45; } button.mst, .mr .mst[data-sid] { cursor:pointer; } .mr .mst[data-sid]:hover u, .mr .mst[data-sid]:focus-visible u { color:#fff; } .mst u { color:var(--cyan); text-decoration:underline dotted; text-underline-offset:3px; }
.mineBox .mgo, #mine .mgo { font-size:11.5px; padding:4px 11px; border-radius:9px; border-color:var(--cyan); background:#6ae8ff14; color:#fff; } .mpw { margin:2px 0 7px !important; }
.mineBox details, #mine details { margin:7px 0 0; } .mineBox .cn details, #mine .cn details { margin:2px 0 0; } #mine .cn, .mineBox .cn { margin-top:8px; } .cn details p { margin:4px 0 0 !important; font-size:10.5px !important; } .mineBox summary, #mine summary { cursor:pointer; color:var(--dim); font-size:11px; line-height:1.45; } .mineBox summary:hover, #mine summary:hover { color:#fff; }
.mineBox .mrg { margin-top:9px; } .mineBox .mrg:first-child { margin-top:0; } .mineBox .mrt { color:var(--accent); font-size:11px; letter-spacing:.06em; margin:0 0 4px; } .mineBox .chip b { color:#8fe3a0; font-weight:500; }
#mine { top:var(--listTop,180px); left:12px; width:300px; box-sizing:border-box; max-height:calc(100% - var(--listTop,180px) - 12px); overflow-y:auto; overflow-x:hidden; padding:8px 12px 12px; z-index:10; font-size:12px; background:rgba(14,9,26,.98); border-color:#6ae8ff55; box-shadow:0 10px 40px rgba(0,0,0,.6); scrollbar-gutter:stable; display:none; }
#mine:focus { outline:none; }
#mine > .ph { position:sticky; top:-8px; z-index:2; margin:-8px -12px 8px; padding:8px 10px 6px 12px; background:#0e091a; border-bottom:1px solid var(--line); }
#mine .mrow { all:unset; box-sizing:border-box; width:100%; cursor:pointer; display:grid; grid-template-columns:minmax(0,1fr) 46px 62px; gap:0 6px; align-items:center; padding:4px 3px; border-top:1px solid #ffffff0d; font-variant-numeric:tabular-nums; }
#mine .mrow:hover, #mine .mrow:focus-visible { background:rgba(255,106,213,.16); } #mine .mrow.pr { grid-template-columns:minmax(0,1fr) 36px 46px 54px; } #mine .mrow.ns { grid-template-columns:minmax(0,1fr) 46px; } #mine .mrow.pr.ns { grid-template-columns:minmax(0,1fr) 46px 66px; } #mine .mrow b { font-weight:500; color:#fff; overflow-wrap:anywhere; } #mine .mrow span { text-align:right; color:var(--text); white-space:nowrap; }
#mine .mrow .g { color:#8fe3a0; } #mine .mrow .g.mo { color:#ffc855; } #mine .mrow small { grid-column:1 / -1; color:var(--dim); font-size:10.5px; } #mine .mthd { color:var(--dim); font-size:10.5px; cursor:default; border-top:none; } #mine .mthd:hover { background:none; } #mine .mthd span { color:var(--dim); }
#mine .mbk { font-size:11px; padding:3px 9px; margin:0 0 8px; border-radius:8px; color:var(--cyan); } #mine .mrow + p.md { margin-top:8px; } #mine h4 { margin:0 0 4px; font-size:14px; color:var(--cyan); }
#mineL { margin-left:auto; margin-right:6px; padding:1px 8px; font-size:11px; border-radius:9px; }
@media (max-width: 760px), (max-height: 520px) and (pointer: coarse) {
  #mine { top:auto; left:8px; right:8px; width:auto; bottom:calc(var(--timeH, 90px) + 64px); max-height:52vh; } body[data-sheet]:not([data-sheet=""]) #mine { display:none !important; } #mine .mrow { padding:7px 3px; } #mine .ph .coll { min-width:34px; min-height:28px; }
}
@media (max-height: 520px) and (pointer: coarse) and (min-width: 561px) { #mine { left:8px; right:auto; width:min(380px, 50vw); top:calc(var(--listTop, 60px) - 10px); bottom:calc(var(--timeH, 50px) + 54px); max-height:none; } }
body.pfull #mine { top:0; bottom:0; left:0; right:auto; width:var(--dw); max-height:none; z-index:14; border-radius:0 14px 14px 0; padding-top:calc(8px + var(--st)); padding-left:calc(12px + var(--sl)); padding-bottom:calc(12px + var(--sb)); overscroll-behavior:contain; }
body.pfull[data-sheet]:not([data-sheet=""]) #mine { display:none !important; } body.pfull #mine > .ph { top:calc(-8px - var(--st)); margin-top:calc(-8px - var(--st)); padding-top:calc(8px + var(--st)); }
body.pfull #mine .mrow { padding:8px 3px; } body.pfull #mine .ph .coll { min-width:38px; min-height:32px; } body.pfull #mineL { min-height:30px; }
html.appsmap #mine { display:none !important; }`;

export function init(ctx, table) {
  C = ctx; T = table;
  const s = document.createElement("style"); s.textContent = CSS; document.head.appendChild(s);
  document.addEventListener("click", e => {
    const t = e.target.closest && e.target.closest("[data-mact]"); if (!t) return;
    const a = t.dataset.mact, v = t.dataset.v || "", b = C.S && C.S.byId.get(+v.split("|")[0]);
    if (a === "ask") C.ask(); else if (a === "close") C.close();
    else if (a === "pick") { C.pick(v); if (el) el.scrollTop = 0; if (v && C.prices === "none" && market()) C.ask(); }      // choosing a material is the player's press: now the prices may be asked for
    else if (a === "body" && b) C.go(b); else if (a === "ring" && b) C.goRing(b, +v.split("|")[1]);
  });
}
const shown = () => !!el && el.style.display === "block";
// ---- facts of the system on screen
/** Everything that may be mined here, by good, and which bodies light up. Worked out once for a system. */
function sys() {
  const S = C.S; if (!S) return null; let r = SYS.get(S); if (r) return r;
  const goods = new Map(), g = x => { let o = goods.get(x.name); if (!o) goods.set(x.name, o = { name: x.name, code: x.code, share: 0, bodies: [], weak: [], rings: [], spots: 0 }); return o; };
  let rings = 0; const unk = [];                       // unk: rocky bodies whose volcanism Spansh does not have
  for (const b of S.bodies) {
    const n = T.locationsOf(b), l = T.surfaceGoods(b), k = T.kindOf(b); if (l.length && k.type === "R" && k.volcanism === "unknown") unk.push(b);
    for (const x of l) { const o = g(x); if (x.weak) o.weak.push(b); else o.bodies.push({ b, share: x.share, n, unk: unk.includes(b) }); if (x.share) o.share = Math.max(o.share, x.share); }
    C.ringRows(b).forEach((ring, i) => { rings++; for (const x of T.ringGoods(ring).spots || []) { const o = g(x); o.rings.push({ b, i, ring, count: x.count, method: x.method }); o.spots += x.count; } });
  }
  for (const o of goods.values()) { o.bodies.sort((x, y) => (y.share || 0) - (x.share || 0) || (x.b.distanceToArrival || 0) - (y.b.distanceToArrival || 0)); o.rings.sort((x, y) => y.count - x.count); }
  r = { goods, unk, rings }; SYS.set(S, r); return r;
}
/** The bodies the filter lights for a good: a share is known or somebody found it on that type of body, or a ring of it has known hotspots. */
export function hits(name) { const o = sys() && sys().goods.get(name); return new Set(o ? [...o.bodies.map(x => x.b), ...o.rings.map(x => x.b)] : []); }
function buyers() { const S = C.S; if (!S || C.prices !== "ok") return null; let m = BUY.get(S); if (!m) BUY.set(S, m = T.buyersOf(C.stations())); return m; }
const market = () => C.stations().some(T.sellsTo);     // is there anything here that could buy at all?
// ---- words
const nm = b => C.esc(C.shortName(b, C.S.sys.name).replace(/^★\s*/, "")), rnm = r => C.esc(C.shortName({ name: r.name || "Ring" }, C.S.sys.name));
const onb = b => (b.name || "").startsWith(C.S.sys.name + " ") ? `body ${nm(b)}` : nm(b);            // in a sentence: "on body 1", but "on Mercury"
const many = n => /(Diamonds|Opals|Crystals)$/.test(n), it = n => many(n) ? "them" : "it";
const SURE = 15, sure = x => x.share >= SURE && !x.unk;         // "is likely" from here on. Under it, without a share, or with a volcanism nobody reported: "may be"
const likely = (n, x) => sure(x) ? (many(n) ? "are likely" : "is likely") : "may be";
const PAD = { L: "large pad", M: "medium pad", S: "small pad" };
const age = x => `<span${x.old ? ' class="mo"' : ""}>${C.esc(C.stwAgo(x.time ? new Date(x.time).toISOString() : ""))}${x.old ? ", may have changed" : ""}</span>`;
const where = x => `${PAD[x.pad] || "pad size not known"}${x.st.distanceToArrival != null ? ` · ${C.fmt(x.st.distanceToArrival, 0)} ls` : ""}`;
const seller = x => `<u>${C.esc(C.stnName(x.st) || x.st.name || "Station")}</u> · ${where(x)} · demand ${C.fmt(x.demand, 0)} · ${age(x)}`;
const seat = (x, lead = "") => `<span class="mst" title="Opens this station" ${C.stnSid(x.st)}>${lead}${seller(x)}</span>`;
const also = b => (b.near && b.near !== b.large ? seat(b.near, `Nearer: ${C.cr(b.near.price)} at `) : "") + (b.large ? seat(b.large, `Large ships: ${C.cr(b.large.price)} at `) : "") + (b.older ? seat(b.older, `An older report: ${C.cr(b.older.price)} at `) : "");
/** Under the bodies of one good: where else it may be (not lit), and which of the shares above hang on a volcanism that nobody reported. */
function elsewhere(name, o, s) {
  const row = T.SURVEY[name] || {}, vol = [row.magma && `metallic or rocky magma (${row.magma}%)`, row.silicate && `silicate vapour geysers (${row.silicate}%)`].filter(Boolean).join(" or ");
  const no = o ? o.weak.filter(b => !(vol && s.unk.includes(b))) : [], u = o && vol ? o.weak.filter(b => s.unk.includes(b)) : [], q = o ? o.bodies.filter(x => x.unk).map(x => x.b) : [];
  return (no.length ? `<p class="md">Players found ${it(name)} on ${[...new Set(no.map(b => T.TYPES[T.kindOf(b).type]))].join(" and ")} too, but no share is known for ${no.length === 1 ? "this one, so it is" : "these, so they are"} not lit: ${no.map(nm).join(", ")}.</p>` : "") +
    (u.length ? `<p class="md">Players found ${it(name)} on rocky bodies with ${vol}. The volcanism of ${u.map(nm).join(", ")} is not known, so ${u.length === 1 ? "it is" : "they are"} not lit.</p>` : "") +
    (q.length ? `<p class="md">The volcanism of ${q.map(nm).join(", ")} is not known. The share shown is the one for rocky bodies without magma or silicate geysers.</p>` : "");
}
/** The price line of the whole box: what is known, on its way, failed, or a button to ask for it. Empty once the prices are in the rows. */
function priceLine() {
  if (!market()) return `<p class="md">No station in this system to sell to, as far as Spansh knows.${C.S.carriers && C.S.carriers.length ? " Fleet carriers are not counted." : ""}</p>`;
  const p = C.prices, m = p === "ok" ? buyers() : null;
  if (p === "load") return `<p class="md mpw" role="status">Prices are loading…</p>`;
  if (p === "err") return `<p class="mpw"><span class="mo">The prices could not be loaded.</span> <button type="button" class="mgo" data-mact="ask" title="Asks for the prices once more">Try Again</button></p>`;
  if (p === "none") return `<p class="mpw"><button type="button" class="mgo" data-mact="ask" title="Loads what the stations of this system buy (from Spansh)">Show What This System Pays</button></p>`;
  return m.size ? "" : `<p class="md">No station here is known to buy any of this. Fleet carriers are not counted.</p>`;
}
const paid = (code, m) => { if (!m || !m.size) return null; return T.bestBuyer(m, code); };
const soldHere = b => ` This system pays <i>${C.cr(b.best.price)}</i>, demand ${C.fmt(b.best.demand, 0)}, ${age(b.best)}.`;
/** The last lines of every box: the short words always, how to read the numbers in a fold. */
const foot = (survey, reports, rings) => `<div class="cn md">Likely, never certain: look on the spot. ${survey && reports ? `Shares from ${T.SOURCES.survey.who}'s survey, finds without a share from ${T.SOURCES.reports.who}'s list, both on the ${T.SOURCES.survey.where}. ` :
  survey ? `Shares from ${T.SOURCES.survey.who}'s survey on the ${T.SOURCES.survey.where}. ` : reports ? `Finds from ${T.SOURCES.reports.who}'s list on the ${T.SOURCES.reports.where}. ` : ""}Locations, hotspots and prices from Spansh.` +
  `<details><summary title="Opens what the shares, methods and prices mean">How to read this</summary>${[survey && srcSurvey(), reports && srcReports(), rings && srcRings(), srcSpansh()].filter(Boolean).map(x => `<p class="md">${x}</p>`).join("")}</details></div>`;
const srcSurvey = () => `Shares: how many of the mining locations on such bodies had the material, from ${T.SOURCES.survey.who}'s survey on the ${T.SOURCES.survey.where} (Sep 2026, over 100 planets, 4,000 locations). It names at most two kinds of body for each material, so other finds are possible.`;
const srcReports = () => `Without a share: found there by players, from ${T.SOURCES.reports.who}'s list on the ${T.SOURCES.reports.where} (Sep 2026).`;
const srcRings = () => `Laser or core: from ${C.esc(T.SOURCES.rings.where)}. Core means the few asteroids that are cracked open with seismic charges.`;
const srcSpansh = () => `Locations, hotspots and prices: Spansh (players' tools). The station shown is where a load of up to ${T.LOAD_T} tonnes brings the most. Reports of the last ${T.OLD_DAYS} days go first, and among older ones a much newer one that brings nearly as much. "ls" is its distance from the arrival star. Fleet carriers and construction sites are not counted.`;
// ---- the box in the body panel and in the ring panel
export function box(b, ri) {
  if (!C.S) return "";
  if (ri != null) { const r = C.ringRows(b)[ri]; return r ? `<div class="ct">What May Be Here</div>${T.ringGoods(r).spots ? priceLine() : ""}${ringHtml(b, r, true)}${foot(false, false, true)}` : ""; }
  const k = T.kindOf(b), goods = T.surfaceGoods(b), rs = C.ringRows(b), m = buyers();
  let h = `<div class="ct">What May Be Here</div>`;
  if (goods.length) {
    const survey = goods.filter(x => x.share), rest = goods.filter(x => !x.share), top = T.headline(goods, m), n = T.locationsOf(b), words = T.GROUPS[k.group].words;
    const pay = top && paid(top.code, m);
    h += `<p class="mh"><b>${C.esc(top.name)}</b> ${likely(top.name, { share: top.share, unk: k.type === "R" && k.volcanism === "unknown" })} here${top.share ? `: ${top.share}% of the mining locations on ${words} had ${it(top.name)}` : ""}.${pay ? soldHere(pay) : ""}</p>`;
    h += `<p class="md">${n != null ? `${C.fmt(n, 0)} mining location${n === 1 ? "" : "s"} on this body.` : "How many mining locations this body has is not known to Spansh."}</p>`;
    if (k.type === "R" && k.volcanism === "unknown") h += `<p class="md">The volcanism of this body is not known. These are the shares for rocky bodies without magma or silicate geysers. With them other materials are likelier.</p>`;
    h += priceLine();
    h += survey.map(x => { const p = paid(x.code, m); return `<div class="mr"><b>${C.esc(x.name)}</b><span class="msh" style="--w:${x.share}%"${C.tipAttr(`${x.name}: in ${x.share}% of the mining locations on ${words}`)}>${x.share}%</span>` +
      `<span class="mpr${p ? "" : " no"}">${p ? C.cr(p.best.price) : m && m.size ? "no buyer known" : ""}</span>${p ? seat(p.best) + also(p) : ""}</div>`; }).join("");
    if (rest.length) h += `<details><summary title="Opens the list">Players also found on ${T.TYPES[k.type]}, share not known (${rest.length})</summary><div class="chips">${rest.map(x => { const p = paid(x.code, m); return `<span class="chip"${p ? ` ${C.stnSid(p.best.st)} title="${C.esc(`${C.stnName(p.best.st) || p.best.st.name}, ${where(p.best)}: demand ${C.fmt(p.best.demand, 0)}, ${C.stwAgo(p.best.time ? new Date(p.best.time).toISOString() : "")}`)}"` : ""}>${C.esc(x.name)}${p ? ` <b>${C.cr(p.best.price)}</b>` : ""}</span>`; }).join("")}</div></details>`;
  } else if (!rs.length) return h + `<p class="md" style="margin:0">${k.landable === null && k.type ? "Spansh does not say whether ships can land here, so nothing is said about mining." : k.landable ? "No players' list for this type of body yet." : "No surface mining: ships cannot land here."}</p>`;
  else h += (b.type !== "Star" ? `<p class="md">${k.landable ? "" : "No surface mining: ships cannot land here. "}Its rings:</p>` : "") + (rs.some(r => T.ringGoods(r).spots) ? priceLine() : "");
  if (rs.length) h += rs.map(r => ringHtml(b, r, false)).join("");
  return h + foot(goods.some(x => x.share), goods.some(x => !x.share), !!rs.length);
}
/** The day somebody last reported the hotspots of a ring to Spansh. */
function seen(r) { const t = String(r.signals.updateTime || ""); return Date.parse(t) ? `Hotspots reported on ${C.esc(t.slice(0, 10))}, ${C.stwAgo(t)}.` : "The day of this hotspot report is not known."; }
function ringHtml(b, r, alone) {
  const g = T.ringGoods(r), m = buyers();
  const head = `${rnm(r)} · ${C.esc(g.type || "type not known")}${b.reserveLevel ? ` · ${C.esc(b.reserveLevel)} reserves` : ""}`;
  const rule = [g.laser.length && `laser ${g.laser.join(", ")}`, g.core.length && `core ${g.core.join(", ")}`].filter(Boolean).join(" · ");
  return `<div class="mrg"><p class="mrt">${head}</p>${g.spots ? g.spots.map(x => { const p = paid(x.code, m);
    return `<div class="mr"><b>${C.esc(x.name)}</b><span class="msh"${C.tipAttr(`${x.count} known hotspot${x.count > 1 ? "s" : ""} of ${x.name}`)}>${x.count} hotspot${x.count > 1 ? "s" : ""}</span><span class="mpr${p ? "" : " no"}">${p ? C.cr(p.best.price) : m && m.size ? "no buyer known" : ""}</span>` +
      (x.method ? `<span class="mst">Method: ${x.method.toLowerCase()}</span>` : "") + (p ? seat(p.best) + also(p) : "") + `</div>`; }).join("") : `<p class="md">No hotspots of this ring are known to Spansh yet.</p>`}` +
    (g.spots ? `<p class="md" style="margin:5px 0 0">${seen(r)}</p>` : "") +
    (rule ? `<p class="md" style="margin:5px 0 0">Worth most in ${C.esc(g.type.toLowerCase())} rings: ${C.esc(rule)}.</p>` : "") + `</div>`;
}
// ---- the panel on the left
let by = null;                                         // the button that opened the panel: the focus goes back to it
export function show() {
  if (!shown()) by = document.activeElement;
  if (!el) { el = document.createElement("div"); el.id = "mine"; el.className = "panel"; el.setAttribute("role", "dialog"); el.setAttribute("aria-label", "Mining");
    el.innerHTML = `<div class="ph"><span class="ttl">Mining</span><button type="button" class="coll" data-mact="close" title="Close. A chosen material stays lit" aria-label="Close">×</button></div><div class="pb"></div>`; el.tabIndex = -1; document.body.appendChild(el);
    el.addEventListener("keydown", e => { if (e.key === "Escape" && !document.body.classList.contains("stnopen")) { e.stopPropagation(); C.close(); } }); }      // from inside the panel only: Esc closes one window, the front one
  el.style.display = "block"; el.scrollTop = 0; panel(); el.focus({ preventScroll: true });
}
export function hide() {
  if (!el) return; const f = el.contains(document.activeElement); el.style.display = "none"; if (!f) return;
  const seen = e => e && e.isConnected && e !== document.body && e.getClientRects().length, b = seen(by) ? by : [...document.querySelectorAll("[data-mopen]")].find(seen); if (b) b.focus({ preventScroll: true });
}
/** The prices came, or another system did: what is on screen is written again. Open folds stay open. */
export function refresh() {
  for (const e of document.querySelectorAll(".mineBox")) { const b = C.S && C.S.byId.get(+e.dataset.mb), ri = e.dataset.mr === "" ? null : +e.dataset.mr;
    if (!b || (ri == null ? C.sel !== b : !(C.ring && C.ring.b === b))) continue; redraw(e, safe(() => box(b, ri))); }
  if (shown()) panel();
}
function panel() {
  const pb = el.querySelector(".pb"), h = safe(() => C.S ? C.name ? one(C.name) : all() : `<p class="md">No system is open.</p>`);
  if (pb._h === h) return; pb._h = h; redraw(pb, h);
}
/** A fault says so in its place: words of the system before must not stay under the name of the new one. */
function safe(f) { try { return f(); } catch (e) { console.warn("mining", e); return `<p class="md">This could not be worked out for this system.</p>`; } }
function redraw(e, h) { const f = el && el.contains(e) && el.contains(document.activeElement), op = [...e.querySelectorAll("details[open] > summary")].map(x => x.textContent); e.innerHTML = h; for (const x of e.querySelectorAll("details > summary")) if (op.includes(x.textContent)) x.parentNode.open = true; if (f) el.focus({ preventScroll: true }); }
// every material this system may hold
function all() {
  const s = sys(), m = buyers(), list = [...s.goods.values()];
  if (!list.length) return `<p class="mh">Nothing to mine is known here.</p><p class="md">${s.rings ? "Its rings have no hotspots known to Spansh, and" : "It has no rings, and"} there is no body in it that ships can land on, as far as Spansh knows.</p>`;
  const main = list.filter(o => o.share || o.rings.length).sort((x, y) => y.share - x.share || y.spots - x.spots || x.name.localeCompare(y.name)), rest = list.filter(o => !main.includes(o)).sort((x, y) => x.name.localeCompare(y.name));
  const pr = m && m.size, sp = main.some(o => o.spots), row = o => { const p = paid(o.code, m); return `<button type="button" class="mrow${pr ? " pr" : ""}${sp ? "" : " ns"}" data-mact="pick" data-v="${C.esc(o.name)}" title="${o.bodies.length || o.rings.length ? `Lights the bodies and rings that may hold ${C.esc(o.name)}` : "No share is known for a body here: shows where players found it"}"><b>${C.esc(o.name)}</b><span>${o.share ? o.share + "%" : o.bodies.length || o.weak.length ? "found" : ""}</span>${sp ? `<span>${o.spots ? `${o.spots} spot${o.spots > 1 ? "s" : ""}` : ""}</span>` : ""}${pr ? `<span class="g${p && p.best.old ? " mo" : ""}">${p ? C.fmt(p.best.price, 0) + (p.best.old ? "*" : "") : ""}</span>` : ""}</button>`; };
  const head = `<div class="mrow mthd${pr ? " pr" : ""}${sp ? "" : " ns"}"><b class="md">Material</b><span title="The best share on a body of this system: how many mining locations on such bodies had it">Likely</span>${sp ? `<span title="Hotspots in the rings of this system, known to Spansh">Rings</span>` : ""}${pr ? `<span title="The best place of this system for a load, credits for a tonne">Pays</span>` : ""}</div>`;
  return `<p class="mh">Choose a material: the bodies that may hold it light up.</p>${priceLine()}${s.unk.length ? `<p class="md">The volcanism of ${s.unk.length === 1 ? "one rocky body" : `${s.unk.length} rocky bodies`} here is not known. Shares for ${s.unk.length === 1 ? "it" : "them"} are those of rocky bodies without magma or silicate geysers.</p>` : ""}${main.length ? head + main.map(row).join("") : ""}` +
    (rest.length ? `<details${main.length ? "" : " open"}><summary title="Opens the list">Players also found on such bodies, share not known (${rest.length})</summary>${rest.map(row).join("")}</details>` : "") + (pr && list.some(o => (paid(o.code, m) || { best: {} }).best.old) ? `<p class="md" style="margin-top:8px"><span class="mo">*</span> Report over ${T.OLD_DAYS} days old or of unknown age, may have changed.</p>` : "") + foot(true, true, s.rings > 0);
}
// one material: where it may be, and what this system pays
function one(name) {
  const s = sys(), o = s.goods.get(name), code = o ? o.code : T.codeOf(name), m = buyers(), p = paid(code, m), E = C.esc(name);
  let h = `<button type="button" class="mbk" data-mact="pick" data-v="" title="Back to the list. Nothing stays lit">‹ All Materials</button><h4>${E}</h4>`;
  const pays = p ? soldHere(p) : m && m.size ? ` No station of this system is known to buy ${it(name)}.` : "", sell = p ? `<div class="mr" style="border:none;padding:0 0 8px"><span class="mst" title="Opens this station" ${C.stnSid(p.best.st)}>Sell at <u>${C.esc(C.stnName(p.best.st) || p.best.st.name || "Station")}</u> · ${where(p.best)}</span>${also(p)}</div>` : priceLine();
  if (!o || !(o.bodies.length || o.rings.length)) {
    return h + `<p class="mh">Not known for any body here: no list ${o && o.weak.length ? "gives a share for" : `names ${it(name)} on`} such bodies, and no hotspot of ${it(name)} is known.${pays}</p>${sell}${elsewhere(name, o, s)}` + `<p class="md">Your choice stays: it lights up again in a system that may have it.</p>` + foot(true, !!(o && o.weak.length), false);
  }
  const n = o.bodies.length, best = o.bodies[0], L = o.bodies.filter(sure), M = o.bodies.filter(x => !sure(x));       // likely on these, may be on those: never one word for both
  const on = l => `${l.length === 1 ? onb(l[0].b) : `${l.length} bodies here${l[0].share > (l[l.length - 1].share || 0) ? `, most of all on ${onb(l[0].b)}` : ""}`}${l[0].share ? ` (${l[0].share}% of the mining locations on such bodies had ${it(name)})` : ""}`;
  const first = L.length ? `<b>${E}</b> ${likely(name, L[0])} on ${on(L)}${M.length ? ` and may be on ${M.length} more` : ""}.` : n ? `<b>${E}</b> may be on ${on(M)}${best.share ? "" : `: players found ${it(name)} on such bodies, no share is known`}.` :
    `<b>${E}</b> ${many(name) ? "have" : "has"} known hotspots in ${o.rings.length === 1 ? "one ring" : `${o.rings.length} rings`} here.`;
  h += `<p class="mh">${first}${pays}</p>${sell}`;
  h += o.bodies.map(x => `<button type="button" class="mrow${o.rings.length ? "" : " ns"}" data-mact="body" data-v="${x.b.bodyId}" title="Show this body"><b>${nm(x.b)}</b><span>${x.share ? x.share + "%" : "found"}</span>${o.rings.length ? "<span></span>" : ""}<small>${x.n != null ? `${C.fmt(x.n, 0)} location${x.n === 1 ? "" : "s"}` : "locations not known"}${x.unk ? " · volcanism not known" : ""}${x.b.gravity != null ? ` · ${C.fmt(x.b.gravity, 2)} g` : ""}${x.b.distanceToArrival != null ? ` · ${C.fmt(x.b.distanceToArrival, 0)} ls` : ""}</small></button>`).join("");
  h += o.rings.map(x => `<button type="button" class="mrow" data-mact="ring" data-v="${x.b.bodyId}|${x.i}" title="Show this ring"><b>${rnm(x.ring)}</b><span></span><span>${x.count} spot${x.count > 1 ? "s" : ""}</span><small>${C.esc(x.ring.type || "")} ring${x.method ? ` · ${x.method.toLowerCase()}` : ""}${x.b.distanceToArrival != null ? ` · ${C.fmt(x.b.distanceToArrival, 0)} ls` : ""}</small></button>`).join("");
  h += elsewhere(name, o, s);
  return h + foot(!!(n && best.share), !!(n && !best.share) || o.weak.length > 0, o.rings.length > 0);
}
