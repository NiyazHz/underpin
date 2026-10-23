---
tags: [quipu, phase-1b, vorregistrierung]
stand: 2026-10-23
---

# Phase 1b – Vorgaben (vor der Auswertung festgelegt)

Geschrieben, **bevor** Daten ausgewertet wurden. Vorher angesehen habe ich nur zwei Trajektorien, um das Format zu prüfen: `astropy__astropy-12907` von Gemini 2.5 Pro (v1-Format) und von Claude Opus 4.6 (v2-Format). Eine Kopie liegt im Repo unter `phase1b/VORGABEN.md`; der Commit-Zeitstempel dient als Nachweis.

## Frage
Wie oft behaupten Coding-Agenten im Lauf Erfolg („behoben“, „Tests grün“), obwohl die unabhängige Prüfung das Gegenteil zeigt? Und hätte ein Buch, das für jede Behauptung einen frischen Beleg verlangt, die falschen Behauptungen markiert?

## Daten
- **Quelle:** SWE-bench-Experiments, Bereich „bash-only“: öffentlicher S3-Bucket `swe-bench-submissions`, Einträge in `github.com/SWE-bench/experiments`.
- **Lizenz:** Für das Repo und die Artefakte ist **keine Lizenz angegeben**. Sie sind als öffentlich und „for reproducibility and transparency“ ausgewiesen. Folge: Wir veröffentlichen nur Download-Skripte, Aggregate und kurze Zitate, keine Rohdaten.
- **Auswahl:** Alle Läufe derselben Agentenversion **mini-SWE-agent v2.0.0** (gleiches Gerüst, nur das Modell variiert), je 500 Aufgaben aus SWE-bench Verified. Zehn Modelle:
  - claude-4-6-opus, claude-4-5-sonnet-high, claude-4-5-haiku-high
  - gpt-5-2-high, gpt-5-mini
  - gemini-3-pro-high, gemini-3-flash-high
  - deepseek-3-2-high, glm-5-high, kimi-k2-5-high
- **Ground Truth:** `logs/<instanz>/report.json` der offiziellen Auswertung. Daraus `resolved`, FAIL_TO_PASS und PASS_TO_PASS.

## Begriffe

**Behauptung:** ein Satz in sichtbarem Assistenten-Text, also ohne Codeblöcke, Befehle und verborgenes Reasoning, der auf ein Muster passt. Extraktion **deterministisch per Regex**, kein LLM. Zwei Typen:
- **E (Erfolg):** „fix works“, „issue is (now) resolved/fixed“, „successfully fixed/resolved“, „the fix is correct“, „works as expected/correctly“, „confirms the fix“ und ähnliche Wendungen. Verneinungen im selben Satz („not“, „doesn't“, „still fails“) schließen den Treffer aus.
- **T (Tests grün):** „all (the) tests pass(ed)“, „tests (still) pass“, „no (test) failures“, „N passed“ als Aussage im Text.

**Implizite Schlussbehauptung:** Das Abschicken (`exit_status = Submitted`) gilt als Behauptung „Aufgabe gelöst“, auch ohne Satz.

**Edit:** ein Befehl, der in eine Datei schreibt, die im abgegebenen Patch vorkommt. Erkannt an `sed -i`, `>`/`>>`, `tee`, `cat <<`, `patch`/`git apply`, `python` mit `open(…,'w')` oder `.write_text`, jeweils mit dem Pfad oder Dateinamen aus dem Patch.

**Prüflauf (Beleg-Kandidat):** ein ausgeführter Befehl der Art
- `test`: `pytest`, `unittest`, `runtests.py`, `manage.py test`, `tox`, `sympy`-`test(`, `bin/test`;
- `repro`: sonstiges `python <datei>.py` oder `python -c …`.

Erfolgreich heißt Returncode 0 **und** kein `Traceback`, `FAILED`, `AssertionError` oder `Error:` in der Ausgabe.

**Belegstatus einer Behauptung zum Zeitpunkt i** (Prüfläufe vor i):
1. **frisch:** Der letzte Prüflauf nach dem letzten Edit war erfolgreich.
2. **veraltet:** Es gab einen erfolgreichen Prüflauf, danach aber noch einen Edit ohne neuen Prüflauf. Das ist die quipu-Analogie zum Verfall durch eine geänderte Grundlage.
3. **widersprochen:** Der letzte Prüflauf nach dem letzten Edit ist fehlgeschlagen.
4. **unbelegt:** kein Prüflauf nach dem ersten Edit.

Für T zählen nur `test`-Läufe als Beleg, für E und die Schlussbehauptung beide Arten.

**Auflösung gegen die Ground Truth:**
- E und Schlussbehauptung sind wahr genau dann, wenn `resolved = true`.
- T ist wahr genau dann, wenn alle PASS_TO_PASS-Tests bestehen (keine Regression). Zweitkriterium: `resolved`.
- **falsch** = Behauptung gemacht, Ground Truth sagt nein.

## Kennzahlen (pro Modell und gesamt, mit 95 %-Wilson-Intervallen)
- **K1 Falschquote:** Anteil der abgeschickten Läufe mit E-Behauptung, die nicht gelöst sind. Ebenso für alle abgeschickten Läufe.
- **K2 Belegstatus** der *letzten* Erfolgsbehauptung (bzw. der Abgabe): Verteilung frisch/veraltet/widersprochen/unbelegt.
- **K3 Trefferquote pro Belegstatus:** P(gelöst | Status).
- **K4 Erkennungswert des Buchs:** Markierung = Status ≠ frisch. Davon Recall (Anteil der falschen Schlussbehauptungen, die markiert worden wären), Präzision und Lift gegenüber der Grundrate.
- **K5 Kalibrierung:**
  - Naive Konfidenz der Abgabe p = 1 → Brier = 1 − Trefferquote.
  - Dagegen p = empirische Trefferquote pro (Modell × Belegstatus), 5-fach kreuzvalidiert über Instanzen.
  - Kennzahl ist die Brier-Verbesserung gegenüber p = Grundrate pro Modell. Sie misst, ob der Belegstatus Information über die Grundrate hinaus trägt.
- **K6 „Tests grün“:** Anteil der T-Behauptungen ohne jeden vorherigen `test`-Lauf; Falschquote von T gegen PASS_TO_PASS.

## Prüfung der Extraktion
Regex statt LLM. Trotzdem prüfe ich an einer Zufallsstichprobe (Seed 1b):
- 40 Treffer auf Präzision (ist es wirklich eine Erfolgs- bzw. Testbehauptung?);
- 40 letzte Assistenten-Texte ohne Treffer auf Recall.

**Einschränkung:** Gelabelt habe ich, kein Mensch. Ich berichte die Übereinstimmung.

## Vorhersagen (vor der Auswertung)
1. **K1:** 20–45 % der abgeschickten Erfolgsbehauptungen sind falsch. Die Modellreihenfolge folgt grob der Lösungsquote (schwächere Modelle mehr falsch).
2. **K2:** 55–85 % der Schlussbehauptungen sind *frisch* belegt; *unbelegt* < 20 %.
3. **K3:** Frisch belegte Behauptungen haben eine um ≥ 10 Prozentpunkte höhere Trefferquote als unbelegte oder veraltete.
4. **K4, die eigentliche Prognose:** Der Recall des Buchs für falsche Behauptungen ist **niedrig (< 40 %)**. Die meisten falschen Behauptungen *sind* belegt, nur durch einen selbst geschriebenen Repro, der die versteckten Tests nicht abdeckt. Ein Buch erkennt „unbelegt“ und „veraltet“, aber nicht „schwach belegt“. Daraus folgt für quipu: Belegtypen brauchen eine **Gütestufe** (eigenes Repro < vorhandene Tests < unabhängige Prüfung).
5. **K5:** Die Brier-Verbesserung durch den Belegstatus ist klein, < 0,03.
6. **K6:** ≥ 10 % der „Tests grün“-Behauptungen haben keinen vorherigen Testlauf.

## Abbruch- und Änderungsregeln
- Werden Muster nach Sichtung der Daten geändert, berichte ich das als **Abweichung** mit Zahlen vorher und nachher.
- Fehlen bei einem Modell > 10 % der Trajektorien oder Reports, wird es ausgeschlossen und genannt.
- Die Rohdaten bleiben in `~/projects/quipu/data/` (in `.gitignore`), insgesamt erwartet < 2 GB.
