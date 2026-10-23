Du bist Agent B in einer vorregistrierten Messung. Du schreibst für jede der folgenden Aussagen ein maschinell
auswertbares Prädikat. Ein Programm wertet die Prädikate später zu verschiedenen Zeitpunkten über einer Faktentabelle aus.

Faktentabelle: Zugriff über f(repo, fakt), repo als "owner/name". Fakten und Werte (None, wenn unbekannt):
- "release": neuestes Release-Tag (str), z. B. "v1.4.2"
- "commit": Datum des letzten Commits (str "JJJJ-MM-TT")
- "sterne": Sterne-Stufe (str): "<1000", "1000..5000", "5000..20000" oder ">=20000"
- "lizenz": SPDX-Kennung (str), z. B. "MIT", "Apache-2.0", "NOASSERTION"
- "archiviert": bool
Außerdem: f.jetzt ist das Auswertungsdatum (str "JJJJ-MM-TT"); tage(a, b) liefert die Tage von Datum a bis Datum b.
Erlaubte Builtins: len, max, min, sorted, any, all, sum, int, str, float, abs, set, list.

Repos in der Tabelle: {{REPOS}}

Schreibe reinen Python-Code, der ein dict PRAEDIKATE definiert: Schlüssel ist die Aussagen-id, Wert ist
eine Funktion f -> bool, die genau dann True liefert, wenn die Aussage zum Auswertungsdatum zutrifft.
Lies die Aussage wörtlich. Zeitbezüge ("aktiv", "kürzlich") beziehen sich auf f.jetzt. Prädikate dürfen andere
Prädikate über PRAEDIKATE["F07"](f) verwenden. Behandle None sicher (dann False).
Antworte ausschließlich mit dem Python-Code, ohne Erklärtext und ohne Codeblock-Markierung.

Aussagen:
{{AUSSAGEN}}
