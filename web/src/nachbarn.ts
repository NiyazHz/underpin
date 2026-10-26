// Nachbarschaft im Graphen: Kante e verbindet kanten[2e] (Grundlage/Beleg) mit kanten[2e+1] (Folgerung/Aussage).
import type { Graph } from "./api";

export interface Nachbarn {
  /** Kanten-Indizes je Knoten: rein = von Grundlagen, raus = zu Folgerungen. */
  rein: number[][];
  raus: number[][];
}

export function nachbarn(g: Graph): Nachbarn {
  const n = g.knoten.nr.length;
  const rein: number[][] = Array.from({ length: n }, () => []);
  const raus: number[][] = Array.from({ length: n }, () => []);
  for (let e = 0; 2 * e < g.kanten.length; e++) {
    raus[g.kanten[2 * e]].push(e);
    rein[g.kanten[2 * e + 1]].push(e);
  }
  return { rein, raus };
}

/** Alle Grundlagen (abwärts) und Folgerungen (aufwärts) eines Knotens. */
export function umfeld(g: Graph, nb: Nachbarn, i: number): Set<number> {
  const drin = new Set([i]);
  for (const [r, ende] of [
    [nb.rein, 0],
    [nb.raus, 1],
  ] as const) {
    const stapel = [i];
    while (stapel.length)
      for (const e of r[stapel.pop()!]) {
        const j = g.kanten[2 * e + ende];
        if (!drin.has(j)) (drin.add(j), stapel.push(j));
      }
  }
  return drin;
}

/** why-Pfad: Kanten von nicht grünen Grundlagen/Belegen hinab, ausgehend von einem nicht grünen Knoten. */
export function whyKanten(g: Graph, nb: Nachbarn, farben: Uint8Array, i: number): Set<number> {
  const aus = new Set<number>();
  const schlecht = (j: number) => farben[j] !== 0 && farben[j] !== 255;
  if (!schlecht(i)) return aus;
  const besucht = new Set([i]);
  const stapel = [i];
  while (stapel.length)
    for (const e of nb.rein[stapel.pop()!]) {
      const a = g.kanten[2 * e];
      if (!schlecht(a)) continue;
      aus.add(e);
      if (!besucht.has(a)) (besucht.add(a), stapel.push(a));
    }
  return aus;
}
