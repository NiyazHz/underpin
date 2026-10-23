# Phase 1c – Ergebnis: Unabhängigkeit des Belegs

Stand 23.10.2026. Vorgaben: `VORGABEN.md` (Commit d57c2cb, vor der Auswertung). Tabellen: `ergebnis_tabellen.md`.
Daten: 4.951 Abgaben, 10 Modelle, SWE-bench Verified, mini-SWE-agent v2.0.0.

## Kurz

**Nullbefund.** Wie unabhängig der letzte Beleg ist, sagt fast nichts darüber, ob die Abgabe stimmt,
sobald man Modell und Aufgabenschwierigkeit kennt. Der große Störfaktor ist die **Aufgabe**, nicht der Beleg.

| Stufe | Anteil | Fehlerrate |
|---|---|---|
| S0 kein grüner Lauf nach letztem Edit | 17 % | 33,7 % |
| S1 nur Eigenbeleg (eigenes Skript/Repro) | 34 % | 30,2 % |
| S2 fremde Projekttests, Name passt nicht | 11 % | 30,1 % |
| S3 fremde Projekttests, Name passt zur geänderten Datei | 38 % | 25,6 % |

Differenz der Fehlerrate S1 − (S2∪S3), 95-%-KI per Cluster-Bootstrap über Aufgaben:
- roh: **+3,6 pp** [−0,1; +6,9]
- geschichtet nach Modell: +3,0 [−1,0; +7,1]
- geschichtet nach Modell × Schwierigkeit: **+1,8 pp** [+0,1; +3,7]

S0 − Fremdbeleg: roh +7,1, adjustiert +3,1 [−0,1; +6,2].
Je Modell (adjustiert) ist S1 in 7 von 10 Modellen schlechter. Die großen Werte stammen von
GPT-5.2 (+12) und GPT-5-mini (+9), beide mit nur 51 bzw. 38 Fremdbelegen. Bei den Claude-Modellen und
DeepSeek liegt der Wert zwischen −2,4 und +0,4.

Brier-Score mit 5-facher Kreuzvalidierung:

| Vorhersage aus | Brier |
|---|---|
| (a) Bonität des Modells | 0,204 |
| (b) Bonität + Stufe | 0,204 (Zugewinn −0,0001 [−0,0015; +0,0014]) |
| (c) Bonität + Schwierigkeit | 0,084 (Zugewinn +0,120) |
| (d) Bonität + Schwierigkeit + Stufe | 0,084 (Zugewinn +0,0001) |

Auffällig: Claude Opus 4.6 gibt in 16 % der Fälle ohne grünen Lauf ab, und genau dort ist es am häufigsten richtig
(14 % falsch). Wer ohne Prüfung abgibt, tut das offenbar bei leichten Aufgaben.

## Kriterien und Vorhersagen

Kriterium: Die adjustierte Differenz von +1,8 pp hat eine KI-Untergrenze über 0, liegt aber unter 2 pp,
und der Brier-Zugewinn ist praktisch null. Damit sind die Bedingungen für „schwach“ und für „Nullbefund“
**beide** erfüllt, die Kriterien überschneiden sich (Fehler der Vorgabe). Inhaltlich ist es ein Nullbefund
für die Vorhersage, mit allenfalls einem kleinen Effekt im Mittel.

| # | Vorhersage | Ergebnis |
|---|---|---|
| 1 | roh S1 ≥ 5 pp schlechter als S2∪S3 | **falsch** (+3,6) |
| 2 | adjustiert < 3 pp, nicht „deutlich“ | eingetroffen (+1,8) |
| 3 | Brier-Zugewinn b−a < 0,005, d−c < 0,003 | eingetroffen (−0,0001 / +0,0001) |
| 4 | S2 − S3 adjustiert < 3 pp | eingetroffen (+1,2), aber S2/S3-Trennung unzuverlässig, siehe unten |
| 5 | S1 bei ≥ 3 Modellen häufigste Stufe **und** S0 ≤ 10 % | **falsch**: Der erste Teil traf zu (3 Modelle), S0 lag aber bei 17 % |
| 6 | Schwierigkeit bringt ≥ 10-mal mehr als die Stufe | eingetroffen (trivial, weil die Stufe ≈ 0 bringt) |

## Prüfung der Zuordnung (agentengelabelt, nicht vom Menschen)

- **Stichprobe 1** (Seed 1, 40 Fälle): Sie deckte Fehler auf und wurde nicht für die Präzision verwendet.
- **Stichprobe 2** (Seed 2, 40 Fälle, je 10 pro Stufe) nach der ersten Korrektur:
  - Achse eigen/fremd/kein Beleg: **37 von 40** richtig (S0 8/10, S1 9/10, S2 10/10, S3 10/10).
  - Fehler: zweimal fehlte ein Eigenbeleg (`pip install … && python -c …` und `python -m sphinx` auf eigenem Beispiel), einmal wurde ein Edit per Python-Skript bei leerem Diff als Prüfung gezählt.
- **Stichprobe 3** (Seed 3, 20 Fälle S2/S3) nach der zweiten Korrektur:
  - S3 ist 10 von 10 Mal wirklich einschlägig.
  - S2 ist aber nur in 2 von 10 Fällen wirklich nicht einschlägig. Die Agenten wählen fast immer thematisch passende Tests (z. B. `aggregation` für `aggregates.py`), nur passt der Name nicht.
  - **S2 gegen S3 misst also Namensgleichheit, nicht Einschlägigkeit.** Die Hauptfrage S1 gegen Fremdbeleg ist davon nicht betroffen.

## Abweichungen von der Vorgabe

Alle Korrekturen entstanden nach der Prüfung der Stichproben und vor dem ersten Blick auf die Ergebnistabellen.

1. **Testlauf-Erkennung ersetzt.** `TEST_RE` aus 1b trifft auch bloße Erwähnungen (`pip install pytest`,
   `cat tox.ini`, Pfade `src/_pytest/…`, `from unittest import mock` in Repro-Skripten). Jetzt gilt nur ein
   Befehlsabschnitt als Testlauf, der mit einem Testläufer beginnt. Umklassifiziert wurden 8.127 Befehle.
   **Das betrifft auch Phase 1b:** Dort sind die Sensitivität „nur Tests als Beleg“ und K6 („ohne vorherigen
   Test“) mit dieser Ungenauigkeit belastet. Nachgerechnet habe ich das nicht.
2. Edit-Befehle zählen nicht mehr als Prüflauf. Skripte, die im selben Befehl geschrieben werden, gelten als eigen.
3. Django-Testlabels ohne Punkt (`sessions_tests`) gelten als Ziel. Die Erkennung von Testdateien läuft jetzt über Pfadmuster statt über
   `"test" in Pfad`. Vorher fielen alle pytest-dev-Quelldateien heraus, weil ihr Pfad `_pytest` enthält.
4. Es gab drei Stichproben statt einer (Seed 2 für die Präzision statt Seed 1).
5. Die Kriterien „schwach“ und „Nullbefund“ überschneiden sich, siehe oben.

## Grenzen

- Die Schwierigkeit stammt aus den Ergebnissen der anderen 9 Modelle (leave-one-model-out). Zur Laufzeit hat ein Werkzeug
  diese Information nicht. Sie dient hier nur der Kontrolle des Störfaktors und ist kein verfügbares Signal.
- Untersucht ist nur ein Agentengerüst und eine Benchmark. Die versteckten Tests sind selbst „fremde Tests“. Ob ein
  unabhängiger Prüfer in der Praxis mehr bringt als hier, bleibt offen: Gemessen ist nur, ob der Agent fremde Tests
  *selbst ausgewählt und ausgeführt* hat, nicht ein echtes Vier-Augen-Prinzip.

## Folgerung für den v0.1-Kern

- Die Gütestufe des Belegs taugt nicht als Wahrheitssignal. Das Buch soll sie aufzeichnen, aber nicht als Bonitätsmaß verkaufen.
- Was vorhersagt, ist die **Schwierigkeit der Aufgabe** (Brier 0,20 → 0,08). Ein echtes Vier-Augen-Prinzip
  müsste einen **vom Agenten nicht ausgewählten** Prüfer haben (z. B. Tests, die der Mensch oder ein zweiter Agent
  festlegt). Die Selbstauswahl fremder Tests reicht nicht.
- Für v0.1 heißt das: Kalibrierung pro Agent **und pro Aufgabenklasse**. Eine Schwierigkeitsschätzung zur
  Laufzeit (z. B. Diffgröße, Anzahl geänderter Dateien, Fehlschläge unterwegs) wäre die nächste Messung, bevor sie in den Kern geht.
