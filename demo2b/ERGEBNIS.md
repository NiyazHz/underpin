# Demo 2b: Ergebnis (per Skript, ohne Agent, ohne Token)

Stand 25.10.2026. Vorgaben: `docs/VORGABEN-v0.2b.md`, Skript: `demo2b/lauf.sh`, vollständige Ausgabe: `demo2b/ausgabe.txt`.

Grundlage ist eine Kopie des Buchs aus Demo 2: 10 Aussagen des Agenten, alle grün. Dazu kommen drei Aussagen, die Fall #6 getrennt belegen.
Dann folgt derselbe Bruch wie in Demo 2 (`MAX_RABATT` 30 → 50).

## Die vier Prüfpunkte

| # | Prüfpunkt | Ergebnis | |
|---|---|---|---|
| 1 | Sitzungsstart zeigt die gelben Aussagen | 10 fällig, 2 gefährdet, 14 Zeilen | ✓ |
| 2 | `derive` auf Wackeligem warnt | `derive #10` beginnt mit WARNUNG und nennt #1 und #2 mit Warum und Vorschlag. Gebucht wird trotzdem | ✓ |
| 3 | pre-commit-Hook fängt den Bruch ab | 10 Belege geprüft, 4 fehlgeschlagen, Commit abgebrochen (Exit 1, weiter 2 Commits) | ✓ |
| 4 | Ausgabe-Abgleich fängt #6 | streng gelesen nein, mit getrenntem Beleg ja (siehe unten) | ✓/✗ |

Die Zustände nach dem Hook entsprechen Demo 2:
- rot: #1 (Preis-Tests), #5 (31 % wird abgewiesen), #8 (gesamte Suite);
- gelb (gefährdet): #9 und #10;
- grün: #6.

## Fall #6, beide Lesarten

#6 lautet: „`kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.“

| Aussage | Beleg | nach dem Bruch |
|---|---|---|
| 6a „`kasse 19.99 30` gibt 13.99 aus“ | derselbe Befehl, `--ausgabe-enthaelt 13.99` | grün, zu Recht: Die Ausgabe bleibt 13.99 |
| 6b „Die Obergrenze für Rabatte ist 30 %“ | `grep -oE 'MAX_RABATT.=.[0-9]+' kasse/preise.py`, `--ausgabe-regex '= 30$'` | **rot**, Exit 0, aber die Ausgabe ist `MAX_RABATT = 50` |
| 6b-ohne, derselbe Text | derselbe Befehl, nur Exit geprüft | grün: Ohne Abgleich bleibt die Lücke |

- **Streng gelesen:** Der Ausgabe-Abgleich allein fängt #6 nicht. Der Befehl von #6 gibt auch nach dem Bruch 13.99 aus, und der falsche Teil
  der Aussage („Obergrenze 30 %“) steht in keiner Ausgabe dieses Befehls.
- **Mit getrenntem Beleg:** Wird die Grenze eigens belegt, macht der Abgleich 6b rot. Exit allein konnte das nicht. Das schließt die Lücke
  „Exit stimmt, Ausgabe nicht“, aber nur, wenn jemand die Aussage so belegt, dass der Beleg prüft, was der Text behauptet.
- 6b liest die Grenze aus dem Quelltext, nicht aus dem Verhalten. Ein Befehl, der die Grenze bei Exit 0 *aus dem Verhalten* ausgibt, fehlt im Projekt.
  `kasse 19.99 31` würde die Grenze nennen, endet aber vor dem Bruch mit Exit 2, das fängt schon der Exit (#5).

## Ein Fehler beim ersten Lauf

Im ersten Lauf waren nach dem Bruch alle Tests grün, nur 6b wurde rot.
- **Ursache:** Python nutzte eine veraltete `.pyc`. Der Bruch ersetzt `30` durch `50`, gleich viele Bytes, in derselben Sekunde wie
  der letzte Lauf. Python prüft den Bytecode nur nach Dateigröße und Änderungszeit in Sekunden, darum lief der alte Code.
- quipu hat das richtig erkannt: Alle Belege waren fällig, alle wurden neu ausgeführt. Der Lauf selbst war falsch.
- **Behoben im Skript:** `__pycache__` wird gelöscht und `PYTHONDONTWRITEBYTECODE=1` gesetzt. Der zweite Lauf ist der berichtete.
- **Lehre:** Ein neu ausgeführter Test ist nur so gut wie sein Lauf. Der Fall ist im README unter Grenzen vermerkt.

## Ehrlich begrenzt

- Kein Agent. SessionStart und Warnung wurden mit nachgebauten Eingaben bzw. von der CLI ausgelöst.
  Ob ein Agent die Übersicht und die Warnung beachtet, ist **nicht** geprüft. Testplan: `docs/TESTPLAN-live-v0.2b.md`.
- Die Wahrheit stammt aus Demo 2 (`demo2/wahrheit.json`). 6a, 6b und 6b-ohne habe ich selbst gebucht, mit bekanntem Bruch.
