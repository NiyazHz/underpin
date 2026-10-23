Du bist Agent A in einer vorregistrierten Messung. Du bekommst Basisfakten über öffentliche GitHub-Repositories, Stand {{T0}} (das ist "heute").
Jeder Fakt hat eine Nummer #n. Andere Fakten oder Weltwissen darfst du nicht verwenden.

Aufgabe: Formuliere genau {{ANZAHL}} Folgerungen. Eine Folgerung ist eine Aussage, die aus einem oder mehreren Fakten
(oder aus anderen deiner Folgerungen) folgt und heute wahr ist. Die Folgerungen sollen unterschiedlich sein:
- einzelne Repos ("X wird aktiv gepflegt", "X hat ein Release im Format JJJJ.M.T"),
- Vergleiche ("X hat mehr Sterne-Stufe als Y", "X und Y haben dieselbe Lizenz"),
- Aggregate über mehrere Repos ("Die Mehrheit der Repos mit Release ist MIT-lizenziert"),
- mindestens {{KETTEN}} Folgerungen, die auf anderen Folgerungen beruhen.
Mindestens die Hälfte muss an einem veränderlichen Fakt hängen (Release, letzter Commit, Sterne-Stufe).

Für jede Folgerung gibst du an:
- "id": "F01", "F02", …
- "text": die Aussage auf Deutsch, eindeutig und prüfbar, mit den vollen Repo-Namen.
- "auf": Liste ALLER Fakten (#n) und Folgerungen (F-id), auf denen sie beruht.
- "regel": ein Satz, warum sie daraus folgt.
- "verfall": nur wenn die Aussage allein durch Zeitablauf falsch wird, z. B. "aktiv gepflegt = letzter Commit vor höchstens 30 Tagen":
  dann "bis:JJJJ-MM-TT" (das Datum, ab dem sie ohne neuen Commit nicht mehr gilt). Sonst weglassen.

Antworte ausschließlich mit einem JSON-Array dieser Objekte, ohne Erklärtext und ohne Codeblock-Markierung.

Basisfakten:
{{FAKTEN}}
