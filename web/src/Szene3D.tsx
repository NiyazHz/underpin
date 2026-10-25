// 3D-Überblick: Knoten per Instancing, Kanten als ein LineSegments-Objekt. Positionen kommen vom Server.
import { useEffect, useLayoutEffect, useMemo, useRef, type RefObject } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { FARBEN, type Graph } from "./api";

/** Farbwechsel als Welle: Knoten i wechselt zur Zeit start[i] (performance.now) von alt[i] zur neuen Farbe. */
export interface Puls {
  knoten: number[];
  start: Map<number, number>;
  alt: Map<number, number>;
  ende: number;
}

interface Props {
  graph: Graph;
  farben: Uint8Array;
  sichtbar: Uint8Array;
  auswahl: number | null;
  hervor: Set<number> | null;
  puls: Puls | null;
  flug: { i: number; n: number } | null;
  fps: boolean;
  /** Kamera und Knotengröße werden nur neu angepasst, wenn sich dieser Schlüssel ändert (Gruppierung). */
  passung: string;
  onWaehle: (i: number) => void;
  onFokus: (i: number) => void;
  onHover: (h: { i: number; x: number; y: number } | null) => void;
}

const FARB_OBJ = FARBEN.map((f) => new THREE.Color(f));
// Der Knoten-Shader gibt Farben unverändert aus: dafür sRGB-Werte, nicht die linearen von THREE.Color
const srgb = (hex: string) => [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16) / 255);
const FARB_SRGB = FARBEN.map(srgb);
/** Anteil der Hintergrundfarbe bei gedimmten Knoten (nicht hervorgehoben). */
const DIMM = 0.82;
function hintergrund() {
  const v = getComputedStyle(document.documentElement).getPropertyValue("--szene").trim();
  return /^#[0-9a-f]{6}$/i.test(v) ? srgb(v) : [0.5, 0.5, 0.5];
}

function masse(g: Graph) {
  const p = g.pos;
  const n = p.length / 3;
  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  for (let i = 0; i < n; i++)
    for (let k = 0; k < 3; k++) {
      min[k] = Math.min(min[k], p[3 * i + k]);
      max[k] = Math.max(max[k], p[3 * i + k]);
    }
  if (n === 0) return { mitte: new THREE.Vector3(), spanne: 10, radius: 1 };
  const spanne = Math.max(max[0] - min[0], max[1] - min[1], max[2] - min[2], 10);
  return {
    mitte: new THREE.Vector3((min[0] + max[0]) / 2, (min[1] + max[1]) / 2, (min[2] + max[2]) / 2),
    spanne,
    radius: Math.min(Math.max((0.2 * spanne) / Math.sqrt(Math.max(n, 4)), spanne / 400), spanne / 70),
  };
}

function Steuerung({ graph, flug, fps, passung }: { graph: Graph; flug: Props["flug"]; fps: boolean; passung: string }) {
  const { camera, gl, invalidate } = useThree();
  const ref = useRef<OrbitControls | null>(null);
  const zielRef = useRef<{ von: THREE.Vector3; nach: THREE.Vector3; t0: number } | null>(null);
  const m = useMemo(() => masse(graph), [passung]); // nur bei neuer Gruppierung, nicht bei jeder Buchung
  useEffect(() => {
    const c = new OrbitControls(camera, gl.domElement);
    c.enableDamping = true;
    c.autoRotate = fps;
    c.autoRotateSpeed = 4;
    c.addEventListener("change", () => invalidate());
    ref.current = c;
    return () => c.dispose();
  }, [camera, gl, invalidate, fps]);
  useEffect(() => {
    camera.up.set(0, 0, 1);
    const d = m.spanne;
    camera.position.set(m.mitte.x, m.mitte.y - 1.15 * d, m.mitte.z + 1.0 * d);
    (camera as THREE.PerspectiveCamera).far = 20 * d;
    (camera as THREE.PerspectiveCamera).near = d / 2000;
    camera.updateProjectionMatrix();
    ref.current?.target.copy(m.mitte);
    ref.current?.update();
    invalidate();
  }, [m, camera, invalidate]);
  useEffect(() => {
    if (!flug || !ref.current) return;
    const p = graph.pos;
    const nach = new THREE.Vector3(p[3 * flug.i], p[3 * flug.i + 1], p[3 * flug.i + 2]);
    zielRef.current = { von: ref.current.target.clone(), nach, t0: performance.now() };
    invalidate();
  }, [flug, graph.pos, invalidate]);
  useFrame(() => {
    const c = ref.current;
    if (!c) return;
    const z = zielRef.current;
    if (z) {
      const t = Math.min(1, (performance.now() - z.t0) / 500);
      const neu = z.von.clone().lerp(z.nach, t * (2 - t));
      camera.position.add(neu.clone().sub(c.target));
      c.target.copy(neu);
      if (t >= 1) zielRef.current = null;
      invalidate();
    }
    c.update();
  });
  return null;
}

// Knoten als instanzierte Billboards: 4 Vertices je Knoten, die Kugel wird im Fragment-Shader schattiert.
// Günstig auch für schwache GPUs; Auswahl per Bildschirmprojektion (siehe Zeiger).
const VS = `
attribute vec3 versatz;
attribute vec3 farbe;
attribute float groesse;
varying vec2 vUv;
varying vec3 vFarbe;
void main() {
  vUv = position.xy;
  vFarbe = farbe;
  vec4 mv = modelViewMatrix * vec4(versatz, 1.0);
  mv.xy += position.xy * groesse;
  gl_Position = projectionMatrix * mv;
}`;
const FS = `
varying vec2 vUv;
varying vec3 vFarbe;
void main() {
  float r2 = dot(vUv, vUv);
  if (r2 > 1.0) discard;
  vec3 n = vec3(vUv, sqrt(1.0 - r2));
  float licht = 0.75 + 0.35 * max(dot(n, normalize(vec3(-0.4, 0.5, 0.8))), 0.0) - 0.15 * (1.0 - n.z);
  float rand = smoothstep(0.78, 1.0, r2);
  gl_FragColor = vec4(mix(vFarbe * licht, vFarbe * 0.55, rand), 1.0);
}`;

function Knoten(p: Props & { radius: number; groessen: RefObject<Float32Array | null> }) {
  const { graph, farben, sichtbar, auswahl, hervor, puls, radius } = p;
  const n = graph.knoten.nr.length;
  const { invalidate } = useThree();
  const geo = useMemo(() => {
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
    g.setIndex([0, 1, 2, 0, 2, 3]);
    g.setAttribute("versatz", new THREE.InstancedBufferAttribute(Float32Array.from(graph.pos), 3));
    g.setAttribute("farbe", new THREE.InstancedBufferAttribute(new Float32Array(3 * n), 3));
    g.setAttribute("groesse", new THREE.InstancedBufferAttribute(new Float32Array(n), 1));
    g.instanceCount = n;
    return g;
  }, [graph, n]);
  const mat = useMemo(() => new THREE.ShaderMaterial({ vertexShader: VS, fragmentShader: FS }), []);
  const bg = useMemo(hintergrund, []);

  const setze = (i: number, jetzt: number, gr: Float32Array, c: Float32Array) => {
    let s = sichtbar[i] ? radius * (graph.knoten.typ[i] === "aussage" ? 1 : 0.6) : 0;
    let f = farben[i];
    const st = puls?.start.get(i);
    if (st !== undefined) {
      if (jetzt < st) f = puls!.alt.get(i) ?? f;
      else s *= 1 + 1.2 * Math.exp(-(jetzt - st) / 220);
      if (f === 255) s = 0;
    }
    if (i === auswahl) s *= 1.9;
    else if (hervor?.has(i)) s *= 1.4;
    gr[i] = s;
    const col = FARB_SRGB[f === 255 ? 2 : f];
    const d = hervor && !hervor.has(i) && i !== auswahl ? DIMM : 0;
    for (let k = 0; k < 3; k++) c[3 * i + k] = col[k] * (1 - d) + bg[k] * d;
  };
  const alle = (nur?: number[]) => {
    const ga = geo.getAttribute("groesse") as THREE.InstancedBufferAttribute;
    const fa = geo.getAttribute("farbe") as THREE.InstancedBufferAttribute;
    const gr = ga.array as Float32Array;
    const c = fa.array as Float32Array;
    const t = performance.now();
    if (nur) for (const i of nur) setze(i, t, gr, c);
    else for (let i = 0; i < n; i++) setze(i, t, gr, c);
    ga.needsUpdate = true;
    fa.needsUpdate = true;
    p.groessen.current = gr;
    invalidate();
  };

  useLayoutEffect(() => alle());

  useFrame(() => {
    if (!puls || performance.now() > puls.ende + 50) return;
    alle(puls.knoten);
  });

  return <mesh geometry={geo} material={mat} frustumCulled={false} raycast={() => null} />;
}

/** Klick, Doppelklick und Hover: nächster sichtbarer Knoten unter dem Zeiger (Projektion aller Knoten). */
function Zeiger(p: Props & { groessen: RefObject<Float32Array | null> }) {
  const { camera, gl } = useThree();
  const aktuell = useRef(p);
  aktuell.current = p;
  useEffect(() => {
    const el = gl.domElement;
    const v = new THREE.Vector3();
    const finde = (x: number, y: number): number | null => {
      const { graph, sichtbar } = aktuell.current;
      const gr = aktuell.current.groessen.current;
      const r = el.getBoundingClientRect();
      const m = new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      const e = m.elements;
      const pos = graph.pos;
      const fy = (camera as THREE.PerspectiveCamera).projectionMatrix.elements[5] * (r.height / 2);
      let best: number | null = null;
      let bestTiefe = Infinity;
      for (let i = 0; i < sichtbar.length; i++) {
        if (!sichtbar[i]) continue;
        v.set(pos[3 * i], pos[3 * i + 1], pos[3 * i + 2]);
        const w = e[3] * v.x + e[7] * v.y + e[11] * v.z + e[15];
        if (w <= 0) continue;
        const sx = r.left + ((e[0] * v.x + e[4] * v.y + e[8] * v.z + e[12]) / w + 1) * (r.width / 2);
        const sy = r.top + (1 - (e[1] * v.x + e[5] * v.y + e[9] * v.z + e[13]) / w) * (r.height / 2);
        const rad = Math.max(((gr ? gr[i] : 1) * fy) / w, 5);
        const d2 = (sx - x) ** 2 + (sy - y) ** 2;
        if (d2 <= rad * rad && w < bestTiefe) {
          best = i;
          bestTiefe = w;
        }
      }
      return best;
    };
    let unten: { x: number; y: number } | null = null;
    let warte = false;
    const runter = (ev: PointerEvent) => (unten = { x: ev.clientX, y: ev.clientY });
    const hoch = (ev: PointerEvent) => {
      if (unten && Math.hypot(ev.clientX - unten.x, ev.clientY - unten.y) < 5) {
        const i = finde(ev.clientX, ev.clientY);
        if (i !== null) aktuell.current.onWaehle(i);
      }
      unten = null;
    };
    const doppel = (ev: MouseEvent) => {
      const i = finde(ev.clientX, ev.clientY);
      if (i !== null) aktuell.current.onFokus(i);
    };
    const bewegt = (ev: PointerEvent) => {
      if (warte || ev.buttons) return;
      warte = true;
      requestAnimationFrame(() => {
        warte = false;
        const i = finde(ev.clientX, ev.clientY);
        aktuell.current.onHover(i === null ? null : { i, x: ev.clientX, y: ev.clientY });
        el.style.cursor = i === null ? "" : "pointer";
      });
    };
    const raus = () => aktuell.current.onHover(null);
    el.addEventListener("pointerdown", runter);
    el.addEventListener("pointerup", hoch);
    el.addEventListener("dblclick", doppel);
    el.addEventListener("pointermove", bewegt);
    el.addEventListener("pointerleave", raus);
    return () => {
      el.removeEventListener("pointerdown", runter);
      el.removeEventListener("pointerup", hoch);
      el.removeEventListener("dblclick", doppel);
      el.removeEventListener("pointermove", bewegt);
      el.removeEventListener("pointerleave", raus);
    };
  }, [camera, gl]);
  return null;
}

function Kanten({ graph, farben, sichtbar, hervor }: Props) {
  const geo = useMemo(() => {
    const g = new THREE.BufferGeometry();
    const k = graph.kanten;
    const pos = new Float32Array(k.length * 3);
    for (let e = 0; e < k.length; e++) for (let d = 0; d < 3; d++) pos[3 * e + d] = graph.pos[3 * k[e] + d];
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    g.setAttribute("color", new THREE.BufferAttribute(new Float32Array(k.length * 4), 4));
    return g;
  }, [graph]);
  const { invalidate } = useThree();
  useLayoutEffect(() => {
    const k = graph.kanten;
    const col = geo.getAttribute("color") as THREE.BufferAttribute;
    const c = col.array as Float32Array;
    const index: number[] = [];
    const grau = new THREE.Color("#8a8a84");
    for (let e = 0; e < k.length; e += 2) {
      const a = k[e];
      const b = k[e + 1];
      if (!sichtbar[a] || !sichtbar[b]) continue;
      index.push(e, e + 1);
      const fb = farben[b];
      // Kaskade: Kanten in gelbe oder rote Knoten tragen deren Farbe
      const kaskade = fb === 1 || fb === 3;
      const f = kaskade ? FARB_OBJ[fb] : grau;
      const alpha = hervor ? (hervor.has(a) && hervor.has(b) ? 0.9 : 0.012) : kaskade ? 0.3 : 0.12;
      for (const v of [e, e + 1]) {
        c[4 * v] = f.r;
        c[4 * v + 1] = f.g;
        c[4 * v + 2] = f.b;
        c[4 * v + 3] = alpha;
      }
    }
    geo.setIndex(index);
    col.needsUpdate = true;
    invalidate();
  }, [geo, graph, farben, sichtbar, hervor, invalidate]);
  return (
    <lineSegments geometry={geo} raycast={() => null}>
      <lineBasicMaterial vertexColors transparent depthWrite={false} />
    </lineSegments>
  );
}

function FpsZaehler() {
  const r = useRef({ n: 0, t0: performance.now(), werte: [] as number[] });
  useFrame(() => {
    const s = r.current;
    s.n++;
    const t = performance.now();
    if (t - s.t0 >= 1000) {
      const fps = (1000 * s.n) / (t - s.t0);
      s.werte.push(fps);
      (window as unknown as { __quipuFps: number[] }).__quipuFps = s.werte;
      const el = document.getElementById("fps");
      if (el) el.textContent = `${fps.toFixed(0)} fps`;
      s.n = 0;
      s.t0 = t;
    }
  });
  return null;
}

export default function Szene3D(p: Props) {
  const m = useMemo(() => masse(p.graph), [p.passung]);
  const groessen = useRef<Float32Array | null>(null);
  return (
    <div className="relative h-full w-full bg-szene">
      <Canvas frameloop={p.fps ? "always" : "demand"} camera={{ fov: 45 }} dpr={[1, 2]} gl={{ antialias: !location.search.includes("aa0") }}>
        <Steuerung graph={p.graph} flug={p.flug} fps={p.fps} passung={p.passung} />
        {!location.search.includes("k0") && <Kanten {...p} />}
        {!location.search.includes("n0") && <Knoten {...p} radius={m.radius} groessen={groessen} />}
        <Zeiger {...p} groessen={groessen} />
        {p.fps && <FpsZaehler />}
      </Canvas>
      {p.fps && <div id="fps" className="absolute top-2 left-2 rounded bg-black/70 px-2 py-0.5 font-mono text-xs text-white" />}
    </div>
  );
}
