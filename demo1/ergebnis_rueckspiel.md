# Demo 1 Rückspiel: Ergebnistabellen

t0 = 2026-07-31T00:00:00Z, 80 Repos, 381 Basisfakten, 120 Folgerungen

Folgerungen zu t0 laut Prädikat wahr: 120 von 120 (falsche werden nicht als 'gekippt' gewertet)

## K1 Anteil geänderter Basisfakten (gegen t0, nur rekonstruierbare)

| Zeitpunkt | release | commit | sterne | lizenz | archiviert | release+commit |
|---|---|---|---|---|---|---|
| 2026-08-14 | 39/65 | 65/78 | – | 0/73 | – | 73 % |
| 2026-08-28 | 45/65 | 67/78 | – | 0/73 | – | 78 % |
| 2026-09-25 | 51/65 | 73/78 | – | 0/73 | – | 87 % |
| 2026-10-23 | 57/65 | 74/78 | – | 0/73 | – | 92 % |

## K2/K3 Kaskade gegen Vergleichsverfahren

Gewertet: Folgerungen, die zu t0 wahr sind und nur rekonstruierbare Fakten lesen. Gekippt: zu t0 wahr, zu t falsch.

| Zeitpunkt | gewertet | gekippt | K2 alle (Wilson) | K2 vollständig | Fehlalarme V2 | V1 | V1b | V1c Recall | V1c Fehlalarme | Prüfungen audit |
|---|---|---|---|---|---|---|---|---|---|---|
| 2026-08-14 | 82 | 14 | 14/14 [0.78–1.00] | 14/14 | 37 | 68 | 68 | 12/14 | 55 | 223 |
| 2026-08-28 | 82 | 15 | 15/15 [0.80–1.00] | 15/15 | 42 | 67 | 67 | 12/15 | 57 | 223 |
| 2026-09-25 | 82 | 20 | 20/20 [0.84–1.00] | 20/20 | 40 | 62 | 62 | 19/20 | 53 | 381 |
| 2026-10-23 | 82 | 18 | 18/18 [0.82–1.00] | 18/18 | 43 | 64 | 64 | 18/18 | 55 | 223 |

K2 (alle) am Hauptzeitpunkt 2026-09-25: Cluster-Bootstrap über Repos 95-%-KI [1.00–1.00]

## K4 Vollständigkeit von beruht_auf

118 von 120 Folgerungen (98 %) nennen alle Fakten, die ihr Prädikat liest.

Unvollständig: F66, F111

## K5 Prüfaufwand

Neuerhebung: 240 URLs je Zeitpunkt; audit siehe Spalte oben.
