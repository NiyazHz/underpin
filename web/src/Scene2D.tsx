// 2D working view: layered layout (from the server) of the subgraph around a center, as SVG with labels.
// Premises at the bottom, conclusions at the top. Cascade edges are colored, the why path of the selection flows.
// A click only selects (sidebar); re-centering happens by double click, the focus button on the card, or from outside
// (search, sidebar, selection outside the subgraph). Back (button, Backspace) goes back through the history of centers.
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { ArrowLeft, Crosshair } from "lucide-react";
import { api, COLORS, type Focus, type Graph } from "./api";
import { Button } from "@/components/ui/button";

interface Props {
  graph: Graph;
  colors: Uint8Array;
  visible: Uint8Array;
  selected: number | null;
  /** Flight from App (double click, search, sidebar): re-centers on flight.i. */
  flight: { i: number; n: number } | null;
  onSelect: (i: number) => void;
  onFocus: (i: number) => void;
}

const BX = 240; // spacing in x
const BY = 112; // spacing of the layers
const W = 210;
const H = 50;
/** From this many cards on, no shadows (SVG filters cost per card). */
const SHADOW_UP_TO = 250;
/** Grid spacing in graph units; on screen between GRID_MIN and 2·GRID_MIN pixels (doubled/halved). */
const GRID = 28;
const GRID_MIN = 18;
const HISTORY = 50;

function short(t: string, n: number) {
  return t.length > n ? t.slice(0, n - 1) + "…" : t;
}

const bad = (f: number) => f !== 0 && f !== 255;

export default function Scene2D({ graph, colors, visible, selected, flight, onSelect, onFocus }: Props) {
  const [depth, setDepth] = useState(3);
  const [center, setCenter] = useState<string | null>(selected !== null ? graph.nodes.hash[selected] : null);
  const [history, setHistory] = useState<string[]>([]);
  const [focus, setFocus] = useState<{ hash: string; f: Focus } | null>(null);
  const [error, setError] = useState<string | null>(null);
  // View: center in graph units and zoom relative to the fit
  const [view, setView] = useState({ cx: 0, cy: 0, k: 1 });
  const [size, setSize] = useState({ w: 1, h: 1 });
  const [hover, setHover] = useState<number | null>(null);
  const drag = useRef<{ x: number; y: number } | null>(null);
  const area = useRef<HTMLDivElement>(null);
  const hoverTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const navigate = (hash: string) => {
    if (hash === center) return;
    if (center) setHistory((v) => [...v.slice(-(HISTORY - 1)), center]);
    setCenter(hash);
  };
  const back = () => {
    const h = history[history.length - 1];
    if (!h) return;
    setHistory((v) => v.slice(0, -1));
    setCenter(h);
    const i = graph.nodes.hash.indexOf(h);
    if (i >= 0) onSelect(i);
  };

  // Flight from outside (double click here, search, sidebar): re-center; a flight before the view was opened does not count
  const flightSeen = useRef(flight?.n ?? 0);
  useEffect(() => {
    if (!flight || flight.n === flightSeen.current) return;
    flightSeen.current = flight.n;
    navigate(graph.nodes.hash[flight.i]);
  }, [flight]);

  // First selection without a center, or a selection outside the loaded subgraph (e.g. click in a list): re-center
  useEffect(() => {
    if (selected === null) return;
    const h = graph.nodes.hash[selected];
    if (!center) setCenter(h);
    else if (focus && focus.hash === center && !focus.f.nodes.includes(selected)) navigate(h);
  }, [selected, focus]);

  useEffect(() => {
    if (!center) return;
    let cancelled = false;
    api
      .focus(center, depth)
      .then((f) => !cancelled && (setFocus({ hash: center, f }), setError(null), setHover(null)))
      .catch((e) => !cancelled && setError(String(e.message)));
    return () => {
      cancelled = true;
    };
  }, [center, depth, graph.snapshot.lines]);

  useEffect(() => {
    const t = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).tagName === "INPUT") return;
      if (e.key === "Backspace" || (e.altKey && e.key === "ArrowLeft")) (e.preventDefault(), back());
    };
    window.addEventListener("keydown", t);
    return () => window.removeEventListener("keydown", t);
  });

  useLayoutEffect(() => {
    const el = area.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: Math.max(el.clientWidth, 1), h: Math.max(el.clientHeight, 1) }));
    ro.observe(el);
    return () => ro.disconnect();
  }, [focus !== null]);

  const f = focus?.f ?? null;
  const layout = useMemo(() => {
    if (!f) return null;
    const n = f.nodes.length;
    const pos = Array.from({ length: n }, (_, k) => ({ x: f.pos[2 * k] * BX, y: -f.pos[2 * k + 1] * BY }));
    const xs = pos.map((p) => p.x);
    const ys = pos.map((p) => p.y);
    const x0 = Math.min(...xs) - W;
    const y0 = Math.min(...ys) - H * 2;
    return { pos, box: [x0, y0, Math.max(...xs) - Math.min(...xs) + 2 * W, Math.max(...ys) - Math.min(...ys) + 4 * H] };
  }, [f]);
  // New subgraph (different center or depth): view on its middle
  useLayoutEffect(() => {
    if (layout) setView({ cx: layout.box[0] + layout.box[2] / 2, cy: layout.box[1] + layout.box[3] / 2, k: 1 });
  }, [layout]);

  // why path in the subgraph: from the selection down through premises that are not green
  const flow = useMemo(() => {
    const out = new Set<number>();
    if (!f || selected === null) return out;
    const m = f.nodes.indexOf(selected);
    if (m < 0 || !bad(colors[selected])) return out;
    const incoming: number[][] = f.nodes.map(() => []);
    for (let e = 0; 2 * e < f.edges.length; e++) incoming[f.edges[2 * e + 1]].push(e);
    const visited = new Set([m]);
    const stack = [m];
    while (stack.length)
      for (const e of incoming[stack.pop()!]) {
        const a = f.edges[2 * e];
        if (!bad(colors[f.nodes[a]])) continue;
        out.add(e);
        if (!visited.has(a)) (visited.add(a), stack.push(a));
      }
    return out;
  }, [f, selected, colors]);

  // Hover: the card and its direct neighbors are highlighted (nothing is dimmed)
  const near = useMemo(() => {
    if (hover === null || !f) return null;
    const s = new Set([hover]);
    for (let e = 0; 2 * e < f.edges.length; e++) {
      if (f.edges[2 * e] === hover) s.add(f.edges[2 * e + 1]);
      if (f.edges[2 * e + 1] === hover) s.add(f.edges[2 * e]);
    }
    return s;
  }, [hover, f]);
  const enter = (k: number) => (clearTimeout(hoverTimer.current), setHover(k));
  const leave = (k: number) => {
    clearTimeout(hoverTimer.current);
    hoverTimer.current = setTimeout(() => setHover((h) => (h === k ? null : h)), 150);
  };
  useEffect(() => () => clearTimeout(hoverTimer.current), []);

  if (!center) return <Note>Select a node (search, click in 3D or in a list); this view then shows its premises and conclusions.</Note>;
  if (error) return <Note>Error: {error}</Note>;
  if (!f || !layout) return <Note>loading …</Note>;

  // View box with the aspect ratio of the area: grid and content reach all edges
  const [, , bw, bh] = layout.box;
  const ppu = Math.min(size.w / bw, size.h / bh, 1) * view.k; // pixels per graph unit
  const vw = size.w / ppu;
  const vh = size.h / ppu;
  const vx = view.cx - vw / 2;
  const vy = view.cy - vh / 2;
  let rw = GRID * ppu;
  while (rw < GRID_MIN) rw *= 2;
  while (rw >= 2 * GRID_MIN) rw /= 2;
  const shadows = f.nodes.length <= SHADOW_UP_TO;
  const ci = graph.nodes.hash.indexOf(center);
  return (
    <div ref={area} className="scene-bg relative h-full w-full overflow-hidden">
      <div className="grid2d" style={{ backgroundSize: `${rw}px ${rw}px`, backgroundPosition: `${-vx * ppu - rw / 2}px ${-vy * ppu - rw / 2}px` }} />
      <div className="absolute top-3 left-3 z-10 flex items-center gap-2 rounded-lg border bg-panel/90 px-1.5 py-1 text-xs shadow-sm">
        <Button variant="ghost" size="sm" className="h-7 px-2" disabled={history.length === 0} onClick={back} title="Back to the previous center (Backspace)">
          <ArrowLeft /> Back
        </Button>
        <span className="h-4 w-px bg-border" />
        <span className="text-muted">Depth</span>
        <div className="flex rounded-md bg-background p-0.5">
          {[1, 2, 3, 5, 8].map((t) => (
            <button
              key={t}
              className={t === depth ? "rounded bg-foreground px-2 py-0.5 font-medium text-background" : "rounded px-2 py-0.5 text-muted hover:text-foreground"}
              onClick={() => setDepth(t)}
            >
              {t}
            </button>
          ))}
        </div>
        <span className="pr-1.5 text-muted tabular-nums">
          {ci >= 0 && `around #${graph.nodes.nr[ci]} · `}
          {f.nodes.length} nodes · click selects · double click or <Crosshair className="inline size-3.5 align-[-3px]" /> centers
        </span>
      </div>
      <svg
        className="relative h-full w-full cursor-grab select-none active:cursor-grabbing"
        viewBox={`${vx} ${vy} ${vw} ${vh}`}
        onWheel={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          const px = e.clientX - r.left;
          const py = e.clientY - r.top;
          setView((s) => {
            const k = Math.min(8, Math.max(0.15, s.k * (e.deltaY < 0 ? 1.15 : 1 / 1.15)));
            const p1 = (ppu * k) / s.k;
            // The point under the pointer stays put
            const ux = vx + px / ppu;
            const uy = vy + py / ppu;
            return { k, cx: ux - px / p1 + size.w / p1 / 2, cy: uy - py / p1 + size.h / p1 / 2 };
          });
        }}
        onPointerDown={(e) => (drag.current = { x: e.clientX, y: e.clientY })}
        onPointerUp={() => (drag.current = null)}
        onPointerLeave={() => (drag.current = null)}
        onPointerMove={(e) => {
          const z = drag.current;
          if (!z) return;
          setView((s) => ({ ...s, cx: s.cx - (e.clientX - z.x) / ppu, cy: s.cy - (e.clientY - z.y) / ppu }));
          drag.current = { x: e.clientX, y: e.clientY };
        }}
      >
        <defs>
          <filter id="shadow" x="-10%" y="-20%" width="120%" height="160%">
            <feDropShadow dx={0} dy={2} stdDeviation={3} floodColor="var(--shadow)" floodOpacity={1} />
          </filter>
          {["var(--edge)", ...COLORS, "var(--foreground)"].map((c, k) => (
            <marker key={k} id={`arrow-${k}`} viewBox="0 0 10 10" refX={8.5} refY={5} markerWidth={9} markerHeight={9} markerUnits="userSpaceOnUse" orient="auto">
              <path d="M1,1.5 L9,5 L1,8.5 Q2.5,5 1,1.5 Z" fill={c} />
            </marker>
          ))}
        </defs>
        {Array.from({ length: f.edges.length / 2 }, (_, e) => {
          const a = f.edges[2 * e];
          const b = f.edges[2 * e + 1];
          const ga = f.nodes[a];
          const gb = f.nodes[b];
          if (!visible[ga] || !visible[gb]) return null;
          const p = layout.pos[a];
          const q = layout.pos[b];
          const fb = colors[gb];
          const cascade = (fb === 1 || fb === 3) && bad(colors[ga]);
          const inFlow = flow.has(e);
          const my = (p.y + q.y) / 2;
          const d = `M${p.x},${p.y - H / 2} C${p.x},${my} ${q.x},${my} ${q.x},${q.y + H / 2 + 2}`;
          const hv = near !== null && hover !== null && (a === hover || b === hover);
          const colored = cascade || inFlow;
          return (
            <g key={e}>
              <path
                d={d}
                fill="none"
                className="soft"
                style={{
                  stroke: hv ? "var(--foreground)" : colored ? COLORS[fb] : "var(--edge)",
                  strokeOpacity: hv ? 0.85 : colored ? 0.85 : 0.5,
                  strokeWidth: hv ? 2.4 : colored ? 2 : 1.3,
                }}
                markerEnd={`url(#arrow-${hv ? 5 : colored ? fb + 1 : 0})`}
              />
              {inFlow && <path d={d} fill="none" className="flow" stroke="var(--foreground)" strokeOpacity={0.55} strokeWidth={2} strokeLinecap="round" />}
            </g>
          );
        })}
        {f.nodes.map((g, k) => {
          if (!visible[g]) return null;
          const p = layout.pos[k];
          const fa = colors[g] === 255 ? 2 : colors[g];
          const evidence = graph.nodes.type[g] !== "claim";
          const sel = g === selected;
          const isHover = hover === k;
          const neighbor = near?.has(k) && !isHover;
          const button = (isHover || sel) && graph.nodes.hash[g] !== center;
          return (
            <g
              key={g}
              transform={`translate(${p.x - W / 2},${p.y - H / 2})`}
              className="cursor-pointer"
              onPointerEnter={() => enter(k)}
              onPointerLeave={() => leave(k)}
              onClick={(e) => (e.stopPropagation(), onSelect(g))}
              onDoubleClick={(e) => (e.stopPropagation(), onFocus(g))}
            >
              <title>{`#${graph.nodes.nr[g]} ${graph.nodes.type[g]}: ${graph.nodes.text[g]}`}</title>
              {sel && <rect x={-4} y={-4} width={W + 8} height={H + 8} rx={evidence ? H / 2 + 4 : 14} fill="none" stroke="var(--ring)" strokeOpacity={0.35} strokeWidth={4} />}
              <rect
                width={W}
                height={H}
                rx={evidence ? H / 2 : 10}
                fill="var(--card)"
                className="soft"
                style={{
                  stroke: sel ? "var(--ring)" : isHover ? "var(--foreground)" : neighbor ? COLORS[fa] : "var(--border)",
                  strokeWidth: sel ? 1.8 : isHover ? 1.8 : neighbor ? 1.6 : 1.2,
                }}
                filter={shadows ? "url(#shadow)" : undefined}
              />
              {evidence ? (
                <path d={`M${18},${H / 2 - 6} l6,6 l-6,6 l-6,-6 z`} fill={COLORS[fa]} />
              ) : (
                <rect x={8} y={9} width={4} height={H - 18} rx={2} fill={COLORS[fa]} />
              )}
              <text x={evidence ? 32 : 20} y={20} fontSize={10.5} fill="var(--muted)" letterSpacing={0.2}>
                #{graph.nodes.nr[g]} · {graph.nodes.type[g]}
              </text>
              <text x={evidence ? 32 : 20} y={36} fontSize={12.5} fontWeight={500} fill="var(--foreground)">
                {short(graph.nodes.text[g], evidence ? 25 : 27)}
              </text>
              {button && (
                <g className="focus-btn" transform={`translate(${W - 15},15)`} onClick={(e) => (e.stopPropagation(), onFocus(g))} onDoubleClick={(e) => e.stopPropagation()}>
                  <title>Center here</title>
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

function Note({ children }: { children: ReactNode }) {
  return <div className="scene-bg flex h-full items-center justify-center p-8 text-center text-muted">{children}</div>;
}
