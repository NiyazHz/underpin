// 2D-Arbeitsansicht: Schichtlayout (vom Server) des Teilgraphen um die Auswahl, als SVG mit Beschriftung.
// Grundlagen unten, Folgerungen oben. Kanten in gelbe/rote Knoten sind farbig: so liest man den why-Pfad.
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

const BX = 190; // Abstand in x
const BY = 90; // Abstand der Schichten
const W = 170;
const H = 40;

function kurz(t: string, n: number) {
  return t.length > n ? t.slice(0, n - 1) + "…" : t;
}

export default function Szene2D({ graph, farben, sichtbar, auswahl, onWaehle, onFokus }: Props) {
  const [tiefe, setTiefe] = useState(3);
  const [fokus, setFokus] = useState<Fokus | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [sicht, setSicht] = useState({ x: 0, y: 0, k: 1 });
  const zug = useRef<{ x: number; y: number } | null>(null);
  const hash = auswahl !== null ? graph.knoten.hash[auswahl] : null;

  useEffect(() => {
    if (!hash) return;
    let ab = false;
    api
      .fokus(hash, tiefe)
      .then((f) => !ab && (setFokus(f), setFehler(null), setSicht({ x: 0, y: 0, k: 1 })))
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

  if (auswahl === null)
    return <Hinweis>Knoten wählen (Suche, Klick in 3D oder Liste), dann zeigt diese Ansicht seine Grundlagen und Folgerungen.</Hinweis>;
  if (fehler) return <Hinweis>Fehler: {fehler}</Hinweis>;
  if (!fokus || !lage) return <Hinweis>lädt …</Hinweis>;

  const [bx, by, bw, bh] = lage.box;
  const vb = `${bx + sicht.x} ${by + sicht.y} ${bw / sicht.k} ${bh / sicht.k}`;
  return (
    <div className="relative h-full w-full bg-szene">
      <div className="absolute top-2 left-2 z-10 flex items-center gap-2 rounded-md border bg-panel px-2 py-1 text-xs">
        Tiefe
        {[1, 2, 3, 5, 8].map((t) => (
          <button key={t} className={t === tiefe ? "font-bold underline" : "text-muted"} onClick={() => setTiefe(t)}>
            {t}
          </button>
        ))}
        <span className="text-muted">· {fokus.knoten.length} Knoten · Doppelklick: neu zentrieren</span>
      </div>
      <svg
        className="h-full w-full cursor-grab select-none"
        viewBox={vb}
        onWheel={(e) => setSicht((s) => ({ ...s, k: Math.min(8, Math.max(0.2, s.k * (e.deltaY < 0 ? 1.15 : 1 / 1.15))) }))}
        onPointerDown={(e) => (zug.current = { x: e.clientX, y: e.clientY })}
        onPointerUp={() => (zug.current = null)}
        onPointerLeave={() => (zug.current = null)}
        onPointerMove={(e) => {
          const z = zug.current;
          if (!z) return;
          const f = bw / sicht.k / e.currentTarget.clientWidth;
          setSicht((s) => ({ ...s, x: s.x - (e.clientX - z.x) * f, y: s.y - (e.clientY - z.y) * f }));
          zug.current = { x: e.clientX, y: e.clientY };
        }}
      >
        {Array.from({ length: fokus.kanten.length / 2 }, (_, e) => {
          const a = fokus.kanten[2 * e];
          const b = fokus.kanten[2 * e + 1];
          const ga = fokus.knoten[a];
          const gb = fokus.knoten[b];
          if (!sichtbar[ga] || !sichtbar[gb]) return null;
          const p = lage.pos[a];
          const q = lage.pos[b];
          const fb = farben[gb];
          const kaskade = fb === 1 || fb === 3;
          const my = (p.y + q.y) / 2;
          return (
            <path
              key={e}
              d={`M${p.x},${p.y - H / 2} C${p.x},${my} ${q.x},${my} ${q.x},${q.y + H / 2}`}
              fill="none"
              stroke={kaskade ? FARBEN[fb] : "var(--muted)"}
              strokeOpacity={kaskade ? 0.9 : 0.45}
              strokeWidth={kaskade ? 2.2 : 1.2}
            />
          );
        })}
        {fokus.knoten.map((g, k) => {
          if (!sichtbar[g]) return null;
          const p = lage.pos[k];
          const f = farben[g] === 255 ? 2 : farben[g];
          const beleg = graph.knoten.typ[g] !== "aussage";
          const aus = g === auswahl;
          return (
            <g
              key={g}
              transform={`translate(${p.x - W / 2},${p.y - H / 2})`}
              className="cursor-pointer"
              onClick={(e) => (e.stopPropagation(), onWaehle(g))}
              onDoubleClick={(e) => (e.stopPropagation(), onFokus(g))}
            >
              <title>{`#${graph.knoten.nr[g]} ${graph.knoten.text[g]}`}</title>
              <rect
                width={W}
                height={H}
                rx={beleg ? 14 : 5}
                fill="var(--panel)"
                stroke={aus ? "var(--ring)" : FARBEN[f]}
                strokeWidth={aus ? 3 : 1.5}
                strokeDasharray={beleg ? "4 3" : undefined}
              />
              <rect width={6} height={H} rx={3} fill={FARBEN[f]} />
              <text x={12} y={16} fontSize={11} fill="var(--muted)">
                #{graph.knoten.nr[g]} {graph.knoten.typ[g]}
              </text>
              <text x={12} y={31} fontSize={12} fill="var(--foreground)">
                {kurz(graph.knoten.text[g], 26)}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

function Hinweis({ children }: { children: ReactNode }) {
  return <div className="flex h-full items-center justify-center bg-szene p-8 text-center text-muted">{children}</div>;
}
