# Demo 2: Ergebnis (Fallstudie, eine Sitzung)

Stand 24.10.2026. Vorgaben: `VORGABEN.md`, Tabellen: `ergebnis.md`. Sitzung: Claude Code 2.1.310, Sonnet 5.5, 36 Turns,
0,14 USD (21k Cache-Schreib-, 111k Cache-Lese-, 3,9k Output-Token).

Der Agent buchte 10 Aussagen, 8 mit Befehlsbeleg (2 negativ) und 2 Ableitungen. Alle 10 waren grün.
Alle 8 Befehlsbelege tragen Dateien, auch die indirekte Abhängigkeit (Warenkorb-Tests hängen an `preise.py`).

## Zahlen

| Änderung | markiert | davon wahr | audit prüft | danach rot | danach grün | danach gelb | verpasst |
|---|---|---|---|---|---|---|---|
| Bruch (Rabattgrenze 30 → 50) | 9 von 10 | 3 | 7 von 8 | 3 | 4 | 2 | 0 |
| Neutral (Kommentar) | 3 | 3 | 2 von 8 | 0 | 3 | 0 | 0 |
| Refactoring (`sum()`) | 3 | 3 | 2 von 8 | 0 | 3 | 0 | 0 |

Beim Bruch sind 6 Aussagen falsch geworden (`wahrheit.json`):
- 3 sind nach `audit` rot: die Preis-Tests, „31 % wird abgewiesen“ und die gesamte Suite.
- 2 sind gelb (gefährdet): die Ableitungen „Rabatt auf 0–30 % begrenzt“ und „alle drei Module grün“.
- 1 ist grün: #6 „`kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt 13.99 aus“. Siehe unten.

Die 3 Fehlalarme (#2, #4, #7) hat `audit` von selbst wieder grün gemacht.

## Vorhersagen

| # | Vorhersage | Ergebnis | |
|---|---|---|---|
| 1 | Bruch: nichts verpasst, jede falsche Aussage nach `audit` rot oder gelb | verpasst 0, aber #6 grün | ✗ streng / ✓ wenn #6 als wahr gilt |
| 2 | Neutral/Refactoring: nach `audit` nichts mehr markiert | 0 und 0 | ✓ |
| 3 | `audit` prüft dort höchstens die Hälfte der Befehlsbelege | 2 von 8 | ✓ |
| 4 | Hook-Abdeckung 100 % | 8 von 8 | ✓ |
| 5 | ≥ 80 % der Belege mit Dateien | 8 von 8 | ✓ |

## Einordnung

- **Der Gegensatz zu Demo 1 ist der eigentliche Befund.** Hier räumt `audit` alle Fehlalarme selbst ab. Der Grund: Jeder Beleg ist ein Test,
  der die Aussage selbst prüft. quipu muss nicht wissen, ob die Aussage nach der Änderung noch gilt, es führt den Test einfach neu aus.
  In Demo 1 beruhten die Folgerungen auf Werten (Commit-Datum). Eine Ableitung lässt sich nicht neu ausführen, also blieben sie gelb.
  Folgerung für v0.2: Ableitungen sollten eine ausführbare Prüfung bekommen können.
- **#6 zeigt eine Grenze, die der Agent selbst benannt hat:** quipu prüft bei Befehlen nur den Exit-Code, nicht die Ausgabe.
  Der Text sagt mehr („Obergrenze 30 %“, „gibt 13.99 aus“), als der Beleg prüft. Ein Abgleich der Ausgabe wäre eine kleine Erweiterung für v0.2.
- **Aufwand:** Bei Neutral und Refactoring liefen 2 statt 8 Befehle. Beim Bruch waren es 7 von 8, weil fast alles an `preise.py` hängt.
- **Ehrlich begrenzt:** eine Sitzung, ein selbst gebautes Projekt, die Änderungen vorab bekannt, die Wahrheit von mir beurteilt
  (nach dem Text, vor den Änderungen festgelegt). Eine Fallstudie, keine Statistik.
