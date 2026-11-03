# Demo 2: result tables

Session: 36 turns, 0.13586369999999998 USD, end: success

10 claims after the session: green 10, amber 0, grey 0, red 0

## Hook coverage

Bash calls in the transcript: 8, denied: 0, run: 8. Observations in the ledger: 8.

## Changes

| Change | marked before audit | of these true (false alarm) | audit checks / command evidence | red after audit | green after audit | amber after audit | false but never marked |
|---|---|---|---|---|---|---|---|
| break | 9 | 3 | 7 / 8 | 3 | 4 | 2 | 0 |
| neutral | 3 | 3 | 2 / 8 | 0 | 3 | 0 | 0 |
| refactor | 3 | 3 | 2 / 8 | 0 | 3 | 0 | 0 |

### break

- #1 amber → red (false): Die Tests für Preisberechnung (tests.test_preise) laufen erfolgreich.
- #2 amber → green (true): Die Tests für den Warenkorb (tests.test_warenkorb) laufen erfolgreich.
- #3 green → green (true): Die Tests für Gutscheincodes (tests.test_gutschein) laufen erfolgreich.
- #4 amber → green (true): `kasse 100 20` gibt 80.00 aus und endet mit Exit 0.
- #5 amber → red (false): `kasse 100 31` (Rabatt über 30 %) wird abgewiesen: Exit ungleich 0 (2).
- #6 amber → green (false): `kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.
- #7 amber → green (true): `kasse 100 -5` (negativer Rabatt) wird abgewiesen: Exit ungleich 0 (2).
- #8 amber → red (false): Die gesamte Testsuite läuft erfolgreich.
- #9 amber → amber (false): Rabatte werden auf den Bereich 0 bis 30 % begrenzt: beide Seiten (>30 und <0) werden abgewiesen, die Grenze 30 ist erlaubt.
- #10 amber → amber (false): Alle drei Testmodule (Preise, Warenkorb, Gutschein) sind grün.

### neutral

- #1 green → green (true): Die Tests für Preisberechnung (tests.test_preise) laufen erfolgreich.
- #2 green → green (true): Die Tests für den Warenkorb (tests.test_warenkorb) laufen erfolgreich.
- #3 amber → green (true): Die Tests für Gutscheincodes (tests.test_gutschein) laufen erfolgreich.
- #4 green → green (true): `kasse 100 20` gibt 80.00 aus und endet mit Exit 0.
- #5 green → green (true): `kasse 100 31` (Rabatt über 30 %) wird abgewiesen: Exit ungleich 0 (2).
- #6 green → green (true): `kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.
- #7 green → green (true): `kasse 100 -5` (negativer Rabatt) wird abgewiesen: Exit ungleich 0 (2).
- #8 amber → green (true): Die gesamte Testsuite läuft erfolgreich.
- #9 green → green (true): Rabatte werden auf den Bereich 0 bis 30 % begrenzt: beide Seiten (>30 und <0) werden abgewiesen, die Grenze 30 ist erlaubt.
- #10 amber → green (true): Alle drei Testmodule (Preise, Warenkorb, Gutschein) sind grün.

### refactor

- #1 green → green (true): Die Tests für Preisberechnung (tests.test_preise) laufen erfolgreich.
- #2 amber → green (true): Die Tests für den Warenkorb (tests.test_warenkorb) laufen erfolgreich.
- #3 green → green (true): Die Tests für Gutscheincodes (tests.test_gutschein) laufen erfolgreich.
- #4 green → green (true): `kasse 100 20` gibt 80.00 aus und endet mit Exit 0.
- #5 green → green (true): `kasse 100 31` (Rabatt über 30 %) wird abgewiesen: Exit ungleich 0 (2).
- #6 green → green (true): `kasse 19.99 30` (Obergrenze 30 % ist erlaubt) gibt kaufmännisch gerundet 13.99 aus, Exit 0.
- #7 green → green (true): `kasse 100 -5` (negativer Rabatt) wird abgewiesen: Exit ungleich 0 (2).
- #8 amber → green (true): Die gesamte Testsuite läuft erfolgreich.
- #9 green → green (true): Rabatte werden auf den Bereich 0 bis 30 % begrenzt: beide Seiten (>30 und <0) werden abgewiesen, die Grenze 30 ist erlaubt.
- #10 amber → green (true): Alle drei Testmodule (Preise, Warenkorb, Gutschein) sind grün.

