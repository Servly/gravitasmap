// ---------------------------------------------------------------- smooth lines
// Every thin line of the 3D view (orbits, belt edges, drop lines, shadow lines, the edge-on ring line). A plain WebGL line is one pixel
// wide and either on or off in each pixel, so it crawled and sparkled with the smallest move of the camera: the strongest trembling of
// the whole map, and most of it stayed with 4 or 8 samples. Here each piece is a thin strip that fades out at its sides, worked out in
// the shader: the same width and brightness, no crawling, on every quality and without any extra samples (phones, no graphics card).
// segGeo(points, pairs): points = Float32Array x,y,z... joined one after the other (pairs = true: two by two). geo.pts is the buffer to
// write to (geo.pts.array, geo.pts.needsUpdate = true). geo.instanceCount = how many pieces are drawn.
// how bright a pixel is whose middle is d pixels from the middle of a line: a soft hill of the same width and light as the lines had with
// many samples (Windows draws them 1.4 pixels wide)
const LINE_GLSL = `float lineHill(float d) { return 0.46 + 0.46 * cos(3.14159265 * clamp(d / 1.5, 0.0, 1.0)); }`;
const _segQuad = new THREE.BufferAttribute(new Float32Array([0, -1, 0, 0, 1, 0, 1, -1, 0, 1, 1, 0]), 3), _segVp = new THREE.Vector4();
// Without a graphics card the processor draws every strip: about 100 ms a frame for the orbits of Sol, against 10 for plain lines.
// There the lines stay plain ones, with the same handles (pts, instanceCount, color, opacity), so no caller has to know
// A browser that hides the card's name is asked once, with 4000 strips on a tiny picture: under 1 ms on any card, 15 and more on the processor
let _plain = null;
function linesPlain() {
  if (_plain !== null) return _plain;
  if (SOFT_GL) return _plain = true;
  _plain = false; if (/nvidia|geforce|quadro|amd|radeon|ati |intel|apple|mali|adreno|powervr|qualcomm|xclipse|samsung|nouveau|virgl/i.test(GPU)) return false;
  try {
    const a = new Float32Array(4001 * 3); for (let i = 0; i < a.length; i++) a[i] = Math.sin(i * 12.9898) * (i % 3 === 2 ? 0.2 : 1);
    const rt = new THREE.WebGLRenderTarget(64, 64), sc = new THREE.Scene(), cam = new THREE.PerspectiveCamera(50, 1, 0.1, 10), m = segMesh(segGeo(a), segMaterial({ color: 0xffffff })), px = new Uint8Array(4);
    cam.position.z = 3; cam.updateMatrixWorld(); sc.add(m); const ms = [1e9, 1e9];     // [0] one strip: the way there and back alone, [1] all of them
    for (let i = 0; i < 8; i++) { m.geometry.instanceCount = i & 1 ? 4000 : 1; const t = performance.now(); renderer.setRenderTarget(rt); renderer.render(sc, cam); renderer.readRenderTargetPixels(rt, 0, 0, 1, 1, px); if (i > 1) ms[i & 1] = Math.min(ms[i & 1], performance.now() - t); }   // the first two build the shader
    renderer.setRenderTarget(null); rt.dispose(); m.geometry.dispose(); m.material.dispose(); linesPlain.ms = ms; _plain = ms[1] - ms[0] > 6;
  } catch (e) { try { renderer.setRenderTarget(null); } catch (x) {} }
  return _plain;
}
function plainGeo(arr, pairs, dist) {
  const g = new THREE.BufferGeometry(); g.setAttribute("position", g.pts = new THREE.BufferAttribute(arr, 3)); g.pairs = pairs;
  if (dist) g.setAttribute("lineDistance", new THREE.BufferAttribute(dist, 1));
  Object.defineProperty(g, "instanceCount", { get() { return Math.min(this.drawRange.count, 1e9); }, set(n) { this.setDrawRange(0, pairs ? n * 2 : n + 1); } }); return g;
}
function segGeo(arr, pairs = false, dist = null) {
  if (linesPlain()) return plainGeo(arr, pairs, dist);
  const g = new THREE.InstancedBufferGeometry(), k = pairs ? 6 : 3, b = new THREE.InstancedInterleavedBuffer(arr, k, 1);
  g.setAttribute("position", _segQuad); g.setIndex([0, 2, 1, 1, 2, 3]);                 // x: which end, y: which side
  g.setAttribute("pa", new THREE.InterleavedBufferAttribute(b, 3, 0)); g.setAttribute("pb", new THREE.InterleavedBufferAttribute(b, 3, 3));
  if (dist) { const d = new THREE.InstancedInterleavedBuffer(dist, 1, 1); g.setAttribute("la", new THREE.InterleavedBufferAttribute(d, 1, 0)); g.setAttribute("lb", new THREE.InterleavedBufferAttribute(d, 1, 1)); }
  g.instanceCount = pairs ? arr.length / 6 : arr.length / 3 - 1; g.pts = b; return g;
}
// { color, opacity, depthTest, dash, gap }: .color and .opacity work as on three.js line materials
function segMaterial(o) {
  if (linesPlain()) { const p = { color: o.color, transparent: true, opacity: o.opacity == null ? 1 : o.opacity, depthTest: o.depthTest !== false, depthWrite: false };
    return o.dash > 0 ? new THREE.LineDashedMaterial({ ...p, dashSize: o.dash, gapSize: o.gap || 1 }) : new THREE.LineBasicMaterial(p); }
  const dash = o.dash > 0, m = new THREE.ShaderMaterial({
    transparent: true, depthWrite: false, depthTest: o.depthTest !== false, side: THREE.DoubleSide, defines: dash ? { DASH: 1 } : {},
    uniforms: { uCol: { value: new THREE.Color(o.color) }, uOp: { value: 1 }, uRes: { value: new THREE.Vector2(1, 1) }, uDash: { value: new THREE.Vector2(o.dash || 1, o.gap || 1) } },
    vertexShader: `
      #include <common>
      #include <logdepthbuf_pars_vertex>
      attribute vec3 pa, pb; uniform vec2 uRes; varying float vS;
      #ifdef DASH
      attribute float la, lb; varying float vL;
      #endif
      void main() {
        vec4 a = modelViewMatrix * vec4(pa, 1.0), b = modelViewMatrix * vec4(pb, 1.0); float n = -1e-4, ta = 0.0, tb = 0.0;
        if (a.z > n && b.z > n) { gl_Position = vec4(0.0, 0.0, 2.0, 1.0); vS = 0.0; }           // all of it is behind the camera
        else {
          if (a.z > n) { ta = (a.z - n) / (a.z - b.z); a = mix(a, b, ta); } else if (b.z > n) { tb = (b.z - n) / (b.z - a.z); b = mix(b, a, tb); }
          vec4 ca = projectionMatrix * a, cb = projectionMatrix * b; vec2 d = (cb.xy / cb.w - ca.xy / ca.w) * uRes * 0.5; float l = length(d);
          d = l > 1e-5 ? d / l : vec2(1.0, 0.0); gl_Position = position.x < 0.5 ? ca : cb;
          gl_Position.xy += vec2(-d.y, d.x) * position.y * 2.0 / (uRes * 0.5) * gl_Position.w;    // 2 pixels to each side
          vS = position.y * 2.0 * gl_Position.w;                                                  // straight on the screen, not in depth: times w here, over w below
          #ifdef DASH
          vL = position.x < 0.5 ? mix(la, lb, ta) : mix(lb, la, tb);
          #endif
        }
        #include <logdepthbuf_vertex>
      }`,
    fragmentShader: `
      #include <common>
      #include <logdepthbuf_pars_fragment>
      uniform vec3 uCol; uniform float uOp; uniform vec2 uDash; varying float vS; ${LINE_GLSL}
      #ifdef DASH
      varying float vL;
      float dashSum(float x, float d) { return floor(x) * d + min(fract(x), d); }
      #endif
      void main() {
        #include <logdepthbuf_fragment>
        float a = lineHill(abs(vS * gl_FragCoord.w));
        #ifdef DASH
        float T = uDash.x + uDash.y, x = vL / T, w = max(fwidth(x), 1e-6);
        a *= clamp((dashSum(x + w * 0.5, uDash.x / T) - dashSum(x - w * 0.5, uDash.x / T)) / w, 0.0, 1.0);
        #endif
        gl_FragColor = vec4(uCol, a * uOp);
      }` });
  m.color = m.uniforms.uCol.value; m.opacity = o.opacity == null ? 1 : o.opacity; return m;
}
function segMesh(geo, mat) {
  if (linesPlain()) { const l = geo.pairs ? new THREE.LineSegments(geo, mat) : new THREE.Line(geo, mat); l.frustumCulled = false; l.raycast = () => {}; return l; }
  const m = new THREE.Mesh(geo, mat); m.frustumCulled = false; m.raycast = () => {};
  m.onBeforeRender = r => { r.getCurrentViewport(_segVp); mat.uniforms.uRes.value.set(_segVp.z, _segVp.w); mat.uniforms.uOp.value = mat.opacity; }; return m;
}
// ---- smooth edges of round bodies and stars, the same idea: the ball is drawn half a pixel larger and its outermost pixel fades out by how
// much of it the ball covers. A ball under one pixel stays one pixel wide and gets fainter (it blinked from pixel to pixel).
// The body is drawn "transparent" for that, before the lines (renderOrder -5); a mostly empty edge pixel leaves the depth free.
const PXH = { get value() { return renderer.domElement.height; } };        // height of the drawn picture in pixels (a uniform every shader here shares)
const LIMB_V = `
      uniform float uPxH; varying vec3 vLimb;                                    // radius in pixels (with the half pixel), how full (balls under a pixel), how much of the edge is soft
      vec3 limbGrow(vec3 p) {
        vec3 c = modelViewMatrix[3].xyz; float L = length(mat3(modelMatrix) * p), D = length(c), d = 1.0, w = 1.0;
        if (!isOrthographic) {                                                // close to the ground the edge is the horizon: nothing may grow there (the camera stands 2 km up and would be inside the ball)
          float q = D / max(L, 1e-12); w = smoothstep(1.05, 1.3, q); d = max(-c.z, D * 0.5) * pow(max(1.0 - 1.0 / (q * q), 0.1), 1.5);
        }
        float r = L * projectionMatrix[1][1] * uPxH * 0.5 / max(d, 1e-12), g = max(1.0, 1.0 / max(r, 1e-6)), h = r * g + 0.5 * w;
        vLimb = vec3(h, 1.0 / (g * g), w); return w > 0.0 ? p * (h / max(r, 1e-6)) : p;
      }`;
const LIMB_F = `
      varying vec3 vLimb;
      float limb(vec3 n, vec3 v) { float c = clamp(dot(n, v), 0.0, 1.0); return mix(1.0, clamp(vLimb.x * (1.0 - sqrt(max(1.0 - c * c, 0.0))), 0.0, 1.0), vLimb.z) * vLimb.y; }`;
