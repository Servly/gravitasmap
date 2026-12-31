// ------------------------------------------------------------ Mining: what may be here (the small part that is always loaded)
// The body panel says what may be mined on a body and in its rings, a filter lights the bodies that may hold a chosen material (System map and 3D), and both
// say what this system buys. The tables (src/lazy/minetable.js) and everything that is drawn (src/lazy/mining.js) load only when they are needed.
// The filter is one more entry in SMAP_FILTERS (28-system-map.js), so it is lit, dimmed and counted by what is already there. Nothing here runs per frame.
// PRICES: the page loads a system without its markets. They come with the Station window's own request (37-station.js stwFull: the same system in full, once
// for each opening of a system) and only after a press of the player (mineAsk): never at the start and never because a panel opened by itself.
var MINE = { mod: null, loading: null, err: false, s: null, name: "", hits: new Set(), open: false };
function mineLoad() {
  if (MINE.mod) return Promise.resolve(MINE.mod);
  if (!MINE.loading) { MINE.err = false;
    MINE.loading = Promise.all([import("./__LAZY_MINING__"), import("./__LAZY_MINETABLE__")]).then(([m, table]) => {
      m.init({ get S() { return S; }, get name() { return MINE.name; }, get prices() { return minePrices(); }, get sel() { return selected; }, get ring() { return SELR; },
        esc, fmt, cr, tipAttr, shortName, stnSid, stnName, stwAgo, stations: stwAll, ringRows, ask: mineAsk, pick: mineSet, close: () => mineShow(false),
        go: b => { infoTab = "Composition"; select(b, !MAPMODE); }, goRing: (b, i) => ringSelect(b, i) }, table);
      return MINE.mod = m; }).catch(e => { MINE.loading = null; MINE.err = true; throw e; }); }
  return MINE.loading;
}
// "ok" the markets are here, "load" on their way, "err" asked and failed, "none" not asked yet
function minePrices() { return !S ? "none" : S.lite === false ? "ok" : STWF.s === S ? (STWF.err ? "err" : "load") : "none"; }
function mineAsk() { if (!S) return; if (STWF.s === S && STWF.err) { STWF.s = null; STWF.err = ""; } if (S.lite) stwFull(); mineFull(); }
function mineFull() { try { if (MINE.mod) MINE.mod.refresh(); } catch (e) { console.warn("mining", e); } }      // the full system came (or failed): the prices are written in
// the box in the body panel (Composition tab: ri undefined) and in the ring panel (ri = which ring, as ringRows counts)
function mineBox(b, ri) {
  try {
    if (b.type === "Star" && !(b.rings && b.rings.length)) return "";
    if (!MINE.mod) mineLoad().then(mineFull, mineFail);
    return `<div class="chart mineBox" data-mb="${b.bodyId}" data-mr="${ri == null ? "" : ri}">${MINE.mod ? MINE.mod.box(b, ri) : `<div class="ct">What May Be Here</div><div class="cn">Loading…</div>`}</div>`;
  } catch (e) { console.warn("mining", e); return ""; }
}
function mineFail() {
  document.querySelectorAll(".mineBox .cn").forEach(e => { e.innerHTML = `This part could not be loaded. Check your connection. <button type="button" data-mload="1" title="Loads this part again">Try Again</button>`; });
  if (MINE.open) { mineShow(false); toast("Mining could not be loaded. Check your connection and try again."); }
}
// ---- the filter
const mineHit = b => MINE.hits.has(b);
function mineApply() {                                 // the chosen material as a filter of this system. No body for it here: no filter, so nothing is dimmed
  const i = SMAP_FILTERS.findIndex(f => f[0] === "mine"); if (i >= 0) SMAP_FILTERS.splice(i, 1);
  MINE.s = S; MINE.hits = new Set(); try { if (MINE.name && MINE.mod && S) MINE.hits = MINE.mod.hits(MINE.name); } catch (e) { console.warn("mining", e); }
  if (MINE.hits.size) { SMAP_FILTERS.push(["mine", esc(MINE.name), mineHit]); SMAP.filters.add("mine"); } else SMAP.filters.delete("mine");
}
function mineSet(name) { MINE.name = name || ""; mineApply(); filtersChanged(); mineFull(); }
function mineSync() {                                  // filtersRender (28) calls this first, so it runs for every new system and after every press on a filter
  try {
    if (MINE.s === S) { if (MINE.hits.size && !SMAP.filters.has("mine")) { MINE.name = ""; mineApply(); if (MINE.open) mineFull(); } return; }     // its own chip was pressed: off
    mineApply(); if (MINE.open) setTimeout(mineFull, 0);   // (a moment later: loadSystem says only after build() whether the markets came with it)
  } catch (e) { console.warn("mining", e); }
}
const MINE_IC = `<svg viewBox="0 0 16 16" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true"><path d="M2.5 5.5C5 2.6 10 2 13.5 4.2M8.6 3.4 3.5 13.5"/></svg>`;
function mineBtn() {                                   // the last button of the filter bar (28)
  const no = MINE.name && !MINE.hits.size;
  return `<button type="button" data-mopen="1" aria-pressed="${MINE.open}" title="Choose a material: the bodies of this system that may hold it light up, with what this system pays for it">${MINE_IC}Mining${no ? `<b>${esc(MINE.name)}: not known here</b>` : ""}<span class="car">▾</span></button>`;
}
function mineShow(on) {
  MINE.open = on; document.querySelectorAll("[data-mopen]").forEach(e => e.setAttribute("aria-pressed", String(on)));
  if (!on) { if (MINE.mod) MINE.mod.hide(); return; }
  if (isPhone()) setSheet("");
  mineLoad().then(m => { if (MINE.open) m.show(); }, mineFail);
}
{ const h = document.querySelector("#list .ph .coll");   // the same button on the left, in the head of the Bodies list
  if (h) h.insertAdjacentHTML("beforebegin", `<button type="button" id="mineL" data-mopen="1" aria-pressed="false" title="What may be mined in this system: choose a material and its bodies light up">${MINE_IC} Mining</button>`); }
document.addEventListener("click", e => {
  const t = e.target.closest && e.target.closest("[data-mopen], [data-mload]"); if (!t) return;
  if (t.dataset.mload) { mineLoad().then(mineFull, mineFail); return; }
  mineShow(!MINE.open);
});
