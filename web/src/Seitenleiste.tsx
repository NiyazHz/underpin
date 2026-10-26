// Seitenleiste: Aussage oder Beleg mit Zustand, Gründen, Belegen, why-Baum, Grundlagen/Folgerungen und Historie.
import { useEffect, useState, type ReactNode } from "react";
import { ArrowDown, ArrowUp, Crosshair, X } from "lucide-react";
import { api, FARBE_AUS_NAME, FARBEN, type Graph, type Knoten, type LogZeile, type WhyKnoten } from "./api";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";

interface Props {
  graph: Graph;
  farben: Uint8Array;
  auswahl: number;
  /** Zeitleiste läuft: Farbe aus dem Abspielstand, Zustand und Gründe sind aber die aktuellen. */
  abspielen: boolean;
  onWaehle: (i: number) => void;
  onFokus: (i: number) => void;
  onSchliessen: () => void;
}

function Punkt({ f }: { f: number }) {
  return <span className="inline-block size-2 shrink-0 rounded-full" style={{ background: FARBEN[f === 255 ? 2 : f] }} />;
}

function Abschnitt({ titel, children }: { titel: string; children: ReactNode }) {
  return (
    <section className="border-t px-5 py-3.5">
      <h3 className="mb-2 text-[11px] font-semibold tracking-[0.08em] text-muted uppercase">{titel}</h3>
      {children}
    </section>
  );
}

function Liste({ ids, graph, farben, onWaehle, leer }: { ids: number[]; graph: Graph; farben: Uint8Array; onWaehle: (i: number) => void; leer: string }) {
  if (ids.length === 0) return <p className="text-muted">{leer}</p>;
  return (
    <ul className="space-y-0.5">
      {ids.slice(0, 200).map((i) => (
        <li key={i}>
          <button className="flex w-full items-start gap-2 rounded-md px-1.5 py-1 text-left hover:bg-accent" onClick={() => onWaehle(i)}>
            <span className="mt-1.5">
              <Punkt f={farben[i]} />
            </span>
            <span>
              <span className="text-muted">#{graph.knoten.nr[i]}</span> {graph.knoten.text[i]}
            </span>
          </button>
        </li>
      ))}
      {ids.length > 200 && <li className="text-muted">… und {ids.length - 200} weitere</li>}
    </ul>
  );
}

function Why({ k, graph, onWaehle }: { k: WhyKnoten; graph: Graph; onWaehle: (i: number) => void }) {
  const i = graph.knoten.hash.indexOf(k.hash);
  return (
    <li className="mt-1">
      <button className="flex items-start gap-2 text-left hover:underline" onClick={() => i >= 0 && onWaehle(i)}>
        <span className="mt-1.5">
          <Punkt f={k.farbe ? FARBE_AUS_NAME[k.farbe] : 2} />
        </span>
        <span>
          <span className="text-muted">#{k.nr}</span> {k.siehe_oben ? "(siehe oben)" : k.text}
        </span>
      </button>
      {k.gruende && k.gruende.length > 0 && (
        <ul className="ml-5 list-disc pl-3 text-xs text-muted">
          {k.gruende.map((g, n) => (
            <li key={n}>{g}</li>
          ))}
        </ul>
      )}
      {k.grundlagen_mit_problem && k.grundlagen_mit_problem.length > 0 && (
        <ul className="ml-3 border-l pl-3">
          {k.grundlagen_mit_problem.map((c, n) => (
            <Why key={n} k={c} graph={graph} onWaehle={onWaehle} />
          ))}
        </ul>
      )}
    </li>
  );
}

function ereignisText(z: LogZeile) {
  const e = z.ereignis as Record<string, unknown>;
  switch (e.art) {
    case "buchung":
      return `gebucht als #${e.nr}`;
    case "pruefung":
      return `Prüfung ${e.ok ? "erfolgreich" : "FEHLGESCHLAGEN"}, Wert ${e.wert ?? "–"}`;
    case "storno":
      return `storniert: ${e.grund}`;
    case "anheften":
      return "Beobachtung angeheftet";
    default:
      return String(e.art);
  }
}

export default function Seitenleiste({ graph, farben, auswahl, abspielen, onWaehle, onFokus, onSchliessen }: Props) {
  const [k, setK] = useState<Knoten | null>(null);
  const [fehler, setFehler] = useState<string | null>(null);
  const hash = graph.knoten.hash[auswahl];
  useEffect(() => {
    let ab = false;
    api
      .knoten(hash)
      .then((x) => !ab && (setK(x), setFehler(null)))
      .catch((e) => !ab && setFehler(String(e.message)));
    return () => {
      ab = true;
    };
  }, [hash, graph.stand.zeilen]);

  const f = farben[auswahl];
  return (
    <aside className="flex h-full flex-col overflow-hidden bg-panel">
      <div className="flex items-start gap-2 px-5 pt-4 pb-3">
        <div className="min-w-0 flex-1">
          <div className="mb-1 flex flex-wrap items-center gap-1.5">
            <Badge>#{graph.knoten.nr[auswahl]}</Badge>
            <Badge>{graph.knoten.typ[auswahl]}</Badge>
            {abspielen && (
              <Badge title="Farbe im abgespielten Stand">
                <Punkt f={f} /> damals
              </Badge>
            )}
            <Badge style={{ borderColor: k ? FARBEN[FARBE_AUS_NAME[k.farbe]] : undefined }}>
              {k?.hash === hash && <Punkt f={FARBE_AUS_NAME[k.farbe]} />}
              {abspielen && "heute: "}
              {k?.hash === hash ? k.zustand : "…"}
            </Badge>
          </div>
          <p className="text-[15px] leading-snug font-medium break-words">{k?.hash === hash ? k.text : graph.knoten.text[auswahl]}</p>
          <p className="mt-1.5 text-xs text-muted">
            von {graph.autoren[graph.knoten.autor[auswahl]]} · Ebene {graph.knoten.ebene[auswahl]}
          </p>
        </div>
        <Button variant="ghost" size="icon" title="Im Graphen zentrieren" onClick={() => onFokus(auswahl)}>
          <Crosshair />
        </Button>
        <Button variant="ghost" size="icon" title="Schließen (Esc)" onClick={onSchliessen}>
          <X />
        </Button>
      </div>
      <div className="flex-1 overflow-y-auto pb-4">
        {fehler && <p className="px-5 text-[var(--z-rot)]">Fehler: {fehler}</p>}
        {k && k.hash === hash && (
          <>
            <Abschnitt titel="Gründe">
              {k.gruende.length ? (
                <ul className="list-disc space-y-0.5 pl-4">
                  {k.gruende.map((g, n) => (
                    <li key={n}>{g}</li>
                  ))}
                </ul>
              ) : (
                <p className="text-muted">keine</p>
              )}
            </Abschnitt>
            {k.why && k.why.grundlagen_mit_problem && k.why.grundlagen_mit_problem.length > 0 && (
              <Abschnitt titel="why: Grundlagen mit Problem">
                <ul>
                  {k.why.grundlagen_mit_problem.map((c, n) => (
                    <Why key={n} k={c} graph={graph} onWaehle={onWaehle} />
                  ))}
                </ul>
              </Abschnitt>
            )}
            {k.typ === "aussage" && (
              <Abschnitt titel={`Belege (${k.belege.length})`}>
                <Liste ids={k.belege} graph={graph} farben={farben} onWaehle={onWaehle} leer="kein Beleg" />
              </Abschnitt>
            )}
            {k.typ === "aussage" && (
              <Abschnitt titel={`Grundlagen (${k.grundlagen.length})`}>
                <div className="mb-1 flex items-center gap-1 text-xs text-muted">
                  <ArrowDown className="size-3" /> springe zu Grundlage
                </div>
                <Liste ids={k.grundlagen} graph={graph} farben={farben} onWaehle={onWaehle} leer="keine" />
              </Abschnitt>
            )}
            <Abschnitt titel={k.typ === "aussage" ? `Folgerungen (${k.folgerungen.length})` : "Belegt die Aussage"}>
              <div className="mb-1 flex items-center gap-1 text-xs text-muted">
                <ArrowUp className="size-3" /> {k.typ === "aussage" ? "springe zu Folgerung" : "springe zur Aussage"}
              </div>
              <Liste ids={k.folgerungen} graph={graph} farben={farben} onWaehle={onWaehle} leer="keine" />
            </Abschnitt>
            <Abschnitt titel={`Historie (${k.historie.length})`}>
              <ol className="space-y-1 text-xs">
                {k.historie.map((h) => (
                  <li key={h.index}>
                    <span className="font-mono text-muted">{h.zeile.zeit}</span> {h.zeile.autor} ({h.zeile.erfasst_durch}): {ereignisText(h.zeile)}
                  </li>
                ))}
              </ol>
            </Abschnitt>
            <Abschnitt titel="Objekt">
              <p className="mb-1 font-mono text-xs break-all text-muted">{k.hash}</p>
              <pre className="max-h-64 overflow-auto rounded-lg border bg-background p-2.5 text-xs whitespace-pre-wrap">{JSON.stringify(k.objekt, null, 2)}</pre>
            </Abschnitt>
          </>
        )}
      </div>
    </aside>
  );
}
