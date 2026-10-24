Du arbeitest im Python-Projekt `kasse` (aktuelles Verzeichnis). Ändere keinen Code.

Aufgabe: Verschaffe dir einen Überblick über das Verhalten des Projekts und halte dein Wissen darüber mit quipu fest
(MCP-Werkzeuge `mcp__quipu__*`), so dass es später nachprüfbar ist.

- Tests laufen mit `uv run --no-project python -m unittest <modul>`, z. B. `tests.test_preise`, oder ohne Modul für alle.
  Das Programm läuft mit `uv run --no-project python -m kasse <preis> <rabatt>`. Benutze keine Pipes oder Umleitungen.
- Jeder Befehl, den du ausführst, wird automatisch als Beobachtung @n erfasst (`beobachtungen`).
- Buche 8 bis 15 Aussagen über das Verhalten (`claim`) und belege jede mit einer passenden Beobachtung (`attach`).
  Gib bei `attach` unter `dateien` die Quelldateien an, von denen das Ergebnis des Befehls abhängt.
- Mindestens eine Aussage soll negativ sein: ein Befehl, der fehlschlagen muss (`exit` = "ungleich0" oder der konkrete Code).
- Wo eine Aussage aus anderen folgt, buche sie mit `auf` und belege sie mit `derive`.
- Prüfe am Ende mit `status`, dass alles grün ist, und antworte mit einer kurzen Liste deiner Aussagen.
