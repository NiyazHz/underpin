# Demo 1 Rückspiel: Ergebnis

Stand 24.10.2026. Vorregistriert in `docs/VORGABEN-v0.1.md` §5 und `demo1/VORGABEN.md`. Tabellen: `ergebnis_rueckspiel.md`.
80 Repos, 381 Basisfakten, 120 Folgerungen (Agent A: Sonnet 5.5), Wahrheit über Prädikate (Agent B: Opus 5.5).
Alle 120 Folgerungen sind zu t0 laut Prädikat wahr. **Gewertet: 82.** 38 lesen einen im Rückspiel nicht rekonstruierbaren Fakt
(Sterne, archiviert, 5 Lizenzen, 2 Releases) und werden nicht gewertet.

## Bewertung am Hauptzeitpunkt (t0 + 56 Tage = 25.09.2026): **Teilerfolg**

| Stufe (in Reihenfolge) | Bedingung | Wert | |
|---|---|---|---|
| 1 nicht auswertbar | < 10 gekippt | 20 gekippt | nein |
| 2 Misserfolg | Wilson-Untergrenze K2 < 0,70 oder K2 < 0,85 | K2 = 20/20 = 1,00 [0,84–1,00] | nein |
| 3 **Teilerfolg** | K2 ≥ 0,85, aber Fehlalarme V2 > 0,5 × V1b | 40 > 0,5 × 62 = 31 | **ja** |

## Vorhersagen (8 Wochen)

| # | Vorhersage | Ergebnis | |
|---|---|---|---|
| 1 | K1 Release+Commit ≥ 25 % | 87 % | ✓ |
| 2 | K2 alle ≥ 0,85, vollständig ≥ 0,95 | 1,00 / 1,00 | ✓ |
| 3 | 30–80 % der V2-Markierungen sind Fehlalarme | 40 von 60 = 67 % | ✓ |
| 4 | Fehlalarme V2 ≤ 0,5 × V1b | 40 / 62 = 0,65 | ✗ |
| 5 | K4 zwischen 70 % und 95 % | 98 % (118/120) | ✗ (höher) |
| 6 | V1c-Recall < 0,7 | 0,95 (19/20) | ✗ |

Über die vier Zeitpunkte (2/4/8/12 Wochen): gekippt 14/15/20/18, K2 jeweils 1,00, Fehlalarme V2 37/42/40/43, V1b 68/67/62/64.

## Einordnung

- **Fehlalarme:** 31 der 40 sind „X wird (nicht) aktiv gepflegt“. Das Commit-Datum hat sich geändert, die Folgerung gilt
  trotzdem. quipu sieht nur, dass die Grundlage sich geändert hat, nicht ob die Folgerung überlebt. Das ist der Preis
  der Kaskade, und er ist hier höher als vorhergesagt.
- **V1 = V1b** zu jedem Zeitpunkt: Nach 14 Tagen sind alle TTLs abgelaufen, und in fast jedem Repo hat sich ein Fakt geändert.
  Beide Vergleichsverfahren markieren also alles. V2 spart gegenüber „alles neu prüfen“ 22 von 62 Fehlalarmen (35 %).
- **V1c** ist stark, weil A in jeden Text den vollen Repo-Namen schreibt und sich bei 92 % der Repos etwas ändert. Es markiert
  aber ebenfalls fast alles (53 Fehlalarme). Vorhersage 6 lag daneben.
- **K2 = 1,00** ist im Rückspiel teilweise konstruktionsbedingt: `audit` sieht genau die rekonstruierten Antworten (K0 = 1),
  und `beruht_auf` ist zu 98 % vollständig. Gemessen ist damit vor allem, dass Graph und Verfall (`bis:`) jede Kippung erreichen.
  Der Cluster-Bootstrap ist entartet [1,00–1,00], weil keine Kippung fehlt.
- **K4 98 %:** Unvollständig sind F66 und F111 (Aggregate über Repo-Listen). Vorhergesagt waren 70–95 %. A nennt seine Grundlagen
  vollständiger als erwartet, wohl weil es ohne Werkzeuge aus einer festen Faktenliste arbeitet.
- **Wahrheit = ein Modell.** Lesarten von B gelten unverändert, z. B. F01 („Stichtag 2026-07-31“): Jeder spätere Commit macht es falsch.
- **Prüfaufwand (K5):** `audit` macht 223 Prüfungen je Zeitpunkt, nach 8 Wochen 381, weil dann auch die 30-Tage-TTLs fällig sind.
  Eine Neuerhebung braucht 240 URLs. Der Grund für den Unterschied: Je Repo hängen drei Fakten an derselben URL `/repos/o/r`,
  und jeder Fakt wird einzeln geprüft. `audit` spart hier also kaum Abrufe; wenn alles fällig ist, macht es sogar mehr.

## Verbrauch

M3-Clienttest 0,06 USD, Agent A 0,33 USD (42k Token ohne Cache-Lesen), Agent B 0,39 USD (25k). Zusammen 0,78 USD.
