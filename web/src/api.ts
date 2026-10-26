// Typen und Abrufe der lesenden JSON-API von `quipu serve` (siehe src/serve/mod.rs).

export type Gruppierung = "autor" | "quelle" | "art";

export interface Graph {
  stand: { zeilen: number; jetzt: string; rueckspiel: boolean };
  gruppen: string[];
  autoren: string[];
  knoten: {
    hash: string[];
    nr: number[];
    typ: ("aussage" | "befehl" | "quelle" | "ableitung")[];
    text: string[];
    farbe: number[];
    ebene: number[];
    gruppe: number[];
    autor: number[];
    zeile: number[];
    zeit: string[];
  };
  kanten: number[];
  pos: number[];
}

export interface Fokus {
  mitte: number;
  knoten: number[];
  kanten: number[];
  pos: number[];
}

export interface WhyKnoten {
  nr: number;
  hash: string;
  text?: string;
  farbe?: string;
  gruende?: string[];
  siehe_oben?: boolean;
  grundlagen_mit_problem?: WhyKnoten[];
}

export interface LogZeile {
  zeit: string;
  autor: string;
  erfasst_durch: string;
  ereignis: { art: string; [k: string]: unknown };
}

export interface Knoten {
  index: number;
  hash: string;
  nr: number;
  typ: string;
  text: string;
  objekt: unknown;
  farbe: string;
  zustand: string;
  gruende: string[];
  why: WhyKnoten | null;
  grundlagen: number[];
  belege: number[];
  folgerungen: number[];
  autor: string;
  historie: { index: number; zeile: LogZeile }[];
}

export interface Schritt {
  bis: number;
  zeit: string;
  autor: string;
  arten: string[];
  aenderungen: [number, number][];
}

export interface Zeitleiste {
  zeilen: number;
  schritte: Schritt[];
  hinweis: string;
}

async function hole<T>(pfad: string): Promise<T> {
  const r = await fetch(pfad, { headers: { Accept: "application/json" } });
  if (!r.ok) {
    let m = `${r.status}`;
    try {
      m = (await r.json()).fehler ?? m;
    } catch {
      /* kein JSON */
    }
    throw new Error(m);
  }
  return r.json() as Promise<T>;
}

const q = encodeURIComponent;
export const api = {
  graph: (g: Gruppierung) => hole<Graph>(`/api/graph?gruppe=${g}`),
  fokus: (id: string, tiefe: number) => hole<Fokus>(`/api/fokus?id=${q(id)}&tiefe=${tiefe}`),
  knoten: (id: string) => hole<Knoten>(`/api/knoten?id=${q(id)}`),
  zeitleiste: () => hole<Zeitleiste>("/api/zeitleiste"),
};

/** Farbcodes wie im Server: 0 grün, 1 gelb, 2 grau, 3 rot, 255 noch nicht gebucht. Werte stehen in index.css. */
export const FARBVARS = ["--z-gruen", "--z-gelb", "--z-grau", "--z-rot"];
export const FARBEN = FARBVARS.map((v) => `var(${v})`);

/** Wert einer CSS-Farbvariable als sRGB 0..1 (für WebGL); nur #rrggbb. */
export function cssFarbe(name: string, ersatz = "#808080"): [number, number, number] {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  const hex = /^#[0-9a-f]{6}$/i.test(v) ? v : ersatz;
  return [1, 3, 5].map((k) => parseInt(hex.slice(k, k + 2), 16) / 255) as [number, number, number];
}
export const FARBNAMEN = ["gültig", "fällig/gefährdet", "unbelegt", "storniert/widerlegt"];
export const FARBE_AUS_NAME: Record<string, number> = { gruen: 0, gelb: 1, grau: 2, rot: 3 };
