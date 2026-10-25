# quipu v0.2b – Ergebnis: quipu meldet sich selbst

Stand 25.10.2026. Vorgabe und Abweichungen: `docs/VORGABEN-v0.2b.md`. Demo: `demo2b/ERGEBNIS.md`.

## Was jetzt geht

| Punkt | Umsetzung | Akzeptanz |
|---|---|---|
| 1 SessionStart | `quipu hook` liefert bei `SessionStart` eine Übersicht als `additionalContext`, leer bei grün | Tests ✓, Demo ✓, live **ungeprüft** |
| 2 Warnung | `claim --auf`, `derive` (CLI, MCP): WARNUNG mit Warum und Vorschlag; `--streng`/`streng` weist ab | Tests ✓, Demo ✓ |
| 3 audit-Hooks | `audit --nur-erlaubt/--ohne-netz/--streng`, `hooks install-git [--blockieren]`, `watch` | Tests mit echtem `git commit` ✓, Demo ✓ |
| 4 Ausgabe-Abgleich | `run`/`attach --ausgabe-enthaelt/--ausgabe-regex/--ausgabe-gleich`; Zwischenspeicher nur nach Zustimmung | Tests ✓, Demo: #6 in beiden Lesarten |
| 5 `init --claude` | führt `.mcp.json` und `.claude/settings.json` zusammen, Diff vor `--ja`, nie global | Tests mit eigenem `HOME`/`CLAUDE_CONFIG_DIR` ✓ |

## Tests

- **`tests/v02b.rs`: 15 Tests, grün.**
  - **SessionStart:**
    - genau rot (widerlegt), fällig, gefährdet;
    - ohne grau und storniert;
    - ≤ 15 Zeilen und ≤ 2.000 Zeichen bei 101 Problemen;
    - leer bei grün und ohne Buch.
  - **Warnung:**
    - CLI und MCP;
    - mit `--streng` bleibt das Log byte-gleich, Code 2 bzw. `isError`.
  - **audit:**
    - `--nur-erlaubt` führt Fremdes nicht aus;
    - `install-git` legt an, ersetzt den eigenen Hook und lässt einen fremden byte-gleich;
    - echter `git commit`: meldet, blockiert mit Option und wird nach der Reparatur wieder grün;
    - `watch` prüft nach einer Dateiänderung.
  - **Ausgabe:**
    - Bei gleichem Exit und geänderter Ausgabe werden `enthaelt`, `regex` und `gleich` rot, ohne Erwartung bleibt der Beleg grün;
    - passt die Erwartung schon beim Buchen nicht, wird abgewiesen;
    - das Objektformat ohne Erwartung bleibt wie in v0.1;
    - `attach` ohne Zustimmung: kein Zwischenspeicher, Abweisung mit Hinweis auf `run`;
    - mit Zustimmung: Rechte 600/700, `.gitignore`, `cache leeren`.
  - **Geheimnis:**
    - Eine abgelegte Ausgabe mit Token erscheint in keiner Antwort von 9 MCP-Aufrufen;
    - auch nicht in `show`, `log`, `graph --dot/--html`;
    - auch nicht in `serve`: alle API-Endpunkte für jeden Knoten und fünf Pfade zum Zwischenspeicher, auch mit `..` und `%2e%2e`.
  - **`init --claude`:**
    - ohne `--ja` unverändert;
    - fremde Einträge bleiben;
    - ein zweiter Lauf ändert nichts;
    - `--absolut` trägt den Pfad der Binary ein;
    - abgewiesen werden: Wurzel = `HOME`, Wurzel in `~/.claude`, `.claude` = `CLAUDE_CONFIG_DIR`, `.claude` als Verweis auf die globale Konfiguration und ungültiges JSON;
    - danach ist die globale `settings.json` jedes Mal byte-gleich.
- **Bisherige Tests** (cli, m2, m3, m4, orakel, serve, Unit): alle grün. Clippy ohne Warnung.
- **Keine neue Crate:** `regex-automata 0.4.18` war über `globset` schon im Baum. `Cargo.lock` hat nur eine Zeile mehr.

## Ungeprüft

- Live mit Claude Code: ob SessionStart-Kontext und Stop-Hook ankommen und beachtet werden. Testplan mit Schätzung: `docs/TESTPLAN-live-v0.2b.md`.
- Ob ein Agent die WARNUNG befolgt, also erst `audit` und dann weiterbauen.
- `watch` auf großen Bäumen. Es fragt nur die Dateien hinter Datei-Belegen ab, die Kosten wachsen aber mit dem ganzen Baum, weil er durchlaufen wird.
- Die Option „auch mit Terminal“ von `--nur-erlaubt` ist nur im Code abgesichert, nicht in einem Test.
