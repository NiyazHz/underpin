// Neighborhood in the graph: edge e connects edges[2e] (premise/evidence) with edges[2e+1] (conclusion/claim).
import type { Graph } from "./api";

export interface Neighbors {
  /** Edge indices per node: incoming = from premises, outgoing = to conclusions. */
  incoming: number[][];
  outgoing: number[][];
}

export function neighbors(g: Graph): Neighbors {
  const n = g.nodes.nr.length;
  const incoming: number[][] = Array.from({ length: n }, () => []);
  const outgoing: number[][] = Array.from({ length: n }, () => []);
  for (let e = 0; 2 * e < g.edges.length; e++) {
    outgoing[g.edges[2 * e]].push(e);
    incoming[g.edges[2 * e + 1]].push(e);
  }
  return { incoming, outgoing };
}

/** All premises (downwards) and conclusions (upwards) of a node. */
export function surroundings(g: Graph, nb: Neighbors, i: number): Set<number> {
  const inside = new Set([i]);
  for (const [r, end] of [
    [nb.incoming, 0],
    [nb.outgoing, 1],
  ] as const) {
    const stack = [i];
    while (stack.length)
      for (const e of r[stack.pop()!]) {
        const j = g.edges[2 * e + end];
        if (!inside.has(j)) (inside.add(j), stack.push(j));
      }
  }
  return inside;
}

/** why path: edges down through premises/evidence that are not green, starting from a node that is not green. */
export function whyEdges(g: Graph, nb: Neighbors, colors: Uint8Array, i: number): Set<number> {
  const out = new Set<number>();
  const bad = (j: number) => colors[j] !== 0 && colors[j] !== 255;
  if (!bad(i)) return out;
  const visited = new Set([i]);
  const stack = [i];
  while (stack.length)
    for (const e of nb.incoming[stack.pop()!]) {
      const a = g.edges[2 * e];
      if (!bad(a)) continue;
      out.add(e);
      if (!visited.has(a)) (visited.add(a), stack.push(a));
    }
  return out;
}
