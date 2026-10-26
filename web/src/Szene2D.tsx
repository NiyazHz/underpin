// 2D-Arbeitsansicht: Schichtlayout (vom Server) des Teilgraphen um ein Zentrum, als SVG mit Beschriftung.
// Grundlagen unten, Folgerungen oben. Kanten der Kaskade sind farbig, der why-Pfad der Auswahl fließt.
// Klick wählt nur aus (Seitenleiste); neu zentriert wird per Doppelklick, Fokus-Knopf an der Karte oder von außen
// (Suche, Seitenleiste, Auswahl außerhalb des Teilgraphen). Zurück (Knopf, Rücktaste) geht im Verlauf der Zentren zurück.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ArrowLeft, Crosshair } from "lucide-react";
import { api, FARBEN, type Fokus, type Graph } from "./api";
import { Button } from "@/components/ui/button";

interface Props {
  graph: Graph;
  farben: Uint8Array;
  sichtbar: Uint8Array;
  auswahl: number | null;
  /** Flug aus App (Doppelklick, Suche, Seitenleiste): zentriert neu auf flug.i. */
  flug: { i: number; n: number } | null;
  onWaehle: (i: number) => void;
  onFokus: (i: number) => void;
}

const BX = 240; // Abstand in x
const BY = 112; // Abstand der Schichten
const W = 210;
const H = 50;
/** Ab so vielen Karten ohne Schatten (SVG-Filter kosten je Karte). */
const SCHATTEN_BIS = 250;
/** Rasterweite in Graph-Einheiten; auf dem Bildschirm zwischen RASTER_MIN und 2·RASTER_MIN Pixeln (verdoppelt/halbiert). */
const RASTER = 28;
const RASTER_MIN = 18;
const VERLAUF = 50;

function kurz(t: string, n: number) {
  return t.length > n ? t.slice(0, n - 1) + "…" : t;
}

const schlecht = (f: number) => f !== 0 && f !== 255;

export default function Szene2D({ graph, farben, sichtbar, auswahl, flug, onWaehle, onFokus }: Props) {
  const [tiefe, setTiefe] = useState(3);
  const [zentrum, setZentrum] = useState<string | null>(auswahl !== null ? graph.knoten.hash[auswahl] : null);
  const [verlauf, setVerlauf] = useState<string[]>([]);
  const [fokus, setFokus] = useState<{ hash: string; f: Fokus } | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  // Sicht: Mittelpunkt in Graph-Einheiten und Zoom relativ zur Einpassung
  const [sicht, setSicht] = useState({ cx: 0, cy: 0, k: 1 });
  const [groesse, setGroesse] = useState({ w: 1, h: 1 });
  const [hover, setHover] = useState<number | null>(null);
  const zug = useRef<{ x: number; y: number } | null>(null);
  const flaeche = useRef<HTMLDivElement>(null);
  const hoverUhr = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const navigiere = (hash: string) => {
    if (hash === zentrum) return;
    if (zentrum) setVerlauf((v) => [...v.slice(-(VERLAUF - 1)), zentrum]);
    setZentrum(hash);
  };
  const zurueck = () => {
    const h = verlauf[verlauf.length - 1];
    if (!h) return;
    setVerlauf((v) => v.slice(0, -1));
    setZentrum(h);
    const i = graph.knoten.hash.indexOf(h);
    if (i >= 0) onWaehle(i);
  };

  // Flug von außen (Doppelklick hier, Suche, Seitenleiste): neu zentrieren; der Flug vor dem Öffnen der Ansicht zählt nicht
  const flugGesehen = useRef(flug?.n ?? 0);
  useEffect(() => {
    if (!flug || flug.n === flugGesehen.current) return;
    flugGesehen.current = flug.n;
    navigiere(graph.knoten.hash[flug.i]);
  }, [flug]);

  // Erste Auswahl ohne Zentrum, oder Auswahl außerhalb des geladenen Teilgraphen (z. B. Klick in der Liste): neu zentrieren
  useEffect(() => {
    if (auswahl === null) return;
    const h = graph.knoten.hash[auswahl];
    if (!zentrum) setZentrum(h);
    else if (fokus && fokus.hash === zentrum && !fokus.f.knoten.includes(auswahl)) navigiere(h);
  }, [auswahl, fokus]);

  useEffect(() => {
    if (!zentrum) return;
    let ab = false;
    api
      .fokus(zentrum, tiefe)
      .then((f) => !ab && (setFokus({ hash: zentrum, f }), setFehler(null), setHover(null)))
      .catch((e) => !ab && setFehler(String(e.message)));
    return () => {
      ab = true;
    };
  }, [zentrum, tiefe, graph.stand.zeilen]);

  useEffect(() => {
    const t = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).tagName === "INPUT") return;
      if (e.key === "Backspace" || (e.altKey && e.key === "ArrowLeft")) (e.preventDefault(), zurueck());
    };
    window.addEventListener("keydown", t);
    return () => window.removeEventListener("keydown", t);
  });

  useLayoutEffect(() => {
    const el = flaeche.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setGroesse({ w: Math.max(el.clientWidth, 1), h: Math.max(el.clientHeight, 1) }));
    ro.observe(el);
    return () => ro.disconnect();
  }, [fokus !== null]);

  const f = fokus?.f ?? null;
  const lage = useMemo(() => {
    if (!f) return null;
    const n = f.knoten.length;
    const pos = Array.from({ length: n }, (_, k) => ({ x: f.pos[2 * k] * BX, y: -f.pos[2 * k + 1] * BY }));
    const xs = pos.map((p) => p.x);
    const ys = pos.map((p) => p.y);
    const x0 = Math.min(...xs) - W;
    const y0 = Math.min(...ys) - H * 2;
    return { pos, box: [x0, y0, Math.max(...xs) - Math.min(...xs) + 2 * W, Math.max(...ys) - Math.min(...ys) + 4 * H] };
  }, [f]);
  // Neuer Teilgraph (anderes Zentrum oder Tiefe): Sicht auf seine Mitte
  useLayoutEffect(() => {
    if (lage) setSicht({ cx: lage.box[0] + lage.box[2] / 2, cy: lage.box[1] + lage.box[3] / 2, k: 1 });
  }, [lage]);

  // why-Pfad im Teilgraphen: von der Auswahl über nicht grüne Grundlagen hinab
  const fluss = useMemo(() => {
    const aus = new Set<number>();
    if (!f || auswahl === null) return aus;
    const m = f.knoten.indexOf(auswahl);
    if (m < 0 || !schlecht(farben[auswahl])) return aus;
    const rein: number[][] = f.knoten.map(() => []);
    for (let e = 0; 2 * e < f.kanten.length; e++) rein[f.kanten[2 * e + 1]].push(e);
    const besucht = new Set([m]);
    const stapel = [m];
    while (stapel.length)
      for (const e of rein[stapel.pop()!]) {
        const a = f.kanten[2 * e];
        if (!schlecht(farben[f.knoten[a]])) continue;
        aus.add(e);
        if (!besucht.has(a)) (besucht.add(a), stapel.push(a));
      }
    return aus;
  }, [f, auswahl, farben]);

  // Hover: die Karte und ihre direkten Nachbarn werden hervorgehoben (nichts wird abgedunkelt)
  const nah = useMemo(() => {
    if (hover === null || !f) return null;
    const s = new Set([hover]);
    for (let e = 0; 2 * e < f.kanten.length; e++) {
      if (f.kanten[2 * e] === hover) s.add(f.kanten[2 * e + 1]);
      if (f.kanten[2 * e + 1] === hover) s.add(f.kanten[2 * e]);
    }
    return s;
  }, [hover, f]);
  const betrete = (k: number) => (clearTimeout(hoverUhr.current), setHover(k));
  const verlasse = (k: number) => {
    clearTimeout(hoverUhr.current);
    hoverUhr.current = setTimeout(() => setHover((h) => (h === k ? null : h)), 150);
  };
  useEffect(() => () => clearTimeout(hoverUhr.current), []);

  if (!zentrum)
    return <Hinweis>Knoten wählen (Suche, Klick in 3D oder Liste), dann zeigt diese Ansicht seine Grundlagen und Folgerungen.</Hinweis>;
  if (fehler) return <Hinweis>Fehler: {fehler}</Hinweis>;
  if (!f || !lage) return <Hinweis>lädt …</Hinweis>;

  // Sichtbereich mit dem Seitenverhältnis der Fläche: so reichen Raster und Inhalt bis an alle Ränder
  const [, , bw, bh] = lage.box;
  const ppu = Math.min(groesse.w / bw, groesse.h / bh, 1) * sicht.k; // Pixel je Graph-Einheit
  const vw = groesse.w / ppu;
  const vh = groesse.h / ppu;
  const vx = sicht.cx - vw / 2;
  const vy = sicht.cy - vh / 2;
  let rw = RASTER * ppu;
  while (rw < RASTER_MIN) rw *= 2;
  while (rw >= 2 * RASTER_MIN) rw /= 2;
  const schatten = f.knoten.length <= SCHATTEN_BIS;
  const zi = graph.knoten.hash.indexOf(zentrum);
  return (
    <div ref={flaeche} className="szene-grund relative h-full w-full overflow-hidden">
      <div
        className="raster2d"
        style={{ backgroundSize: `${rw}px ${rw}px`, backgroundPosition: `${-vx * ppu - rw / 2}px ${-vy * ppu - rw / 2}px` }}
      />
      <div className="absolute top-3 left-3 z-10 flex items-center gap-2 rounded-lg border bg-panel/90 px-1.5 py-1 text-xs shadow-sm">
        <Button variant="ghost" size="sm" className="h-7 px-2" disabled={verlauf.length === 0} onClick={zurueck} title="Zurück zum vorigen Zentrum (Rücktaste)">
          <ArrowLeft /> Zurück
        </Button>
        <span className="h-4 w-px bg-border" />
        <span className="text-muted">Tiefe</span>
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
        <span className="pr-1.5 text-muted tabular-nums">
          {zi >= 0 && `um #${graph.knoten.nr[zi]} · `}
          {f.knoten.length} Knoten · Klick wählt · Doppelklick oder <Crosshair className="inline size-3.5 align-[-3px]" /> zentriert
        </span>
      </div>
      <svg
        className="relative h-full w-full cursor-grab select-none active:cursor-grabbing"
        viewBox={`${vx} ${vy} ${vw} ${vh}`}
        onWheel={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          const px = e.clientX - r.left;
          const py = e.clientY - r.top;
          setSicht((s) => {
            const k = Math.min(8, Math.max(0.15, s.k * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
            const p1 = (ppu * k) / s.k;
            // Punkt unter dem Zeiger bleibt stehen
            const ux = vx + px / ppu;
            const uy = vy + py / ppu;
            return { k, cx: ux - px / p1 + groesse.w / p1 / 2, cy: uy - py / p1 + groesse.h / p1 / 2 };
          });
        }}
        onPointerDown={(e) => (zug.current = { x: e.clientX, y: e.clientY })}
        onPointerUp={() => (zug.current = null)}
        onPointerLeave={() => (zug.current = null)}
        onPointerMove={(e) => {
          const z = zug.current;
          if (!z) return;
          setSicht((s) => ({ ...s, cx: s.cx - (e.clientX - z.x) / ppu, cy: s.cy - (e.clientY - z.y) / ppu }));
          zug.current = { x: e.clientX, y: e.clientY };
        }}
      >
        <defs>
          <filter id="schatten" x="-10%" y="-20%" width="120%" height="160%">
            <feDropShadow dx={0} dy={2} stdDeviation={3} floodColor="var(--schatten)" floodOpacity={1} />
          </filter>
          {["var(--kante)", ...FARBEN, "var(--foreground)"].map((c, k) => (
            <marker key={k} id={`pfeil-${k}`} viewBox="0 0 10 10" refX={8.5} refY={5} markerWidth={9} markerHeight={9} markerUnits="userSpaceOnUse" orient="auto">
              <path d="M1,1.5 L9,5 L1,8.5 Q2.5,5 1,1.5 Z" fill={c} />
            </marker>
          ))}
        </defs>
        {Array.from({ length: f.kanten.length / 2 }, (_, e) => {
          const a = f.kanten[2 * e];
          const b = f.kanten[2 * e + 1];
          const ga = f.knoten[a];
          const gb = f.knoten[b];
          if (!sichtbar[ga] || !sichtbar[gb]) return null;
          const p = lage.pos[a];
          const q = lage.pos[b];
          const fb = farben[gb];
          const kaskade = (fb === 1 || fb === 3) && schlecht(farben[ga]);
          const im = fluss.has(e);
          const my = (p.y + q.y) / 2;
          const d = `M${p.x},${p.y - H / 2} C${p.x},${my} ${q.x},${my} ${q.x},${q.y + H / 2 + 2}`;
          const hv = nah !== null && hover !== null && (a === hover || b === hover);
          const farbig = kaskade || im;
          return (
            <g key={e}>
              <path
                d={d}
                fill="none"
                className="weich"
                style={{
                  stroke: hv ? "var(--foreground)" : farbig ? FARBEN[fb] : "var(--kante)",
                  strokeOpacity: hv ? 0.85 : farbig ? 0.85 : 0.5,
                  strokeWidth: hv ? 2.4 : farbig ? 2 : 1.3,
                }}
                markerEnd={`url(#pfeil-${hv ? 5 : farbig ? fb + 1 : 0})`}
              />
              {im && <path d={d} fill="none" className="fluss" stroke="var(--foreground)" strokeOpacity={0.55} strokeWidth={2} strokeLinecap="round" />}
            </g>
          );
        })}
        {f.knoten.map((g, k) => {
          if (!sichtbar[g]) return null;
          const p = lage.pos[k];
          const fa = farben[g] === 255 ? 2 : farben[g];
          const beleg = graph.knoten.typ[g] !== "aussage";
          const aus = g === auswahl;
          const istHover = hover === k;
          const nachbar = nah?.has(k) && !istHover;
          const knopf = (istHover || aus) && graph.knoten.hash[g] !== zentrum;
          return (
            <g
              key={g}
              transform={`translate(${p.x - W / 2},${p.y - H / 2})`}
              className="cursor-pointer"
              onPointerEnter={() => betrete(k)}
              onPointerLeave={() => verlasse(k)}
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
                className="weich"
                style={{
                  stroke: aus ? "var(--ring)" : istHover ? "var(--foreground)" : nachbar ? FARBEN[fa] : "var(--border)",
                  strokeWidth: aus ? 1.8 : istHover ? 1.8 : nachbar ? 1.6 : 1.2,
                }}
                filter={schatten ? "url(#schatten)" : undefined}
              />
              {beleg ? (
                <path d={`M${18},${H / 2 - 6} l6,6 l-6,6 l-6,-6 z`} fill={FARBEN[fa]} />
              ) : (
                <rect x={8} y={9} width={4} height={H - 18} rx={2} fill={FARBEN[fa]} />
              )}
              <text x={beleg ? 32 : 20} y={20} fontSize={10.5} fill="var(--muted)" letterSpacing={0.2}>
                #{graph.knoten.nr[g]} · {graph.knoten.typ[g]}
              </text>
              <text x={beleg ? 32 : 20} y={36} fontSize={12.5} fontWeight={500} fill="var(--foreground)">
                {kurz(graph.knoten.text[g], beleg ? 25 : 27)}
              </text>
              {knopf && (
                <g
                  className="fokus-knopf"
                  transform={`translate(${W - 15},15)`}
                  onClick={(e) => (e.stopPropagation(), onFokus(g))}
                  onDoubleClick={(e) => e.stopPropagation()}
                >
                  <title>Hierhin zentrieren</title>
                  <circle r={10} />
                  <circle r={3.6} fill="none" strokeWidth={1.4} />
                  <path d="M0,-7 V-4.5 M0,4.5 V7 M-7,0 H-4.5 M4.5,0 H7" strokeWidth={1.4} strokeLinecap="round" />
                </g>
              )}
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
