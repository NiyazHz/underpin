// Bottom bar: in live mode a filter by time range, in playback mode the timeline controls.
import { Funnel, Pause, Play, Radio, SkipBack, SkipForward } from "lucide-react";
import type { Graph, Timeline as TL } from "./api";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";

export interface Playback {
  tl: TL;
  step: number;
  running: boolean;
  speed: number;
}

interface Props {
  graph: Graph;
  playback: Playback | null;
  range: [number, number];
  setRange: (z: [number, number]) => void;
  start: () => void;
  setPlayback: (f: (a: Playback) => Playback) => void;
  stop: () => void;
  loading: boolean;
  /** Set while a filter (state chips, author, time range) hides nodes */
  filter: { shown: number; of: number; reset: () => void } | null;
}

const KINDS: Record<string, string> = {
  record: "record",
  check: "check",
  failed_check: "check failed",
  retract: "retraction",
  observation: "observation",
  attach: "attach",
};

function summary(kinds: string[]) {
  const z: Record<string, number> = {};
  for (const a of kinds) z[a] = (z[a] ?? 0) + 1;
  return Object.entries(z)
    .map(([a, n]) => (n > 1 ? `${n}× ${KINDS[a] ?? a}` : (KINDS[a] ?? a)))
    .join(", ");
}

/** Record time of the first node from this log line on (for the range label). */
function timeAt(graph: Graph, line: number) {
  const z = graph.nodes.line;
  for (let i = 0; i < z.length; i++) if (z[i] >= line) return graph.nodes.time[i].slice(0, 16).replace("T", " ");
  return "end";
}

/** "Filtered: 3 of 17 shown · Reset", clearly visible whenever a filter is active. */
function Filtered({ filter }: { filter: NonNullable<Props["filter"]> }) {
  return (
    <span
      className="flex items-center gap-1.5 rounded-full border border-[var(--s-amber)] bg-[color-mix(in_srgb,var(--s-amber)_14%,transparent)] py-0.5 pr-1 pl-2.5 font-medium"
      data-testid="filtered"
    >
      <Funnel className="size-3.5" />
      Filtered: {filter.shown} of {filter.of} shown ·
      <button className="rounded-full px-1.5 py-0.5 underline underline-offset-2 hover:bg-accent" onClick={filter.reset}>
        Reset
      </button>
    </span>
  );
}

export default function Timeline({ graph, playback, range, setRange, start, setPlayback, stop, loading, filter }: Props) {
  const max = Math.max(graph.snapshot.lines - 1, 0);
  if (!playback)
    return (
      <div className="flex flex-wrap items-center gap-3 border-t bg-panel px-4 py-2.5 text-xs">
        <Button size="sm" variant="outline" onClick={start} disabled={loading || graph.snapshot.lines === 0} title="Play the log from the beginning">
          <Play /> Timeline
        </Button>
        <span className="text-muted">Recorded in</span>
        <Slider className="max-w-md min-w-40 flex-1" min={0} max={max} step={1} value={range} onValueChange={(v) => setRange([v[0], v[1]])} />
        <span className="text-muted tabular-nums">
          {range[0] === 0 && range[1] >= max ? "whole log" : `${timeAt(graph, range[0])} to ${timeAt(graph, range[1])}`}
        </span>
        {filter && <Filtered filter={filter} />}
      </div>
    );

  const s = playback.tl.steps;
  const cur = s[playback.step];
  return (
    <div className="flex flex-wrap items-center gap-2 border-t bg-panel px-4 py-2.5 text-xs">
      <Button size="icon" variant="outline" title="To the beginning" onClick={() => setPlayback((a) => ({ ...a, step: 0, running: false }))}>
        <SkipBack />
      </Button>
      <Button
        size="icon"
        title={playback.running ? "Pause (Space)" : "Play (Space)"}
        onClick={() => setPlayback((a) => ({ ...a, running: !a.running, step: a.step >= s.length - 1 ? 0 : a.step }))}
      >
        {playback.running ? <Pause /> : <Play />}
      </Button>
      <Button size="icon" variant="outline" title="One step forward" onClick={() => setPlayback((a) => ({ ...a, running: false, step: Math.min(a.step + 1, s.length - 1) }))}>
        <SkipForward />
      </Button>
      <select
        className="h-8 rounded-md border bg-panel px-1"
        value={playback.speed}
        onChange={(e) => setPlayback((a) => ({ ...a, speed: Number(e.target.value) }))}
        title="Steps per second"
      >
        {[1, 2, 5, 10, 30, 100].map((t) => (
          <option key={t} value={t}>
            {t}/s
          </option>
        ))}
      </select>
      <Slider className="min-w-40 flex-1" min={0} max={s.length - 1} step={1} value={[playback.step]} onValueChange={(v) => setPlayback((a) => ({ ...a, step: v[0], running: false }))} />
      <span className="min-w-56 text-muted tabular-nums">
        Step {playback.step + 1}/{s.length} · {cur.time} · {cur.author} · {summary(cur.kinds)}
      </span>
      <Button size="sm" variant="outline" onClick={stop} title="Back to the current state (resets the time range)">
        <Radio /> Live
      </Button>
      {filter && <Filtered filter={filter} />}
      <span className="basis-full text-muted">{playback.tl.note}</span>
    </div>
  );
}
