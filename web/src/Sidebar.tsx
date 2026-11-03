// Sidebar: claim or evidence with state, reasons, evidence, why tree, premises/conclusions and history.
import { useEffect, useState, type ReactNode } from "react";
import { ArrowDown, ArrowUp, Crosshair, X } from "lucide-react";
import { api, COLOR_FROM_NAME, COLORS, type Graph, type LogEntry, type NodeDetail, type WhyNode } from "./api";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

interface Props {
  graph: Graph;
  colors: Uint8Array;
  selected: number;
  /** The timeline is playing: color from the played-back state, but state and reasons are the current ones. */
  playing: boolean;
  onSelect: (i: number) => void;
  onFocus: (i: number) => void;
  onClose: () => void;
}

function Dot({ f }: { f: number }) {
  return <span className="inline-block size-2 shrink-0 rounded-full" style={{ background: COLORS[f === 255 ? 2 : f] }} />;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="border-t px-5 py-3.5">
      <h3 className="mb-2 text-[11px] font-semibold tracking-[0.08em] text-muted uppercase">{title}</h3>
      {children}
    </section>
  );
}

function List({ ids, graph, colors, onSelect, empty }: { ids: number[]; graph: Graph; colors: Uint8Array; onSelect: (i: number) => void; empty: string }) {
  if (ids.length === 0) return <p className="text-muted">{empty}</p>;
  return (
    <ul className="space-y-0.5">
      {ids.slice(0, 200).map((i) => (
        <li key={i}>
          <button className="flex w-full items-start gap-2 rounded-md px-1.5 py-1 text-left hover:bg-accent" onClick={() => onSelect(i)}>
            <span className="mt-1.5">
              <Dot f={colors[i]} />
            </span>
            <span>
              <span className="text-muted">#{graph.nodes.nr[i]}</span> {graph.nodes.text[i]}
            </span>
          </button>
        </li>
      ))}
      {ids.length > 200 && <li className="text-muted">… and {ids.length - 200} more</li>}
    </ul>
  );
}

function Why({ k, graph, onSelect }: { k: WhyNode; graph: Graph; onSelect: (i: number) => void }) {
  const i = graph.nodes.hash.indexOf(k.hash);
  return (
    <li className="mt-1">
      <button className="flex items-start gap-2 text-left hover:underline" onClick={() => i >= 0 && onSelect(i)}>
        <span className="mt-1.5">
          <Dot f={k.color ? COLOR_FROM_NAME[k.color] : 2} />
        </span>
        <span>
          <span className="text-muted">#{k.nr}</span> {k.see_above ? "(see above)" : k.text}
        </span>
      </button>
      {k.reasons && k.reasons.length > 0 && (
        <ul className="ml-5 list-disc pl-3 text-xs text-muted">
          {k.reasons.map((g, n) => (
            <li key={n}>{g}</li>
          ))}
        </ul>
      )}
      {k.premises_with_problems && k.premises_with_problems.length > 0 && (
        <ul className="ml-3 border-l pl-3">
          {k.premises_with_problems.map((c, n) => (
            <Why key={n} k={c} graph={graph} onSelect={onSelect} />
          ))}
        </ul>
      )}
    </li>
  );
}

function eventText(z: LogEntry) {
  const e = z.event as Record<string, unknown>;
  switch (e.kind) {
    case "record":
      return `recorded as #${e.nr}`;
    case "check":
      return `check ${e.ok ? "passed" : "FAILED"}, value ${e.value ?? "–"}`;
    case "retract":
      return `retracted: ${e.reason}`;
    case "attach":
      return "observation attached";
    default:
      return String(e.kind);
  }
}

export default function Sidebar({ graph, colors, selected, playing, onSelect, onFocus, onClose }: Props) {
  const [k, setK] = useState<NodeDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const hash = graph.nodes.hash[selected];
  useEffect(() => {
    let cancelled = false;
    api
      .node(hash)
      .then((x) => !cancelled && (setK(x), setError(null)))
      .catch((e) => !cancelled && setError(String(e.message)));
    return () => {
      cancelled = true;
    };
  }, [hash, graph.snapshot.lines]);

  const f = colors[selected];
  return (
    <aside className="flex h-full flex-col overflow-hidden bg-panel">
      <div className="flex items-start gap-2 px-5 pt-4 pb-3">
        <div className="min-w-0 flex-1">
          <div className="mb-1 flex flex-wrap items-center gap-1.5">
            <Badge>#{graph.nodes.nr[selected]}</Badge>
            <Badge>{graph.nodes.type[selected]}</Badge>
            {playing && (
              <Badge title="Color in the played-back state">
                <Dot f={f} /> then
              </Badge>
            )}
            <Badge style={{ borderColor: k ? COLORS[COLOR_FROM_NAME[k.color]] : undefined }}>
              {k?.hash === hash && <Dot f={COLOR_FROM_NAME[k.color]} />}
              {playing && "now: "}
              {k?.hash === hash ? k.state : "…"}
            </Badge>
          </div>
          <p className="text-[15px] leading-snug font-medium break-words">{k?.hash === hash ? k.text : graph.nodes.text[selected]}</p>
          <p className="mt-1.5 text-xs text-muted">
            by {graph.authors[graph.nodes.author[selected]]} · level {graph.nodes.level[selected]}
          </p>
        </div>
        <Button variant="ghost" size="icon" title="Center in the graph" onClick={() => onFocus(selected)}>
          <Crosshair />
        </Button>
        <Button variant="ghost" size="icon" title="Close (Esc)" onClick={onClose}>
          <X />
        </Button>
      </div>
      <div className="flex-1 overflow-y-auto pb-4">
        {error && <p className="px-5 text-[var(--s-red)]">Error: {error}</p>}
        {k && k.hash === hash && (
          <>
            <Section title="Reasons">
              {k.reasons.length ? (
                <ul className="list-disc space-y-0.5 pl-4">
                  {k.reasons.map((g, n) => (
                    <li key={n}>{g}</li>
                  ))}
                </ul>
              ) : (
                <p className="text-muted">none</p>
              )}
            </Section>
            {k.why && k.why.premises_with_problems && k.why.premises_with_problems.length > 0 && (
              <Section title="why: premises with problems">
                <ul>
                  {k.why.premises_with_problems.map((c, n) => (
                    <Why key={n} k={c} graph={graph} onSelect={onSelect} />
                  ))}
                </ul>
              </Section>
            )}
            {k.type === "claim" && (
              <Section title={`Evidence (${k.evidence.length})`}>
                <List ids={k.evidence} graph={graph} colors={colors} onSelect={onSelect} empty="no evidence" />
              </Section>
            )}
            {k.type === "claim" && (
              <Section title={`Premises (${k.premises.length})`}>
                <div className="mb-1 flex items-center gap-1 text-xs text-muted">
                  <ArrowDown className="size-3" /> jump to premise
                </div>
                <List ids={k.premises} graph={graph} colors={colors} onSelect={onSelect} empty="none" />
              </Section>
            )}
            <Section title={k.type === "claim" ? `Conclusions (${k.conclusions.length})` : "Backs the claim"}>
              <div className="mb-1 flex items-center gap-1 text-xs text-muted">
                <ArrowUp className="size-3" /> {k.type === "claim" ? "jump to conclusion" : "jump to the claim"}
              </div>
              <List ids={k.conclusions} graph={graph} colors={colors} onSelect={onSelect} empty="none" />
            </Section>
            <Section title={`History (${k.history.length})`}>
              <ol className="space-y-1 text-xs">
                {k.history.map((h) => (
                  <li key={h.index}>
                    <span className="font-mono text-muted">{h.entry.time}</span> {h.entry.author} ({h.entry.channel}): {eventText(h.entry)}
                  </li>
                ))}
              </ol>
            </Section>
            <Section title="Object">
              <p className="mb-1 font-mono text-xs break-all text-muted">{k.hash}</p>
              <pre className="max-h-64 overflow-auto rounded-lg border bg-background p-2.5 text-xs whitespace-pre-wrap">{JSON.stringify(k.object, null, 2)}</pre>
            </Section>
          </>
        )}
      </div>
    </aside>
  );
}
