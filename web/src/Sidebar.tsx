// Sidebar: a claim or a piece of evidence in plain language. Summary first, then the root causes, what it rests on,
// what depends on it, and (collapsed) how a problem propagates, the history and the raw object.
import { useEffect, useState, type ReactNode } from "react";
import { Crosshair, X } from "lucide-react";
import { api, COLOR_FROM_NAME, COLORS, type EvidenceInfo, type Graph, type LogEntry, type NodeDetail, type RootCause, type WhyNode } from "./api";
import { ago, authorName, evidenceLabel, expiryWords, since } from "./words";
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

function Diamond({ f }: { f: number }) {
  return (
    <svg viewBox="-1 -1 2 2" className="size-2.5 shrink-0" style={{ color: COLORS[f === 255 ? 2 : f] }} aria-hidden="true">
      <path d="M0,-1 L1,0 L0,1 L-1,0 Z" fill="currentColor" />
    </svg>
  );
}

/** Relative time with the exact time as tooltip. */
function When({ iso, now }: { iso: string; now: string }) {
  return (
    <time dateTime={iso} title={iso} className="underline decoration-dotted decoration-1 underline-offset-2">
      {ago(iso, now)}
    </time>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="border-t px-5 py-3.5">
      <h3 className="mb-2 text-[11px] font-semibold tracking-[0.08em] text-muted uppercase">{title}</h3>
      {children}
    </section>
  );
}

/** Collapsed section (details/summary, no script needed). */
function Fold({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details className="group border-t px-5 py-3.5">
      <summary className="cursor-pointer text-[11px] font-semibold tracking-[0.08em] text-muted uppercase select-none hover:text-foreground">{title}</summary>
      <div className="mt-2">{children}</div>
    </details>
  );
}

const STATUS_COLOR: Record<EvidenceInfo["status"], number> = { ok: 0, derived: 0, unchecked: 2, failed: 3, retracted: 3, expired: 1, files_changed: 1 };

/** The status of one piece of evidence as one sentence. */
function evidenceStatus(e: EvidenceInfo, now: string): ReactNode {
  switch (e.status) {
    case "ok":
      return (
        <>
          passed, last checked {e.checked && <When iso={e.checked} now={now} />}
          {e.kind === "source" && e.value !== null && <> (value {e.value})</>}
          {e.expires && (
            <>
              ; {e.expiry.startsWith("until:") ? "valid until" : "due again"} <When iso={e.expires} now={now} />
            </>
          )}
        </>
      );
    case "derived":
      return "follows from the claim's premises; it has no check of its own";
    case "unchecked":
      return "never checked";
    case "failed":
      return (
        <>
          check failed {e.checked && <When iso={e.checked} now={now} />}: expected {e.expected}, got {e.kind === "command" ? `exit ${e.value ?? "?"}` : (e.value ?? "nothing")}
        </>
      );
    case "expired":
      return e.last_ok ? (
        <>
          not re-checked for {since(e.last_ok, now)}
          {e.expires && (
            <>
              {" "}
              (expired <When iso={e.expires} now={now} />)
            </>
          )}
        </>
      ) : (
        <>never checked successfully ({expiryWords(e.expiry)})</>
      );
    case "files_changed":
      return <>files changed since it was checked{e.files ? `: ${e.files}` : ""}</>;
    case "retracted":
      return e.retraction ? (
        <>
          retracted by {authorName(e.retraction.author)} <When iso={e.retraction.time} now={now} />: {e.retraction.reason}
        </>
      ) : (
        "retracted"
      );
  }
}

/** One line per piece of evidence: what it is and how it stands (clickable). */
function EvidenceLine({ e, graph, now, onSelect }: { e: EvidenceInfo; graph: Graph; now: string; onSelect: (i: number) => void }) {
  const i = graph.nodes.hash.indexOf(e.hash);
  return (
    <li>
      <button className="flex w-full items-start gap-2 rounded-md px-1.5 py-1 text-left hover:bg-accent" onClick={() => i >= 0 && onSelect(i)}>
        <span className="mt-1.5">
          <Diamond f={STATUS_COLOR[e.status]} />
        </span>
        <span className="min-w-0 break-words">
          {evidenceLabel(e)}: <span className="text-muted">{evidenceStatus(e, now)}</span>
        </span>
      </button>
    </li>
  );
}

function ClaimLine({ i, graph, colors, onSelect, note }: { i: number; graph: Graph; colors: Uint8Array; onSelect: (i: number) => void; note?: string }) {
  return (
    <li>
      <button className="flex w-full items-start gap-2 rounded-md px-1.5 py-1 text-left hover:bg-accent" onClick={() => onSelect(i)}>
        <span className="mt-1.5">
          <Dot f={colors[i]} />
        </span>
        <span className="min-w-0 break-words">
          <span className="text-muted">#{graph.nodes.nr[i]}</span> {graph.nodes.text[i]}
          {note && <span className="text-muted"> · {note}</span>}
        </span>
      </button>
    </li>
  );
}

function Cause({ r, graph, now, onSelect }: { r: RootCause; graph: Graph; now: string; onSelect: (i: number) => void }) {
  const i = graph.nodes.hash.indexOf(r.hash);
  return (
    <li className="py-1">
      <button className="flex w-full items-start gap-2 rounded-md px-1.5 py-1 text-left hover:bg-accent" onClick={() => i >= 0 && onSelect(i)}>
        <span className="mt-1.5">
          <Dot f={COLOR_FROM_NAME[r.color]} />
        </span>
        <span className="min-w-0 break-words">
          <span className="text-muted">#{r.nr}</span> {r.text} <span className="text-muted">· {r.state}</span>
        </span>
      </button>
      <ul className="ml-5 border-l pl-2 text-xs">
        {r.retraction && (
          <li className="px-1.5 py-0.5 text-muted">
            retracted by {authorName(r.retraction.author)} <When iso={r.retraction.time} now={now} />: {r.retraction.reason}
          </li>
        )}
        {!r.retraction && r.evidence.map((e) => <EvidenceLine key={e.hash} e={e} graph={graph} now={now} onSelect={onSelect} />)}
        {!r.retraction && r.evidence.length === 0 && r.state.includes("unsupported") && <li className="px-1.5 py-0.5 text-muted">no evidence yet</li>}
      </ul>
    </li>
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

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;

/** Root causes below the claim, most severe first (refuted/retracted, then stale, then unsupported); stable otherwise. */
function causesBelow(k: NodeDetail) {
  const rank = (r: RootCause) => (r.retraction || r.state.includes("refuted") || r.evidence.some((e) => e.status === "failed" || e.status === "retracted") ? 0 : r.state.includes("stale") ? 1 : 2);
  return k.root_causes.filter((r) => r.hash !== k.hash).sort((a, b) => rank(a) - rank(b));
}

/** One sentence on the state of a claim, plus the command that helps next. */
function claimSummary(k: NodeDetail, graph: Graph, now: string): { text: ReactNode; next?: string } {
  const nr = `#${k.nr}`;
  const own = k.root_causes.find((r) => r.hash === k.hash);
  const below = causesBelow(k);
  const parts: ReactNode[] = [];
  let next: string | undefined;
  if (own?.retraction) {
    parts.push(
      <>
        Retracted by {authorName(own.retraction.author)} <When iso={own.retraction.time} now={now} />: {own.retraction.reason}.
      </>,
    );
  } else if (own) {
    for (const e of own.evidence) {
      if (e.status === "failed") ((next = "underpin audit"), parts.push(<>Refuted: {evidenceLabel(e)} failed its check {e.checked && <When iso={e.checked} now={now} />}.</>));
      if (e.status === "expired")
        ((next = "underpin audit --stale"), parts.push(<>Stale: {evidenceLabel(e)} has not been re-checked {e.last_ok ? `for ${since(e.last_ok, now)}` : "successfully yet"}.</>));
      if (e.status === "files_changed") ((next = "underpin audit --stale"), parts.push(<>Stale: files changed since its check{e.files ? ` (${e.files})` : ""}.</>));
      if (e.status === "retracted") parts.push(<>Its evidence #{e.nr} was retracted{e.retraction ? `: ${e.retraction.reason}` : ""}.</>);
      if (e.status === "unchecked") ((next ??= "underpin audit"), parts.push(<>{evidenceLabel(e)} was never checked.</>));
    }
    if (own.state.includes("unsupported") && parts.length === 0) {
      parts.push("No evidence yet.");
      next = `underpin run '${nr}' -- <command>   or   underpin cite '${nr}' <url> --quote <text>`;
    }
  }
  if (below.length > 0) {
    // "further down" only for indirect causes; direct premises are named as such
    const direct = new Set(k.premises.map((i) => graph.nodes.hash[i]));
    const loc = (rs: RootCause[]) => (rs.every((r) => direct.has(r.hash)) ? "" : rs.some((r) => direct.has(r.hash)) ? " below" : " further down");
    const retracted = below.filter((r) => r.retraction);
    const withEvidence = below.filter((r) => !r.retraction).flatMap((r) => r.evidence.map((e) => ({ r, e })));
    const failed = withEvidence.filter((x) => x.e.status === "failed");
    const stale = withEvidence.filter((x) => x.e.status === "expired" || x.e.status === "files_changed");
    const unsupported = below.filter((r) => !r.retraction && r.state.includes("unsupported") && r.evidence.length === 0);
    const owners = (xs: { r: RootCause }[]) => xs.map((x) => x.r);
    const oldest = stale
      .map((x) => x.e.last_ok)
      .filter((t): t is string => !!t)
      .sort()[0];
    const words: string[] = [];
    if (retracted.length) words.push(`${plural(retracted.length, "premise")}${loc(retracted)} ${retracted.length === 1 ? "was" : "were"} retracted`);
    if (failed.length) words.push(`${plural(failed.length, "check")}${loc(owners(failed)) || " of its premises"} failed`);
    if (stale.length) {
      const kind = stale.every((x) => x.e.kind === "source") ? "source" : stale.every((x) => x.e.kind === "command") ? "command" : "piece of evidence";
      words.push(
        `${plural(stale.length, kind, kind === "piece of evidence" ? "pieces of evidence" : `${kind}s`)}${loc(owners(stale)) || " of its premises"} ${stale.length === 1 ? "has" : "have"} not been re-checked${oldest ? ` for ${since(oldest, now)}` : ""}`,
      );
    }
    if (unsupported.length) words.push(`${plural(unsupported.length, "premise")}${loc(unsupported)} ${unsupported.length === 1 ? "has" : "have"} no evidence`);
    if (below.length === 1) {
      // One trigger: name it
      const r = below[0];
      const where = direct.has(r.hash) ? `its premise #${r.nr}` : `premise #${r.nr} further down`;
      const what = r.retraction
        ? "was retracted"
        : failed.length
          ? "failed its check"
          : stale.length
            ? `has not been re-checked${oldest ? ` for ${since(oldest, now)}` : ""}`
            : unsupported.length
              ? "has no evidence"
              : "has a problem";
      parts.push(<>At risk: {where} {what}.</>);
    } else parts.push(<>At risk: {words.join("; ") || "a premise further down has a problem"}.</>);
    if (stale.length) next ??= "underpin audit --stale";
    else if (failed.length) next ??= "underpin audit";
    else next ??= `underpin why '${nr}'`;
  }
  if (parts.length === 0) {
    const checked = k.evidence_info
      .map((e) => e.checked)
      .filter((t): t is string => !!t)
      .sort()
      .at(-1);
    if (checked)
      parts.push(
        <>
          All checks passed, last checked <When iso={checked} now={now} />.
        </>,
      );
    else parts.push("Holds: it is derived from premises that all hold; it has no check of its own.");
  }
  return {
    text: parts.map((p, n) => (
      <span key={n}>
        {n > 0 && " "}
        {p}
      </span>
    )),
    next,
  };
}

/** What a piece of evidence checks, from its object. */
function evidenceWhat(object: unknown): string {
  // The payload is flattened into the evidence object (serde: tag "type")
  const p = object as Record<string, unknown>;
  const expiry = typeof p.expiry === "string" ? `; ${expiryWords(p.expiry)}` : "";
  if (p.type === "command") {
    const exit = typeof p.expected_exit === "object" && p.expected_exit ? `exit ${(p.expected_exit as { code: number }).code}` : "a non-zero exit";
    const out = p.output as { kind: string; text?: string; pattern?: string } | undefined;
    const outText = out ? (out.kind === "contains" ? ` and output containing "${out.text}"` : out.kind === "regex" ? ` and output matching /${out.pattern}/` : " and the same output as before") : "";
    return `Runs \`${(p.argv as string[]).join(" ")}\` and expects ${exit}${outText}${expiry}.`;
  }
  if (p.type === "source") return `Fetches ${p.url} and expects "${p.expected}"${expiry}.`;
  return "A derivation: the claim follows from its premises by this rule. It has no check of its own; it holds while the premises hold.";
}

function levelText(type: string, level: number) {
  if (type !== "claim") return "evidence (bottom layer)";
  if (level <= 1) return "rests directly on evidence";
  return `${plural(level - 1, "level")} of premises below`;
}

function eventText(z: LogEntry, type: string) {
  const e = z.event as Record<string, unknown>;
  switch (e.kind) {
    case "record":
      return `recorded as #${e.nr}`;
    case "check":
      return `check ${e.ok ? "passed" : "failed"}${type === "source" && e.value != null ? ` (value ${e.value})` : ""}`;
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
  const now = graph.snapshot.now;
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
  const type = graph.nodes.type[selected];
  const ready = k !== null && k.hash === hash;
  const summary = ready && k.type === "claim" ? claimSummary(k, graph, now) : null;
  const ev = ready && k.type !== "claim" ? k.evidence_info[0] : null;
  const below = ready ? causesBelow(k) : [];
  return (
    <aside className="flex h-full flex-col overflow-hidden bg-panel">
      <div className="flex items-start gap-2 px-5 pt-4 pb-3">
        <div className="min-w-0 flex-1">
          <div className="mb-1 flex flex-wrap items-center gap-1.5">
            <Badge>#{graph.nodes.nr[selected]}</Badge>
            <Badge>{type === "claim" ? "claim" : `${type} evidence`}</Badge>
            {playing && (
              <Badge title="Color in the played-back state">
                <Dot f={f} /> then
              </Badge>
            )}
            <Badge style={{ borderColor: ready ? COLORS[COLOR_FROM_NAME[k.color]] : undefined }}>
              {ready && <Dot f={COLOR_FROM_NAME[k.color]} />}
              {playing && "now: "}
              {ready ? k.state : "…"}
            </Badge>
          </div>
          <p className="text-[15px] leading-snug font-medium break-words">{ready ? k.text : graph.nodes.text[selected]}</p>
          <p className="mt-1.5 text-xs text-muted">
            by {authorName(graph.authors[graph.nodes.author[selected]])} ·{" "}
            <span title="Height in the 3D view: the longest chain of premises down to the evidence" className="underline decoration-dotted decoration-1 underline-offset-2">
              {levelText(type, graph.nodes.level[selected])}
            </span>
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
        {ready && (
          <>
            <div className="border-t px-5 py-3.5" data-testid="summary">
              {summary && <p className="leading-snug">{summary.text}</p>}
              {ev && (
                <>
                  <p className="leading-snug first-letter:uppercase">
                    {evidenceStatus(ev, now)}.
                  </p>
                  <p className="mt-1.5 text-xs text-muted break-words">{evidenceWhat(k.object)}</p>
                </>
              )}
              {summary?.next && (
                <p className="mt-2 text-xs text-muted">
                  Next: <code className="rounded border bg-background px-1.5 py-0.5 text-foreground">{summary.next}</code>
                </p>
              )}
            </div>
            {below.length > 0 && (
              <Section title={`Root causes (${below.length})`}>
                <ul>
                  {below.map((r) => (
                    <Cause key={r.hash} r={r} graph={graph} now={now} onSelect={onSelect} />
                  ))}
                </ul>
                {k.why?.premises_with_problems && k.why.premises_with_problems.length > 0 && (
                  <details className="mt-2">
                    <summary className="cursor-pointer text-xs text-muted select-none hover:text-foreground">How it propagates</summary>
                    <ul className="mt-1">
                      <Why k={k.why} graph={graph} onSelect={onSelect} />
                    </ul>
                  </details>
                )}
              </Section>
            )}
            {k.type === "claim" && (
              <Section title="Rests on">
                {k.premises.length + k.evidence_info.length === 0 && <p className="text-muted">nothing yet: no premises and no evidence</p>}
                <ul className="space-y-0.5">
                  {k.premises.map((i) => (
                    <ClaimLine key={i} i={i} graph={graph} colors={colors} onSelect={onSelect} note="premise" />
                  ))}
                  {k.evidence_info.map((e) => (
                    <EvidenceLine key={e.hash} e={e} graph={graph} now={now} onSelect={onSelect} />
                  ))}
                </ul>
              </Section>
            )}
            <Section title={k.type === "claim" ? "Depends on this" : "Backs the claim"}>
              {k.type === "claim" && (
                <p className="mb-1 text-muted">
                  {k.dependents === 0
                    ? "No claim depends on this yet."
                    : `${plural(k.dependents, "claim")} ${k.dependents === 1 ? "depends" : "depend"} on this${k.dependents > k.conclusions.length ? ` (${k.conclusions.length} directly)` : ""}.`}
                </p>
              )}
              <ul className="space-y-0.5">
                {k.conclusions.slice(0, 200).map((i) => (
                  <ClaimLine key={i} i={i} graph={graph} colors={colors} onSelect={onSelect} />
                ))}
                {k.conclusions.length > 200 && <li className="text-muted">… and {k.conclusions.length - 200} more</li>}
              </ul>
            </Section>
            <Fold title={`History (${k.history.length})`}>
              <ol className="space-y-1 text-xs">
                {k.history.map((h) => (
                  <li key={h.index}>
                    <When iso={h.entry.time} now={now} /> · {authorName(h.entry.author)} via {h.entry.channel}: {eventText(h.entry, k.type)}
                  </li>
                ))}
              </ol>
            </Fold>
            <Fold title="Raw object">
              <p className="mb-1 font-mono text-xs break-all text-muted">{k.hash}</p>
              <pre className="max-h-64 overflow-auto rounded-lg border bg-background p-2.5 text-xs whitespace-pre-wrap">{JSON.stringify(k.object, null, 2)}</pre>
            </Fold>
          </>
        )}
      </div>
    </aside>
  );
}
