// 3D overview: nodes via instancing (claims as spheres, evidence as diamonds, size by number of conclusions),
// edges as curved lines in one object. Positions come from the server. After the fly-in the camera only moves
// through the user (or by double click, overview, key R).
import { useEffect, useLayoutEffect, useMemo, useRef, type RefObject } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { cssColor, COLOR_VARS, type Graph } from "./api";
import type { Neighbors } from "./neighbors";

/** Color change as a wave: node i switches at time start[i] (performance.now) from old[i] to its new color. */
export interface Pulse {
  nodes: number[];
  start: Map<number, number>;
  old: Map<number, number>;
  end: number;
}

interface Props {
  graph: Graph;
  nb: Neighbors;
  colors: Uint8Array;
  visible: Uint8Array;
  selected: number | null;
  /** Everything outside this set is dimmed (surroundings of the selection or search hits), else null. */
  highlight: Set<number> | null;
  /** Node under the pointer: it and its direct neighbors are emphasized, nothing is dimmed. */
  hover: number | null;
  /** Edges of the why path of the selection (flow), else null. */
  flow: Set<number> | null;
  /** Nodes with a label; main = detailed (hover, selection). */
  labels: { i: number; main: boolean }[];
  pulse: Pulse | null;
  flight: { i: number; n: number } | null;
  /** Counter: every increment flies back to the overview. */
  overview: number;
  rotate: boolean;
  fps: boolean;
  /** Camera and node size are only refitted when the grouping changes … */
  fitKey: string;
  /** … or this changes: a live ledger has grown (App: once per doubling of the node count). */
  grown: number;
  onSelect: (i: number) => void;
  onFocus: (i: number) => void;
  onHover: (h: number | null) => void;
}

export const REDUCED = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
/** From this many edges on: edges with fewer segments. */
const LARGE = 4000;
/** Viewing direction of the overview: from the front, 24° above the plane. */
const ELEVATION = (24 * Math.PI) / 180;
const FOV = 42;
/** ?e2e: the canvas gets a `underpinView()` for the UI tests (web/e2e) */
const E2E = new URLSearchParams(location.search).has("e2e");

function palette() {
  return { state: COLOR_VARS.map((v) => cssColor(v)), scene: cssColor("--scene"), edge: cssColor("--edge"), fg: cssColor("--foreground") };
}

function measures(g: Graph) {
  const p = g.pos;
  const n = p.length / 3;
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < n; i++)
    for (let k = 0; k < 3; k++) {
      min[k] = Math.min(min[k], p[3 * i + k]);
      max[k] = Math.max(max[k], p[3 * i + k]);
    }
  if (n === 0) return { center: new THREE.Vector3(), span: 10, radius: 1 };
  const span = Math.max(max[0] - min[0], max[1] - min[1], max[2] - min[2], 10);
  return {
    center: new THREE.Vector3((min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2),
    span,
    radius: Math.min(Math.max((0.2 * span) / Math.sqrt(Math.max(n, 4)), span / 400), span / 70),
  };
}

/** Camera distance at which all nodes fit into the picture from direction dir (8 % margin). */
function fittingDistance(g: Graph, center: THREE.Vector3, dir: THREE.Vector3, aspect: number, margin: number) {
  const up = new THREE.Vector3(0, 0, 1);
  const fwd = dir.clone().negate();
  const right = new THREE.Vector3().crossVectors(fwd, up).normalize();
  const top = new THREE.Vector3().crossVectors(right, fwd);
  const tv = Math.tan((FOV * Math.PI) / 360) * 0.92;
  const th = tv * aspect;
  const p = g.pos;
  let d = 0;
  for (let i = 0; 3 * i < p.length; i++) {
    const qx = p[3 * i] - center.x;
    const qy = p[3 * i + 1] - center.y;
    const qz = p[3 * i + 2] - center.z;
    const deep = qx * dir.x + qy * dir.y + qz * dir.z;
    const r = Math.abs(qx * right.x + qy * right.y + qz * right.z) + margin;
    const o = Math.abs(qx * top.x + qy * top.y + qz * top.z) + margin;
    d = Math.max(d, deep + r / th, deep + o / tv);
  }
  return Math.max(d, 1);
}

const smooth = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);

interface Pose {
  target: THREE.Vector3;
  pos: THREE.Vector3;
}

/** Spherical coordinates of the camera position relative to the target (z up). */
function sphere(p: Pose) {
  const v = p.pos.clone().sub(p.target);
  const r = v.length();
  return { r, az: Math.atan2(v.y, v.x), el: Math.asin(THREE.MathUtils.clamp(v.z / r, -1, 1)) };
}

function Controls(p: { graph: Graph; flight: Props["flight"]; overview: number; rotate: boolean; fitKey: string; grown: number }) {
  const { camera, gl, invalidate, size } = useThree();
  const ref = useRef<OrbitControls | null>(null);
  const anim = useRef<{ from: Pose; to: Pose; t0: number; duration: number } | null>(null);
  const home = useRef<Pose | null>(null);
  const first = useRef(true);
  const lastKey = useRef(p.fitKey);
  /** The user moved the camera (or flew to a node) since the last fit */
  const moved = useRef(false);
  const m = useMemo(() => measures(p.graph), [p.fitKey, p.grown]); // not for every record

  const fly = (to: Pose, duration: number) => {
    const c = ref.current;
    if (!c) return;
    if (REDUCED || duration <= 0) {
      anim.current = null;
      camera.position.copy(to.pos);
      c.target.copy(to.target);
      c.update();
    } else anim.current = { from: { target: c.target.clone(), pos: camera.position.clone() }, to, t0: performance.now(), duration };
    invalidate();
  };

  useEffect(() => {
    camera.up.set(0, 0, 1); // before creating the controls: they rotate around this axis
    const c = new OrbitControls(camera, gl.domElement);
    c.enableDamping = true;
    c.dampingFactor = 0.08;
    c.zoomSpeed = 0.8;
    c.rotateSpeed = 0.7;
    c.addEventListener("change", () => invalidate());
    c.addEventListener("start", () => ((anim.current = null), (moved.current = true))); // the user takes over: cancel the flight
    ref.current = c;
    return () => c.dispose();
  }, [camera, gl, invalidate]);

  // Overview: the whole graph in the picture, slightly from above. With a fly-in on first load.
  useEffect(() => {
    const cam = camera as THREE.PerspectiveCamera;
    const dir = new THREE.Vector3(0, -Math.cos(ELEVATION), Math.sin(ELEVATION));
    const d = fittingDistance(p.graph, m.center, dir, size.width / Math.max(size.height, 1), 2 * m.radius);
    cam.fov = FOV;
    cam.far = 30 * Math.max(d, m.span);
    cam.near = m.span / 2000;
    cam.updateProjectionMatrix();
    const goal: Pose = { target: m.center.clone(), pos: m.center.clone().addScaledVector(dir, d) };
    home.current = goal;
    if (first.current) {
      first.current = false;
      // Fly-in: from further away, from the side and higher up
      const az = -Math.PI / 2 + 0.9;
      const el = 0.95;
      const r = 1.9 * d;
      const v = new THREE.Vector3(Math.cos(el) * Math.cos(az), Math.cos(el) * Math.sin(az), Math.sin(el)).multiplyScalar(r);
      camera.position.copy(m.center).add(v);
      ref.current?.target.copy(m.center);
      ref.current?.update();
      fly(goal, 2600);
    } else if (lastKey.current !== p.fitKey || !moved.current) {
      fly(goal, 900);
      moved.current = false;
    } // the graph grew while the user looks at something: only the overview (Home) changes
    lastKey.current = p.fitKey;
  }, [m, camera, invalidate]);

  // The overview fits the graph as it is now: in a live ledger it has grown since the measures were taken
  useEffect(() => {
    if (p.overview === 0 || !home.current) return;
    const dir = new THREE.Vector3(0, -Math.cos(ELEVATION), Math.sin(ELEVATION));
    const center = measures(p.graph).center;
    const d = fittingDistance(p.graph, center, dir, size.width / Math.max(size.height, 1), 2 * m.radius);
    const cam = camera as THREE.PerspectiveCamera;
    cam.far = Math.max(cam.far, 30 * d);
    cam.updateProjectionMatrix();
    home.current = { target: center.clone(), pos: center.clone().addScaledVector(dir, d) };
    fly(home.current, 1000);
    moved.current = false;
  }, [p.overview]);

  useEffect(() => {
    if (!p.flight || !ref.current || !home.current) return;
    const q = p.graph.pos;
    const target = new THREE.Vector3(q[3 * p.flight.i], q[3 * p.flight.i + 1], q[3 * p.flight.i + 2]);
    const c = ref.current;
    const look = camera.position.clone().sub(c.target);
    const r = Math.min(look.length(), 0.38 * home.current.pos.distanceTo(home.current.target));
    fly({ target, pos: target.clone().addScaledVector(look.normalize(), r) }, 1000);
    moved.current = true;
  }, [p.flight]);

  useEffect(invalidate, [p.rotate, invalidate]);

  // For the UI tests: share of the nodes inside the picture and how much of the picture they span (0..1), once the flight is over
  useEffect(() => {
    if (!E2E) return;
    (gl.domElement as HTMLCanvasElement & { underpinView?: () => unknown }).underpinView = () => {
      if (anim.current) return null;
      const q = p.graph.pos;
      const v = new THREE.Vector3();
      let inside = 0;
      const lo = [Infinity, Infinity];
      const hi = [-Infinity, -Infinity];
      for (let i = 0; 3 * i < q.length; i++) {
        v.set(q[3 * i], q[3 * i + 1], q[3 * i + 2]).project(camera);
        if (Math.abs(v.x) <= 1 && Math.abs(v.y) <= 1 && v.z < 1) inside++;
        lo[0] = Math.min(lo[0], v.x);
        lo[1] = Math.min(lo[1], v.y);
        hi[0] = Math.max(hi[0], v.x);
        hi[1] = Math.max(hi[1], v.y);
      }
      const n = q.length / 3;
      return { inside: n ? inside / n : 1, spread: Math.max(hi[0] - lo[0], hi[1] - lo[1]) / 2 };
    };
  }, [p.graph, camera, gl]);

  useFrame((_, delta) => {
    const c = ref.current;
    if (!c) return;
    const a = anim.current;
    if (a) {
      const t = Math.min(1, (performance.now() - a.t0) / a.duration);
      const e = smooth(t);
      const k0 = sphere(a.from);
      const k1 = sphere(a.to);
      let daz = k1.az - k0.az;
      daz -= 2 * Math.PI * Math.round(daz / (2 * Math.PI)); // shortest way
      const target = a.from.target.clone().lerp(a.to.target, e);
      const r = k0.r * Math.pow(k1.r / k0.r, e); // logarithmic distance: even zoom
      const az = k0.az + daz * e;
      const el = k0.el + (k1.el - k0.el) * e;
      camera.position.set(Math.cos(el) * Math.cos(az), Math.cos(el) * Math.sin(az), Math.sin(el)).multiplyScalar(r).add(target);
      c.target.copy(target);
      if (t >= 1) anim.current = null;
      invalidate();
    } else if (p.rotate) {
      // Rotation (key R): one turn in 2 min around the vertical axis; off = immediate standstill (no damping)
      const v = camera.position.clone().sub(c.target);
      v.applyAxisAngle(new THREE.Vector3(0, 0, 1), ((2 * Math.PI) / 120) * Math.min(delta, 0.1));
      camera.position.copy(c.target).add(v);
      invalidate();
    }
    c.update();
  });
  return null;
}

// Nodes as instanced billboards: 4 vertices per node, shape and shading in the fragment shader.
// No glow: state color with a fine outline and a Fresnel edge, haze towards the background color at the back.
// emph = (hv, dm, ring): emphasized (larger, brighter), dimmed (only on selection/search), ring around the node.
// The emphasis levels glide to their target in TRANSITION ms. The vertex shader computes one pixel in radius units (aa)
// from the image size (cheaper than fwidth without a GPU); anti-aliasing via alpha-to-coverage.
const VS = `
attribute vec3 offset;
attribute vec3 tint;
attribute float radius;
attribute float shape;
attribute vec3 emph;
uniform vec2 haze;
uniform float pixel;
varying vec2 vUv;
varying vec3 vTint;
varying float vShape;
varying vec3 vEmph;
varying float vHaze;
varying float vAa;
void main() {
  float q = emph.z > 0.004 ? 1.7 : 1.0; // room for the ring only if there is one
  vUv = position.xy * q;
  vTint = tint;
  vShape = shape;
  vEmph = emph;
  float s = radius * (1.0 + 0.32 * emph.x) * (1.0 - 0.3 * emph.y);
  vec4 mv = modelViewMatrix * vec4(offset, 1.0);
  vHaze = smoothstep(haze.x, haze.y, -mv.z);
  vAa = -mv.z / max(s * projectionMatrix[1][1] * pixel, 1e-6);
  mv.xy += position.xy * s * q;
  gl_Position = projectionMatrix * mv;
}`;
const FS = `
uniform float style;
uniform vec3 bg;
uniform vec3 fg;
varying vec2 vUv;
varying vec3 vTint;
varying float vShape;
varying vec3 vEmph;
varying float vHaze;
varying float vAa;
void main() {
  vec2 p = vUv;
  bool diamond = vShape > 0.5;
  float d = diamond ? abs(p.x) + abs(p.y) : length(p);
  float aa = min(vAa, 1.0);
  // depth of field (style flat): softer edges at the back
  float w = style > 1.5 ? 1.0 + 4.0 * vHaze * (1.0 - vEmph.x) : 1.0;
  float k = 1.0 - smoothstep(1.0 - aa * w, 1.0, d);
  float r0 = min(1.0 + max(0.16, 2.2 * aa), 1.35);
  float rw = min(max(0.12, 1.6 * aa), 0.25);
  float ring = vEmph.z * (smoothstep(r0 - aa, r0, d) - smoothstep(r0 + rw, r0 + rw + aa, d));
  float a = max(k, ring);
  if (a < 0.01) discard;
  vec3 n;
  if (diamond) {
    n = normalize(vec3(sign(p.x) * 0.55, sign(p.y) * 0.55, 1.0));
    if (d < 0.42) n = vec3(0.0, 0.0, 1.0);
  } else n = vec3(p, sqrt(max(1.0 - dot(p, p), 0.0)));
  vec3 L = normalize(vec3(-0.4, 0.55, 0.75));
  float diff = max(dot(n, L), 0.0);
  float fres = 1.0 - n.z;
  fres = fres * fres * fres;
  vec3 c;
  if (style < 0.5) {
    // matte: soft ambient light, hardly any gloss, a fine bright Fresnel edge
    c = vTint * (0.7 + 0.38 * diff);
    c = mix(c, min(vTint * 1.3 + 0.06, 1.0), 0.45 * fres);
  } else if (style < 1.5) {
    // satin: light, broad gloss and a clearer Fresnel edge
    float sp = max(dot(reflect(-L, n), vec3(0.0, 0.0, 1.0)), 0.0);
    sp *= sp; sp *= sp; sp *= sp;
    c = vTint * (0.55 + 0.52 * diff) + 0.14 * sp;
    c = mix(c, min(vTint * 1.45 + 0.12, 1.0), 0.6 * fres);
  } else {
    // flat: a clean surface with a slight gradient from the top
    c = vTint * (0.95 + 0.1 * p.y);
  }
  // fine dark outline (about 1 px)
  c = mix(c, c * 0.6, 0.8 * smoothstep(1.0 - 2.4 * aa * w, 1.0 - aa * w, d));
  c = mix(c, min(c * 1.18 + 0.06, 1.0), vEmph.x);
  c = mix(c, bg, 0.86 * vEmph.y);
  c = mix(c, bg, 0.5 * vHaze * (1.0 - vEmph.x));
  gl_FragColor = vec4(k >= ring ? c : fg, a);
}`;
/** Duration of the soft transitions (hover, selection) in ms. */
const TRANSITION = 150;
const STYLES = ["matte", "satin", "flat"];
const STYLE = Math.max(0, STYLES.indexOf(new URLSearchParams(location.search).get("style") ?? "satin"));

/** Instanced quads with the attributes of the node shaders. */
function quads(n: number, offset: Float32Array, shape: Float32Array) {
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
  g.setIndex([0, 1, 2, 0, 2, 3]);
  g.setAttribute("offset", new THREE.InstancedBufferAttribute(offset, 3));
  g.setAttribute("tint", new THREE.InstancedBufferAttribute(new Float32Array(3 * n), 3));
  g.setAttribute("radius", new THREE.InstancedBufferAttribute(new Float32Array(n), 1));
  g.setAttribute("shape", new THREE.InstancedBufferAttribute(shape, 1));
  g.setAttribute("emph", new THREE.InstancedBufferAttribute(new Float32Array(3 * n), 3));
  g.instanceCount = n;
  return g;
}

/** Moves cur[k] linearly towards goal[k] (for all k in active) with step size step; returns true while something is still moving. */
function glide(cur: Float32Array, goal: Float32Array, active: Set<number>, width: number, step: number) {
  for (const i of active) {
    let done = true;
    for (let k = width * i; k < width * (i + 1); k++) {
      const d = goal[k] - cur[k];
      if (Math.abs(d) <= step) cur[k] = goal[k];
      else (cur[k] += Math.sign(d) * step), (done = false);
    }
    if (done) active.delete(i);
  }
  return active.size > 0;
}

/** Haze: from the middle of the graph to its far end (distances along the viewing direction). */
function setHaze(u: { value: THREE.Vector2 }, camera: THREE.Camera, center: THREE.Vector3, span: number) {
  const d = camera.position.distanceTo(center);
  u.value.set(d - 0.1 * span, d + 0.7 * span);
}

type Measures = ReturnType<typeof measures>;
type Extra = { m: Measures; sizes: RefObject<Float32Array | null>; emphasis: RefObject<Float32Array | null> };

function Nodes(p: Props & Extra) {
  const { graph, nb, colors, visible, selected, highlight, hover, pulse, m } = p;
  const n = graph.nodes.nr.length;
  const { invalidate, camera, gl } = useThree();
  const pal = useMemo(palette, []);
  const buffer = useMemo(() => new THREE.Vector2(), []);
  const geo = useMemo(() => quads(n, Float32Array.from(graph.pos), Float32Array.from(graph.nodes.type, (t) => (t === "claim" ? 0 : 1))), [graph, n]);
  // Significance: claims grow with the number of their conclusions (logarithmic, at most 1.9×)
  const base = useMemo(
    () => Float32Array.from({ length: n }, (_, i) => (graph.nodes.type[i] === "claim" ? Math.min(0.8 + 0.32 * Math.log2(1 + nb.outgoing[i].length), 1.9) : 0.62)),
    [graph, nb, n],
  );
  const mat = useMemo(
    () =>
      new THREE.ShaderMaterial({
        vertexShader: VS,
        fragmentShader: FS,
        uniforms: {
          style: { value: STYLE },
          bg: { value: new THREE.Vector3(...pal.scene) },
          fg: { value: new THREE.Vector3(...pal.fg) },
          haze: { value: new THREE.Vector2(1e9, 2e9) },
          pixel: { value: 400 },
        },
        alphaToCoverage: true,
      }),
    [pal],
  );
  const goal = useMemo(() => new Float32Array(3 * n), [n]);
  const active = useRef(new Set<number>());
  const last = useRef(0);
  const lastGeo = useRef<THREE.BufferGeometry | null>(null);

  // State color and base size (the timeline pulse briefly enlarges and switches the color with a delay)
  const apply = (i: number, now: number, sz: Float32Array, c: Float32Array) => {
    let s = visible[i] ? m.radius * base[i] : 0;
    let f = colors[i];
    const st = pulse?.start.get(i);
    if (st !== undefined) {
      if (now < st) f = pulse!.old.get(i) ?? f;
      else s *= 1 + 1.2 * Math.exp(-(now - st) / 220);
      if (f === 255) s = 0;
    }
    sz[i] = s;
    const col = pal.state[f === 255 ? 2 : f];
    for (let k = 0; k < 3; k++) c[3 * i + k] = col[k];
  };
  const baseValues = (only?: number[]) => {
    const ga = geo.getAttribute("radius") as THREE.InstancedBufferAttribute;
    const fa = geo.getAttribute("tint") as THREE.InstancedBufferAttribute;
    const sz = ga.array as Float32Array;
    const c = fa.array as Float32Array;
    const t = performance.now();
    if (only) for (const i of only) apply(i, t, sz, c);
    else for (let i = 0; i < n; i++) apply(i, t, sz, c);
    ga.needsUpdate = fa.needsUpdate = true;
    p.sizes.current = sz;
    invalidate();
  };
  useLayoutEffect(() => baseValues(), [geo, colors, visible, base, pulse, m]);

  // Emphasis goals: hover emphasizes (without dimming), selection and search dim the rest
  useLayoutEffect(() => {
    const sa = geo.getAttribute("emph") as THREE.InstancedBufferAttribute;
    const cur = sa.array as Float32Array;
    p.emphasis.current = cur;
    const near = new Set<number>();
    if (hover !== null) for (const e of [...nb.incoming[hover], ...nb.outgoing[hover]]) near.add(graph.edges[2 * e]), near.add(graph.edges[2 * e + 1]);
    for (let i = 0; i < n; i++) {
      const core = i === hover || i === selected;
      const dm = highlight !== null && !highlight.has(i) && !core && !near.has(i) ? 1 : 0;
      const hv = core ? 1 : near.has(i) ? 0.45 : 0;
      const ring = i === selected ? 1 : i === hover ? 0.85 : near.has(i) ? 0.4 : 0;
      goal[3 * i] = hv;
      goal[3 * i + 1] = dm;
      goal[3 * i + 2] = ring;
      if (cur[3 * i] !== hv || cur[3 * i + 1] !== dm || cur[3 * i + 2] !== ring) active.current.add(i);
    }
    // no transition with reduced motion and for a new geometry (new snapshot: nothing should flash)
    if (REDUCED || lastGeo.current !== geo) (cur.set(goal), active.current.clear(), (sa.needsUpdate = true));
    lastGeo.current = geo;
    last.current = performance.now();
    invalidate();
  }, [geo, hover, selected, highlight, nb, n]);

  useFrame(() => {
    setHaze(mat.uniforms.haze, camera, m.center, m.span);
    mat.uniforms.pixel.value = gl.getDrawingBufferSize(buffer).y / 2;
    const now = performance.now();
    if (active.current.size) {
      const sa = geo.getAttribute("emph") as THREE.InstancedBufferAttribute;
      const step = Math.max(now - last.current, 1) / TRANSITION;
      glide(sa.array as Float32Array, goal, active.current, 3, step);
      sa.needsUpdate = true;
      invalidate();
    }
    last.current = now;
    if (pulse && now <= pulse.end + 50) baseValues(pulse.nodes);
  });

  return <mesh geometry={geo} material={mat} frustumCulled={false} raycast={() => null} />;
}

/** Click, double click and hover: the nearest visible node under the pointer (projection of all nodes).
 * Against flicker: hit area by base size (not by the emphasized size), the current node has a larger
 * catch radius (hysteresis), and changes are only reported after a short pause, leaving even later. */
function Pointer(p: Props & Extra) {
  const { camera, gl } = useThree();
  const current = useRef(p);
  current.current = p;
  useEffect(() => {
    const el = gl.domElement;
    const v = new THREE.Vector3();
    let last: number | null = null;
    const find = (x: number, y: number): number | null => {
      const { graph, visible } = current.current;
      const sz = current.current.sizes.current;
      const r = el.getBoundingClientRect();
      const m = new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      const e = m.elements;
      const pos = graph.pos;
      const fy = (camera as THREE.PerspectiveCamera).projectionMatrix.elements[5] * (r.height / 2);
      let best: number | null = null;
      let bestDepth = Infinity;
      for (let i = 0; i < visible.length; i++) {
        if (!visible[i]) continue;
        v.set(pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]);
        const w = e[3] * v.x + e[7] * v.y + e[11] * v.z + e[15];
        if (w <= 0) continue;
        const sx = r.left + ((e[0] * v.x + e[4] * v.y + e[8] * v.z + e[12]) / w + 1) * (r.width / 2);
        const sy = r.top + (1 - (e[1] * v.x + e[5] * v.y + e[9] * v.z + e[13]) / w) * (r.height / 2);
        const rad = Math.max(((sz ? sz[i] : 1) * fy) / w, 5) * (i === last ? 1.5 : 1);
        const d2 = (sx - x) ** 2 + (sy - y) ** 2;
        if (d2 <= rad * rad && (w < bestDepth || (i === last && best !== last))) {
          best = i;
          bestDepth = i === last ? -Infinity : w; // the current node keeps priority as long as it is hit
        }
      }
      return best;
    };
    let down: { x: number; y: number } | null = null;
    let waiting = false;
    let candidate: number | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const onDown = (ev: PointerEvent) => (down = { x: ev.clientX, y: ev.clientY });
    const onUp = (ev: PointerEvent) => {
      if (down && Math.hypot(ev.clientX - down.x, ev.clientY - down.y) < 5) {
        const i = find(ev.clientX, ev.clientY);
        if (i !== null) current.current.onSelect(i);
      }
      down = null;
    };
    const onDouble = (ev: MouseEvent) => {
      const i = find(ev.clientX, ev.clientY);
      if (i !== null) current.current.onFocus(i);
    };
    const report = (i: number | null) => {
      el.style.cursor = i === null ? "" : "pointer";
      if (i === candidate) return;
      candidate = i;
      clearTimeout(timer);
      if (i === last) return;
      // Leaving: 250 ms, switching to another node: 90 ms, first hit: 40 ms
      timer = setTimeout(
        () => {
          last = i;
          current.current.onHover(i);
          // for measure/motion.mjs: number of reported changes (flicker)
          const w = window as unknown as { __underpinHover?: { changes: number; i: number | null } };
          w.__underpinHover = { changes: (w.__underpinHover?.changes ?? 0) + 1, i };
        },
        i === null ? 250 : last === null ? 40 : 90,
      );
    };
    const onMove = (ev: PointerEvent) => {
      if (waiting || ev.buttons) return;
      waiting = true;
      requestAnimationFrame(() => {
        waiting = false;
        report(find(ev.clientX, ev.clientY));
      });
    };
    const onLeave = () => report(null);
    el.addEventListener("pointerdown", onDown);
    el.addEventListener("pointerup", onUp);
    el.addEventListener("dblclick", onDouble);
    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerleave", onLeave);
    return () => {
      clearTimeout(timer);
      el.removeEventListener("pointerdown", onDown);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("dblclick", onDouble);
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerleave", onLeave);
    };
  }, [camera, gl]);
  return null;
}

// Edges: cubic curves that rise vertically from the premise and enter the conclusion vertically.
// Direction: stronger towards the conclusion. Flow: pulses in the state color travel up along the why path.
// Hover: the edges of the neighborhood become calm and bright (hv), without motion, so they differ from the flow.
const EVS = `
attribute vec4 tint;
attribute float t;
attribute float kind; // 2·flow + hv
uniform vec2 haze;
varying vec4 vTint;
varying float vT;
varying float vFlow;
varying float vHv;
varying float vHaze;
void main() {
  vTint = tint;
  vT = t;
  vFlow = step(1.5, kind);
  vHv = kind - 2.0 * vFlow;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vHaze = smoothstep(haze.x, haze.y, -mv.z);
  gl_Position = projectionMatrix * mv;
}`;
const EFS = `
uniform float time;
uniform float motion;
uniform vec3 fg;
varying vec4 vTint;
varying float vT;
varying float vFlow;
varying float vHv;
varying float vHaze;
void main() {
  float a = vTint.a * (0.35 + 0.65 * vT) * (1.0 - 0.5 * vHaze);
  vec3 c = vTint.rgb;
  if (vFlow > 0.5) {
    float w = fract(vT * 1.5 - time * 0.6);
    float pulse = motion * smoothstep(0.0, 0.2, w) * (1.0 - smoothstep(0.2, 0.42, w));
    c = mix(c, vec3(1.0), 0.5 * pulse);
    a = max(a, 0.75) + 0.25 * pulse;
  }
  c = mix(c, fg, 0.8 * vHv);
  a = mix(a, 0.6 + 0.35 * vT, vHv);
  gl_FragColor = vec4(c, min(a, 1.0));
}`;

function Edges({ graph, nb, colors, visible, highlight, flow, hover, m }: Props & Extra) {
  const ne = graph.edges.length / 2;
  const S = Number(new URLSearchParams(location.search).get("seg")) || (ne > LARGE ? 2 : 6); // segments per edge
  const pal = useMemo(palette, []);
  const geo = useMemo(() => {
    const g = new THREE.BufferGeometry();
    const k = graph.edges;
    const P = graph.pos;
    const pos = new Float32Array(ne * 2 * S * 3);
    const ts = new Float32Array(ne * 2 * S);
    const a = new THREE.Vector3();
    const b = new THREE.Vector3();
    const curve = new THREE.CubicBezierCurve3(a, new THREE.Vector3(), new THREE.Vector3(), b);
    const q = new THREE.Vector3();
    for (let e = 0; e < ne; e++) {
      a.fromArray(P, 3 * k[2 * e]);
      b.fromArray(P, 3 * k[2 * e + 1]);
      const h = 0.42 * (b.z - a.z);
      curve.v1.set(a.x, a.y, a.z + h);
      curve.v2.set(b.x, b.y, b.z - h);
      for (let s = 0; s < S; s++)
        for (let j = 0; j < 2; j++) {
          const v = e * 2 * S + 2 * s + j;
          const t = (s + j) / S;
          curve.getPoint(t, q);
          pos[3 * v] = q.x;
          pos[3 * v + 1] = q.y;
          pos[3 * v + 2] = q.z;
          ts[v] = t;
        }
    }
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    g.setAttribute("t", new THREE.BufferAttribute(ts, 1));
    g.setAttribute("tint", new THREE.BufferAttribute(new Float32Array(ne * 2 * S * 4), 4));
    g.setAttribute("kind", new THREE.BufferAttribute(new Float32Array(ne * 2 * S), 1));
    return g;
  }, [graph, ne, S]);
  const mat = useMemo(
    () =>
      new THREE.ShaderMaterial({
        vertexShader: EVS,
        fragmentShader: EFS,
        uniforms: {
          time: { value: 0 },
          motion: { value: REDUCED ? 0 : 1 },
          fg: { value: new THREE.Vector3(...pal.fg) },
          haze: { value: new THREE.Vector2(1e9, 2e9) },
        },
        transparent: true,
        depthWrite: false,
      }),
    [pal],
  );
  const { invalidate, camera } = useThree();
  // Color changes (selection, filter, snapshot) glide from old to new
  const change = useRef<{ geo: THREE.BufferGeometry; old: Float32Array; next: Float32Array; t0: number } | null>(null);
  useLayoutEffect(() => {
    const k = graph.edges;
    const fa = geo.getAttribute("tint") as THREE.BufferAttribute;
    const fl = geo.getAttribute("kind") as THREE.BufferAttribute;
    const cur = fa.array as Float32Array;
    const c = new Float32Array(cur.length);
    const fc = fl.array as Float32Array;
    const index: number[] = [];
    const notGreen = (f: number) => f !== 0 && f !== 255;
    for (let e = 0; e < ne; e++) {
      const a = k[2 * e];
      const b = k[2 * e + 1];
      if (!visible[a] || !visible[b]) continue;
      const fb = colors[b];
      // Cascade: the problem comes from below (premise not green) and the conclusion is amber or red
      const cascade = (fb === 1 || fb === 3) && notGreen(colors[a]);
      const inFlow = flow?.has(e) ?? false;
      const f = cascade || inFlow ? pal.state[fb] : pal.edge;
      const alpha = inFlow ? 0.9 : highlight ? (highlight.has(a) && highlight.has(b) ? (cascade ? 0.85 : 0.55) : 0.02) : cascade ? 0.42 : 0.12;
      for (let v = e * 2 * S; v < (e + 1) * 2 * S; v++) {
        index.push(v);
        c[4 * v] = f[0];
        c[4 * v + 1] = f[1];
        c[4 * v + 2] = f[2];
        c[4 * v + 3] = alpha;
        fc[v] = 2 * +inFlow + hvCur[e];
      }
    }
    geo.setIndex(index);
    if (REDUCED || change.current?.geo !== geo) cur.set(c), (change.current = { geo, old: c, next: c, t0: 0 });
    else change.current = { geo, old: Float32Array.from(cur), next: c, t0: performance.now() };
    fa.needsUpdate = fl.needsUpdate = true;
    invalidate();
  }, [geo, graph, colors, visible, highlight, flow, invalidate, ne, S, pal]);

  // Hover: edges of the node under the pointer glide to hv = 1, the previous ones back to 0
  const hvGoal = useMemo(() => new Float32Array(ne), [ne]);
  const hvCur = useMemo(() => new Float32Array(ne), [ne]);
  const hvOn = useRef<number[]>([]);
  const hvActive = useRef(new Set<number>());
  const last = useRef(0);
  const writeHv = (list: Iterable<number>) => {
    const ha = geo.getAttribute("kind") as THREE.BufferAttribute;
    const h = ha.array as Float32Array;
    for (const e of list) for (let v = e * 2 * S; v < (e + 1) * 2 * S; v++) h[v] = (h[v] >= 1.5 ? 2 : 0) + hvCur[e];
    ha.needsUpdate = true;
  };
  useLayoutEffect(() => {
    for (const e of hvOn.current) if (e < ne) (hvGoal[e] = 0), hvActive.current.add(e);
    hvOn.current = hover !== null ? [...nb.incoming[hover], ...nb.outgoing[hover]] : [];
    for (const e of hvOn.current) (hvGoal[e] = 1), hvActive.current.add(e);
    if (REDUCED) {
      for (const e of hvActive.current) hvCur[e] = hvGoal[e];
      writeHv(hvActive.current);
      hvActive.current.clear();
    }
    last.current = performance.now();
    invalidate();
  }, [hover, nb, ne]);
  // new geometry (new snapshot): take over the current hover values
  useLayoutEffect(() => writeHv(hvOn.current), [geo]);

  const running = !REDUCED && flow !== null && flow.size > 0;
  useFrame(({ clock }) => {
    setHaze(mat.uniforms.haze, camera, m.center, m.span);
    const now = performance.now();
    const w = change.current;
    if (w && w.old !== w.next) {
      const fa = geo.getAttribute("tint") as THREE.BufferAttribute;
      const cur = fa.array as Float32Array;
      const e = Math.min(1, (now - w.t0) / TRANSITION);
      for (let k = 0; k < cur.length; k++) cur[k] = w.old[k] + (w.next[k] - w.old[k]) * e;
      if (e >= 1) w.old = w.next;
      fa.needsUpdate = true;
      invalidate();
    }
    if (hvActive.current.size) {
      const step = Math.max(now - last.current, 1) / TRANSITION;
      const list = [...hvActive.current];
      glide(hvCur, hvGoal, hvActive.current, 1, step);
      writeHv(list);
      invalidate();
    }
    last.current = now;
    if (running) {
      mat.uniforms.time.value = clock.elapsedTime;
      invalidate();
    }
  });
  return <lineSegments geometry={geo} material={mat} raycast={() => null} renderOrder={1} frustumCulled={false} />;
}

/** Labels: projects the nodes every frame; covered (overlapping) labels are hidden (softly, via CSS). */
function Labels({ graph, labels, sizes, emphasis, box: target }: Props & Extra & { box: RefObject<HTMLDivElement | null> }) {
  const { camera, size } = useThree();
  const v = useMemo(() => new THREE.Vector3(), []);
  useFrame(() => {
    const box = target.current;
    if (!box) return;
    const els = box.children as HTMLCollectionOf<HTMLElement>;
    const fy = (camera as THREE.PerspectiveCamera).projectionMatrix.elements[5] * (size.height / 2);
    const st = emphasis.current;
    const taken: [number, number, number, number][] = [];
    for (let k = 0; k < els.length && k < labels.length; k++) {
      const i = labels[k].i;
      const el = els[k];
      v.fromArray(graph.pos, 3 * i);
      const w = v.clone().applyMatrix4(camera.matrixWorldInverse).z;
      v.project(camera);
      if (w >= 0 || Math.abs(v.x) > 1.1 || Math.abs(v.y) > 1.1) {
        el.style.opacity = "0";
        continue;
      }
      const factor = st ? (1 + 0.32 * st[3 * i]) * (1 - 0.3 * st[3 * i + 1]) : 1;
      const r = ((sizes.current?.[i] ?? 0) * factor * fy) / -w;
      const x = ((v.x + 1) / 2) * size.width;
      const y = ((1 - v.y) / 2) * size.height - r - 8;
      const bw = el.offsetWidth;
      const bh = el.offsetHeight;
      const rect: [number, number, number, number] = [x - bw / 2, y - bh, x + bw / 2, y];
      const free = labels[k].main || !taken.some((o) => rect[0] < o[2] && rect[2] > o[0] && rect[1] < o[3] && rect[3] > o[1]);
      el.style.opacity = free ? "1" : "0";
      if (free) taken.push(rect);
      el.style.transform = `translate(${Math.round(rect[0])}px, ${Math.round(rect[1])}px)`;
    }
  });
  return null;
}

function FpsCounter() {
  const r = useRef({ n: 0, t0: performance.now(), values: [] as number[] });
  useFrame(() => {
    const s = r.current;
    s.n++;
    const t = performance.now();
    if (t - s.t0 >= 1000) {
      const fps = (1000 * s.n) / (t - s.t0);
      s.values.push(fps);
      (window as unknown as { __underpinFps: number[] }).__underpinFps = s.values;
      const el = document.getElementById("fps");
      if (el) el.textContent = `${fps.toFixed(0)} fps`;
      s.n = 0;
      s.t0 = t;
    }
  });
  return null;
}

function short(t: string, n: number) {
  return t.length > n ? t.slice(0, n - 1) + "…" : t;
}

export default function Scene3D(p: Props) {
  const m = useMemo(() => measures(p.graph), [p.fitKey, p.grown]);
  const sizes = useRef<Float32Array | null>(null);
  const emphasis = useRef<Float32Array | null>(null);
  const x = { m, sizes, emphasis };
  const labelBox = useRef<HTMLDivElement | null>(null);
  const k = p.graph.nodes;
  return (
    <div className="scene-bg relative h-full w-full overflow-hidden">
      <Canvas frameloop={p.fps ? "always" : "demand"} camera={{ fov: FOV }} dpr={[1, 2]} gl={{ antialias: !location.search.includes("aa0"), alpha: true }}>
        <Controls graph={p.graph} flight={p.flight} overview={p.overview} rotate={p.rotate} fitKey={p.fitKey} grown={p.grown} />
        {!location.search.includes("e0") && <Edges {...p} {...x} />}
        {!location.search.includes("n0") && <Nodes {...p} {...x} />}
        <Pointer {...p} {...x} />
        <Labels {...p} {...x} box={labelBox} />
        {p.fps && <FpsCounter />}
      </Canvas>
      <div ref={labelBox} className="pointer-events-none absolute inset-0">
        {p.labels.map(({ i, main }) => (
          <div key={i} className={main ? "label label-main" : "label"} style={{ opacity: 0 }}>
            <span className="text-muted">#{k.nr[i]}</span> {short(k.text[i], main ? 140 : 48)}
          </div>
        ))}
      </div>
      {p.fps && <div id="fps" className="absolute top-2 left-2 rounded bg-black/70 px-2 py-0.5 font-mono text-xs text-white" />}
    </div>
  );
}
