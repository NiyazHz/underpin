// 2D-Arbeitsansicht: Schichtlayout (vom Server) des Teilgraphen um die Auswahl, als SVG mit Beschriftung.
// Grundlagen unten, Folgerungen oben. Kanten der Kaskade sind farbig, der why-Pfad der Auswahl fließt.
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { api, FARBEN, type Fokus, type Graph } from "./api";

interface Props {
  graph: Graph;
  farben: Uint8Array;
  sichtbar: Uint8Array;
  auswahl: number | null;
  onWaehle: (i: number) => void;
  onFokus: (i: number) => void;
}

const BX = 240; // Abstand in x
const BY = 112; // Abstand der Schichten
const W = 210;
const H = 50;
/** Ab so vielen Karten ohne Schatten (SVG-Filter kosten je Karte). */
const SCHATTEN_BIS = 250;

function kurz(t: string, n: number) {
  return t.length > n ? t.slice(0, n - 1) + "…" : t;
}

const schlecht = (f: number) => f !== 0 && f !== 255;

export default function Szene2D({ graph, farben, sichtbar, auswahl, onWaehle, onFokus }: Props) {
  const [tiefe, setTiefe] = useState(3);
  const [fokus, setFokus] = useState<Fokus | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [sicht, setSicht] = useState({ x: 0, y: 0, k: 1 });
  const [hover, setHover] = useState<number | null>(null);
  const zug = useRef<{ x: number; y: number } | null>(null);
  const hash = auswahl !== null ? graph.knoten.hash[auswahl] : null;

  useEffect(() => {
    if (!hash) return;
    let ab = false;
    api
      .fokus(hash, tiefe)
      .then((f) => !ab && (setFokus(f), setFehler(null), setSicht({ x: 0, y: 0, k: 1 }), setHover(null)))
      .catch((e) => !ab && setFehler(String(e.message)));
    return () => {
      ab = true;
    };
  }, [hash, tiefe, graph.stand.zeilen]);

  const lage = useMemo(() => {
    if (!fokus) return null;
    const n = fokus.knoten.length;
    const pos = Array.from({ length: n }, (_, k) => ({ x: fokus.pos[2 * k] * BX, y: -fokus.pos[2 * k + 1] * BY }));
    const xs = pos.map((p) => p.x);
    const ys = pos.map((p) => p.y);
    return {
      pos,
      box: [Math.min(...xs) - W, Math.min(...ys) - H * 2, Math.max(...xs) - Math.min(...xs) + 2 * W, Math.max(...ys) - Math.min(...ys) + 4 * H],
    };
  }, [fokus]);

  // why-Pfad im Teilgraphen: von der Auswahl über nicht grüne Grundlagen hinab
  const fluss = useMemo(() => {
    const aus = new Set<number>();
    if (!fokus || auswahl === null) return aus;
    const m = fokus.knoten.indexOf(auswahl);
    if (m < 0 || !schlecht(farben[auswahl])) return aus;
    const rein: number[][] = fokus.knoten.map(() => []);
    for (let e = 0; 2 * e < fokus.kanten.length; e++) rein[fokus.kanten[2 * e + 1]].push(e);
    const besucht = new Set([m]);
    const stapel = [m];
    while (stapel.length)
      for (const e of rein[stapel.pop()!]) {
        const a = fokus.kanten[2 * e];
        if (!schlecht(farben[fokus.knoten[a]])) continue;
        aus.add(e);
        if (!besucht.has(a)) (besucht.add(a), stapel.push(a));
      }
    return aus;
  }, [fokus, auswahl, farben]);

  // Hover: direkte Nachbarn hervorheben
  const nah = useMemo(() => {
    if (hover === null || !fokus) return null;
    const s = new Set([hover]);
    for (let e = 0; 2 * e < fokus.kanten.length; e++) {
      if (fokus.kanten[2 * e] === hover) s.add(fokus.kanten[2 * e + 1]);
      if (fokus.kanten[2 * e + 1] === hover) s.add(fokus.kanten[2 * e]);
    }
    return s;
  }, [hover, fokus]);

  if (auswahl === null)
    return <Hinweis>Knoten wählen (Suche, Klick in 3D oder Liste), dann zeigt diese Ansicht seine Grundlagen und Folgerungen.</Hinweis>;
  if (fehler) return <Hinweis>Fehler: {fehler}</Hinweis>;
  if (!fokus || !lage) return <Hinweis>lädt …</Hinweis>;

  const [bx, by, bw, bh] = lage.box;
  const vx = bx + sicht.x;
  const vy = by + sicht.y;
  const vw = bw / sicht.k;
  const vh = bh / sicht.k;
  const schatten = fokus.knoten.length <= SCHATTEN_BIS;
  return (
    <div className="szene-grund relative h-full w-full">
      <div className="absolute top-3 left-3 z-10 flex items-center gap-2 rounded-lg border bg-panel/90 px-2 py-1 text-xs shadow-sm backdrop-blur">
        <span className="pl-1 text-muted">Tiefe</span>
        <div className="flex rounded-md bg-background p-0.5">
          {[1, 2, 3, 5, 8].map((t) => (
            <button
              key={t}
              className={t === tiefe ? "rounded bg-foreground px-2 py-0.5 font-medium text-background" : "rounded px-2 py-0.5 text-muted hover:text-foreground"}
              onClick={() => setTiefe(t)}
            >
              {t}
            </button>
          ))}
        </div>
        <span className="pr-1 text-muted tabular-nums">{fokus.knoten.length} Knoten · Doppelklick zentriert neu</span>
      </div>
      <svg
        className="h-full w-full cursor-grab select-none active:cursor-grabbing"
        viewBox={`${vx} ${vy} ${vw} ${vh}`}
        onWheel={(e) => setSicht((s) => ({ ...s, k: Math.min(8, Math.max(0.2, s.k * (e.deltaY < 0 ? 1.15 : 1 / 1.15))) }))}
        onPointerDown={(e) => (zug.current = { x: e.clientX, y: e.clientY })}
        onPointerUp={() => (zug.current = null)}
        onPointerLeave={() => (zug.current = null)}
        onPointerMove={(e) => {
          const z = zug.current;
          if (!z) return;
          const f = vw / e.currentTarget.clientWidth;
          setSicht((s) => ({ ...s, x: s.x - (e.clientX - z.x) * f, y: s.y - (e.clientY - z.y) * f }));
          zug.current = { x: e.clientX, y: e.clientY };
        }}
      >
        <defs>
          <pattern id="raster" width={28} height={28} patternUnits="userSpaceOnUse">
            <circle cx={14} cy={14} r={1.1} fill="var(--raster)" />
          </pattern>
          <filter id="schatten" x="-10%" y="-20%" width="120%" height="160%">
            <feDropShadow dx={0} dy={2} stdDeviation={3} floodColor="var(--schatten)" floodOpacity={1} />
          </filter>
          {["var(--kante)", ...FARBEN].map((c, k) => (
            <marker key={k} id={`pfeil-${k}`} viewBox="0 0 10 10" refX={8.5} refY={5} markerWidth={9} markerHeight={9} markerUnits="userSpaceOnUse" orient="auto">
              <path d="M1,1.5 L9,5 L1,8.5 Q2.5,5 1,1.5 Z" fill={c} />
            </marker>
          ))}
        </defs>
        <rect x={vx} y={vy} width={vw} height={vh} fill="url(#raster)" />
        {Array.from({ length: fokus.kanten.length / 2 }, (_, e) => {
          const a = fokus.kanten[2 * e];
          const b = fokus.kanten[2 * e + 1];
          const ga = fokus.knoten[a];
          const gb = fokus.knoten[b];
          if (!sichtbar[ga] || !sichtbar[gb]) return null;
          const p = lage.pos[a];
          const q = lage.pos[b];
          const fb = farben[gb];
          const kaskade = (fb === 1 || fb === 3) && schlecht(farben[ga]);
          const im = fluss.has(e);
          const my = (p.y + q.y) / 2;
          const d = `M${p.x},${p.y - H / 2} C${p.x},${my} ${q.x},${my} ${q.x},${q.y + H / 2 + 2}`;
          const blass = nah !== null && !(nah.has(a) && nah.has(b));
          const farbig = kaskade || im;
          return (
            <g key={e} opacity={blass ? 0.15 : 1}>
              <path
                d={d}
                fill="none"
                stroke={farbig ? FARBEN[fb] : "var(--kante)"}
                strokeOpacity={farbig ? 0.85 : 0.5}
                strokeWidth={farbig ? 2 : 1.3}
                markerEnd={`url(#pfeil-${farbig ? fb + 1 : 0})`}
              />
              {im && <path d={d} fill="none" className="fluss" stroke="var(--foreground)" strokeOpacity={0.55} strokeWidth={2} strokeLinecap="round" />}
            </g>
          );
        })}
        {fokus.knoten.map((g, k) => {
          if (!sichtbar[g]) return null;
          const p = lage.pos[k];
          const f = farben[g] === 255 ? 2 : farben[g];
          const beleg = graph.knoten.typ[g] !== "aussage";
          const aus = g === auswahl;
          const blass = nah !== null && !nah.has(k);
          return (
            <g
              key={g}
              transform={`translate(${p.x - W / 2},${p.y - H / 2})`}
              className="cursor-pointer"
              opacity={blass ? 0.35 : 1}
              onPointerEnter={() => setHover(k)}
              onPointerLeave={() => setHover((h) => (h === k ? null : h))}
              onClick={(e) => (e.stopPropagation(), onWaehle(g))}
              onDoubleClick={(e) => (e.stopPropagation(), onFokus(g))}
            >
              <title>{`#${graph.knoten.nr[g]} ${graph.knoten.typ[g]}: ${graph.knoten.text[g]}`}</title>
              {aus && <rect x={-4} y={-4} width={W + 8} height={H + 8} rx={beleg ? H / 2 + 4 : 14} fill="none" stroke="var(--ring)" strokeOpacity={0.35} strokeWidth={4} />}
              <rect
                width={W}
                height={H}
                rx={beleg ? H / 2 : 10}
                fill="var(--karte)"
                stroke={aus ? "var(--ring)" : hover === k ? FARBEN[f] : "var(--border)"}
                strokeWidth={aus ? 1.8 : 1.2}
                filter={schatten ? "url(#schatten)" : undefined}
              />
              {beleg ? (
                <path d={`M${18},${H / 2 - 6} l6,6 l-6,6 l-6,-6 z`} fill={FARBEN[f]} />
              ) : (
                <rect x={8} y={9} width={4} height={H - 18} rx={2} fill={FARBEN[f]} />
              )}
              <text x={beleg ? 32 : 20} y={20} fontSize={10.5} fill="var(--muted)" letterSpacing={0.2}>
                #{graph.knoten.nr[g]} · {graph.knoten.typ[g]}
              </text>
              <text x={beleg ? 32 : 20} y={36} fontSize={12.5} fontWeight={500} fill="var(--foreground)">
                {kurz(graph.knoten.text[g], beleg ? 25 : 27)}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

function Hinweis({ children }: { children: ReactNode }) {
  return <div className="szene-grund flex h-full items-center justify-center p-8 text-center text-muted">{children}</div>;
}
