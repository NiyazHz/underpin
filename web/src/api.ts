// Types and requests of the read-only JSON API of `underpin serve` (see src/serve/mod.rs).

export type Grouping = "author" | "source" | "topic";

export interface Graph {
  /** observations: number of commands the hook observed (a count only, never their output) */
  snapshot: { lines: number; observations: number; now: string; replay: boolean };
  groups: string[];
  authors: string[];
  nodes: {
    hash: string[];
    nr: number[];
    type: ("claim" | "command" | "source" | "derivation")[];
    text: string[];
    color: number[];
    level: number[];
    group: number[];
    author: number[];
    line: number[];
    time: string[];
  };
  edges: number[];
  pos: number[];
}

export interface Focus {
  center: number;
  nodes: number[];
  edges: number[];
  pos: number[];
}

export interface WhyNode {
  nr: number;
  hash: string;
  text?: string;
  color?: string;
  reasons?: string[];
  see_above?: boolean;
  premises_with_problems?: WhyNode[];
}

export interface LogEntry {
  time: string;
  author: string;
  channel: string;
  event: { kind: string; [k: string]: unknown };
}

export interface Retraction {
  time: string;
  author: string;
  reason: string;
}

/** One piece of evidence with its current status (server: serve/data.rs `evidence_info`). */
export interface EvidenceInfo {
  nr: number;
  hash: string;
  kind: "command" | "source" | "derivation";
  label: string;
  status: "ok" | "derived" | "unchecked" | "failed" | "expired" | "files_changed" | "retracted";
  expiry: string;
  expires: string | null;
  checked: string | null;
  last_ok: string | null;
  value: string | null;
  expected: string;
  files: string | null;
  retraction: Retraction | null;
}

/** A claim with a problem of its own below (or at) the selected claim. */
export interface RootCause {
  nr: number;
  hash: string;
  text: string;
  color: string;
  state: string;
  retraction: Retraction | null;
  /** only the evidence that is not fine */
  evidence: EvidenceInfo[];
}

export interface NodeDetail {
  evidence_info: EvidenceInfo[];
  root_causes: RootCause[];
  /** claims that depend on this node, directly or further up */
  dependents: number;
  index: number;
  hash: string;
  nr: number;
  type: string;
  text: string;
  object: unknown;
  color: string;
  state: string;
  reasons: string[];
  why: WhyNode | null;
  premises: number[];
  evidence: number[];
  conclusions: number[];
  author: string;
  history: { index: number; entry: LogEntry }[];
}

export interface Step {
  until: number;
  time: string;
  author: string;
  kinds: string[];
  changes: [number, number][];
}

export interface Timeline {
  lines: number;
  steps: Step[];
  note: string;
}

async function get<T>(path: string): Promise<T> {
  const r = await fetch(path, { headers: { Accept: "application/json" } });
  if (!r.ok) {
    let m = `${r.status}`;
    try {
      m = (await r.json()).error ?? m;
    } catch {
      /* not JSON */
    }
    throw new Error(m);
  }
  return r.json() as Promise<T>;
}

const q = encodeURIComponent;
export const api = {
  graph: (g: Grouping) => get<Graph>(`/api/graph?group=${g}`),
  focus: (id: string, depth: number) => get<Focus>(`/api/focus?id=${q(id)}&depth=${depth}`),
  node: (id: string) => get<NodeDetail>(`/api/node?id=${q(id)}`),
  timeline: () => get<Timeline>("/api/timeline"),
};

/** Color codes as on the server: 0 green, 1 amber, 2 grey, 3 red, 255 not recorded yet. Values live in index.css. */
export const COLOR_VARS = ["--s-green", "--s-amber", "--s-grey", "--s-red"];
export const COLORS = COLOR_VARS.map((v) => `var(${v})`);

/** Value of a CSS color variable as sRGB 0..1 (for WebGL); #rrggbb only. */
export function cssColor(name: string, fallback = "#808080"): [number, number, number] {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const hex = /^#[0-9a-f]{6}$/i.test(v) ? v : fallback;
  return [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16) / 255) as [number, number, number];
}
export const COLOR_NAMES = ["verified", "stale/at-risk", "unsupported", "retracted/refuted"];
export const COLOR_FROM_NAME: Record<string, number> = { green: 0, amber: 1, grey: 2, red: 3 };
