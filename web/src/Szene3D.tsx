// 3D-Überblick: Knoten per Instancing (Aussagen als Kugeln, Belege als Rauten, Größe nach Folgerungen),
// Kanten als gebogene Linien in einem Objekt. Positionen kommen vom Server. Die Kamera bewegt sich nach dem
// Einflug nur noch durch den Nutzer (oder per Doppelklick, Übersicht, Taste R).
import { useEffect, useLayoutEffect, useMemo, useRef, type RefObject } from "react";
import { Canvas, useFrame, useThree } from "@react-three/fiber";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { cssFarbe, FARBVARS, type Graph } from "./api";
import type { Nachbarn } from "./nachbarn";

/** Farbwechsel als Welle: Knoten i wechselt zur Zeit start[i] (performance.now) von alt[i] zur neuen Farbe. */
export interface Puls {
  knoten: number[];
  start: Map<number, number>;
  alt: Map<number, number>;
  ende: number;
}

interface Props {
  graph: Graph;
  nb: Nachbarn;
  farben: Uint8Array;
  sichtbar: Uint8Array;
  auswahl: number | null;
  /** Abgedunkelt wird alles außerhalb dieser Menge (Auswahl-Umfeld oder Suchtreffer), sonst null. */
  hervor: Set<number> | null;
  /** Knoten unter dem Zeiger: er und seine direkten Nachbarn werden hervorgehoben, nichts wird abgedunkelt. */
  hover: number | null;
  /** Kanten des why-Pfads der Auswahl (Fluss), sonst null. */
  fluss: Set<number> | null;
  /** Knoten mit Beschriftung; haupt = ausführlich (Hover, Auswahl). */
  marken: { i: number; haupt: boolean }[];
  puls: Puls | null;
  flug: { i: number; n: number } | null;
  /** Zähler: jede Erhöhung fliegt zurück zur Übersicht. */
  uebersicht: number;
  drehen: boolean;
  fps: boolean;
  /** Kamera und Knotengröße werden nur neu angepasst, wenn sich dieser Schlüssel ändert (Gruppierung). */
  passung: string;
  onWaehle: (i: number) => void;
  onFokus: (i: number) => void;
  onHover: (h: number | null) => void;
}

export const REDUZIERT = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
/** Ab dieser Kantenzahl: Kanten mit weniger Stützpunkten. */
const GROSS = 4000;
/** Blickrichtung der Übersicht: von vorn, 24° über der Ebene. */
const ERHEBUNG = (24 * Math.PI) / 180;
const FOV = 42;

function palette() {
  return { zustand: FARBVARS.map((v) => cssFarbe(v)), szene: cssFarbe("--szene"), kante: cssFarbe("--kante"), hell: cssFarbe("--foreground") };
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

/** Kameraabstand, bei dem alle Knoten aus Richtung dir ins Bild passen (Rand 8 %). */
function passenderAbstand(g: Graph, mitte: THREE.Vector3, dir: THREE.Vector3, aspekt: number, rand: number) {
  const up = new THREE.Vector3(0, 0, 1);
  const vor = dir.clone().negate();
  const rechts = new THREE.Vector3().crossVectors(vor, up).normalize();
  const oben = new THREE.Vector3().crossVectors(rechts, vor);
  const tv = Math.tan((FOV * Math.PI) / 360) * 0.92;
  const th = tv * aspekt;
  const p = g.pos;
  let d = 0;
  for (let i = 0; 3 * i < p.length; i++) {
    const qx = p[3 * i] - mitte.x;
    const qy = p[3 * i + 1] - mitte.y;
    const qz = p[3 * i + 2] - mitte.z;
    const tief = qx * dir.x + qy * dir.y + qz * dir.z;
    const r = Math.abs(qx * rechts.x + qy * rechts.y + qz * rechts.z) + rand;
    const o = Math.abs(qx * oben.x + qy * oben.y + qz * oben.z) + rand;
    d = Math.max(d, tief + r / th, tief + o / tv);
  }
  return Math.max(d, 1);
}

const glatt = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);

interface Pose {
  ziel: THREE.Vector3;
  pos: THREE.Vector3;
}

/** Kugelkoordinaten des Kamerastandorts relativ zum Ziel (z oben). */
function kugel(p: Pose) {
  const v = p.pos.clone().sub(p.ziel);
  const r = v.length();
  return { r, az: Math.atan2(v.y, v.x), el: Math.asin(THREE.MathUtils.clamp(v.z / r, -1, 1)) };
}

function Steuerung(p: { graph: Graph; flug: Props["flug"]; uebersicht: number; drehen: boolean; passung: string }) {
  const { camera, gl, invalidate, size } = useThree();
  const ref = useRef<OrbitControls | null>(null);
  const anim = useRef<{ von: Pose; nach: Pose; t0: number; dauer: number } | null>(null);
  const start = useRef<Pose | null>(null);
  const erster = useRef(true);
  const m = useMemo(() => masse(p.graph), [p.passung]); // nur bei neuer Gruppierung, nicht bei jeder Buchung

  const fliege = (nach: Pose, dauer: number) => {
    const c = ref.current;
    if (!c) return;
    if (REDUZIERT || dauer <= 0) {
      anim.current = null;
      camera.position.copy(nach.pos);
      c.target.copy(nach.ziel);
      c.update();
    } else anim.current = { von: { ziel: c.target.clone(), pos: camera.position.clone() }, nach, t0: performance.now(), dauer };
    invalidate();
  };

  useEffect(() => {
    camera.up.set(0, 0, 1); // vor dem Anlegen der Steuerung: sie dreht um diese Achse
    const c = new OrbitControls(camera, gl.domElement);
    c.enableDamping = true;
    c.dampingFactor = 0.08;
    c.zoomSpeed = 0.8;
    c.rotateSpeed = 0.7;
    c.addEventListener("change", () => invalidate());
    c.addEventListener("start", () => (anim.current = null)); // Nutzer übernimmt: Flug abbrechen
    ref.current = c;
    return () => c.dispose();
  }, [camera, gl, invalidate]);

  // Übersicht: ganzer Graph im Bild, leicht schräg von oben. Beim ersten Laden mit Einflug.
  useEffect(() => {
    const cam = camera as THREE.PerspectiveCamera;
    const dir = new THREE.Vector3(0, -Math.cos(ERHEBUNG), Math.sin(ERHEBUNG));
    const d = passenderAbstand(p.graph, m.mitte, dir, size.width / Math.max(size.height, 1), 2 * m.radius);
    cam.fov = FOV;
    cam.far = 30 * Math.max(d, m.spanne);
    cam.near = m.spanne / 2000;
    cam.updateProjectionMatrix();
    const ziel: Pose = { ziel: m.mitte.clone(), pos: m.mitte.clone().addScaledVector(dir, d) };
    start.current = ziel;
    if (erster.current) {
      erster.current = false;
      // Einflug: von weiter weg, seitlich und höher
      const az = -Math.PI / 2 + 0.9;
      const el = 0.95;
      const r = 1.9 * d;
      const v = new THREE.Vector3(Math.cos(el) * Math.cos(az), Math.cos(el) * Math.sin(az), Math.sin(el)).multiplyScalar(r);
      camera.position.copy(m.mitte).add(v);
      ref.current?.target.copy(m.mitte);
      ref.current?.update();
      fliege(ziel, 2600);
    } else fliege(ziel, 900);
  }, [m, camera, invalidate]);

  useEffect(() => {
    if (p.uebersicht > 0 && start.current) fliege(start.current, 1000);
  }, [p.uebersicht]);

  useEffect(() => {
    if (!p.flug || !ref.current || !start.current) return;
    const q = p.graph.pos;
    const ziel = new THREE.Vector3(q[3 * p.flug.i], q[3 * p.flug.i + 1], q[3 * p.flug.i + 2]);
    const c = ref.current;
    const blick = camera.position.clone().sub(c.target);
    const r = Math.min(blick.length(), 0.38 * start.current.pos.distanceTo(start.current.ziel));
    fliege({ ziel, pos: ziel.clone().addScaledVector(blick.normalize(), r) }, 1000);
  }, [p.flug]);

  useEffect(invalidate, [p.drehen, invalidate]);

  useFrame((_, delta) => {
    const c = ref.current;
    if (!c) return;
    const a = anim.current;
    if (a) {
      const t = Math.min(1, (performance.now() - a.t0) / a.dauer);
      const e = glatt(t);
      const k0 = kugel(a.von);
      const k1 = kugel(a.nach);
      let daz = k1.az - k0.az;
      daz -= 2 * Math.PI * Math.round(daz / (2 * Math.PI)); // kürzester Weg
      const ziel = a.von.ziel.clone().lerp(a.nach.ziel, e);
      const r = k0.r * Math.pow(k1.r / k0.r, e); // Abstand logarithmisch: gleichmäßiger Zoom
      const az = k0.az + daz * e;
      const el = k0.el + (k1.el - k0.el) * e;
      camera.position.set(Math.cos(el) * Math.cos(az), Math.cos(el) * Math.sin(az), Math.sin(el)).multiplyScalar(r).add(ziel);
      c.target.copy(ziel);
      if (t >= 1) anim.current = null;
      invalidate();
    } else if (p.drehen) {
      // Rotation (Taste R): eine Umdrehung in 2 min um die senkrechte Achse; aus = sofort Stillstand (ohne Dämpfung)
      const v = camera.position.clone().sub(c.target);
      v.applyAxisAngle(new THREE.Vector3(0, 0, 1), ((2 * Math.PI) / 120) * Math.min(delta, 0.1));
      camera.position.copy(c.target).add(v);
      invalidate();
    }
    c.update();
  });
  return null;
}

// Knoten als instanzierte Billboards: 4 Vertices je Knoten, Form und Schattierung im Fragment-Shader.
// Kein Schein: Zustandsfarbe mit feiner Kontur und Fresnel-Kante, nach hinten Nebel zur Hintergrundfarbe.
// stufe = (hv, dm, ring): hervorgehoben (größer, heller), abgedunkelt (nur bei Auswahl/Suche), Ring um den Knoten.
// Die Stufen gleiten in UEBERGANG ms zum Ziel. Ein Pixel in Radius-Einheiten (aa) rechnet der Vertex-Shader aus der Bildgröße
// (billiger als fwidth ohne GPU); Kantenglättung per Alpha-to-Coverage.
const VS = `
attribute vec3 versatz;
attribute vec3 farbe;
attribute float groesse;
attribute float form;
attribute vec3 stufe;
uniform vec2 nebel;
uniform float pixel;
varying vec2 vUv;
varying vec3 vFarbe;
varying float vForm;
varying vec3 vStufe;
varying float vNebel;
varying float vAa;
void main() {
  float q = stufe.z > 0.004 ? 1.7 : 1.0; // Platz für den Ring nur, wenn einer da ist
  vUv = position.xy * q;
  vFarbe = farbe;
  vForm = form;
  vStufe = stufe;
  float s = groesse * (1.0 + 0.32 * stufe.x) * (1.0 - 0.3 * stufe.y);
  vec4 mv = modelViewMatrix * vec4(versatz, 1.0);
  vNebel = smoothstep(nebel.x, nebel.y, -mv.z);
  vAa = -mv.z / max(s * projectionMatrix[1][1] * pixel, 1e-6);
  mv.xy += position.xy * s * q;
  gl_Position = projectionMatrix * mv;
}`;
const FS = `
uniform float stil;
uniform vec3 grund;
uniform vec3 hell;
varying vec2 vUv;
varying vec3 vFarbe;
varying float vForm;
varying vec3 vStufe;
varying float vNebel;
varying float vAa;
void main() {
  vec2 p = vUv;
  bool raute = vForm > 0.5;
  float d = raute ? abs(p.x) + abs(p.y) : length(p);
  float aa = min(vAa, 1.0);
  // Tiefenunschärfe (Stil flach): hinten weichere Ränder
  float w = stil > 1.5 ? 1.0 + 4.0 * vNebel * (1.0 - vStufe.x) : 1.0;
  float k = 1.0 - smoothstep(1.0 - aa * w, 1.0, d);
  float r0 = min(1.0 + max(0.16, 2.2 * aa), 1.35);
  float rw = min(max(0.12, 1.6 * aa), 0.25);
  float ring = vStufe.z * (smoothstep(r0 - aa, r0, d) - smoothstep(r0 + rw, r0 + rw + aa, d));
  float a = max(k, ring);
  if (a < 0.01) discard;
  vec3 n;
  if (raute) {
    n = normalize(vec3(sign(p.x) * 0.55, sign(p.y) * 0.55, 1.0));
    if (d < 0.42) n = vec3(0.0, 0.0, 1.0);
  } else n = vec3(p, sqrt(max(1.0 - dot(p, p), 0.0)));
  vec3 L = normalize(vec3(-0.4, 0.55, 0.75));
  float diff = max(dot(n, L), 0.0);
  float fres = 1.0 - n.z;
  fres = fres * fres * fres;
  vec3 c;
  if (stil < 0.5) {
    // matt: weiches Umlicht, kaum Glanz, feine helle Fresnel-Kante
    c = vFarbe * (0.7 + 0.38 * diff);
    c = mix(c, min(vFarbe * 1.3 + 0.06, 1.0), 0.45 * fres);
  } else if (stil < 1.5) {
    // satin: leichter, breiter Glanz und deutlichere Fresnel-Kante
    float sp = max(dot(reflect(-L, n), vec3(0.0, 0.0, 1.0)), 0.0);
    sp *= sp; sp *= sp; sp *= sp;
    c = vFarbe * (0.55 + 0.52 * diff) + 0.14 * sp;
    c = mix(c, min(vFarbe * 1.45 + 0.12, 1.0), 0.6 * fres);
  } else {
    // flach: klare Fläche mit leichtem Verlauf von oben
    c = vFarbe * (0.95 + 0.1 * p.y);
  }
  // feine dunkle Kontur (etwa 1 px)
  c = mix(c, c * 0.6, 0.8 * smoothstep(1.0 - 2.4 * aa * w, 1.0 - aa * w, d));
  c = mix(c, min(c * 1.18 + 0.06, 1.0), vStufe.x);
  c = mix(c, grund, 0.86 * vStufe.y);
  c = mix(c, grund, 0.5 * vNebel * (1.0 - vStufe.x));
  gl_FragColor = vec4(k >= ring ? c : hell, a);
}`;
/** Dauer der weichen Übergänge (Hover, Auswahl) in ms. */
const UEBERGANG = 150;
const STILE = ["matt", "satin", "flach"];
const STIL = Math.max(0, STILE.indexOf(new URLSearchParams(location.search).get("stil") ?? "satin"));

/** Instanzierte Quads mit den Attributen der Knoten-Shader. */
function quads(n: number, versatz: Float32Array, form: Float32Array) {
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute("position", new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
  g.setIndex([0, 1, 2, 0, 2, 3]);
  g.setAttribute("versatz", new THREE.InstancedBufferAttribute(versatz, 3));
  g.setAttribute("farbe", new THREE.InstancedBufferAttribute(new Float32Array(3 * n), 3));
  g.setAttribute("groesse", new THREE.InstancedBufferAttribute(new Float32Array(n), 1));
  g.setAttribute("form", new THREE.InstancedBufferAttribute(form, 1));
  g.setAttribute("stufe", new THREE.InstancedBufferAttribute(new Float32Array(3 * n), 3));
  g.instanceCount = n;
  return g;
}

/** Bewegt ist[k] linear zu soll[k] (für alle k in aktiv), Schrittweite schritt; liefert true, solange noch etwas läuft. */
function gleite(ist: Float32Array, soll: Float32Array, aktiv: Set<number>, breite: number, schritt: number) {
  for (const i of aktiv) {
    let fertig = true;
    for (let k = breite * i; k < breite * (i + 1); k++) {
      const d = soll[k] - ist[k];
      if (Math.abs(d) <= schritt) ist[k] = soll[k];
      else (ist[k] += Math.sign(d) * schritt), (fertig = false);
    }
    if (fertig) aktiv.delete(i);
  }
  return aktiv.size > 0;
}

/** Nebel: von der Mitte des Graphen bis an sein hinteres Ende (Abstände entlang der Blickrichtung). */
function nebelSetzen(u: { value: THREE.Vector2 }, camera: THREE.Camera, mitte: THREE.Vector3, spanne: number) {
  const d = camera.position.distanceTo(mitte);
  u.value.set(d - 0.1 * spanne, d + 0.7 * spanne);
}

type Masse = ReturnType<typeof masse>;
type Extra = { m: Masse; groessen: RefObject<Float32Array | null>; stufen: RefObject<Float32Array | null> };

function Knoten(p: Props & Extra) {
  const { graph, nb, farben, sichtbar, auswahl, hervor, hover, puls, m } = p;
  const n = graph.knoten.nr.length;
  const { invalidate, camera, gl } = useThree();
  const pal = useMemo(palette, []);
  const puffer = useMemo(() => new THREE.Vector2(), []);
  const geo = useMemo(() => quads(n, Float32Array.from(graph.pos), Float32Array.from(graph.knoten.typ, (t) => (t === "aussage" ? 0 : 1))), [graph, n]);
  // Bedeutung: Aussagen wachsen mit der Zahl ihrer Folgerungen (logarithmisch, höchstens 1,9-fach)
  const basis = useMemo(
    () => Float32Array.from({ length: n }, (_, i) => (graph.knoten.typ[i] === "aussage" ? Math.min(0.8 + 0.32 * Math.log2(1 + nb.raus[i].length), 1.9) : 0.62)),
    [graph, nb, n],
  );
  const mat = useMemo(
    () =>
      new THREE.ShaderMaterial({
        vertexShader: VS,
        fragmentShader: FS,
        uniforms: {
          stil: { value: STIL },
          grund: { value: new THREE.Vector3(...pal.szene) },
          hell: { value: new THREE.Vector3(...pal.hell) },
          nebel: { value: new THREE.Vector2(1e9, 2e9) },
          pixel: { value: 400 },
        },
        alphaToCoverage: true,
      }),
    [pal],
  );
  const soll = useMemo(() => new Float32Array(3 * n), [n]);
  const aktiv = useRef(new Set<number>());
  const zuletzt = useRef(0);
  const geoZuletzt = useRef<THREE.BufferGeometry | null>(null);

  // Zustandsfarbe und Grundgröße (der Puls der Zeitleiste vergrößert kurz und wechselt die Farbe verzögert)
  const setze = (i: number, jetzt: number, gr: Float32Array, c: Float32Array) => {
    let s = sichtbar[i] ? m.radius * basis[i] : 0;
    let f = farben[i];
    const st = puls?.start.get(i);
    if (st !== undefined) {
      if (jetzt < st) f = puls!.alt.get(i) ?? f;
      else s *= 1 + 1.2 * Math.exp(-(jetzt - st) / 220);
      if (f === 255) s = 0;
    }
    gr[i] = s;
    const col = pal.zustand[f === 255 ? 2 : f];
    for (let k = 0; k < 3; k++) c[3 * i + k] = col[k];
  };
  const grundwerte = (nur?: number[]) => {
    const ga = geo.getAttribute("groesse") as THREE.InstancedBufferAttribute;
    const fa = geo.getAttribute("farbe") as THREE.InstancedBufferAttribute;
    const gr = ga.array as Float32Array;
    const c = fa.array as Float32Array;
    const t = performance.now();
    if (nur) for (const i of nur) setze(i, t, gr, c);
    else for (let i = 0; i < n; i++) setze(i, t, gr, c);
    ga.needsUpdate = fa.needsUpdate = true;
    p.groessen.current = gr;
    invalidate();
  };
  useLayoutEffect(() => grundwerte(), [geo, farben, sichtbar, basis, puls, m]);

  // Ziele der Stufen: Hover hebt hervor (ohne Abdunkeln), Auswahl und Suche dunkeln den Rest ab
  useLayoutEffect(() => {
    const sa = geo.getAttribute("stufe") as THREE.InstancedBufferAttribute;
    const ist = sa.array as Float32Array;
    p.stufen.current = ist;
    const nah = new Set<number>();
    if (hover !== null) for (const e of [...nb.rein[hover], ...nb.raus[hover]]) nah.add(graph.kanten[2 * e]), nah.add(graph.kanten[2 * e + 1]);
    for (let i = 0; i < n; i++) {
      const kern = i === hover || i === auswahl;
      const dm = hervor !== null && !hervor.has(i) && !kern && !nah.has(i) ? 1 : 0;
      const hv = kern ? 1 : nah.has(i) ? 0.45 : 0;
      const ring = i === auswahl ? 1 : i === hover ? 0.85 : nah.has(i) ? 0.4 : 0;
      soll[3 * i] = hv;
      soll[3 * i + 1] = dm;
      soll[3 * i + 2] = ring;
      if (ist[3 * i] !== hv || ist[3 * i + 1] !== dm || ist[3 * i + 2] !== ring) aktiv.current.add(i);
    }
    // ohne Übergang bei reduzierter Bewegung und bei neuer Geometrie (neuer Stand: nichts soll aufblitzen)
    if (REDUZIERT || geoZuletzt.current !== geo) (ist.set(soll), aktiv.current.clear(), (sa.needsUpdate = true));
    geoZuletzt.current = geo;
    zuletzt.current = performance.now();
    invalidate();
  }, [geo, hover, auswahl, hervor, nb, n]);

  useFrame(() => {
    nebelSetzen(mat.uniforms.nebel, camera, m.mitte, m.spanne);
    mat.uniforms.pixel.value = gl.getDrawingBufferSize(puffer).y / 2;
    const jetzt = performance.now();
    if (aktiv.current.size) {
      const sa = geo.getAttribute("stufe") as THREE.InstancedBufferAttribute;
      const schritt = Math.max(jetzt - zuletzt.current, 1) / UEBERGANG;
      gleite(sa.array as Float32Array, soll, aktiv.current, 3, schritt);
      sa.needsUpdate = true;
      invalidate();
    }
    zuletzt.current = jetzt;
    if (puls && jetzt <= puls.ende + 50) grundwerte(puls.knoten);
  });

  return <mesh geometry={geo} material={mat} frustumCulled={false} raycast={() => null} />;
}

/** Klick, Doppelklick und Hover: nächster sichtbarer Knoten unter dem Zeiger (Projektion aller Knoten).
 * Gegen Flackern: Trefferfläche nach Grundgröße (nicht nach der hervorgehobenen), der aktuelle Knoten hat einen
 * größeren Fangradius (Hysterese), und Wechsel werden erst nach kurzer Ruhe gemeldet, das Verlassen noch später. */
function Zeiger(p: Props & Extra) {
  const { camera, gl } = useThree();
  const aktuell = useRef(p);
  aktuell.current = p;
  useEffect(() => {
    const el = gl.domElement;
    const v = new THREE.Vector3();
    let zuletzt: number | null = null;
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
        const rad = Math.max(((gr ? gr[i] : 1) * fy) / w, 5) * (i === zuletzt ? 1.5 : 1);
        const d2 = (sx - x) ** 2 + (sy - y) ** 2;
        if (d2 <= rad * rad && (w < bestTiefe || (i === zuletzt && best !== zuletzt))) {
          best = i;
          bestTiefe = i === zuletzt ? -Infinity : w; // der aktuelle Knoten behält Vorrang, solange er getroffen ist
        }
      }
      return best;
    };
    let unten: { x: number; y: number } | null = null;
    let warte = false;
    let kandidat: number | null = null;
    let uhr: ReturnType<typeof setTimeout> | undefined;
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
    const melde = (i: number | null) => {
      el.style.cursor = i === null ? "" : "pointer";
      if (i === kandidat) return;
      kandidat = i;
      clearTimeout(uhr);
      if (i === zuletzt) return;
      // Verlassen: 250 ms, Wechsel zu einem anderen Knoten: 90 ms, erster Treffer: 40 ms
      uhr = setTimeout(
        () => {
          zuletzt = i;
          aktuell.current.onHover(i);
          // für messung/bewegung.mjs: Zahl der gemeldeten Wechsel (Flackern)
          const w = window as unknown as { __quipuHover?: { wechsel: number; i: number | null } };
          w.__quipuHover = { wechsel: (w.__quipuHover?.wechsel ?? 0) + 1, i };
        },
        i === null ? 250 : zuletzt === null ? 40 : 90,
      );
    };
    const bewegt = (ev: PointerEvent) => {
      if (warte || ev.buttons) return;
      warte = true;
      requestAnimationFrame(() => {
        warte = false;
        melde(finde(ev.clientX, ev.clientY));
      });
    };
    const raus = () => melde(null);
    el.addEventListener("pointerdown", runter);
    el.addEventListener("pointerup", hoch);
    el.addEventListener("dblclick", doppel);
    el.addEventListener("pointermove", bewegt);
    el.addEventListener("pointerleave", raus);
    return () => {
      clearTimeout(uhr);
      el.removeEventListener("pointerdown", runter);
      el.removeEventListener("pointerup", hoch);
      el.removeEventListener("dblclick", doppel);
      el.removeEventListener("pointermove", bewegt);
      el.removeEventListener("pointerleave", raus);
    };
  }, [camera, gl]);
  return null;
}

// Kanten: kubische Kurven, die senkrecht aus der Grundlage steigen und senkrecht in die Folgerung münden.
// Richtung: zur Folgerung hin kräftiger. Fluss: Pulse in der Zustandsfarbe wandern entlang des why-Pfads nach oben.
// Hover: die Kanten zur Nachbarschaft werden ruhig und hell (hv), ohne Bewegung, damit sie sich vom Fluss unterscheiden.
const KVS = `
attribute vec4 farbe;
attribute float t;
attribute float art; // 2·fluss + hv
uniform vec2 nebel;
varying vec4 vFarbe;
varying float vT;
varying float vFluss;
varying float vHv;
varying float vNebel;
void main() {
  vFarbe = farbe;
  vT = t;
  vFluss = step(1.5, art);
  vHv = art - 2.0 * vFluss;
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vNebel = smoothstep(nebel.x, nebel.y, -mv.z);
  gl_Position = projectionMatrix * mv;
}`;
const KFS = `
uniform float zeit;
uniform float bewegt;
uniform vec3 hell;
varying vec4 vFarbe;
varying float vT;
varying float vFluss;
varying float vHv;
varying float vNebel;
void main() {
  float a = vFarbe.a * (0.35 + 0.65 * vT) * (1.0 - 0.5 * vNebel);
  vec3 c = vFarbe.rgb;
  if (vFluss > 0.5) {
    float w = fract(vT * 1.5 - zeit * 0.6);
    float puls = bewegt * smoothstep(0.0, 0.2, w) * (1.0 - smoothstep(0.2, 0.42, w));
    c = mix(c, vec3(1.0), 0.5 * puls);
    a = max(a, 0.75) + 0.25 * puls;
  }
  c = mix(c, hell, 0.8 * vHv);
  a = mix(a, 0.6 + 0.35 * vT, vHv);
  gl_FragColor = vec4(c, min(a, 1.0));
}`;

function Kanten({ graph, nb, farben, sichtbar, hervor, fluss, hover, m }: Props & Extra) {
  const ne = graph.kanten.length / 2;
  const S = Number(new URLSearchParams(location.search).get("seg")) || (ne > GROSS ? 2 : 6); // Stützpunkte je Kante
  const pal = useMemo(palette, []);
  const geo = useMemo(() => {
    const g = new THREE.BufferGeometry();
    const k = graph.kanten;
    const P = graph.pos;
    const pos = new Float32Array(ne * 2 * S * 3);
    const ts = new Float32Array(ne * 2 * S);
    const a = new THREE.Vector3();
    const b = new THREE.Vector3();
    const kurve = new THREE.CubicBezierCurve3(a, new THREE.Vector3(), new THREE.Vector3(), b);
    const q = new THREE.Vector3();
    for (let e = 0; e < ne; e++) {
      a.fromArray(P, 3 * k[2 * e]);
      b.fromArray(P, 3 * k[2 * e + 1]);
      const h = 0.42 * (b.z - a.z);
      kurve.v1.set(a.x, a.y, a.z + h);
      kurve.v2.set(b.x, b.y, b.z - h);
      for (let s = 0; s < S; s++)
        for (let j = 0; j < 2; j++) {
          const v = e * 2 * S + 2 * s + j;
          const t = (s + j) / S;
          kurve.getPoint(t, q);
          pos[3 * v] = q.x;
          pos[3 * v + 1] = q.y;
          pos[3 * v + 2] = q.z;
          ts[v] = t;
        }
    }
    g.setAttribute("position", new THREE.BufferAttribute(pos, 3));
    g.setAttribute("t", new THREE.BufferAttribute(ts, 1));
    g.setAttribute("farbe", new THREE.BufferAttribute(new Float32Array(ne * 2 * S * 4), 4));
    g.setAttribute("art", new THREE.BufferAttribute(new Float32Array(ne * 2 * S), 1));
    return g;
  }, [graph, ne, S]);
  const mat = useMemo(
    () =>
      new THREE.ShaderMaterial({
        vertexShader: KVS,
        fragmentShader: KFS,
        uniforms: {
          zeit: { value: 0 },
          bewegt: { value: REDUZIERT ? 0 : 1 },
          hell: { value: new THREE.Vector3(...pal.hell) },
          nebel: { value: new THREE.Vector2(1e9, 2e9) },
        },
        transparent: true,
        depthWrite: false,
      }),
    [pal],
  );
  const { invalidate, camera } = useThree();
  // Farbwechsel (Auswahl, Filter, Stand) gleiten von alt nach neu
  const wechsel = useRef<{ geo: THREE.BufferGeometry; alt: Float32Array; neu: Float32Array; t0: number } | null>(null);
  useLayoutEffect(() => {
    const k = graph.kanten;
    const fa = geo.getAttribute("farbe") as THREE.BufferAttribute;
    const fl = geo.getAttribute("art") as THREE.BufferAttribute;
    const ist = fa.array as Float32Array;
    const c = new Float32Array(ist.length);
    const fc = fl.array as Float32Array;
    const index: number[] = [];
    const ok = (f: number) => f !== 0 && f !== 255;
    for (let e = 0; e < ne; e++) {
      const a = k[2 * e];
      const b = k[2 * e + 1];
      if (!sichtbar[a] || !sichtbar[b]) continue;
      const fb = farben[b];
      // Kaskade: das Problem kommt von unten (Grundlage nicht grün) und die Folgerung ist gelb oder rot
      const kaskade = (fb === 1 || fb === 3) && ok(farben[a]);
      const im = fluss?.has(e) ?? false;
      const f = kaskade || im ? pal.zustand[fb] : pal.kante;
      const alpha = im ? 0.9 : hervor ? (hervor.has(a) && hervor.has(b) ? (kaskade ? 0.85 : 0.55) : 0.02) : kaskade ? 0.42 : 0.12;
      for (let v = e * 2 * S; v < (e + 1) * 2 * S; v++) {
        index.push(v);
        c[4 * v] = f[0];
        c[4 * v + 1] = f[1];
        c[4 * v + 2] = f[2];
        c[4 * v + 3] = alpha;
        fc[v] = 2 * +im + hvIst[e];
      }
    }
    geo.setIndex(index);
    if (REDUZIERT || wechsel.current?.geo !== geo) ist.set(c), (wechsel.current = { geo, alt: c, neu: c, t0: 0 });
    else wechsel.current = { geo, alt: Float32Array.from(ist), neu: c, t0: performance.now() };
    fa.needsUpdate = fl.needsUpdate = true;
    invalidate();
  }, [geo, graph, farben, sichtbar, hervor, fluss, invalidate, ne, S, pal]);

  // Hover: Kanten des Knotens unter dem Zeiger gleiten auf hv = 1, die vorigen zurück auf 0
  const hvSoll = useMemo(() => new Float32Array(ne), [ne]);
  const hvIst = useMemo(() => new Float32Array(ne), [ne]);
  const hvAn = useRef<number[]>([]);
  const hvAktiv = useRef(new Set<number>());
  const zuletzt = useRef(0);
  const schreibeHv = (liste: Iterable<number>) => {
    const ha = geo.getAttribute("art") as THREE.BufferAttribute;
    const h = ha.array as Float32Array;
    for (const e of liste) for (let v = e * 2 * S; v < (e + 1) * 2 * S; v++) h[v] = (h[v] >= 1.5 ? 2 : 0) + hvIst[e];
    ha.needsUpdate = true;
  };
  useLayoutEffect(() => {
    for (const e of hvAn.current) if (e < ne) (hvSoll[e] = 0), hvAktiv.current.add(e);
    hvAn.current = hover !== null ? [...nb.rein[hover], ...nb.raus[hover]] : [];
    for (const e of hvAn.current) (hvSoll[e] = 1), hvAktiv.current.add(e);
    if (REDUZIERT) {
      for (const e of hvAktiv.current) hvIst[e] = hvSoll[e];
      schreibeHv(hvAktiv.current);
      hvAktiv.current.clear();
    }
    zuletzt.current = performance.now();
    invalidate();
  }, [hover, nb, ne]);
  // neue Geometrie (neuer Stand): aktuelle Hover-Werte übernehmen
  useLayoutEffect(() => schreibeHv(hvAn.current), [geo]);

  const laeuft = !REDUZIERT && fluss !== null && fluss.size > 0;
  useFrame(({ clock }) => {
    nebelSetzen(mat.uniforms.nebel, camera, m.mitte, m.spanne);
    const jetzt = performance.now();
    const w = wechsel.current;
    if (w && w.alt !== w.neu) {
      const fa = geo.getAttribute("farbe") as THREE.BufferAttribute;
      const ist = fa.array as Float32Array;
      const e = Math.min(1, (jetzt - w.t0) / UEBERGANG);
      for (let k = 0; k < ist.length; k++) ist[k] = w.alt[k] + (w.neu[k] - w.alt[k]) * e;
      if (e >= 1) w.alt = w.neu;
      fa.needsUpdate = true;
      invalidate();
    }
    if (hvAktiv.current.size) {
      const schritt = Math.max(jetzt - zuletzt.current, 1) / UEBERGANG;
      const liste = [...hvAktiv.current];
      gleite(hvIst, hvSoll, hvAktiv.current, 1, schritt);
      schreibeHv(liste);
      invalidate();
    }
    zuletzt.current = jetzt;
    if (laeuft) {
      mat.uniforms.zeit.value = clock.elapsedTime;
      invalidate();
    }
  });
  return <lineSegments geometry={geo} material={mat} raycast={() => null} renderOrder={1} frustumCulled={false} />;
}

/** Beschriftungen: projiziert die Knoten je Bild, verdeckte (überlappende) Marken werden ausgeblendet (weich, per CSS). */
function Marken({ graph, marken, groessen, stufen, ziel }: Props & Extra & { ziel: RefObject<HTMLDivElement | null> }) {
  const { camera, size } = useThree();
  const v = useMemo(() => new THREE.Vector3(), []);
  useFrame(() => {
    const box = ziel.current;
    if (!box) return;
    const els = box.children as HTMLCollectionOf<HTMLElement>;
    const fy = (camera as THREE.PerspectiveCamera).projectionMatrix.elements[5] * (size.height / 2);
    const st = stufen.current;
    const belegt: [number, number, number, number][] = [];
    for (let k = 0; k < els.length && k < marken.length; k++) {
      const i = marken[k].i;
      const el = els[k];
      v.fromArray(graph.pos, 3 * i);
      const w = v.clone().applyMatrix4(camera.matrixWorldInverse).z;
      v.project(camera);
      if (w >= 0 || Math.abs(v.x) > 1.1 || Math.abs(v.y) > 1.1) {
        el.style.opacity = "0";
        continue;
      }
      const faktor = st ? (1 + 0.32 * st[3 * i]) * (1 - 0.3 * st[3 * i + 1]) : 1;
      const r = ((groessen.current?.[i] ?? 0) * faktor * fy) / -w;
      const x = ((v.x + 1) / 2) * size.width;
      const y = ((1 - v.y) / 2) * size.height - r - 8;
      const bw = el.offsetWidth;
      const bh = el.offsetHeight;
      const rect: [number, number, number, number] = [x - bw / 2, y - bh, x + bw / 2, y];
      const frei = marken[k].haupt || !belegt.some((o) => rect[0] < o[2] && rect[2] > o[0] && rect[1] < o[3] && rect[3] > o[1]);
      el.style.opacity = frei ? "1" : "0";
      if (frei) belegt.push(rect);
      el.style.transform = `translate(${Math.round(rect[0])}px, ${Math.round(rect[1])}px)`;
    }
  });
  return null;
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

function kurz(t: string, n: number) {
  return t.length > n ? t.slice(0, n - 1) + "…" : t;
}

export default function Szene3D(p: Props) {
  const m = useMemo(() => masse(p.graph), [p.passung]);
  const groessen = useRef<Float32Array | null>(null);
  const stufen = useRef<Float32Array | null>(null);
  const x = { m, groessen, stufen };
  const markenBox = useRef<HTMLDivElement | null>(null);
  const k = p.graph.knoten;
  return (
    <div className="szene-grund relative h-full w-full overflow-hidden">
      <Canvas frameloop={p.fps ? "always" : "demand"} camera={{ fov: FOV }} dpr={[1, 2]} gl={{ antialias: !location.search.includes("aa0"), alpha: true }}>
        <Steuerung graph={p.graph} flug={p.flug} uebersicht={p.uebersicht} drehen={p.drehen} passung={p.passung} />
        {!location.search.includes("k0") && <Kanten {...p} {...x} />}
        {!location.search.includes("n0") && <Knoten {...p} {...x} />}
        <Zeiger {...p} {...x} />
        <Marken {...p} {...x} ziel={markenBox} />
        {p.fps && <FpsZaehler />}
      </Canvas>
      <div ref={markenBox} className="pointer-events-none absolute inset-0">
        {p.marken.map(({ i, haupt }) => (
          <div key={i} className={haupt ? "marke marke-haupt" : "marke"} style={{ opacity: 0 }}>
            <span className="text-muted">#{k.nr[i]}</span> {kurz(k.text[i], haupt ? 140 : 48)}
          </div>
        ))}
      </div>
      {p.fps && <div id="fps" className="absolute top-2 left-2 rounded bg-black/70 px-2 py-0.5 font-mono text-xs text-white" />}
    </div>
  );
}
