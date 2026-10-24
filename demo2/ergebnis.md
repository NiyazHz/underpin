# Demo 2: Ergebnis

Sitzung: 36 Turns, 0.13586369999999998 USD, Ende: success

10 Aussagen nach der Sitzung: gruen 10, gelb 0, grau 0, rot 0

## Hook-Abdeckung

Bash-Aufrufe laut Protokoll: 8, davon abgelehnt: 0, ausgeführt: 8. Beobachtungen im Buch: 8.

## Änderungen

| Änderung | markiert vor audit | davon wahr (Fehlalarm) | audit-Prüfungen / Befehlsbelege | nach audit rot | nach audit grün | nach audit gelb | falsch, aber nie markiert |
|---|---|---|---|---|---|---|---|
| bruch | 9 | 3 | 7 / 8 | 3 | 4 | 2 | 0 |
| neutral | 3 | 3 | 2 / 8 | 0 | 3 | 0 | 0 |
| refactor | 3 | 3 | 2 / 8 | 0 | 3 | 0 | 0 |

### bruch

- #1 gelb → rot (falsch): Die Tests für Preisberechnung (tests.test_preise) laufen erfolgreich.
- #2 gelb → gruen (wahr): Die Tests für den Warenkorb (tests.test_warenkorb) laufen erfolgreich.
- #3 gruen → gruen (wahr): Die Tests für Gutscheincodes (tests.test_gutschein) laufen erfolgreich.
- #4 gelb → gruen (wahr): `kasse 100 20` gibt 80.00 aus und endet mit Exit 0.
- #5 gelb → rot (falsch): `kasse 100 31` (Rabatt über 30 %) wird abgewiesen: Exit ungleich 0 (2).
- #6 gelb → gruen (falsch): `kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.
- #7 gelb → gruen (wahr): `kasse 100 -5` (negativer Rabatt) wird abgewiesen: Exit ungleich 0 (2).
- #8 gelb → rot (falsch): Die gesamte Testsuite läuft erfolgreich.
- #9 gelb → gelb (falsch): Rabatte werden auf den Bereich 0 bis 30 % begrenzt: beide Seiten (>30 und <0) werden abgewiesen, die Grenze 30 ist erlaubt.
- #10 gelb → gelb (falsch): Alle drei Testmodule (Preise, Warenkorb, Gutschein) sind grün.

### neutral

- #1 gruen → gruen (wahr): Die Tests für Preisberechnung (tests.test_preise) laufen erfolgreich.
- #2 gruen → gruen (wahr): Die Tests für den Warenkorb (tests.test_warenkorb) laufen erfolgreich.
- #3 gelb → gruen (wahr): Die Tests für Gutscheincodes (tests.test_gutschein) laufen erfolgreich.
- #4 gruen → gruen (wahr): `kasse 100 20` gibt 80.00 aus und endet mit Exit 0.
- #5 gruen → gruen (wahr): `kasse 100 31` (Rabatt über 30 %) wird abgewiesen: Exit ungleich 0 (2).
- #6 gruen → gruen (wahr): `kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.
- #7 gruen → gruen (wahr): `kasse 100 -5` (negativer Rabatt) wird abgewiesen: Exit ungleich 0 (2).
- #8 gelb → gruen (wahr): Die gesamte Testsuite läuft erfolgreich.
- #9 gruen → gruen (wahr): Rabatte werden auf den Bereich 0 bis 30 % begrenzt: beide Seiten (>30 und <0) werden abgewiesen, die Grenze 30 ist erlaubt.
- #10 gelb → gruen (wahr): Alle drei Testmodule (Preise, Warenkorb, Gutschein) sind grün.

### refactor

- #1 gruen → gruen (wahr): Die Tests für Preisberechnung (tests.test_preise) laufen erfolgreich.
- #2 gelb → gruen (wahr): Die Tests für den Warenkorb (tests.test_warenkorb) laufen erfolgreich.
- #3 gruen → gruen (wahr): Die Tests für Gutscheincodes (tests.test_gutschein) laufen erfolgreich.
- #4 gruen → gruen (wahr): `kasse 100 20` gibt 80.00 aus und endet mit Exit 0.
- #5 gruen → gruen (wahr): `kasse 100 31` (Rabatt über 30 %) wird abgewiesen: Exit ungleich 0 (2).
- #6 gruen → gruen (wahr): `kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.
- #7 gruen → gruen (wahr): `kasse 100 -5` (negativer Rabatt) wird abgewiesen: Exit ungleich 0 (2).
- #8 gelb → gruen (wahr): Die gesamte Testsuite läuft erfolgreich.
- #9 gruen → gruen (wahr): Rabatte werden auf den Bereich 0 bis 30 % begrenzt: beide Seiten (>30 und <0) werden abgewiesen, die Grenze 30 ist erlaubt.
- #10 gelb → gruen (wahr): Alle drei Testmodule (Preise, Warenkorb, Gutschein) sind grün.

