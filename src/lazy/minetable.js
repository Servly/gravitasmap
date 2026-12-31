// GRAVITAS mining tables: what players found where, and a few pure functions on them. No page, no three.js, no network: plain data in, plain data out,
// so the site (src/lazy/mining.js) and later the app's Mining page can both use this one file. Loaded only when it is needed (tools/build.py: a lazy part).
// WHERE IT COMES FROM (notes/mining.md): everything here was read off the screen by players and written down by them. Nothing comes from inside the game's files.
//   SURVEY  table B: Grumlop, Frontier forum, 9 Sep 2026, over 100 planets and 4,000 mining locations. Share of the mining locations on such bodies that listed
//           the material. NOT the chance of a good deposit, and the shares of one body do not add up to 100. It names at most two kinds of body for each
//           material, so a missing pair is "no share known", never "not there".
//   SEEN    table A: Connor11223, Frontier forum, 21 Sep 2026: on which types of body players found it at all. No share.
//   RINGS   table F: a players' sheet, "Commodities by Ring Type" (author and date not shown on it): laser or core, by the type of ring.
// A player always confirms on the spot: the words for all of this are "likely" and "may", never "is".
export const SOURCES = {
  survey: { who: "Grumlop", where: "Frontier forum", date: "2026-09-09", what: "survey of over 100 planets and 4,000 mining locations" },
  reports: { who: "Connor11223", where: "Frontier forum", date: "2026-09-21", what: "list of what players found on which type of body" },
  rings: { who: "", where: "a players' sheet, \"Commodities by Ring Type\" (author not shown)", date: "", what: "laser or core, by type of ring" },
};
// body types: HMC high metal content, MR metal rich, R rocky, RI rocky ice, I icy. Only rocky bodies are split by their volcanism:
// "magma" = metallic or rocky magma, "silicate" = silicate vapour geysers, "rocky" = all other rocky bodies. Every other type stays one group, volcanic or not.
export const GROUPS = {
  HMC: { type: "HMC", words: "high metal content worlds" }, MR: { type: "MR", words: "metal-rich bodies" }, RI: { type: "RI", words: "rocky ice worlds" }, I: { type: "I", words: "icy bodies" },
  rocky: { type: "R", words: "rocky bodies" }, magma: { type: "R", words: "rocky bodies with metallic or rocky magma" }, silicate: { type: "R", words: "rocky bodies with silicate vapour geysers" },
};
export const TYPES = { HMC: "high metal content worlds", MR: "metal-rich bodies", R: "rocky bodies", RI: "rocky ice worlds", I: "icy bodies" };
export const SURVEY = {
  "Diamond": { MR: 30, magma: 9 }, "Ruby": { magma: 12, MR: 6 }, "Sapphire": { magma: 18, MR: 8 }, "Iridium": { MR: 30, HMC: 16 },
  "Osmium": { HMC: 39, MR: 33 }, "Platinum": { MR: 46, HMC: 34 }, "Rhodplumsite": { MR: 10, HMC: 4 }, "Alexandrite": { magma: 35, silicate: 8 },
  "Bastnasite": { magma: 42, rocky: 9 }, "Grandidierite": { rocky: 12, silicate: 12 }, "Helium": { silicate: 51, rocky: 10 }, "Jadeite": { silicate: 56, rocky: 22 },
  "Low Temperature Diamonds": { I: 27, RI: 7 }, "Magnesite": { rocky: 43, silicate: 31 }, "Monazite": { magma: 46, silicate: 8 }, "Olivine": { magma: 56, RI: 14 },
  "Periclase Dunite": { rocky: 12, silicate: 4 }, "Quartz Pyroxenite": { magma: 18, silicate: 4 }, "Serendibite": { magma: 32, silicate: 5 },
  "Thortveitite": { silicate: 10, rocky: 10 }, "Deuterium": { I: 54, RI: 36 }, "Helium-3": { I: 17 },
};
export const SEEN = {
  "Helium": "HMC MR R RI", "Helium-3": "I", "Tritium": "I", "Water": "RI I", "Iridium": "HMC MR R", "Platinum": "HMC MR R", "Palladium": "HMC MR R RI", "Gold": "HMC MR R",
  "Osmium": "HMC MR R", "Silver": "HMC MR R", "Samarium": "HMC MR R", "Tantalum": "HMC MR R", "Thorium": "HMC MR R", "Uranium": "HMC MR R", "Titanium": "HMC MR R",
  "Lithium": "HMC MR R", "Copper": "HMC MR R RI", "Thortveitite": "R", "Periclase Dunite": "R", "Monazite": "R", "Rhodplumsite": "HMC R", "Diamond": "HMC MR R",
  "Alexandrite": "R", "Sapphire": "HMC MR R", "Ruby": "HMC MR R", "Grandidierite": "R", "Serendibite": "R", "Bastnasite": "R", "Low Temperature Diamonds": "R RI I",
  "Quartz Pyroxenite": "R", "Deuterium": "R RI I", "Magnesite": "R", "Olivine": "R RI", "Jadeite": "R", "Uraninite": "R", "Haematite": "HMC MR R RI",
  "Methanol Monohydrate Crystals": "RI I",                             // (the list calls it "Methanol Crystals": the market has only this one)
};
// each ring type: [laser, worth much], [laser, worth little], [core, worth much], [core, worth little]
export const RINGS = {
  "Icy": [["Low Temperature Diamonds"], ["Bromellite", "Hydrogen Peroxide", "Liquid Oxygen", "Lithium Hydroxide", "Methane Clathrate", "Methanol Monohydrate Crystals", "Tritium", "Water"],
    ["Alexandrite", "Grandidierite", "Low Temperature Diamonds", "Void Opals"], ["Bromellite"]],
  "Metallic": [["Osmium", "Painite", "Platinum"], ["Bertrandite", "Gold", "Indite", "Palladium", "Praseodymium", "Samarium", "Silver"], ["Monazite", "Rhodplumsite", "Serendibite"], ["Painite", "Platinum"]],
  "Metal Rich": [["Osmium"], ["Bertrandite", "Coltan", "Gallite", "Gold", "Indite", "Lepidolite", "Praseodymium", "Samarium", "Silver", "Uraninite"],
    ["Alexandrite", "Benitoite", "Monazite", "Rhodplumsite", "Serendibite"], ["Painite", "Platinum"]],
  "Rocky": [[], ["Bauxite", "Cobalt", "Coltan", "Gallite", "Indite", "Lepidolite", "Rutile", "Samarium", "Uraninite"], ["Alexandrite", "Benitoite", "Monazite", "Musgravite", "Serendibite"], []],
};
// Spansh names goods by a code (market "symbol", ring hotspots): the name without its spaces, except these
const CODES = { "Low Temperature Diamonds": "LowTemperatureDiamond", "Void Opals": "Opal", "Helium-3": "Helium3" };
const own = (o, k) => Object.hasOwn(o, k) ? o[k] : undefined;          // names come from outside: "constructor" is no entry of a table
export const codeOf = name => own(CODES, name) || String(name).replace(/ /g, "");
const NAMES = new Map([...Object.keys(SEEN), ...Object.values(RINGS).flat(2)].map(n => [codeOf(n).toLowerCase(), n]));
/** The name of a good from Spansh's code ("Opal" -> "Void Opals"). An unknown code is split at its capitals. */
export const nameOf = code => NAMES.get(String(code).toLowerCase()) || String(code).replace(/([a-z])([A-Z])/g, "$1 $2");

/** What kind of body it is for the tables. Takes a body of a Spansh dump or a Journal Scan line.
 *  -> { type, group, volcanism: "known" | "unknown", landable: true | false | null } (type and group are null for stars, giants, worlds with no table) */
export function kindOf(b) {
  const t = String(b && (b.subType || b.PlanetClass) || "").toLowerCase(), v = b ? b.volcanismType ?? b.Volcanism : null, land = b ? b.isLandable ?? b.Landable : null;
  const type = /^metal[- ]rich/.test(t) ? "MR" : /^high metal content/.test(t) ? "HMC" : /^rocky ice/.test(t) ? "RI" : /^rocky/.test(t) ? "R" : /^icy/.test(t) ? "I" : null;
  const group = type !== "R" ? type : /(metallic|rocky) magma/i.test(v || "") ? "magma" : /silicate vapou?r geysers/i.test(v || "") ? "silicate" : "rocky";
  return { type, group, volcanism: v == null ? "unknown" : "known", landable: land == null ? null : !!land };
}
/** How many surface mining locations Spansh knows on a body of its dump. null = not known. Never read a null as "none". */
export function locationsOf(b) {
  const sg = b && b.signals && b.signals.signals; if (!sg) return null;
  for (const k in sg) if (/PlanetaryMiningLocation/i.test(k) && typeof sg[k] === "number") return sg[k];
  return null;
}
/** What may be mined on the surface of a body, the largest share first, then by name.
 *  -> [{ name, code, share: percent or null, source: "survey" | "reports", weak }]   [] when it is not landable or its type is in no table
 *  "reports" has no share: somebody found it on this type of body. weak: the survey has shares for it, but none for this kind of body (another type, or a
 *  rocky body with other volcanism): name it, say that no share is known, never "not there". */
export function surfaceGoods(b) {
  const k = kindOf(b); if (!k.type || k.landable !== true) return [];
  const out = [];
  for (const name of Object.keys(SEEN)) {
    const row = SURVEY[name], share = row ? row[k.group] : null;
    if (share != null) { out.push({ name, code: codeOf(name), share, source: "survey", weak: false }); continue; }
    if (!SEEN[name].split(" ").includes(k.type)) continue;
    out.push({ name, code: codeOf(name), share: null, source: "reports", weak: !!row });
  }
  return out.sort((x, y) => (y.share || 0) - (x.share || 0) || x.weak - y.weak || x.name.localeCompare(y.name));
}
/** How a good is mined in a type of ring: "Laser", "Core", "Laser or core", or "" when the sheet does not list the pair. */
export function methodOf(ringType, name) {
  const r = own(RINGS, ringType); if (!r) return "";
  const l = r[0].includes(name) || r[1].includes(name), c = r[2].includes(name) || r[3].includes(name);
  return l && c ? "Laser or core" : l ? "Laser" : c ? "Core" : "";
}
/** A ring of a Spansh dump: -> { type, spots: [{ name, code, count, method }] or null when no hotspots are known, laser: [names], core: [names] } (the names worth much) */
export function ringGoods(r) {
  const type = r && r.type || "", sg = r && r.signals && r.signals.signals, t = own(RINGS, type);
  const spots = sg ? Object.entries(sg).filter(([, n]) => typeof n === "number" && n > 0).map(([code, count]) => { const name = nameOf(code); return { name, code: codeOf(name), count, method: methodOf(type, name) }; })
    .sort((x, y) => y.count - x.count || x.name.localeCompare(y.name)) : [];
  return { type, spots: spots.length ? spots : null, laser: t ? t[0] : [], core: t ? t[2] : [] };
}

export const LOAD_T = 500;                                             // one load, for ranking only: a high price for 5 tonnes is no place to sell a hold full of ore
export const FAR_LS = 10000;                                           // from here on a nearer station is named too, when there is one that brings at least half as much
export const NEWER_DAYS = 90;                                          // among old reports, this much newer counts for more than a little more money
export const OLD_DAYS = 30;                                            // a report older than this may be out of date (the Station window uses the same limit)
const padOf = p => !p ? "" : p.large ? "L" : p.medium ? "M" : p.small ? "S" : "";
/** Can a player count on selling here? Fleet carriers move and set their own prices, a building site only takes what it still needs. */
export const sellsTo = st => !!st && !/carrier/i.test(st.type || "") && !/construction site/i.test(st.name || "");
/** Every station that buys our goods, once per system. stations: the full dump's own records (with market). -> Map code -> [{ st, price, demand, time, old, pad, worth }],
 *  the best place for a load first: price x what it still wants, up to LOAD_T tonnes (so the highest price wins among all that take a full load) */
export function buyersOf(stations, now = Date.now()) {
  const want = new Set([...NAMES.values()].map(n => codeOf(n).toLowerCase())), m = new Map();
  for (const st of stations || []) {
    const mk = st && st.market; if (!mk || !mk.commodities || !sellsTo(st)) continue;
    const time = Date.parse(mk.updateTime || "") || null, old = !time || now - time > OLD_DAYS * 864e5, pad = padOf(st.landingPads);
    for (const c of mk.commodities) {
      if (!(c.demand > 0 && c.sellPrice > 0) || c.supply > 0) continue;       // a station that has it for sale does not want it (Spansh gives it a demand of 1)
      const code = String(c.symbol || codeOf(c.name || "")).toLowerCase(); if (!want.has(code)) continue;
      if (!m.has(code)) m.set(code, []); m.get(code).push({ st, price: c.sellPrice, demand: c.demand, time, old, pad, worth: c.sellPrice * Math.min(c.demand, LOAD_T) });
    }
  }
  for (const l of m.values()) l.sort((x, y) => y.worth - x.worth || y.price - x.price || y.demand - x.demand || (y.time || 0) - (x.time || 0));
  return m;
}
/** The best place to sell one good. -> null (nobody here buys it, as far as Spansh knows) or { best, older, large, near }
 *  best: where a load brings the most among reports that are not old, or, when all are old, among those, a much newer one before a slightly better one (best.old is then true: say so).
 *  older: an old report that promises over a quarter more than best. large: the same as best where a large ship can land, only when best has no large pad.
 *  near: only when best is over FAR_LS from the star: a station at less than a tenth of the way that brings at least half as much. */
export function bestBuyer(buyers, code) {
  const l = buyers && buyers.get(String(code).toLowerCase()); if (!l || !l.length) return null;
  // the reports are sorted by what a load brings. A fresh one goes first. When all are old: the first, or one that is NEWER_DAYS newer and brings at least three quarters as much
  const pick = a => a.find(x => !x.old) || a.reduce((o, x) => (x.time || 0) - (o.time || 0) >= NEWER_DAYS * 864e5 && x.worth >= a[0].worth * .75 ? x : o, a[0]) || null, best = pick(l), ls = x => x.st.distanceToArrival;
  const near = ls(best) > FAR_LS ? pick(l.filter(x => ls(x) != null && ls(x) < ls(best) / 10 && x.old <= best.old && x.worth >= best.worth * .5)) : null;
  return { best, older: !best.old && l[0].old && l[0].worth > best.worth * 1.25 ? l[0] : null, large: best.pad === "L" ? null : pick(l.filter(x => x.pad === "L")), near };
}
/** The one good to name first: the largest share, or, once prices are known, the largest share x what a load brings here (only an order, never shown as a number). */
export function headline(goods, buyers) {
  let top = null, w = 0;
  if (buyers) for (const g of goods) { const b = g.share && bestBuyer(buyers, g.code); if (b && g.share * b.best.worth > w) { w = g.share * b.best.worth; top = g; } }
  return top || goods.find(g => g.share) || goods[0] || null;
}
