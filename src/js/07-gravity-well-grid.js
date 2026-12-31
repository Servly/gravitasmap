// ------------------------------------------------------- gravity well grid
// An illustrative layer (spacetime has no literal surface). Depth follows
// mass; it never moves bodies. One grid per view mode.
function makeGrid(extent, H) {
  const wells = Array.from({ length: MAX_WELLS }, () => new THREE.Vector4());
  const mat = new THREE.ShaderMaterial({
    transparent: true, depthWrite: false, blending: THREE.AdditiveBlending, side: THREE.DoubleSide,
    uniforms: { uN: { value: 0 }, uWells: { value: wells }, uCount: { value: 0 }, uExtent: { value: extent }, uH: { value: H }, uAlpha: { value: 1 } },
    vertexShader: `
      #include <common>
      #include <logdepthbuf_pars_vertex>
      uniform vec4 uWells[${MAX_WELLS}]; uniform int uCount; uniform float uExtent, uN;
      varying float vDepth; varying float vFade; varying vec2 vG;
      void main() {
        vec3 p = position; float y = 0.0; vG = p.xz / (2.0 * uExtent) * uN;      // whole numbers on the lines
        for (int i = 0; i < ${MAX_WELLS}; i++) { if (i >= uCount) break; vec4 w = uWells[i]; vec2 d = p.xz - w.xy; y -= w.z / sqrt(1.0 + dot(d, d) / (w.w * w.w)); }
        p.y = y; vDepth = -y; vFade = 1.0 - smoothstep(uExtent * 0.55, uExtent, length(p.xz));
        gl_Position = projectionMatrix * modelViewMatrix * vec4(p, 1.0);
        #include <logdepthbuf_vertex>
      }`,
    fragmentShader: `
      #include <logdepthbuf_pars_fragment>
      uniform float uH, uAlpha; varying float vDepth; varying float vFade; varying vec2 vG; ${LINE_GLSL}
      // how much the lines of one direction light this pixel. Where they stand closer than a few pixels they melt
      // into their average brightness: drawn one by one there they sparkled and made false patterns
      float lines(float g) {
        float w = length(vec2(dFdx(g), dFdy(g))), d = abs(g - floor(g + 0.5)) / max(w, 1e-7);
        return mix(lineHill(d), min(w * 1.38, 6.0), smoothstep(0.2, 0.4, w));
      }
      void main() {
        #include <logdepthbuf_fragment>
        float k = clamp(vDepth / uH, 0.0, 1.0);
        vec3 c = mix(vec3(0.42, 0.20, 0.78), vec3(1.0, 0.45, 0.92), smoothstep(0.05, 0.6, k));
        c = mix(c, vec3(1.0, 0.85, 1.0), smoothstep(0.7, 1.0, k));
        gl_FragColor = vec4(c * (lines(vG.x) + lines(vG.y)), (0.2 + 0.45 * k) * vFade * uAlpha);
      }`,
  });
  const mesh = new THREE.Mesh(gridGeo(extent), mat); mesh.frustumCulled = false; mesh.raycast = () => {};
  mesh.onBeforeRender = () => { mat.uniforms.uN.value = mesh.geometry.userData.n; };
  return { mesh, mat, wells, extent };
}
// v0.71: every point of the grid sums every well on every frame, so its density follows the quality setting.
// Low draws about a sixth of High's points (the well shapes stay, the lines are just farther apart)
// The grid is one bent sheet and its lines are worked out in the shader (they were a few hundred thousand separate one-pixel lines, each
// on or off in a pixel: they sparkled with every move, on every quality). [lines to a side, pieces of the sheet between two lines]
const GRID_RES = { low: [96, 2], medium: [160, 2], high: [240, 2], ultra: [240, 2] };
function gridGeo(extent) {
  const q = Object.keys(PRESETS).find(k => PRESETS[k] === QUALITY) || "medium", [N, sub] = GRID_RES[q], M = N * sub, V = M + 1;
  const pts = new Float32Array(V * V * 3), ix = new Uint32Array(M * M * 6); let o = 0;
  for (let i = 0; i < V; i++) for (let j = 0; j < V; j++) { pts[o] = -extent + (2 * extent * j) / M; pts[o + 2] = -extent + (2 * extent * i) / M; o += 3; }
  o = 0; for (let i = 0; i < M; i++) for (let j = 0; j < M; j++) { const a = i * V + j; ix.set([a, a + V, a + 1, a + 1, a + V, a + V + 1], o); o += 6; }
  const g = new THREE.BufferGeometry(); g.setAttribute("position", new THREE.BufferAttribute(pts, 3)); g.setIndex(new THREE.BufferAttribute(ix, 1)); g.userData.q = q; g.userData.n = N;
  return g;
}

