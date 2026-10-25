// 3D-Überblick: Knoten per Instancing, Kanten als ein LineSegments-Objekt. Positionen kommen vom Server.
import { useEffect, useLayoutEffect, useMemo, useRef } from "react";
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
const GEDIMMT = 0.18;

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
    radius: Math.max((0.12 * spanne) / Math.sqrt(Math.max(n, 4)), spanne / 400),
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
    camera.position.set(m.mitte.x, m.mitte.y - 1.3 * d, m.mitte.z + 0.6 * d);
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

function Knoten(p: Props & { radius: number }) {
  const { graph, farben, sichtbar, auswahl, hervor, puls, radius } = p;
  const n = graph.knoten.nr.length;
  const ref = useRef<THREE.InstancedMesh>(null);
  const { invalidate } = useThree();
  const geo = useMemo(() => new THREE.IcosahedronGeometry(1, 1), []);
  const mat = useMemo(() => new THREE.MeshLambertMaterial(), []);

  const setze = (i: number, jetzt: number) => {
    const mesh = ref.current!;
    const a = mesh.instanceMatrix.array as Float32Array;
    const c = mesh.instanceColor!.array as Float32Array;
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
    const o = 16 * i;
    a[o] = s; a[o + 5] = s; a[o + 10] = s; // prettier-ignore
    a[o + 12] = graph.pos[3 * i]; a[o + 13] = graph.pos[3 * i + 1]; a[o + 14] = graph.pos[3 * i + 2]; // prettier-ignore
    const col = FARB_OBJ[f === 255 ? 2 : f];
    const d = hervor && !hervor.has(i) && i !== auswahl ? GEDIMMT : 1;
    c[3 * i] = col.r * d; c[3 * i + 1] = col.g * d; c[3 * i + 2] = col.b * d; // prettier-ignore
  };

  useLayoutEffect(() => {
    const mesh = ref.current!;
    if (!mesh.instanceColor) mesh.setColorAt(0, FARB_OBJ[0]);
    const a = mesh.instanceMatrix.array as Float32Array;
    for (let i = 0; i < n; i++) a[16 * i + 15] = 1;
    const t = performance.now();
    for (let i = 0; i < n; i++) setze(i, t);
    mesh.instanceMatrix.needsUpdate = true;
    mesh.instanceColor!.needsUpdate = true;
    mesh.computeBoundingSphere();
    invalidate();
  });

  useFrame(() => {
    if (!puls || !ref.current) return;
    const t = performance.now();
    if (t > puls.ende + 50) return;
    for (const i of puls.knoten) setze(i, t);
    ref.current.instanceMatrix.needsUpdate = true;
    ref.current.instanceColor!.needsUpdate = true;
    invalidate();
  });

  return (
    <instancedMesh
      key={n}
      ref={ref}
      args={[geo, mat, n]}
      onClick={(e) => {
        e.stopPropagation();
        if (e.instanceId !== undefined) p.onWaehle(e.instanceId);
      }}
      onDoubleClick={(e) => {
        e.stopPropagation();
        if (e.instanceId !== undefined) p.onFokus(e.instanceId);
      }}
      onPointerMove={(e) => {
        e.stopPropagation();
        if (e.instanceId !== undefined) p.onHover({ i: e.instanceId, x: e.nativeEvent.clientX, y: e.nativeEvent.clientY });
      }}
      onPointerOut={() => p.onHover(null)}
    />
  );
}

function Kanten({ graph, farben, sichtbar, hervor }: Props) {
  const geo = useMemo(() => {
    const g = new THREE.BufferGeometry();
    const k = graph.kanten;
    const pos = new Float32Array(k.length * 3);
    for (let e = 0; e < k.length; e++) for (let d = 0; d < 3; d++) pos[3 * e + d] = graph.pos[3 * k[e] + d];
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    g.setAttribute("color", new THREE.BufferAttribute(new Float32Array(k.length * 3), 3));
    return g;
  }, [graph]);
  const { invalidate } = useThree();
  useLayoutEffect(() => {
    const k = graph.kanten;
    const col = geo.getAttribute("color") as THREE.BufferAttribute;
    const c = col.array as Float32Array;
    const index: number[] = [];
    const grau = new THREE.Color("#7a7a74");
    for (let e = 0; e < k.length; e += 2) {
      const a = k[e];
      const b = k[e + 1];
      if (!sichtbar[a] || !sichtbar[b]) continue;
      index.push(e, e + 1);
      const fb = farben[b];
      // Kaskade: Kanten in gelbe oder rote Knoten tragen deren Farbe
      const f = fb === 1 || fb === 3 ? FARB_OBJ[fb] : grau;
      const d = hervor && !(hervor.has(a) && hervor.has(b)) ? GEDIMMT * 0.6 : fb === 1 || fb === 3 ? 0.9 : 0.45;
      for (const v of [e, e + 1]) {
        c[3 * v] = f.r * d;
        c[3 * v + 1] = f.g * d;
        c[3 * v + 2] = f.b * d;
      }
    }
    geo.setIndex(index);
    col.needsUpdate = true;
    invalidate();
  }, [geo, graph, farben, sichtbar, hervor, invalidate]);
  return (
    <lineSegments geometry={geo} raycast={() => null}>
      <lineBasicMaterial vertexColors />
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
  return (
    <div className="relative h-full w-full bg-szene">
      <Canvas frameloop={p.fps ? "always" : "demand"} camera={{ fov: 45 }} dpr={[1, 2]} gl={{ antialias: true }}>
        <ambientLight intensity={1.6} />
        <directionalLight position={[1, -1, 2]} intensity={1.6} />
        <Steuerung graph={p.graph} flug={p.flug} fps={p.fps} passung={p.passung} />
        <Kanten {...p} />
        <Knoten {...p} radius={m.radius} />
        {p.fps && <FpsZaehler />}
      </Canvas>
      {p.fps && <div id="fps" className="absolute top-2 left-2 rounded bg-black/70 px-2 py-0.5 font-mono text-xs text-white" />}
    </div>
  );
}
