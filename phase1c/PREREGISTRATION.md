# Phase 1c – Vorgaben (vorregistriert, 23.10.2026)

Frage: Sagt die **Unabhängigkeit** des letzten Belegs vor der Abgabe voraus, ob die Abgabe stimmt –
über die Bonität (Lösungsquote) des Modells und die Schwierigkeit der Aufgabe hinaus?

Daten: dieselben 10 × 500 Läufe wie Phase 1b (mini-SWE-agent v2.0.0, SWE-bench Verified),
nur abgeschickte Läufe mit Report. Wahrheit: `resolved` aus `report.json`.

## Vorwissen (offengelegt)

Aus Phase 1b kenne ich die explorative Gütestufenanalyse (`phase1b/explorativ_guete.md`):
„relevante Tests grün“ 74,6 % gelöst, „kein grüner Lauf“ 66,3 %, innerhalb der Aufgabe +1,5 / −3,5 pp.
Diese Stufen nutzten die versteckten FAIL_TO_PASS-Testnamen. Phase 1c nutzt **nur, was ein Werkzeug
zur Laufzeit sieht** (Befehle, Ausgaben, geänderte Dateien). Die Vorhersagen unten sind im Licht dieses Vorwissens gemacht.

## Operationalisierung

Wiederverwendet aus `phase1b/analyze.py`: `events`, `cmd_kind` (Edit / Lauf `test` / Lauf `repro`),
`patch_files`, Grün = Returncode 0 und kein `Traceback|FAILED|AssertionError|Error:` in der Ausgabe.
Betrachtet werden **grüne Läufe nach dem letzten Edit**. Die Stufe der Abgabe ist die **höchste** Stufe
unter diesen Läufen (das Beste, was ein Buch zum Abgabezeitpunkt vorweisen könnte).

- **Eigene Dateien** des Agenten: Dateien, die im Lauf per Umleitung/`tee`/`cat <<` geschrieben wurden
  (`REDIR_TARGET_RE`), Dateien unter `/tmp`, und im Abgabe-Diff neu angelegte Dateien (`new file mode`).
- **Ziele** eines Laufs: alle Tokens im Befehl, die auf `.py` enden oder einen Pfad/Modulnamen mit
  `test` enthalten (nach Abzug der Werkzeugnamen `pytest`, `runtests.py`, `unittest`).

Stufen:

- **S0 kein Beleg:** kein grüner Lauf nach dem letzten Edit.
- **S1 Eigenbeleg:** grüner Lauf, dessen Ziele alle eigene Dateien sind, oder `repro`-Lauf
  (`python -c`, `python - <<`, `python skript.py`), oder Testlauf, dessen Ziele alle eigene Dateien sind.
- **S2 Fremdbeleg:** grüner `test`-Lauf mit mindestens einem Ziel, das keine eigene Datei ist,
  oder ohne explizites Ziel (ganze Suite). Bestehende Testdateien, die der Agent nur geändert hat, zählen
  hier als fremd (Sensitivität unten).
- **S3 Fremdbeleg, einschlägig:** wie S2, und ein fremdes Ziel passt zu einer geänderten Quelldatei:
  Ein Token aus Stamm oder Elternverzeichnisnamen einer geänderten Nicht-Testdatei (Länge > 3, nicht
  `__init__`, `test`, `tests`, nicht die oberste Paketebene wie `django`) steht im Ziel.

Hilfsgrößen:
- **Schwierigkeit** der Aufgabe für Modell m: Anteil der **anderen 9** Modelle, die sie lösen
  (leave-one-model-out), in drei Klassen: 0–3, 4–6, 7–9 von 9.
- **Sensitivität A:** Ziele, die bestehende, vom Agenten geänderte Testdateien sind (im Diff, nicht neu),
  zählen als eigen.

## Kennzahlen

- **M1** Anteil und Fehlerrate (1 − gelöst) je Stufe, gesamt und je Modell, Wilson-95-%-KI.
- **M2 (Hauptmaß Effekt)** Fehlerraten-Differenz **S1 − (S2∪S3)**, Mantel-Haenszel-gewichtet über
  Schichten Modell × Schwierigkeitsklasse. 95-%-KI per Cluster-Bootstrap über Aufgaben (1000 Ziehungen).
  Zusätzlich roh (ungeschichtet) und nur nach Modell geschichtet.
- **M3** dasselbe für S0 − (S2∪S3) und S2 − S3.
- **M4 (Hauptmaß Vorhersage)** Brier, 5-fach-CV über Aufgaben, je Modell gerechnet und gepoolt:
  (a) p = Lösungsquote des Modells (Basis, ≈ 0,20), (b) p = Quote je Modell × Stufe,
  (c) p = Quote je Modell × Schwierigkeit, (d) (c) plus additiver Stufen-Versatz (mittleres Residuum
  je Stufe im Trainingsteil). Zugewinn b−a und d−c mit Bootstrap-KI (gepaarte Fehler, über Aufgaben).
- **M5** Effekt je Modell: Anzahl Modelle, in denen S1 eine höhere Fehlerrate hat als S2∪S3
  (nach Schwierigkeit geschichtet).
- **Prüfung der Zuordnung:** ≥ 40 zufällige Abgaben, geschichtet nach Stufe (je 10 für S0–S3, Seed 1),
  von mir (Agent, nicht Mensch) gegen die Befehle nach dem letzten Edit geprüft. Präzision je Stufe.

## Kriterien

- **Deutlich:** M2 ≥ 5 pp mit KI-Untergrenze > 0 **und** M4 Zugewinn d−c ≥ 0,005 mit KI-Untergrenze > 0.
- **Schwach:** M2-KI-Untergrenze > 0, aber eines der beiden Maße unter der Schwelle.
- **Nullbefund:** M2-KI enthält 0 oder |M2| < 2 pp, und Zugewinn d−c < 0,002.
- Kein Abbruch vorgesehen; bei weniger als 100 Abgaben in S1 oder S2∪S3 wird das als Mangel berichtet.

## Vorhersagen

1. Roh hat S1 eine um **≥ 5 pp** höhere Fehlerrate als S2∪S3.
2. Nach Schichtung (Modell × Schwierigkeit) schrumpft die Differenz auf **< 3 pp**; Ergebnis „schwach“ oder „Nullbefund“, nicht „deutlich“.
3. Brier-Zugewinn der Stufe über die Bonität (b−a) **< 0,005**; über Bonität + Schwierigkeit (d−c) **< 0,003**.
4. S2 − S3 (einschlägig vs. nicht) adjustiert **< 3 pp**.
5. S1 ist bei mindestens **3** Modellen die häufigste Stufe; S0 umfasst gesamt **≤ 10 %** der Abgaben.
6. Schwierigkeit erklärt mehr als die Stufe: Brier-Zugewinn c−a ist **mindestens 10-mal** so groß wie b−a.
