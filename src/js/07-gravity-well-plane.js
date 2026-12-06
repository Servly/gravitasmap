// ------------------------------------------------------- gravity well grid: optional alignment to the main orbital plane
// v0.99.49 (Canonn feedback: "How is the orbital plane determined for gravity well view? Several systems are way off plane").
// The true tilt grid is a flat plane of the scene and does not follow any orbit. This adds one View checkbox,
// "Align grid to the main orbit plane", OFF by default.
//   OFF: gridAlignTick() only turns the grid back to flat once (if it was turned) and nothing else runs, so the drawing is as before.
//   ON:  the grid mesh is turned so that its normal is the direction of the system's angular momentum: the sum over all orbits of
//        mass * sqrt(parent mass * a * (1 - e^2)) * orbit normal (a weighted "invariable plane"). Bodies, orbits and the
//        shader do not change, only the mesh turn and the well positions seen from the turned mesh.
// Only the true tilt grid (S.gridT) uses it. The stylised grid and the surface view are not touched.
const GRID_AL = { sys: null, n: null, q: new THREE.Quaternion(), qi: new THREE.Quaternion(), on: false };
const _gaV = new THREE.Vector3(), _gaUp = new THREE.Vector3(0, 1, 0);
// the normal of the main orbital plane in scene axes (scene y up), or null when it cannot be found
function gridPlaneNormal() {
  const par = S.parentOf, kids = new Map();
  for (const b of S.bodies) { const p = par.get(b.bodyId); if (p !== undefined && p !== null) { if (!kids.has(p)) kids.set(p, []); kids.get(p).push(b.bodyId); } }
  const massOf = (id, d = 0) => {                                          // a barycentre weighs what its members weigh
    const b = S.byId.get(id); if (!b || d > 8) return 0;
    if (b.type !== "Barycentre") return b._mass || 0;
    return (kids.get(id) || []).reduce((s, c) => s + massOf(c, d + 1), 0);
  };
  let lx = 0, ly = 0, lz = 0;
  for (const b of S.bodies) {
    const p = par.get(b.bodyId); if (p === undefined || p === null) continue;
    if (!(b.semiMajorAxis > 0 && b.orbitalPeriod > 0)) continue;
    const m = massOf(b.bodyId), Mp = massOf(p); if (!(m > 0 && Mp > 0)) continue;
    const e = Math.min(b.orbitalEccentricity || 0, 0.99), w = m * Math.sqrt(Mp * b.semiMajorAxis * (1 - e * e));
    const r0 = relPos(b, 0, 0), r1 = relPos(b, 0, Math.PI / 2);          // two points of the orbit, in the direction of motion
    const cx = r0.y * r1.z - r0.z * r1.y, cy = r0.z * r1.x - r0.x * r1.z, cz = r0.x * r1.y - r0.y * r1.x, len = Math.hypot(cx, cy, cz);
    if (!(len > 1e-12)) continue;
    lx += w * cx / len; ly += w * cy / len; lz += w * cz / len;
  }
  const len = Math.hypot(lx, ly, lz); if (!(len > 0)) return null;
  const n = new THREE.Vector3(lx / len, lz / len, -ly / len);              // world (x, y, z) -> scene (x, z, -y), as toScene
  if (n.y < 0) n.negate();                                                 // never turn the grid upside down
  return n;
}
function gridAlignTick(G, ws, P) {
  const want = !!($("vGridAlign") && $("vGridAlign").checked);
  if (want && GRID_AL.sys !== S) {                                         // once per system
    GRID_AL.sys = S; GRID_AL.n = null;
    try { GRID_AL.n = gridPlaneNormal(); } catch (e) { GRID_AL.n = null; }
    if (GRID_AL.n) { GRID_AL.q.setFromUnitVectors(_gaUp, GRID_AL.n); GRID_AL.qi.copy(GRID_AL.q).invert(); }
  }
  if (!want || !GRID_AL.n) { if (GRID_AL.on) { G.mesh.quaternion.identity(); GRID_AL.on = false; } return; }
  G.mesh.quaternion.copy(GRID_AL.q); GRID_AL.on = true;
  const lift = G.extent * 0.004;                                           // the small drop below the bodies goes along the new normal
  G.mesh.position.y += lift; G.mesh.position.addScaledVector(GRID_AL.n, -lift);
  ws.forEach((b, i) => {                                                   // the wells, seen from the turned mesh (its x and z are the plane)
    const w = P.get(b.bodyId); _gaV.set(w.x, w.z, -w.y).applyQuaternion(GRID_AL.qi);
    G.wells[i].x = _gaV.x; G.wells[i].y = _gaV.z;
  });
}
