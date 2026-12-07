// ------------------------------------------------------------ v0.90 day and night at settlements
// A body that is tidally locked keeps the same face to what it orbits, so where a spot on its surface faces at any
// moment follows from the orbits (which the data gives). For those bodies GRAVITAS works out, for every settlement and
// port on the surface: day or night now, how high the star is, the next sunrise and sunset, how long a day lasts, and
// whether the planet it orbits hangs in its sky. Bodies that spin freely: the data has no rotation phase, so no times.
// How the game numbers longitude on a locked body (which meridian faces the parent, which way is east, which pole is
// north) is our assumption below until it is checked in the game: the panel says so.
// v0.99.41: measured against 14 bodies (see CLAUDE.md): the pole we called north is the south one (north: -1, east: -1 is the
// same picture with latitude turned over), and which meridian faces the parent is NOT 0° but different on every body and
// not in the data (lonKnown: false). So only what does not depend on longitude is told: polar day or night, how high the
// star climbs, how long it is up. Day or night right now and sunrise times need lonKnown (a per-body longitude).
const DN = { L0: 0, east: -1, north: -1, checked: false, lonKnown: false };
const DN_SCAN = 480;
// v0.99.44: which meridian faces what the body orbits, measured in the game (Burak, 2-3 Dec 2026; the star height at the spots, three or more spots
// per body, rms under 2 degrees). It is not in the data and no formula was found, so only these bodies have it; every other locked body stays "unknown".
// A locked body keeps its face, so a value should hold; if the game turns out to creep (rotation period a little off the orbit period), re-measure and put the date here.
const DN_L0 = { "Hyades Sector ZU-Y d68 4 b": 270, "Col 285 Sector XK-O d6-90 2 a": 119, "Sosong B 1 a": 229, "Col 285 Sector FQ-L b9-3 4 c": 167, "Col 285 Sector FQ-L b9-3 4 d": 95 };
const dnL0 = b => (b && DN_L0[b.name] != null) ? DN_L0[b.name] : DN.L0, dnKnown = b => !!(b && DN_L0[b.name] != null) || DN.lonKnown;
// v0.99.41, the 3D globe of a tidally locked body: its surface spots use the same turned-over pole as the card above, and the
// globe is turned so that the meridian DN.L0 faces what the body orbits (a locked body never turns away from it). Which
// meridian that is in the game is not in the data, so L0 stays 0. Switch off: ?dn3d=0.
const DN3D = !/[?&]dn3d=0(&|$)/.test(location.search);
const dn3dOn = b => DN3D && dnLocked(b);
const dn3dLat = (b, lat) => dn3dOn(b) && dnNorth(b) < 0 ? -lat : lat;
// v0.99.43: the same turn needs the longitude turned too. Turning only the latitude gave the MIRROR IMAGE of the surface (found by Burak on Hyades Sector
// ZU-Y d68 4 b: the three construction sites stand in the order the game shows them only when both are turned, which is a turn of the globe by 180 degrees
// about the meridian that faces the parent, not a mirror). Bodies that spin freely and the locked bodies with a barycentre above were always right.
const dn3dLon = (b, lon) => dn3dOn(b) && dnNorth(b) < 0 ? -lon : lon;           // north: -1 with east: -1 is the same picture as latitude turned over
const _dn3q = new THREE.Quaternion(), _dn3v = new THREE.Vector3(), _dn3x = new THREE.Vector3(), _dn3z = new THREE.Vector3(), _dn3m = new THREE.Matrix4();
function dn3dTurn(b) {                                          // sets the globe's own turn: pole up, meridian DN.L0 towards the parent
  const W = S.world, pb = W.get(b.bodyId), pp = W.get(S.parentOf.get(b.bodyId)); if (!pb || !pp) return false;
  const P0 = dnPole(b), ng = dnNorth(b), Pw = [P0[0] * ng, P0[1] * ng, P0[2] * ng];   // the globe's own pole (the picture's south for the turned-over group, where the latitude is turned instead)
  _dn3q.copy(b._tilt.quaternion).invert();
  const y = _dn3v.set(Pw[0], Pw[2], -Pw[1]).applyQuaternion(_dn3q).normalize();                    // pole, world to scene, then into the tilted frame
  _dn3x.set(pp.x - pb.x, pp.z - pb.z, -(pp.y - pb.y)).applyQuaternion(_dn3q); _dn3x.addScaledVector(y, -_dn3x.dot(y));
  if (_dn3x.lengthSq() < 1e-18) return false; _dn3x.normalize();
  _dn3x.applyAxisAngle(y, dnL0(b) * DEG);                          // lon L0 faces the parent: turn the zero meridian away from it by L0
  _dn3z.crossVectors(_dn3x, y);
  _dn3m.makeBasis(_dn3x, y, _dn3z); b._mesh.quaternion.setFromRotationMatrix(_dn3m); dn3dPin(b); return true;
}
// a short cyan pin on the point that faces the parent, so a viewer sees at once that the face stays put while time runs fast
function dn3dPin(b) {
  const m = b._mesh; let g = b._dnPin;
  if (!g) {
    const R = (m.geometry.boundingSphere || (m.geometry.computeBoundingSphere(), m.geometry.boundingSphere)).radius || 1;
    g = new THREE.Group(); g.userData.pin = true;
    const mat = new THREE.LineBasicMaterial({ color: 0x8fd3ff, transparent: true, opacity: .95, depthTest: false });
    const line = new THREE.Line(new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(R, 0, 0), new THREE.Vector3(R * 1.6, 0, 0)]), mat);   // v0.99.50: shorter and a smaller dot (it looked like a loose blue disc) line.renderOrder = 9;
    const dot = new THREE.Mesh(new THREE.SphereGeometry(R * .03, 10, 8), new THREE.MeshBasicMaterial({ color: 0x8fd3ff, depthTest: false })); dot.position.set(R * 1.6, 0, 0); dot.renderOrder = 9;
    g.add(line, dot); m.add(g); b._dnPin = g; g.userData.dot = dot;
  }
  g.rotation.y = -dnL0(b) * DEG; g.visible = !$("vPin") || $("vPin").checked;   // v0.99.50: View > Facing pin
                 // mesh x turned by L0 about the pole: the pin goes back to the parent's own direction
}
const dnLocked = b => !!(b && b.type !== "Star" && b.rotationalPeriodTidallyLocked && b._F && S.parentOf.get(b.bodyId) !== undefined);
// the star that lights the body: the nearest one
function dnStar(b, W) {
  const pb = W.get(b.bodyId); let best = null, bd = Infinity;
  for (const s of S.stars) { const p = W.get(s.bodyId); if (!p) continue; const d = Math.hypot(p.x - pb.x, p.y - pb.y, p.z - pb.z); if (d < bd) { bd = d; best = s; } }
  return best;
}
const _n3 = v => { const l = Math.hypot(v[0], v[1], v[2]) || 1; return [v[0] / l, v[1] / l, v[2] / l]; };
const _dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const _cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
// the local up direction at (lat, lon) on a locked body, world frame
// Which way a locked body's pole points, from in-game measurements (2 Dec 2026, star centred on the pitch ladder):
//  - a barycentre ABOVE the planet the body orbits (Col 285 Sector XK-O d6-90 2 a: star 38 up, heading 115, pole 38.0/115;
//    Sosong B 1 a at 85 N: star 32 up, heading 221, pole 31.5/220): pole un-turned, own tilt counted +1
//  - everything else (no barycentre; or the barycentre sits between the body and its planet, Col 285 Sector FQ-L b9-3 4 d:
//    pole about -20, fitted -19.5 from two points, the code's own tilt sign would give -58): pole turned over, own tilt counted -1
const dnBinary = b => { let seen = false; for (let p = S.parentOf.get(b.bodyId); p !== undefined; p = S.parentOf.get(p)) { const q = S.byId.get(p); if (!q) break; if (q.type === "Planet") seen = true; else if (q.type === "Barycentre" && seen) return true; } return false; };
const dnNorth = b => dnBinary(b) ? 1 : DN.north, dnEast = b => dnBinary(b) ? 1 : DN.east;
function dnPole(b) {                                           // world pole in the picture the card uses (the "north" of the turned-over group is its south)
  const p = S.byId.get(S.parentOf.get(b.bodyId)), pp = p ? S.byId.get(S.parentOf.get(p.bodyId)) : null;
  const ts = p && p.type === "Barycentre" && !(pp && pp.type === "Barycentre") ? 1 : -1;   // the sign the orbit code used for this tilt
  const sg = dnBinary(b) ? 1 : -1, Fp = MZ(M3(b._Fraw, RX((sg - ts) * (b.axialTilt || 0))));
  return _n3([Fp[0][2] * sg, Fp[1][2] * sg, Fp[2][2] * sg]);
}
function dnUp(b, lat, lon, W) {
  const P = dnPole(b);
  const pb = W.get(b.bodyId), pp = W.get(S.parentOf.get(b.bodyId)); if (!pb || !pp) return null;
  let e1 = [pp.x - pb.x, pp.y - pb.y, pp.z - pb.z]; const k = _dot(e1, P); e1 = _n3([e1[0] - k * P[0], e1[1] - k * P[1], e1[2] - k * P[2]]);
  const e2 = _cross(P, e1).map(v => v * dnEast(b)), la = lat * DEG, lo = (lon - dnL0(b)) * DEG;
  return [0, 1, 2].map(i => Math.cos(la) * (Math.cos(lo) * e1[i] + Math.sin(lo) * e2[i]) + Math.sin(la) * P[i]);
}
// height of a body above the horizon at the spot, degrees (the star: its centre; sunrise is when the top edge shows)
function dnAlt(b, up, W, o) {
  const pb = W.get(b.bodyId), po = W.get(o.bodyId); const d = _n3([po.x - pb.x, po.y - pb.y, po.z - pb.z]);
  return Math.asin(Math.max(-1, Math.min(1, _dot(up, d)))) / DEG;
}
// the state at one moment: star height, its half-width, light reaching the body (eclipses), the parent's height
function dnAt(b, st, t, light) {
  const W = worldAt(t), star = dnStar(b, W), up = dnUp(b, st.latitude, st.longitude, W); if (!star || !up) return null;
  const ps = W.get(star.bodyId), pb = W.get(b.bodyId), dS = Math.hypot(ps.x - pb.x, ps.y - pb.y, ps.z - pb.z);
  const half = Math.asin(Math.min(1, star._r / dS)) / DEG, alt = dnAlt(b, up, W, star), lit = light ? starlightWho(b, star, W).vis : 1;
  const par = S.byId.get(S.parentOf.get(b.bodyId)), pAlt = par && par.type !== "Barycentre" && par.type !== "Star" ? dnAlt(b, up, W, par) : null;
  return { t, alt, half, up: alt > -half, lit, star, par, pAlt };
}
// how long one day lasts at the spot: one turn relative to the star (the moon's orbit, seen from the star)
function dnDayLen(b) {
  const par = S.byId.get(S.parentOf.get(b.bodyId)), P1 = Math.abs(b.orbitalPeriod || b.rotationalPeriod || 0);
  let P2 = 0; for (let p = par; p; p = S.byId.get(S.parentOf.get(p.bodyId))) { if (p.type === "Star") break; if (p.orbitalPeriod && p.orbitalPeriod > P1 * 1.01) { P2 = p.orbitalPeriod; break; } }
  if (!P1) return 0; if (!P2 || (par && par.type === "Star")) return P1;   // locked to a star: no sunrise at all (handled below)
  return 1 / Math.abs(1 / P1 - 1 / P2);
}
// the next moment the star's top edge crosses the horizon (rise or set), searched then refined
function dnNext(b, st, t0, span, rising) {
  const N = DN_SCAN, step = span / N; let prev = dnAt(b, st, t0); if (!prev) return null;
  for (let i = 1; i <= N; i++) {
    const t = t0 + i * step, cur = dnAt(b, st, t); if (!cur) return null;
    const a = prev.alt + prev.half, c = cur.alt + cur.half;
    if ((rising ? a <= 0 && c > 0 : a > 0 && c <= 0)) {
      let lo = t - step, hi = t;
      for (let k = 0; k < 22; k++) { const m = (lo + hi) / 2, s = dnAt(b, st, m); const v = s.alt + s.half; if ((v > 0) === rising) hi = m; else lo = m; }
      return hi;
    }
    prev = cur;
  }
  return null;
}
// v0.99.41: one day at the spot, sampled: the star's highest and lowest height, the share of the day its top edge is up,
// and polar day or night. None of these depends on which meridian faces the star, only on the pole and the latitude.
function dnCycle(b, st, day) {
  const N = 96, span = day * 86400000; let hi = -90, lo = 90, hiE = -90, loE = 90, up = 0;
  for (let i = 0; i < N; i++) {
    const s = dnAt(b, st, simTime + i * span / N); if (!s) return null;
    hi = Math.max(hi, s.alt); lo = Math.min(lo, s.alt);
    const e = s.alt + s.half; hiE = Math.max(hiE, e); loE = Math.min(loE, e); if (e > 0) up++;
  }
  return { hi, lo, share: up / N, always: hiE <= 0 ? "night" : loE > 0 ? "day" : "" };
}
// everything the panels show for one settlement, cached for a minute of game time
function dnInfo(b, st) {
  if (!dnLocked(b) || st.latitude == null || st.longitude == null) return null;
  const key = `${b.bodyId}|${st.latitude}|${st.longitude}|${Math.floor(simTime / 60000)}|${dnL0(b)}${DN.east}${DN.north}${dnKnown(b)}`;
  st._dn = st._dn || {}; if (st._dn.key === key) return st._dn.v;
  const par = S.byId.get(S.parentOf.get(b.bodyId)), toStar = par && par.type === "Star";
  const day = dnDayLen(b);
  if (!dnKnown(b)) {          // v0.99.41: only what holds at any longitude
    const cyc = !toStar && day ? dnCycle(b, st, day) : null;
    const v = { lonOk: false, day, toStar, cyc, always: cyc ? cyc.always : "" };
    st._dn.key = key; st._dn.v = v; return v;
  }
  const now = dnAt(b, st, simTime, true); if (!now) return null;
  const span = toStar ? 0 : day * 86400000 * 1.05;
  const rise = span ? dnNext(b, st, simTime, span, true) : null, set = span ? dnNext(b, st, simTime, span, false) : null;
  const v = { lonOk: true, now, day, toStar, rise, set, always: toStar ? (now.up ? "day" : "night") : (!rise && !set ? (now.up ? "day" : "night") : "") };
  st._dn.key = key; st._dn.v = v; return v;
}
const dnDur = d => d >= 2 ? `${fmt(d, 1)} days` : `${fmt(d * 24, 1)} hours`;
const dnIn = ms => { const m = Math.max(0, Math.round(ms / 60000)); if (m < 90) return untilText(ms); const h = Math.floor(m / 60); return h < 48 ? `in ${h} h ${m % 60} min` : `in ${Math.floor(h / 24)} days ${h % 24} h`; };
const dnWhen = t => `${gameTime(t).slice(0, 16)} game time · ${dnIn(t - simTime)}`;
// v0.99.41: the block while the meridian that faces the star is not known: what holds at any longitude, said as such
function dnBlockCycle(b, d) {
  const nm = esc(shortName(b, S.sys.name)), c = d.cyc;
  const why = `<em title="Which way the poles of a tidally locked body point is worked out from its axial tilt (an estimate). Which meridian faces the star is not in the game's data, so sunrise and sunset times, and day or night right now, cannot be told.">estimated pole · longitude 0 not in the data</em>`;
  if (d.toStar) return `<div class="dnb dim"><b>Day and night</b><span>${nm} keeps one side to its star. How high the star stands at a spot depends on which longitude faces it, and that is not in the data.</span>${why}</div>`;
  if (!c) return `<div class="dnb dim"><b>Day and night</b><span>Not enough orbit data to work out the day here.</span>${why}</div>`;
  const len = d.day ? `<span>One day here lasts ${dnDur(d.day)}</span>` : "";
  if (c.always) {
    const night = c.always === "night";
    return `<div class="dnb ${c.always}"><b>${night ? "☾ Night all day" : "☀ Day all day"}</b><span>${night ? `Even at its highest the star stays ${fmt(Math.max(0, -c.hi), 1)}° below the horizon` : `Even at its lowest the star stays ${fmt(Math.max(0, c.lo), 1)}° above the horizon`}</span><span>${night ? "No sunrise here at any time of the day" : "No sunset here at any time of the day"}</span>${len}${why}</div>`;
  }
  return `<div class="dnb dim"><b>◐ Day and night cycle</b><span>The star is up for about ${Math.round(c.share * 100)} % of each day, and climbs to ${fmt(c.hi, 0)}° at most (lowest ${fmt(c.lo, 0)}°)</span>${len}<span>Whether it is day or night right now is not in the data: which side of ${nm} faces the star is not given</span>${why}</div>`;
}
// the block in the station window and in the Body window's Sky tab
function dnBlock(b, st, compact) {
  if (!b || st.latitude == null) return "";
  if (!dnLocked(b)) return compact ? "" : `<div class="dnb dim"><b>Day and night</b><span>${esc(shortName(b, S.sys.name))} spins freely: the data does not say which way its surface faces at a given moment, so sunrise times here cannot be known.${b.rotationalPeriod ? ` One turn takes ${dnDur(Math.abs(b.rotationalPeriod))}.` : ""}</span></div>`;
  const d = dnInfo(b, st); if (!d) return "";
  if (!d.lonOk) return dnBlockCycle(b, d);
  const n = d.now, dark = n.up && n.lit < 0.5, state = !n.up ? "Night" : dark ? "Eclipse" : "Day";
  const ico = state === "Day" ? "☀" : state === "Night" ? "☾" : "◐";
  const sun = n.up ? `the star ${fmt(Math.max(0, n.alt), 1)}° above the horizon` : `the star ${fmt(-n.alt, 1)}° below the horizon`;
  const ecl = dark ? ` · ${n.lit < 0.02 ? "fully" : "partly"} hidden by another body` : "";
  const nextEv = d.always ? `<span>Always ${d.always} here: ${d.toStar ? "this side never turns away from the star" : "the star never crosses the horizon"}.</span>`
    : [d.rise && `<span class="dnr" data-ev="rise" data-t="${d.rise}">Sunrise ${esc(dnWhen(d.rise))}</span>`, d.set && `<span class="dnr" data-ev="set" data-t="${d.set}">Sunset ${esc(dnWhen(d.set))}</span>`].filter(Boolean).sort((a, z) => +a.match(/data-t="(\d+)/)[1] - +z.match(/data-t="(\d+)/)[1]).join("");
  const pl = n.par && n.pAlt != null ? `<span>${esc(shortName(n.par, S.sys.name))} in the sky: ${n.pAlt > 0 ? `yes, always ${fmt(n.pAlt, 0)}° high` : "no, it stays below the horizon"}</span>` : "";
  const dl = d.day && !d.toStar ? `<span>One day here lasts ${dnDur(d.day)}</span>` : "";
  return `<div class="dnb ${state.toLowerCase()}"><b>${ico} ${state} now</b><span>${sun}${ecl}</span>${nextEv}${dl}${pl}${DN.checked ? "" : DN_L0[b.name] != null ? `<em title="Which side of this body faces what it orbits is not in the data. It was measured in the game (3 Dec 2026) with the star height at the settlements.">facing measured in the game</em>` : `<em title="How the game numbers longitude on a locked moon (which side faces its planet, which way is east) is assumed here and still to be checked in the game">assumed facing · being checked</em>`}</div>`;
}
// the Sky tab: every settlement on the body
function dnSky(b) {
  const sts = (b.stations || []).filter(st => st.latitude != null);
  if (!sts.length || b.type === "Star") return "";
  if (!dnLocked(b)) return chart("Day and night at the settlements", dnBlock(b, sts[0]));
  return chart("Day and night at the settlements", sts.slice(0, 12).map(st => `<div class="dns" data-st="${esc(st.name)}" data-b="${b.bodyId}"><i>${esc(st.name)}</i>${dnBlock(b, st, true)}</div>`).join(""),
    dnKnown(b) ? `Tidally locked: ${esc(shortName(b, S.sys.name))} keeps one face to what it orbits, so the sky at each spot follows from the orbits. Sunrise is when the top edge of the star clears a flat horizon. Eclipses by other bodies are included.`
      : `Tidally locked: ${esc(shortName(b, S.sys.name))} keeps one face to what it orbits. Its poles are worked out from its axial tilt, and which meridian faces the star is not in the data, so only what holds at every longitude is shown: polar day or night, how high the star climbs, how long it is up. Sunrise is when the top edge of the star clears a flat horizon. Eclipses are not counted here.`);
}
