# Demo 2 – Vorgaben (vorregistriert)

Stand 24.10.2026. Konkretisiert `docs/VORGABEN-v0.1.md` §5 „Demo 2“. Diese Datei, `projekt/`, `prompt.md`, `lauf.sh`,
`aendern.py` und `auswerten.py` werden vor der Agentensitzung committet; `wahrheit.json` nach der Sitzung und vor den Änderungen.

## Frage

Hilft quipu in einer Coding-Sitzung, wo sich selten und gezielt etwas ändert? Konkret: Markiert es nach einer Codeänderung
die Aussagen, die falsch geworden sind, und wie viele Fehlalarme räumt `audit` ohne menschliches Zutun wieder ab?

## Aufbau

- **Projekt:** `projekt/`, ein selbst geschriebenes Kassenmodul (Python, nur Standardbibliothek): Preise (Steuer, Rabatt bis 30 %,
  Rundung), Warenkorb, Gutscheincodes, Kommandozeile. 9 Tests in 3 Dateien.
- **Sitzung:** ein Lauf von Claude Code (isolierte Konfiguration `~/.quipu-spike-claude`, Hooks und MCP aus `lauf.sh`),
  Auftrag in `prompt.md`: 8–15 Aussagen über das Verhalten buchen, mit Beobachtungen belegen und Dateien angeben,
  mindestens eine negative Aussage, Ableitungen wo sinnvoll. Der Agent ändert keinen Code.
  Erlaubt sind nur Lesen und die beiden Befehlsformen `uv run --no-project python -m unittest …` und `… -m kasse …`.
- **Änderungen** (`aendern.py`), jede auf einer eigenen Kopie von Projekt und Buch nach der Sitzung:
  1. **Bruch:** `MAX_RABATT` 30 → 50 in `kasse/preise.py`. Rabatte von 31–50 % gehen dann durch, `test_rabatt_grenze` schlägt fehl.
  2. **Neutral:** ein Kommentar in `kasse/gutschein.py`.
  3. **Refactoring:** die Summenschleife in `kasse/warenkorb.py` wird durch `sum()` ersetzt, gleiches Verhalten.
- Nach jeder Änderung: `status`, dann `audit` (ohne `--ja`; geprüft wird, was in `.quipu/erlaubt` steht), dann `status`.

## Wahrheit

- Neutral und Refactoring ändern kein Verhalten: Alle Aussagen bleiben wahr (die Tests bestätigen das, siehe `aendern.py`-Probe).
- Für den Bruch lege ich **nach der Sitzung und vor den Änderungen** in `wahrheit.json` fest, welche Aussagen falsch werden.
  Regel: Eine Aussage ist falsch, wenn ihr Wortlaut für den geänderten Code nicht mehr zutrifft. Ich urteile nur nach dem Text,
  nicht nach den Belegen. Grenzfälle werden einzeln begründet.

## Kennzahlen je Änderung

- markiert vor `audit` (gelb oder rot), davon wahr (Fehlalarm vor `audit`)
- nach `audit`: rot, wieder grün, weiter gelb (z. B. nicht prüfbar)
- **verpasst:** falsch, aber weder vor noch nach `audit` markiert
- Prüfaufwand: Prüfungen von `audit` gegen die Zahl aller Befehlsbelege
- Hook-Abdeckung: ausgeführte Bash-Aufrufe laut Sitzungsprotokoll gegen Beobachtungen im Buch

## Vorhersagen

1. **Bruch:** verpasst = 0, und jede falsch gewordene Aussage ist nach `audit` rot oder (bei Ableitungen) gelb.
2. **Neutral und Refactoring:** Nach `audit` ist keine Aussage mehr gelb oder rot. Vor `audit` sind höchstens die Aussagen markiert,
   deren Belege an der geänderten Datei hängen, und ihre Folgerungen.
3. **Prüfaufwand:** Bei Neutral und Refactoring prüft `audit` höchstens die Hälfte der Befehlsbelege.
4. **Hook-Abdeckung:** 100 % der ausgeführten Bash-Aufrufe sind als Beobachtung im Buch.
5. Der Agent gibt bei mindestens 80 % der angehefteten Belege Dateien an.

Verfehlte Vorhersagen werden berichtet, nicht nachträglich umgedeutet. Mit einer Sitzung ist das eine Fallstudie, keine Statistik.

## Abweichungen vom Hauptplan

- Die Änderungen macht ein Skript, nicht der Agent. So sind sie für alle drei Fälle gleich und vorher festgelegt.
- Jede Änderung startet vom Stand nach der Sitzung, nicht kumulativ.
- §5 sah eine rein qualitative Auswertung vor. Die Zählungen oben kommen hinzu, auf Wunsch nach Demo 1 („schärfer machen“).
