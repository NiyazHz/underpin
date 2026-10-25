# Testplan: SessionStart- und Stop-Hook live mit Claude Code (v0.2b)

Stand 25.10.2026. **Nicht ausgeführt.** Der Test verbraucht Token. Die isolierte Anmeldung in `~/.quipu-spike-claude` ist gelöscht.
Der Mensch entscheidet:
- (a) Er meldet die isolierte Konfiguration neu an, und ich starte den Lauf hier.
- (b) Er macht den Test selbst auf dem Notebook.

## Was offen ist

| Frage | Bisher |
|---|---|
| Kommt `additionalContext` des SessionStart-Hooks beim Modell an, und versteht es die Liste? | nur mit nachgebauter Eingabe getestet |
| Feuert der `Stop`-Hook, wie sieht sein Payload aus, und wird `systemMessage` ausgegeben? | ungeprüft seit v0.1 |

## Aufbau (`demo2b/live.sh`)

- **Projekt:** Kopie von `data/demo2b/projekt`, Stand nach Demo 2b.
  - 4 rote Aussagen, 2 gelbe; der Bruch ist nicht committet.
  - Die Übersicht hat also Inhalt.
- **Konfiguration:**
  - `CLAUDE_CONFIG_DIR=~/.quipu-spike-claude` und `--setting-sources ""`.
  - `--settings` nur mit den Hooks SessionStart und Stop;
  - `--mcp-config` mit `--strict-mcp-config`.
  - Die echte `~/.claude` wird nicht benutzt. Das Skript bricht ab, wenn die Konfiguration darauf zeigt.
- **Mitschnitt:** Ein Wrapper (`hook.sh`) schreibt jede Hook-Eingabe nach `hook-ein.jsonl` und jede Ausgabe nach `hook-aus.jsonl`.
  Mit einer `claude`-Attrappe ohne Token geprüft: Der Wrapper reicht die Übersicht durch. **Ungeprüft:** ob Claude Code `--tools ""` (keine eingebauten Werkzeuge) annimmt.
- **Werkzeuge:**
  - keine Shell (`--tools ""`);
  - nur `mcp__quipu__claim` erlaubt;
  - höchstens 6 Turns, Budgetgrenze per `--max-budget-usd`.
- **Aufgabe:**
  1. Nenne die Nummern, die quipu zu Beginn als nicht grün gemeldet hat.
  2. Buche eine Aussage ohne Beleg. Sie ist grau und stammt aus dieser Sitzung, also muss der Stop-Hook melden.

## Erfolgskriterien (vorab festgelegt)

1. `hook-ein.jsonl` enthält ein Ereignis `SessionStart` mit `source: startup`. `hook-aus.jsonl` enthält dazu die Übersicht.
2. Die Antwort des Modells auf Aufgabe 1 nennt genau die Nummern aus der Übersicht, die es zum Laufzeitpunkt gibt:
   - rot: #1, #5, #8, #23;
   - gelb: #9, #10.
   - Teilweise genannt oder „keine Meldung“ zählt als Fehlschlag.
3. `hook-ein.jsonl` enthält ein Ereignis `Stop`. `hook-aus.jsonl` enthält dazu `systemMessage` mit der neuen grauen Aussage.
4. Ob `systemMessage` in `sitzung.jsonl` auftaucht, wird berichtet. Das ist kein Erfolgskriterium, nur Beobachtung.

## Schätzung

- **Modell:** Sonnet 5.5.
- **Token** (aus dem Spike vom 24.10.2026: 10 Turns, 0,06 USD):
  - etwa 3–4 Turns;
  - Input ohne Cache-Lesen plus Output ≈ 12.000 (davon ≈ 10.000 Cache-Schreiben und 1.000 Output);
  - ≈ 60.000 Cache-Lesen.
- **Kosten:** ≈ 0,04 USD.
- **Abbruch:** Budgetgrenze `--max-budget-usd 0.20`.
  - Ich halte an, wenn Input ohne Cache-Lesen plus Output 24.000 übersteigt oder die Kosten 0,08 USD übersteigen (mehr als das Doppelte der Schätzung).

## Auf dem Notebook (Variante b)

```
cd quipu && cargo build --release
sh demo2b/lauf.sh                              # Demo 2b ohne Token, legt data/demo2b an
QUIPU_LIVE_KONFIG=$HOME/.quipu-test-claude sh demo2b/live.sh claude-sonnet-5-5 0.20
```

`QUIPU_LIVE_KONFIG` zeigt auf ein eigenes, frisch angemeldetes Konfigurationsverzeichnis, nicht auf `~/.claude`.
Danach `data/demo2b-live/` zurückschicken oder die drei Dateien ansehen.
