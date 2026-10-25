// Oberfläche von `quipu serve`: Kopfzeile (Zähler/Filter, Suche, Gruppierung, Ansicht), Szene, Seitenleiste, Zeitleiste.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Box, Network } from "lucide-react";
import { api, FARBEN, FARBNAMEN, type Graph, type Gruppierung } from "./api";
import Szene3D, { type Puls } from "./Szene3D";
import Szene2D from "./Szene2D";
import Seitenleiste from "./Seitenleiste";
import Zeitleiste, { type Abspiel } from "./Zeitleiste";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { cn } from "@/lib/utils";

const FPS = new URLSearchParams(location.search).has("fps");

/** Alle Grundlagen (abwärts) und Folgerungen (aufwärts) eines Knotens. */
function umfeld(g: Graph, i: number): Set<number> {
  const n = g.knoten.nr.length;
  const unten: number[][] = Array.from({ length: n }, () => []);
  const oben: number[][] = Array.from({ length: n }, () => []);
  for (let e = 0; e < g.kanten.length; e += 2) {
    unten[g.kanten[e + 1]].push(g.kanten[e]);
    oben[g.kanten[e]].push(g.kanten[e + 1]);
  }
  const drin = new Set([i]);
  for (const r of [unten, oben]) {
    const stapel = [i];
    while (stapel.length) for (const j of r[stapel.pop()!]) if (!drin.has(j)) (drin.add(j), stapel.push(j));
  }
  return drin;
}

export default function App() {
  const [gruppe, setGruppe] = useState<Gruppierung>("autor");
  const [graph, setGraph] = useState<Graph | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const [live, setLive] = useState(false);
  const [ansicht, setAnsicht] = useState<"3d" | "2d">("3d");
  const [auswahl, setAuswahl] = useState<number | null>(null);
  const [flug, setFlug] = useState<{ i: number; n: number } | null>(null);
  const [hover, setHover] = useState<{ i: number; x: number; y: number } | null>(null);
  const [suche, setSuche] = useState("");
  const [farbFilter, setFarbFilter] = useState([true, true, true, true]);
  const [autor, setAutor] = useState(-1);
  const [zeitraum, setZeitraum] = useState<[number, number]>([0, Number.MAX_SAFE_INTEGER]);
  const [abspiel, setAbspielRoh] = useState<Abspiel | null>(null);
  const [laedtZl, setLaedtZl] = useState(false);
  const sucheRef = useRef<HTMLInputElement>(null);

  const laden = useCallback(() => {
    api
      .graph(gruppe)
      .then((g) => (setGraph(g), setFehler(null)))
      .catch((e) => setFehler(String(e.message)));
  }, [gruppe]);
  useEffect(laden, [laden]);

  // Live-Updates: der Server meldet Log-Änderungen (und jede Minute einen Takt für zeitlichen Verfall)
  useEffect(() => {
    const es = new EventSource("/api/ereignisse");
    let t: ReturnType<typeof setTimeout> | undefined;
    const neu = () => (clearTimeout(t), (t = setTimeout(laden, 250)));
    es.addEventListener("stand", neu);
    es.addEventListener("takt", neu);
    es.onopen = () => setLive(true);
    es.onerror = () => setLive(false);
    return () => (es.close(), clearTimeout(t));
  }, [laden]);

  const n = graph?.knoten.nr.length ?? 0;
  const hashAuswahl = auswahl !== null && graph ? graph.knoten.hash[auswahl] : null;

  // Abspielen: Farben aus den Änderungen der Schritte 0..schritt. Beim Schritt um eins vor läuft der
  // Farbwechsel als Welle nach Ebene von unten nach oben (Puls); berechnet im selben Durchlauf, damit nichts aufblitzt.
  const kumuliert = useRef<{ zl: unknown; schritt: number; farben: Uint8Array } | null>(null);
  const { farben, puls } = useMemo((): { farben: Uint8Array; puls: Puls | null } => {
    if (!graph) return { farben: new Uint8Array(), puls: null };
    if (!abspiel) return { farben: Uint8Array.from(graph.knoten.farbe), puls: null };
    let k = kumuliert.current;
    if (!k || k.zl !== abspiel.zl || k.schritt > abspiel.schritt || k.farben.length !== n)
      k = { zl: abspiel.zl, schritt: -1, farben: new Uint8Array(n).fill(255) };
    const f = Uint8Array.from(k.farben);
    for (let s = k.schritt + 1; s <= abspiel.schritt; s++) for (const [i, c] of abspiel.zl.schritte[s].aenderungen) if (i < n) f[i] = c;
    let p: Puls | null = null;
    const aend = abspiel.zl.schritte[abspiel.schritt].aenderungen.filter(([i]) => i < n);
    if (abspiel.schritt === k.schritt + 1 && aend.length > 0) {
      const e0 = Math.min(...aend.map(([i]) => graph.knoten.ebene[i]));
      const t0 = performance.now();
      const takt = Math.min(140, 1000 / abspiel.tempo / 4);
      const start = new Map<number, number>();
      const alt = new Map<number, number>();
      for (const [i] of aend) {
        start.set(i, t0 + Math.min(graph.knoten.ebene[i] - e0, 12) * takt);
        alt.set(i, k.farben[i]);
      }
      p = { knoten: aend.map(([i]) => i), start, alt, ende: Math.max(...start.values()) + 900 };
    }
    kumuliert.current = { zl: abspiel.zl, schritt: abspiel.schritt, farben: f };
    return { farben: f, puls: p };
  }, [graph, abspiel?.zl, abspiel?.schritt, n]);

  const setAbspiel = useCallback((f: (a: Abspiel) => Abspiel) => setAbspielRoh((a) => (a ? f(a) : a)), []);
  useEffect(() => {
    if (!abspiel?.laeuft) return;
    const t = setInterval(
      () => setAbspiel((a) => (a.schritt >= a.zl.schritte.length - 1 ? { ...a, laeuft: false } : { ...a, schritt: a.schritt + 1 })),
      1000 / abspiel.tempo,
    );
    return () => clearInterval(t);
  }, [abspiel?.laeuft, abspiel?.tempo, setAbspiel]);
  const starte = () => {
    setLaedtZl(true);
    api
      .zeitleiste()
      .then((zl) => setAbspielRoh({ zl, schritt: 0, laeuft: true, tempo: zl.schritte.length > 300 ? 30 : 5 }))
      .catch((e) => setFehler(String(e.message)))
      .finally(() => setLaedtZl(false));
  };

  const bis = abspiel ? abspiel.zl.schritte[abspiel.schritt].bis : Infinity;
  const sichtbar = useMemo(() => {
    const s = new Uint8Array(n);
    if (!graph) return s;
    const k = graph.knoten;
    for (let i = 0; i < n; i++) {
      const f = farben[i];
      s[i] = +(f !== 255 && farbFilter[f] && (autor < 0 || k.autor[i] === autor) && k.zeile[i] >= zeitraum[0] && k.zeile[i] <= zeitraum[1] && k.zeile[i] < bis);
    }
    return s;
  }, [graph, n, farben, farbFilter, autor, zeitraum, bis]);

  const treffer = useMemo(() => {
    const q = suche.trim().toLowerCase();
    if (!graph || !q) return [];
    const k = graph.knoten;
    const nr = q.startsWith("#") ? Number(q.slice(1)) : NaN;
    const aus: number[] = [];
    for (let i = 0; i < n && aus.length < 500; i++)
      if (sichtbar[i] && (k.nr[i] === nr || k.text[i].toLowerCase().includes(q) || k.hash[i].startsWith(q))) aus.push(i);
    return aus;
  }, [graph, n, suche, sichtbar]);

  const hervor = useMemo(() => {
    if (suche.trim()) return new Set(treffer);
    if (auswahl !== null && graph) return umfeld(graph, auswahl);
    return null;
  }, [suche, treffer, auswahl, graph]);

  const waehle = useCallback((i: number) => setAuswahl(i), []);
  const fokus = useCallback((i: number) => (setAuswahl(i), setFlug((f) => ({ i, n: (f?.n ?? 0) + 1 }))), []);

  useEffect(() => {
    const t = (e: KeyboardEvent) => {
      const imFeld = (e.target as HTMLElement).tagName === "INPUT";
      if (e.key === "/" && !imFeld) (e.preventDefault(), sucheRef.current?.focus());
      else if (e.key === "Escape") (setSuche(""), setAuswahl(null), sucheRef.current?.blur());
      else if (e.key === " " && !imFeld && abspiel) (e.preventDefault(), setAbspiel((a) => ({ ...a, laeuft: !a.laeuft })));
    };
    window.addEventListener("keydown", t);
    return () => window.removeEventListener("keydown", t);
  }, [abspiel, setAbspiel]);

  // Auswahl über neue Stände hinweg am Hash festhalten
  useEffect(() => {
    if (graph && hashAuswahl && graph.knoten.hash[auswahl!] !== hashAuswahl) {
      const i = graph.knoten.hash.indexOf(hashAuswahl);
      setAuswahl(i >= 0 ? i : null);
    }
  }, [graph]);

  if (!graph)
    return <div className="flex h-full items-center justify-center text-muted">{fehler ? `Fehler: ${fehler}` : "lädt Graph …"}</div>;

  const zaehler = [0, 0, 0, 0];
  for (let i = 0; i < n; i++) if (farben[i] !== 255 && graph.knoten.typ[i] === "aussage") zaehler[farben[i]]++;

  return (
    <div className="flex h-full flex-col">
      <header className="flex flex-wrap items-center gap-x-3 gap-y-2 border-b bg-panel px-4 py-2">
        <b className="text-base">quipu</b>
        <span className={cn("size-2 rounded-full", live ? "bg-green-600" : "bg-neutral-400")} title={live ? "live verbunden" : "nicht verbunden"} />
        <div className="flex flex-wrap gap-1" title="Aussagen je Zustand; klicken blendet aus/ein">
          {FARBNAMEN.map((name, f) => (
            <button
              key={f}
              onClick={() => setFarbFilter((ff) => ff.map((x, k) => (k === f ? !x : x)))}
              className={cn("flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-xs", !farbFilter[f] && "opacity-40 line-through")}
            >
              <span className="size-2.5 rounded-full" style={{ background: FARBEN[f] }} />
              {name} <span className="tabular-nums">{zaehler[f]}</span>
            </button>
          ))}
        </div>
        <div className="relative min-w-48 flex-1">
          <Input ref={sucheRef} placeholder="Suche: Text, #n oder Hash  ( / )" value={suche} onChange={(e) => setSuche(e.target.value)} />
          {suche.trim() && (
            <ul className="absolute z-20 mt-1 max-h-80 w-full overflow-y-auto rounded-md border bg-panel text-sm shadow-lg">
              {treffer.length === 0 && <li className="px-3 py-2 text-muted">kein Treffer</li>}
              {treffer.slice(0, 50).map((i) => (
                <li key={i}>
                  <button className="flex w-full items-start gap-2 px-3 py-1.5 text-left hover:bg-accent" onClick={() => (fokus(i), setSuche(""))}>
                    <span className="mt-1.5 size-2.5 shrink-0 rounded-full" style={{ background: FARBEN[farben[i]] }} />
                    <span>
                      <span className="text-muted">#{graph.knoten.nr[i]}</span> {graph.knoten.text[i]}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
        <select className="h-8 rounded-md border bg-panel px-1 text-sm" value={autor} onChange={(e) => setAutor(Number(e.target.value))} title="Agent">
          <option value={-1}>alle Agenten</option>
          {graph.autoren.map((a, i) => (
            <option key={i} value={i}>
              {a}
            </option>
          ))}
        </select>
        <select className="h-8 rounded-md border bg-panel px-1 text-sm" value={gruppe} onChange={(e) => setGruppe(e.target.value as Gruppierung)} title="Gruppierung in der Ebene (3D)">
          <option value="autor">gruppiert nach Agent</option>
          <option value="quelle">nach Quelle</option>
          <option value="art">nach Thema</option>
        </select>
        <div className="flex rounded-md border">
          <Button variant={ansicht === "3d" ? "default" : "ghost"} size="sm" onClick={() => setAnsicht("3d")} title="3D-Überblick">
            <Box /> 3D
          </Button>
          <Button variant={ansicht === "2d" ? "default" : "ghost"} size="sm" onClick={() => setAnsicht("2d")} title="2D: Grundlagen und Folgerungen der Auswahl">
            <Network /> 2D
          </Button>
        </div>
      </header>
      {fehler && <div className="bg-red-100 px-4 py-1 text-sm text-red-800">Fehler: {fehler}</div>}
      <main className="flex min-h-0 flex-1 flex-col md:flex-row">
        <div className="relative min-h-0 flex-1">
          {ansicht === "3d" ? (
            <Szene3D graph={graph} farben={farben} sichtbar={sichtbar} auswahl={auswahl} hervor={hervor} puls={puls} flug={flug} fps={FPS} passung={gruppe} onWaehle={waehle} onFokus={fokus} onHover={setHover} />
          ) : (
            <Szene2D graph={graph} farben={farben} sichtbar={sichtbar} auswahl={auswahl} onWaehle={waehle} onFokus={fokus} />
          )}
          {ansicht === "3d" && (
            <div className="pointer-events-none absolute bottom-2 left-2 text-xs text-muted">
              Ebenen: Belege unten, Folgerungen oben · Klick wählt, Doppelklick zentriert · Ziehen dreht, Rad zoomt
            </div>
          )}
        </div>
        {auswahl !== null && (
          <div className="h-[45%] border-t md:h-auto md:w-[400px] md:border-t-0 md:border-l">
            <Seitenleiste graph={graph} farben={farben} auswahl={auswahl} abspielen={abspiel !== null} onWaehle={fokus} onFokus={fokus} onSchliessen={() => setAuswahl(null)} />
          </div>
        )}
      </main>
      <Zeitleiste
        graph={graph}
        abspiel={abspiel}
        zeitraum={[zeitraum[0], Math.min(zeitraum[1], Math.max(graph.stand.zeilen - 1, 0))]}
        setZeitraum={(z) => setZeitraum([z[0], z[1] >= graph.stand.zeilen - 1 ? Number.MAX_SAFE_INTEGER : z[1]])}
        starte={starte}
        setAbspiel={setAbspiel}
        beende={() => setAbspielRoh(null)}
        laedt={laedtZl}
      />
      {hover && ansicht === "3d" && sichtbar[hover.i] === 1 && (
        <div className="pointer-events-none fixed z-30 max-w-xs rounded-md border bg-panel px-2 py-1 text-xs shadow" style={{ left: hover.x + 12, top: hover.y + 12 }}>
          <span className="text-muted">#{graph.knoten.nr[hover.i]}</span> {graph.knoten.text[hover.i]}
        </div>
      )}
    </div>
  );
}
