// UI of `underpin serve`: header (counters/filters, search, grouping, view), scene, sidebar, timeline.
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { Box, Network, Rotate3d, Scan } from "lucide-react";
import { api, COLORS, COLOR_NAMES, type Graph, type Grouping } from "./api";
import Scene3D, { type Pulse } from "./Scene3D";
import Scene2D from "./Scene2D";
import Sidebar from "./Sidebar";
import Timeline, { type Playback } from "./Timeline";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";
import { neighbors, surroundings, whyEdges } from "./neighbors";
import { authorName } from "./words";

const PARAM = new URLSearchParams(location.search);
const FPS = PARAM.has("fps");
/** At most this many neighbors of the selection get a label in 3D. */
const LABELS = 8;
const WHOLE: [number, number] = [0, Number.MAX_SAFE_INTEGER];
const ALL_COLORS = [true, true, true, true];

export default function App() {
  const [group, setGroup] = useState<Grouping>("author");
  const [graph, setGraph] = useState<Graph | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [live, setLive] = useState(false);
  const [view, setView] = useState<"3d" | "2d">("3d");
  const [selected, setSelected] = useState<number | null>(null);
  const [flight, setFlight] = useState<{ i: number; n: number } | null>(null);
  const [hover, setHover] = useState<number | null>(null);
  const [rotate, setRotate] = useState(PARAM.has("rotate"));
  const [overview, setOverview] = useState(0);
  const [search, setSearch] = useState("");
  const [colorFilter, setColorFilter] = useState(ALL_COLORS);
  // The author filter by name: the server sorts the authors, so an index would shift when a new author appears
  const [authorFilter, setAuthorFilter] = useState<string | null>(null);
  const [range, setRange] = useState<[number, number]>(WHOLE);
  const [playback, setPlaybackRaw] = useState<Playback | null>(null);
  const [loadingTl, setLoadingTl] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);

  const load = useCallback(() => {
    api
      .graph(group)
      .then((g) => (setGraph(g), setError(null)))
      .catch((e) => setError(String(e.message)));
  }, [group]);
  useEffect(load, [load]);

  // Live updates: the server reports log changes (and a tick every minute for time-based expiry)
  useEffect(() => {
    const es = new EventSource("/api/events");
    let t: ReturnType<typeof setTimeout> | undefined;
    const reload = () => (clearTimeout(t), (t = setTimeout(load, 250)));
    es.addEventListener("snapshot", reload);
    es.addEventListener("tick", reload);
    es.onopen = () => setLive(true);
    es.onerror = () => setLive(false);
    return () => (es.close(), clearTimeout(t));
  }, [load]);

  const n = graph?.nodes.nr.length ?? 0;
  const author = authorFilter === null || !graph ? -1 : graph.authors.indexOf(authorFilter);
  const selectedHash = selected !== null && graph ? graph.nodes.hash[selected] : null;

  // Playback: colors from the changes of steps 0..step. When stepping forward by one, the color change
  // runs as a wave by level from bottom to top (pulse); computed in the same pass, so nothing flashes.
  const accumulated = useRef<{ tl: unknown; step: number; colors: Uint8Array } | null>(null);
  const { colors, pulse } = useMemo((): { colors: Uint8Array; pulse: Pulse | null } => {
    if (!graph) return { colors: new Uint8Array(), pulse: null };
    if (!playback) return { colors: Uint8Array.from(graph.nodes.color), pulse: null };
    let k = accumulated.current;
    if (!k || k.tl !== playback.tl || k.step > playback.step || k.colors.length !== n)
      k = { tl: playback.tl, step: -1, colors: new Uint8Array(n).fill(255) };
    const f = Uint8Array.from(k.colors);
    for (let s = k.step + 1; s <= playback.step; s++) for (const [i, c] of playback.tl.steps[s].changes) if (i < n) f[i] = c;
    let p: Pulse | null = null;
    const changed = playback.tl.steps[playback.step].changes.filter(([i]) => i < n);
    if (playback.step === k.step + 1 && changed.length > 0) {
      const e0 = Math.min(...changed.map(([i]) => graph.nodes.level[i]));
      const t0 = performance.now();
      const beat = Math.min(140, 1000 / playback.speed / 4);
      const start = new Map<number, number>();
      const old = new Map<number, number>();
      for (const [i] of changed) {
        start.set(i, t0 + Math.min(graph.nodes.level[i] - e0, 12) * beat);
        old.set(i, k.colors[i]);
      }
      p = { nodes: changed.map(([i]) => i), start, old, end: Math.max(...start.values()) + 900 };
    }
    accumulated.current = { tl: playback.tl, step: playback.step, colors: f };
    return { colors: f, pulse: p };
  }, [graph, playback?.tl, playback?.step, n]);

  const setPlayback = useCallback((f: (a: Playback) => Playback) => setPlaybackRaw((a) => (a ? f(a) : a)), []);
  useEffect(() => {
    if (!playback?.running) return;
    const t = setInterval(
      () => setPlayback((a) => (a.step >= a.tl.steps.length - 1 ? { ...a, running: false } : { ...a, step: a.step + 1 })),
      1000 / playback.speed,
    );
    return () => clearInterval(t);
  }, [playback?.running, playback?.speed, setPlayback]);
  const startPlayback = () => {
    setLoadingTl(true);
    api
      .timeline()
      .then((tl) => setPlaybackRaw({ tl, step: 0, running: true, speed: tl.steps.length > 300 ? 30 : 5 }))
      .catch((e) => setError(String(e.message)))
      .finally(() => setLoadingTl(false));
  };

  const until = playback ? playback.tl.steps[playback.step].until : Infinity;
  const visible = useMemo(() => {
    const s = new Uint8Array(n);
    if (!graph) return s;
    const k = graph.nodes;
    for (let i = 0; i < n; i++) {
      const f = colors[i];
      s[i] = +(f !== 255 && colorFilter[f] && (authorFilter === null || k.author[i] === author) && k.line[i] >= range[0] && k.line[i] <= range[1] && k.line[i] < until);
    }
    return s;
  }, [graph, n, colors, colorFilter, authorFilter, author, range, until]);
  // Filters hide nodes without a trace in the scene, so they are named in the bottom bar with a reset
  const filtered = range[0] !== WHOLE[0] || range[1] !== WHOLE[1] || authorFilter !== null || colorFilter.some((x) => !x);
  const resetFilters = useCallback(() => (setRange(WHOLE), setAuthorFilter(null), setColorFilter(ALL_COLORS)), []);
  let shown = 0;
  let recorded = 0;
  for (let i = 0; i < n; i++) {
    shown += visible[i];
    if (colors[i] !== 255 && graph!.nodes.line[i] < until) recorded++;
  }

  const hits = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!graph || !q) return [];
    const k = graph.nodes;
    const nr = q.startsWith("#") ? Number(q.slice(1)) : NaN;
    const out: number[] = [];
    for (let i = 0; i < n && out.length < 500; i++)
      if (visible[i] && (k.nr[i] === nr || k.text[i].toLowerCase().includes(q) || k.hash[i].startsWith(q))) out.push(i);
    return out;
  }, [graph, n, search, visible]);

  const nb = useMemo(() => (graph ? neighbors(graph) : null), [graph]);
  const hoverOk = hover !== null && hover < n && visible[hover] === 1 && view === "3d" ? hover : null;
  // Dim only on search (hits stay bright) or selection (its surroundings stay bright), never on hover:
  // the node under the pointer and its neighbors are only emphasized in the scene.
  const highlight = useMemo(() => {
    if (search.trim()) return new Set(hits);
    if (!graph || !nb || selected === null) return null;
    return surroundings(graph, nb, selected);
  }, [search, hits, selected, graph, nb]);
  const flow = useMemo(
    () => (graph && nb && selected !== null && !search.trim() ? whyEdges(graph, nb, colors, selected) : null),
    [graph, nb, colors, selected, search],
  );
  // Labels: node under the pointer and the selection in detail, direct neighbors of the selection short
  const labels = useMemo(() => {
    const out: { i: number; main: boolean }[] = [];
    if (!graph || !nb) return out;
    if (hoverOk !== null) out.push({ i: hoverOk, main: true });
    if (selected !== null && selected < n && visible[selected]) {
      if (selected !== hoverOk) out.push({ i: selected, main: true });
      const near = [...nb.incoming[selected].map((e) => graph.edges[2 * e]), ...nb.outgoing[selected].map((e) => graph.edges[2 * e + 1])];
      // non-green first: they explain the state
      near.sort((a, b) => +(colors[a] === 0) - +(colors[b] === 0));
      for (const j of near.slice(0, LABELS)) if (visible[j] && j !== hoverOk) out.push({ i: j, main: false });
    }
    return out;
  }, [graph, nb, selected, hoverOk, visible, colors, n]);

  const select = useCallback((i: number) => setSelected(i), []);
  const focus = useCallback((i: number) => (setSelected(i), setFlight((f) => ({ i, n: (f?.n ?? 0) + 1 }))), []);

  useEffect(() => {
    const t = (e: KeyboardEvent) => {
      const inField = (e.target as HTMLElement).tagName === "INPUT";
      if (e.key === "/" && !inField) (e.preventDefault(), searchRef.current?.focus());
      else if (e.key === "Escape") (setSearch(""), setSelected(null), searchRef.current?.blur());
      else if (e.key === " " && !inField && playback) (e.preventDefault(), setPlayback((a) => ({ ...a, running: !a.running })));
      else if ((e.key === "r" || e.key === "R") && !inField && !e.ctrlKey && !e.metaKey) setRotate((d) => !d);
      else if (e.key === "Home" && !inField) setOverview((u) => u + 1);
    };
    window.addEventListener("keydown", t);
    return () => window.removeEventListener("keydown", t);
  }, [playback, setPlayback]);

  // Keep the selection across new snapshots by its hash
  useEffect(() => {
    if (graph && selectedHash && graph.nodes.hash[selected!] !== selectedHash) {
      const i = graph.nodes.hash.indexOf(selectedHash);
      setSelected(i >= 0 ? i : null);
    }
  }, [graph]);

  if (!graph || !nb)
    return <div className="scene-bg flex h-full items-center justify-center text-muted">{error ? `Error: ${error}` : "loading graph …"}</div>;

  const counts = [0, 0, 0, 0];
  for (let i = 0; i < n; i++) if (colors[i] !== 255 && graph.nodes.type[i] === "claim") counts[colors[i]]++;

  return (
    <div className="flex h-full flex-col">
      <header className="relative z-20 flex flex-wrap items-center gap-x-3 gap-y-2 border-b bg-panel px-4 py-2.5">
        <div className="mr-1 flex items-center gap-2">
          <Logo />
          <b className="text-[15px] font-semibold tracking-tight">underpin</b>
          <span className={cn("size-1.5 rounded-full", live ? "bg-[var(--s-green)]" : "bg-[var(--s-grey)]")} title={live ? "live connection" : "not connected"} />
        </div>
        <div className="flex flex-wrap gap-1" title="Claims per state; click to hide/show">
          {COLOR_NAMES.map((name, f) => (
            <button
              key={f}
              onClick={() => setColorFilter((ff) => ff.map((x, k) => (k === f ? !x : x)))}
              className={cn(
                "flex h-7 items-center gap-1.5 rounded-full border bg-background px-2.5 text-xs transition-opacity hover:bg-accent",
                !colorFilter[f] && "opacity-40 line-through",
              )}
            >
              <span className="size-2 rounded-full" style={{ background: COLORS[f] }} />
              <span className="text-muted">{name}</span>
              <span className="font-medium tabular-nums">{counts[f]}</span>
            </button>
          ))}
        </div>
        <div className="relative min-w-48 flex-1">
          <Input ref={searchRef} placeholder="Search: text, #n or hash" value={search} onChange={(e) => setSearch(e.target.value)} />
          {!search && <kbd className="pointer-events-none absolute top-1.5 right-2 rounded border px-1.5 text-[11px] text-muted">/</kbd>}
          {search.trim() && (
            <ul className="absolute z-20 mt-1.5 max-h-80 w-full overflow-y-auto rounded-lg border bg-panel py-1 text-sm shadow-xl">
              {hits.length === 0 && <li className="px-3 py-2 text-muted">no match</li>}
              {hits.slice(0, 50).map((i) => (
                <li key={i}>
                  <button className="flex w-full items-start gap-2 px-3 py-1.5 text-left hover:bg-accent" onClick={() => (focus(i), setSearch(""))}>
                    <span className="mt-1.5 size-2 shrink-0 rounded-full" style={{ background: COLORS[colors[i]] }} />
                    <span>
                      <span className="text-muted tabular-nums">#{graph.nodes.nr[i]}</span> {graph.nodes.text[i]}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
        <select
          className="h-8 rounded-lg border bg-panel px-2 text-sm"
          value={author}
          onChange={(e) => setAuthorFilter(Number(e.target.value) < 0 ? null : graph.authors[Number(e.target.value)])}
          title="Show only what this author recorded"
        >
          <option value={-1}>Author: all</option>
          {graph.authors.map((a, i) => (
            <option key={i} value={i}>
              Author: {authorName(a)}
            </option>
          ))}
        </select>
        <select
          className="h-8 rounded-lg border bg-panel px-2 text-sm"
          value={group}
          onChange={(e) => setGroup(e.target.value as Grouping)}
          title="Layout of the 3D ground plane; height = dependency depth"
        >
          <option value="author">Arrange by: author</option>
          <option value="source">Arrange by: source</option>
          <option value="topic">Arrange by: topic</option>
        </select>
        <div className="flex rounded-lg border bg-background p-0.5">
          <Button variant={view === "3d" ? "default" : "ghost"} size="sm" onClick={() => setView("3d")} title="3D overview">
            <Box /> 3D
          </Button>
          <Button variant={view === "2d" ? "default" : "ghost"} size="sm" onClick={() => setView("2d")} title="2D: premises and conclusions of the selection">
            <Network /> 2D
          </Button>
        </div>
      </header>
      {error && <div className="bg-[color-mix(in_srgb,var(--s-red)_15%,transparent)] px-4 py-1 text-sm">Error: {error}</div>}
      <main className="flex min-h-0 flex-1 flex-col md:flex-row">
        {/* data-*: counts for the e2e tests (web/e2e) */}
        <div className="relative min-h-0 min-w-0 flex-1" data-testid="scene" data-nodes={n} data-recorded={recorded} data-shown={shown}>
          {view === "3d" ? (
            <Scene3D
              graph={graph}
              nb={nb}
              colors={colors}
              visible={visible}
              selected={selected}
              highlight={highlight}
              hover={hoverOk}
              flow={flow}
              labels={labels}
              pulse={pulse}
              flight={flight}
              overview={overview}
              rotate={rotate}
              fps={FPS}
              fitKey={group}
              grown={n === 0 ? -1 : Math.floor(Math.log2(n))}
              onSelect={select}
              onFocus={focus}
              onHover={setHover}
            />
          ) : n === 0 ? null : (
            <Scene2D graph={graph} colors={colors} visible={visible} selected={selected} flight={flight} onSelect={select} onFocus={focus} />
          )}
          {n === 0 && <EmptyHint observations={graph.snapshot.observations} />}
          {recorded > 0 && shown === 0 && filtered && <FilteredOut reset={resetFilters} />}
          {view === "3d" && (
            <>
              <div className="pointer-events-none absolute bottom-3 left-3 flex flex-col gap-1.5 rounded-lg border bg-panel/90 px-3 py-2 text-xs text-muted shadow-sm">
                <div className="flex items-center gap-3">
                  <span className="flex items-center gap-1.5">
                    <svg viewBox="-1 -1 2 2" className="size-2.5">
                      <circle r="1" fill="currentColor" />
                    </svg>
                    claim
                  </span>
                  <span className="flex items-center gap-1.5">
                    <svg viewBox="-1 -1 2 2" className="size-2.5">
                      <path d="M0,-1 L1,0 L0,1 L-1,0 Z" fill="currentColor" />
                    </svg>
                    evidence
                  </span>
                  <span>size: number of conclusions</span>
                </div>
                <div>evidence at the bottom, conclusions on top · colored edges: cascade</div>
                <div className="hidden sm:block">click selects · double click flies there · drag rotates · wheel zooms</div>
              </div>
              <div className="absolute right-3 bottom-3 flex gap-1 rounded-lg border bg-panel/90 p-1 shadow-sm">
                <Button variant="ghost" size="icon" title="Overview (Home)" onClick={() => setOverview((u) => u + 1)}>
                  <Scan />
                </Button>
                <Button
                  variant={rotate ? "default" : "ghost"}
                  size="icon"
                  title={rotate ? "Rotation off (R)" : "Rotation on (R)"}
                  aria-pressed={rotate}
                  onClick={() => setRotate((d) => !d)}
                >
                  <Rotate3d />
                </Button>
              </div>
            </>
          )}
        </div>
        {selected !== null && (
          <div className="h-[45%] border-t md:h-auto md:w-[400px] md:border-t-0 md:border-l">
            <Sidebar graph={graph} colors={colors} selected={selected} playing={playback !== null} onSelect={focus} onFocus={focus} onClose={() => setSelected(null)} />
          </div>
        )}
      </main>
      <Timeline
        graph={graph}
        playback={playback}
        range={[range[0], Math.min(range[1], Math.max(graph.snapshot.lines - 1, 0))]}
        setRange={(z) => setRange([z[0], z[1] >= graph.snapshot.lines - 1 ? Number.MAX_SAFE_INTEGER : z[1]])}
        start={startPlayback}
        setPlayback={setPlayback}
        stop={() => (setPlaybackRaw(null), setRange(WHOLE))}
        loading={loadingTl}
        filter={filtered ? { shown, of: recorded, reset: resetFilters } : null}
      />
    </div>
  );
}

/** Shown instead of an empty scene: why there is nothing yet and how claims get in. */
function EmptyHint({ observations }: { observations: number }) {
  const seen = observations === 1 ? "1 command observed by the hook." : `${observations} commands observed by the hook.`;
  return (
    <div className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center p-4">
      <div className="pointer-events-auto max-w-md rounded-xl border bg-panel/95 px-5 py-4 text-sm shadow-sm">
        <div className="mb-1 font-semibold">No claims yet</div>
        <p className="text-muted">
          {observations > 0 ? seen : "No commands observed yet."} Claims are recorded by the agent via MCP (claim, cite, attach, derive) or with the CLI, for
          example:
        </p>
        <pre className="mt-2 overflow-x-auto rounded-lg border bg-background px-3 py-2 text-xs">
          {"underpin claim \"The tests pass\"\nunderpin run '#1' -- cargo test"}
        </pre>
      </div>
    </div>
  );
}

/** Shown instead of an empty scene when the filters hide every node. */
function FilteredOut({ reset }: { reset: () => void }) {
  return (
    <div className="pointer-events-none absolute inset-0 z-10 flex items-center justify-center p-4">
      <div className="pointer-events-auto max-w-md rounded-xl border bg-panel/95 px-5 py-4 text-sm shadow-sm" data-testid="filtered-out">
        <div className="mb-1 font-semibold">No node matches the filters</div>
        <p className="mb-3 text-muted">The state chips, the author or the time range ("Recorded in") hide everything.</p>
        <Button size="sm" onClick={reset}>
          Reset filters
        </Button>
      </div>
    </div>
  );
}

/** Logo: a claim (green circle) resting on its evidence (a flat rhombus, split in the middle), apart by negative space.
 * The 16-px drawing of docs/images/logo/mark16-*.svg (wider gaps), which stays crisp at 20 px. */
function Logo() {
  const mask = useId();
  return (
    <svg viewBox="0 0 32 32" className="size-5" aria-hidden="true">
      <mask id={mask} maskUnits="userSpaceOnUse" x="0" y="0" width="32" height="32">
        <rect width="32" height="32" fill="#fff" />
        <circle cx="16" cy="11.5" r="7.9" />
        <rect x="14.4" y="11.5" width="3.2" height="20.5" />
      </mask>
      <path d="M16 8 1.5 18 16 28 30.5 18Z" mask={`url(#${mask})`} fill="var(--foreground)" />
      <circle cx="16" cy="11.5" r="5.3" fill="var(--s-green)" />
    </svg>
  );
}
