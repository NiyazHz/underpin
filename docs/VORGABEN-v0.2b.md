# quipu v0.2b – Vorgaben: quipu meldet sich selbst

Stand 25.10.2026. Auftrag des Menschen, übermittelt von home-3f. Abweichungen beim Bau werden am Ende unter
„Abweichungen“ und im Commit dokumentiert.

## Ziel

Aus dem Nachschlagewerk wird ein Wächter. quipu meldet sich selbst:
- zu Beginn einer Sitzung;
- wenn auf Wackeligem weitergebaut wird;
- vor einem Commit.

Befehlsbelege prüfen dazu künftig auch die Ausgabe, nicht nur den Exit-Code. Die Einrichtung für Claude Code
geht in einem Schritt.

**Nicht in v0.2b** (kommt als v0.3, vorab registriert):
- ausführbare Prüfung für Ableitungen;
- Alarm nur bei relevanter Faktänderung.

**Unverändert:**
- Der MCP-Server führt keine Befehle aus.
- `audit` führt Belege aus MCP und Hook nur per Allowlist (`.quipu/erlaubt`) aus.
- Keine neuen Crates. Für Regex wird `regex-automata 0.4.18` direkt eingebunden. Es steckt über `globset` schon im Baum.

## 1 SessionStart-Hook

- `quipu hook` verarbeitet zusätzlich `hook_event_name = "SessionStart"`, und zwar für alle `source`-Werte
  (startup, resume, clear, compact, fork).
- Ausgabe:
  `{"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": "…"}}`
  (Format laut code.claude.com/docs/en/hooks, gelesen am 25.10.2026).
- **Inhalt:** Aussagen, die rot (widerlegt), fällig oder gefährdet sind. In dieser Reihenfolge, innerhalb nach #n.
  - Stornierte und graue Aussagen gehören nicht dazu. Stornieren ist eine Entscheidung, kein Alarm.
  - Je Aussage eine Zeile: `#n farbe [zustand] text`, der Text auf 90 Zeichen gekürzt.
  - Dazu eine Kopfzeile mit den Zahlen und eine Schlusszeile mit dem Hinweis `quipu why #n` und `quipu audit`.
- **Höchstens 15 Zeilen.** Was nicht passt, steht als „… und N weitere (quipu status)“ darin.
- Alles grün oder kein Buch im `cwd`: keine Ausgabe.
- Fehler gehen nur auf stderr, der Exit-Code ist immer 0 (wie bisher).

**Akzeptanz:**
- Test: Ein Buch mit roten, gelben, grauen und stornierten Aussagen ergibt genau die erwarteten Zeilen. Es sind ≤ 15 Zeilen und ≤ 2.000 Zeichen,
  auch bei 100 gelben Aussagen.
- Test: Ein grünes Buch und ein Verzeichnis ohne Buch ergeben eine leere Ausgabe.
- Demo 2b: Nach dem Bruch zeigt der Sitzungsstart die gelben Aussagen.

## 2 Warnung beim Weiterbauen auf Wackeligem

- `claim --auf …` und `derive` (CLI und MCP) prüfen die Grundlagen:
  - bei `claim` die angegebenen;
  - bei `derive` die der Aussage.
- Ist eine Grundlage nicht grün, beginnt die Antwort mit einer deutlichen Warnung:
  - `WARNUNG: baut auf nicht grünen Grundlagen auf`;
  - je Grundlage ihre Zeile und die Gründe wie bei `why` (höchstens 6 Zeilen je Grundlage);
  - dann der Vorschlag: `Vorschlag: erst neu prüfen (quipu audit), dann erneut buchen.`
- Die Buchung geschieht trotzdem, der Exit-Code ist 0. Im JSON steht die Warnung unter `warnung`.
- `--streng` (MCP: `streng: true`): Die Buchung unterbleibt, Exit-Code 2 („abgewiesen“) mit derselben Warnung.
  Über MCP kommt dann `isError: true`.

**Akzeptanz:**
- Tests für CLI und MCP:
  - grüne Grundlage: keine Warnung;
  - gelbe Grundlage: Warnung mit Warum und Vorschlag, gebucht;
  - mit `--streng`: nicht gebucht, Log byte-gleich, Code 2.
- Demo 2b: `derive` auf einer Folgerung über gelben Grundlagen warnt.

## 3 Automatisches audit

- `quipu audit --nur-erlaubt`: führt nur Befehle aus, die in `.quipu/erlaubt` stehen.
  - Es fragt nie nach.
  - Quellen werden wie bisher abgerufen. Mit `--ohne-netz` wird das übersprungen.
- `quipu hooks install-git [--blockieren]` schreibt `pre-commit` in das Hook-Verzeichnis des Git-Repos
  (`git rev-parse --git-path hooks`). Der Hook ruft `quipu audit --nur-erlaubt` auf und gibt das Ergebnis aus.
  - Standard: Er blockiert nicht, der Exit-Code ist 0.
  - Mit `--blockieren`: Exit 1, wenn eine Prüfung in diesem Lauf fehlschlägt. Dann bricht der Commit ab.
  - Fehlt `quipu` im PATH, endet der Hook mit einem Hinweis und Exit 0.
  - Ein fremder `pre-commit` wird nicht überschrieben, das ergibt einen Fehler mit Hinweis.
  - Den eigenen erkennt quipu an einer Kennzeile und ersetzt ihn.
  - Grenze: Geprüft wird der Arbeitsbaum, nicht der Index (`git add -p`).
- `quipu watch [--ruhe 2s]`, optional:
  - Es fragt den Arbeitsbaum ab. Gezählt werden Pfad, Länge und Änderungszeit, `.git` und `.quipu` bleiben außen vor, keine neue Crate.
  - Ist der Baum nach einer Änderung `--ruhe` lang still, folgt `audit --nur-erlaubt` für die fälligen Belege.
  - Danach eine Zeile je Zustandsänderung.

**Akzeptanz:**
- Tests:
  - `--nur-erlaubt` führt einen nicht erlaubten CLI-Beleg nicht aus, auch nicht mit Terminal;
  - `install-git` legt den Hook an und ersetzt einen eigenen;
  - ein fremder Hook bleibt byte-gleich.
- Test: Ein echter `git commit` in einem Temp-Repo:
  - ohne `--blockieren`: Commit gelingt, Meldung sichtbar;
  - mit `--blockieren`: Commit scheitert, wenn ein Test bricht.
- Test `watch`: Nach einer Dateiänderung wird ein Beleg innerhalb weniger Sekunden neu geprüft (Zeitlimit im Test).
- Demo 2b: Der pre-commit-Hook fängt den Bruch ab.

## 4 Abgleich der Ausgabe

- `run` und `attach` (CLI und MCP) bekommen optional genau eine Erwartung an die Ausgabe:
  - `--ausgabe-enthaelt TEXT`: Leerraum wird wie beim Zitat zusammengefasst.
  - `--ausgabe-regex MUSTER`: Syntax von regex-automata, ohne Lookaround.
  - `--ausgabe-gleich`: Hash der Ausgabe wie beim Buchen.
- Geprüft wird gegen stdout + Zeilenumbruch + stderr (UTF-8, verlustbehaftet).
- Der Beleg speichert die Erwartung im Objekt (`ausgabe`). Ohne Erwartung bleibt das Objekt wie bisher, der Hash ändert sich nicht.
- `ok` heißt jetzt: Exit passt **und** die Ausgabe passt.
- `why` nennt die Erwartung, `audit` den Grund (`FEHL: Ausgabe passt nicht`).
- `run` und `attach` buchen nur, wenn die Erwartung beim Buchen erfüllt ist. Sonst kommt Exit-Code 2 („abgewiesen“), wie bei `cite`.
- `attach` braucht für `enthaelt` und `regex` die Ausgabe der Beobachtung, das Log speichert aber nur deren Hash.
  Befehlsausgaben können Geheimnisse enthalten (env, Tokens, Logs). Darum gilt (Auflage des Menschen via home-3f):
  - Der Hook legt Ausgaben **nur nach Zustimmung** ab:
    - `konfig.json` → `"ausgaben_merken": true`;
    - setzbar mit `quipu init --claude --ausgaben-merken`;
    - Standard: aus.
  - Ablage: `.quipu/cache/ausgaben/<hash>`, nur bis 64 KiB, höchstens die letzten 200, mit `.gitignore`.
    Die Dateien haben die Rechte 600, die Verzeichnisse 700.
  - Das ist ein Zwischenspeicher, nicht Teil des Buchs. `fsck` ignoriert ihn.
  - **Nur der Abgleich liest ihn.** `serve`, MCP-Antworten und `graph` liefern ihn nie aus.
  - `quipu cache leeren` löscht ihn. Im README steht ein Satz zum Risiko.
  - Ohne Zwischenspeicher, also ohne Zustimmung oder bei verdrängter Ausgabe, wird `attach` mit `enthaelt`/`regex` abgewiesen.
    Der Hinweis nennt `quipu run`. `attach` mit `--ausgabe-gleich` geht immer, der Hash steht im Log. Ausnahme:
    Beobachtungen mit Exit ≠ 0. Deren Hash bezieht sich auf den gekürzten Fehlertext und ist nicht vergleichbar.

**Wichtig zu Demo 2, Fall #6:** Der Abgleich allein fängt #6 **nicht**.
- `kasse 19.99 30` gibt auch nach dem Bruch 13.99 aus, mit Exit 0. Der falsche Teil von #6 („Obergrenze 30 %“)
  steht in keiner Ausgabe dieses Befehls.
- Der Abgleich schließt die Lücke nur, wenn der Beleg die Ausgabe prüft, die die Behauptung trägt.
- Demo 2b zeigt deshalb beides:
  - **6a** „`kasse 19.99 30` gibt 13.99 aus“ mit `--ausgabe-enthaelt 13.99`: bleibt grün, zu Recht.
  - **6b** „Die Obergrenze ist 30 %“ mit einem Befehl, der die Grenze ausgibt, und `--ausgabe-regex '^30$'`:
    Der Exit bleibt nach dem Bruch 0, nur der Abgleich macht 6b rot. Ohne Abgleich bliebe 6b grün.
- Ob man #6 damit als gefangen zählt, entscheidet der Mensch. Berichtet werden beide Lesarten.

**Akzeptanz:**
- Test: Ein Befehl mit gleichem Exit und geänderter Ausgabe:
  - mit `enthaelt`, `regex` oder `gleich` nach `audit` rot;
  - ohne Erwartung grün.
- Test: Objekthashes alter Belege bleiben gleich (bestehendes Testbuch, `fsck` ok).
- Test: Wenn die Erwartung beim Buchen nicht passt, wird abgewiesen und nichts gebucht.
- Test: `attach` mit Erwartung aus dem Zwischenspeicher; ohne Zwischenspeicher wird abgewiesen.
- Test: Ohne Zustimmung legt der Hook nichts ab. Mit Zustimmung gelten die Rechte 600/700, und `cache leeren` leert den Speicher.
- Test: Ein Geheimnis in einer gemerkten Ausgabe erscheint in keiner Antwort von `serve` (alle Endpunkte) und
  keiner MCP-Antwort (alle Werkzeuge).

## 5 Einrichtung in einem Schritt: `quipu init --claude`

- Legt das Buch an, falls es fehlt. Danach werden zwei projektlokale Dateien in der Buchwurzel zusammengeführt:
  - `.mcp.json`: `mcpServers.quipu = {type: stdio, command: quipu, args: [mcp]}`;
  - `.claude/settings.json`: Hooks `SessionStart`, `PostToolUse` und `PostToolUseFailure` (matcher `Bash`), `Stop`, jeweils `quipu hook`.
- **Zusammenführen statt Überschreiben:**
  - Fremde Schlüssel, Server und Hooks bleiben erhalten.
  - Ein Hook gilt als vorhanden, wenn sein `command` schon `quipu hook` aufruft.
  - Ungültiges JSON ergibt einen Fehler, es wird nichts geschrieben.
- Ohne `--ja` zeigt der Befehl je Datei einen Zeilen-Diff und schreibt nichts. Mit `--ja` schreibt er.
- `--absolut` trägt den Pfad der laufenden Binary statt `quipu` ein. Das hilft, wenn der PATH der Shell fehlt (fish).
- **Die globale Konfiguration wird nie angefasst:**
  - quipu liest und schreibt nur `<wurzel>/.mcp.json` und `<wurzel>/.claude/settings.json`.
  - Liegt die Buchwurzel in `$HOME`, gilt `<wurzel>/.claude` als global. Dasselbe gilt für `$CLAUDE_CONFIG_DIR`.
    In beiden Fällen wird abgewiesen.

**Akzeptanz:**
- Tests, jeweils mit `HOME` und `CLAUDE_CONFIG_DIR` auf Temp-Verzeichnissen, die eine `settings.json` enthalten:
  - ohne `--ja` ändert sich nichts;
  - mit `--ja` stimmen beide Dateien;
  - fremde Einträge bleiben;
  - ein zweiter Lauf ändert nichts;
  - die Dateien unter `HOME` und `CLAUDE_CONFIG_DIR` sind danach byte-gleich;
  - Wurzel = `HOME` wird abgewiesen.

## Demo 2b (ohne Token, per Skript)

`demo2b/lauf.sh` auf einer Kopie des Demo-2-Buchs (`data/demo2/sitzung/projekt`, nach `data/demo2b/`):

1. `git init` und Commit, `quipu hooks install-git --blockieren`.
2. 6a und 6b per `quipu run` mit Ausgabe-Abgleich buchen.
3. Den Bruch anwenden (`demo2/aendern.py bruch`).
4. Sitzungsstart: einen SessionStart-Payload an `quipu hook` geben. Die Ausgabe zeigt die gelben Aussagen.
5. `quipu derive #9 …`: Die Warnung erscheint.
6. `git commit -a`: Der Hook prüft, meldet die Fehlschläge und bricht den Commit ab.
7. Ergebnis: Zustände vorher und nachher, 6a grün und 6b rot.

Das Ergebnis steht in `demo2b/ERGEBNIS.md`.

## Live-Test mit Claude Code (nur nach Freigabe)

- Ein Testplan für SessionStart und Stop-Hook liegt bei, mit isolierter Konfiguration und geschätzten Token.
- Vor jedem Token-Verbrauch wird angehalten. Der Mensch entscheidet, ob er die isolierte Anmeldung erneuert oder den Test selbst auf dem Notebook macht.

## Abweichungen

Beim Bau ergänzt, Stand 25.10.2026.

1. **`audit --streng` endet mit Exit 3, nicht 1.** Exit 1 bedeutet in quipu „Fehler“, etwa wenn kein Buch da ist. Der Git-Hook muss
   „Prüfung fehlgeschlagen“ davon unterscheiden: Er blockiert nur bei 3, bei anderen Codes meldet er und lässt den Commit durch.
2. **`audit` prüft auch reparierte Fehlschläge.** Bisher galt ein Beleg nur dann als fällig, wenn sich seine Dateien seit der letzten
   *erfolgreichen* Prüfung geändert hatten. Kehrten die Dateien nach einem Fehlschlag zum alten Stand zurück, blieb er rot, bis jemand
   `--alle` aufrief. Ein Test des Git-Hooks hat das gezeigt (Bruch, Commit blockiert, repariert, Commit). Jetzt ist ein Datei-Beleg
   auch fällig, wenn seine letzte Prüfung fehlschlug und sich seine Dateien seither geändert haben.
3. **`init --claude` schreibt zusammengeführte Dateien mit sortierten Schlüsseln.** `serde_json` ist ohne `preserve_order` gebaut,
   das kanonische JSON der Objekte braucht die Sortierung. Der Diff zeigt die Umstellung vorher an. Eine Datei, die schon eingerichtet
   ist, wird nicht neu geschrieben.
4. **Zwischenspeicher nur nach Zustimmung** (Auflage via home-3f), siehe §4. `attach --ausgabe-gleich` geht auch ohne.
5. **6b in Demo 2b liest die Grenze aus dem Quelltext** (`grep`). Im Projekt gibt kein Befehl die Grenze bei Exit 0 aus seinem Verhalten aus.
6. **„auch mit Terminal“** (§3) ist nur im Code abgesichert: Mit `--nur-erlaubt` wird die Rückfrage gar nicht aufgerufen. Der Test läuft ohne Terminal.
7. **`watch` reagiert nur auf Dateiänderungen.** Wird ein Beleg durch Zeitablauf (`ttl`) fällig, löst das keinen Lauf aus.
8. **Warnung:** höchstens 7 Zeilen je Grundlage (Zeile der Aussage + 6 Gründe), dann ein Verweis auf `quipu why`.
9. **Fehlgeschlagene Beobachtungen:** Der Hook legt den Fehlertext ohne die Zeile `Exit code N` ab. Claude Code kürzt ihn bei langen
   Ausgaben in der Mitte.
10. **Demo 2b:** Das Skript löscht den Python-Bytecode und schaltet ihn ab. Im ersten Lauf ließ eine veraltete `.pyc` die Tests nach
   dem Bruch grün aussehen (siehe `demo2b/ERGEBNIS.md`).
