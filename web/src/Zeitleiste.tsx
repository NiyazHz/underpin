// Untere Leiste: im Live-Modus Filter nach Zeitraum, im Abspielmodus Steuerung der Zeitleiste.
import { Pause, Play, Radio, SkipBack, SkipForward } from "lucide-react";
import type { Graph, Zeitleiste as ZL } from "./api";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";

export interface Abspiel {
  zl: ZL;
  schritt: number;
  laeuft: boolean;
  tempo: number;
}

interface Props {
  graph: Graph;
  abspiel: Abspiel | null;
  zeitraum: [number, number];
  setZeitraum: (z: [number, number]) => void;
  starte: () => void;
  setAbspiel: (f: (a: Abspiel) => Abspiel) => void;
  beende: () => void;
  laedt: boolean;
}

const ARTEN: Record<string, string> = {
  buchung: "Buchung",
  pruefung: "Prüfung",
  fehlpruefung: "Prüfung fehlgeschlagen",
  storno: "Storno",
  beobachtung: "Beobachtung",
  anheften: "Anheften",
};

function zusammenfassung(arten: string[]) {
  const z: Record<string, number> = {};
  for (const a of arten) z[a] = (z[a] ?? 0) + 1;
  return Object.entries(z)
    .map(([a, n]) => (n > 1 ? `${n}× ${ARTEN[a] ?? a}` : (ARTEN[a] ?? a)))
    .join(", ");
}

/** Buchungszeit des ersten Knotens ab dieser Log-Zeile (für die Zeitraum-Beschriftung). */
function zeitBei(graph: Graph, zeile: number) {
  const z = graph.knoten.zeile;
  for (let i = 0; i < z.length; i++) if (z[i] >= zeile) return graph.knoten.zeit[i].slice(0, 16).replace("T", " ");
  return "Ende";
}

export default function Zeitleiste({ graph, abspiel, zeitraum, setZeitraum, starte, setAbspiel, beende, laedt }: Props) {
  const max = Math.max(graph.stand.zeilen - 1, 0);
  if (!abspiel)
    return (
      <div className="flex flex-wrap items-center gap-3 border-t bg-panel px-4 py-2.5 text-xs">
        <Button size="sm" variant="outline" onClick={starte} disabled={laedt || graph.stand.zeilen === 0} title="Log von Anfang an abspielen">
          <Play /> Zeitleiste
        </Button>
        <span className="text-muted">Gebucht in</span>
        <Slider className="max-w-md min-w-40 flex-1" min={0} max={max} step={1} value={zeitraum} onValueChange={(v) => setZeitraum([v[0], v[1]])} />
        <span className="text-muted tabular-nums">
          {zeitraum[0] === 0 && zeitraum[1] >= max ? "ganzes Log" : `${zeitBei(graph, zeitraum[0])} bis ${zeitBei(graph, zeitraum[1])}`}
        </span>
      </div>
    );

  const s = abspiel.zl.schritte;
  const akt = s[abspiel.schritt];
  return (
    <div className="flex flex-wrap items-center gap-2 border-t bg-panel px-4 py-2.5 text-xs">
      <Button size="icon" variant="outline" title="Zum Anfang" onClick={() => setAbspiel((a) => ({ ...a, schritt: 0, laeuft: false }))}>
        <SkipBack />
      </Button>
      <Button size="icon" title={abspiel.laeuft ? "Pause (Leertaste)" : "Abspielen (Leertaste)"} onClick={() => setAbspiel((a) => ({ ...a, laeuft: !a.laeuft, schritt: a.schritt >= s.length - 1 ? 0 : a.schritt }))}>
        {abspiel.laeuft ? <Pause /> : <Play />}
      </Button>
      <Button size="icon" variant="outline" title="Ein Schritt vor" onClick={() => setAbspiel((a) => ({ ...a, laeuft: false, schritt: Math.min(a.schritt + 1, s.length - 1) }))}>
        <SkipForward />
      </Button>
      <select
        className="h-8 rounded-md border bg-panel px-1"
        value={abspiel.tempo}
        onChange={(e) => setAbspiel((a) => ({ ...a, tempo: Number(e.target.value) }))}
        title="Schritte pro Sekunde"
      >
        {[1, 2, 5, 10, 30, 100].map((t) => (
          <option key={t} value={t}>
            {t}/s
          </option>
        ))}
      </select>
      <Slider className="min-w-40 flex-1" min={0} max={s.length - 1} step={1} value={[abspiel.schritt]} onValueChange={(v) => setAbspiel((a) => ({ ...a, schritt: v[0], laeuft: false }))} />
      <span className="min-w-56 text-muted tabular-nums">
        Schritt {abspiel.schritt + 1}/{s.length} · {akt.zeit} · {akt.autor} · {zusammenfassung(akt.arten)}
      </span>
      <Button size="sm" variant="outline" onClick={beende} title="Zurück zum aktuellen Stand">
        <Radio /> Live
      </Button>
      <span className="basis-full text-muted">{abspiel.zl.hinweis}</span>
    </div>
  );
}
