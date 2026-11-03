# Demo 1 – Vorgaben Rückspiel (vorregistriert)

Stand 23.10.2026. Konkretisiert `docs/VORGABEN-v0.1.md` §5. Diese Datei, `konfig.json`, `repos.json`, alle Skripte
in `demo1/`, `folgerungen.json` (Agent A) und `praedikate.py` (Agent B) werden committet, **bevor** Folgerungen gebucht
und Inventuren gerechnet werden. Rohdaten (API-Antworten) bleiben lokal in `data/demo1/`.

## Festlegungen

- **Auswahl:** GitHub-Suche `topic:mcp-server`, sortiert nach Sternen, am 23.10.2026 abgerufen und in `repos.json` eingefroren.
  Demo 1 nimmt die ersten 40, bei Erweiterung die ersten 80.
  Bekannte Verzerrung: Ausgewählt wird nach dem heutigen Stand. Repos, die seit t0 stark gewachsen sind, sind überrepräsentiert.
- **Zeit:** Start S = 2026-10-23, t0 = S − 84 Tage = **2026-07-31**. Inventuren bei t0 + 14, 28, **56 (Hauptzeitpunkt)** und 84 Tagen.
- **Basisfakten** (`fakten.py`): fünf je Repo. URL, JSON-Pfad, Extraktor und Verfall stehen im Schema.

  | Fakt | Verfall | Rückspiel |
  |---|---|---|
  | Release-Tag | ttl:14d | ja |
  | Datum des letzten Commits | ttl:14d | ja |
  | Sterne-Stufe (Grenzen 1000/5000/20000) | ttl:14d | nein, konstant |
  | Lizenz | ttl:30d | ja, falls die Lizenzdatei seit t0 unverändert ist, sonst nicht gewertet |
  | archiviert | ttl:30d | nein, konstant |

  Fehlt ein Fakt zu t0 (z. B. kein Release), wird er nicht gebucht.
- **Rekonstruktion** (`fakten.antworten`):
  - Release zu t: neuestes Release ohne Entwurf und ohne Vorabversion mit `published_at ≤ t`, maximal nach `created_at`. Bis zu 5 Seiten zu je 100.
    Reichen sie nicht bis t, gilt der Fakt für dieses Repo als nicht rekonstruierbar.
  - Commit zu t: `commits?until=t&per_page=1`.
- **Archiv:** Antworten werden auf die genutzten Felder gekürzt, sonst sind sie unverändert.

## Abweichungen vom Hauptplan (vor t0 festgelegt)

1. **Basisfakten bucht ein Skript** (`buche_fakten.py`), nicht Agent A. Abruf und Extraktion macht ohnehin quipu.
   A bucht nur Folgerungen. Das spart rund 200 Werkzeugaufrufe.
2. **Power-Regel präzisiert:** Erwartete Kippungen hängen an der Zahl der Folgerungen, nicht der Repos.
   - Formel: Erwartung = (Anzahl volatiler Folgerungen) × P(volatiler Fakt ändert sich bis Woche 8) × q.
   - q = 0,35 wird angenommen; P kommt aus `aenderungsrate.py` über die 40 Repos.
   - Ist die Erwartung < 15, gilt **80 Repos und 120 Folgerungen** (statt 40 und 60).
3. **Volatilitätsprüfung vor t0** über das `auf` von A (transitiv). Mindestens die Hälfte der Folgerungen muss einen Fakt der Art Release, Commit oder Sterne enthalten.
   Andernfalls bekommt A einen zweiten Lauf mit Hinweis auf die Quote. Beide Läufe werden berichtet.
4. **Agentenmodus**, offen bis zur Freigabe:
   - (a) A bucht über MCP, realistisch und teuer.
   - (b) A liefert JSON, `buche_folgerungen.py` bucht es über die CLI, billig.
   Die Messgrößen sind bei beiden gleich.

## Definitionen in der Auswertung (`wahrheit.py`)

- **Wahrheit:** Prädikat von B über der Faktentabelle zu t, rekonstruiert aus der Historie, ohne quipu.
  Ein Prädikat, das zur Laufzeit scheitert, schließt seine Folgerung aus. Das wird berichtet.
- **Gewertet:** Folgerung ist zu t0 wahr und liest nur rekonstruierbare Fakten. Zu t0 falsche Folgerungen werden gezählt, aber nicht gewertet.
- **Gekippt:** gewertet und zu t falsch.
- **V2 markiert:** quipu-Farbe gelb oder rot nach `audit` zu t.
- **V1 (TTL):** ab t0 + 14 Tagen alle markiert.
- **V1b:** Hat sich irgendein Basisfakt seit t0 geändert, sind alle markiert.
- **V1c:** markiert, wenn der Text den vollen oder kurzen Namen eines Repos mit geändertem Fakt enthält.
- **Fehlalarm:** markiert und zu t wahr.
- **K4 vollständig:** Die Fakten, die das Prädikat liest (über alle Zeitpunkte vereinigt), sind Teilmenge der transitiv über `auf` erreichten Basisfakten.
- **Cluster-Bootstrap:** über das erste gelesene Repo je Folgerung (Primärrepo), 2.000 Ziehungen, Seed 1.

Die Bewertungsstufen und Vorhersagen gelten unverändert aus `docs/VORGABEN-v0.1.md` §5 und werden auf das Rückspiel angewandt.
K0 wird im Rückspiel nicht berichtet: Archiv und Wahrheit lesen dieselbe Historie, der Wert ist dort per Konstruktion 1.

## Reihenfolge

1. `auswahl.py`
2. `historie.py`
3. `aenderungsrate.py` (Power-Entscheidung)
4. `archiv.py`
5. `buche_fakten.py`
6. Agent A (`agent_lauf.py a`), Volatilitätsprüfung, **Commit `folgerungen.json`**
7. Agent B (`agent_lauf.py b`, sieht nur id und Text), **Commit `praedikate.py`**
8. `buche_folgerungen.py`, `inventur.py`, `wahrheit.py`
9. Ergebnisbericht

## Power-Entscheidung (24.10.2026, vor t0-Buchungen)

`aenderungsrate_40.md`: P(Release ändert sich bis Woche 8) = 0,72, P(Commit-Datum) = 0,97, gemittelt 0,84.
Erwartung bei 30 volatilen Folgerungen und q = 0,35: **8,9 < 15** ⇒ laut Regel **80 Repos, 120 Folgerungen**
(`konfig.json`). Die Zahl der Ketten (Folgerungen auf Folgerungen) wird proportional von 10 auf 20 angehoben.
Bei 120 Folgerungen, davon mindestens 60 volatil, ist die Erwartung 17,8.

Release-Paging: Bei n8n und gemini-cli reichen 2 Seiten bis vor t0. Bei xerj-org/xerj reichen 5 Seiten (500 Releases)
nur bis 18.10.2026; dort ist der Release-Fakt laut Regel nicht rekonstruierbar und wird nicht gewertet.

## Stand vor Agent A (24.10.2026)

- Historie 80 Repos vollständig. `aenderungsrate_80.md` zur Information (P bis Woche 8 ≈ 0,80).
- Archiv: 1.200 Einträge. Basisfakten zu t0: **381 gebucht**, 19 nicht vorhanden (meist Repos ohne Release).
  - xerj-org/xerj und mcp-use/mcp-use: 500 Releases reichen nicht bis t0, Release nicht gebucht.
  - Evil0ctal/Douyin_TikTok_Download_API: `commits?until=` liefert bis 28.08. nichts, obwohl das Repo seit 2021 besteht
    (vermutlich umgeschriebene Historie); Commit-Fakt nicht gebucht.
  - Lizenz nicht gewertet (Lizenzdatei seit t0 geändert): 5 Repos.

## Agent A (24.10.2026)

Ein Lauf, `claude-sonnet-5-5`, ohne Werkzeuge, isolierte Konfiguration. Verbrauch: 2 Input-, 14.295 Cache-Schreib-,
649 Cache-Lese- und 27.666 Output-Token (davon 13.938 Denken), 0,33 USD.
Ergebnis: 120 Folgerungen, 63 Repos berührt. Volatilitätsprüfung: **103 von 120** hängen transitiv an Release, Commit
oder Sterne (Soll ≥ 60), also kein zweiter Lauf. 32 Folgerungen beruhen auf Folgerungen (Soll ≥ 20), 38 haben `verfall: bis:`.
Keine unbekannten Verweise, keine Vorwärtsverweise.

## Agent B (24.10.2026)

Ein Lauf, `claude-opus-5-5`, ohne Werkzeuge, sah nur id und Text. Verbrauch: 2 Input-, 10.295 Cache-Schreib-,
649 Cache-Lese- und 15.139 Output-Token (davon 4.667 Denken), 0,39 USD.
`praedikate.py` vollständig gelesen, bevor es ausgeführt wurde: reine Funktionen über `f`, keine Importe, kein Dateizugriff, 120 Schlüssel.
Auffällig (unverändert übernommen): F01 nennt im Text „Stichtag 2026-07-31“, das Prädikat verlangt 0 ≤ Tage(Commit, Stichtag) ≤ 30. Jeder Commit nach dem Stichtag macht es falsch (eigenwillige, aber wörtliche Lesart). Korrektur: In der ersten Fassung dieser Notiz stand fälschlich, F01 könne nicht kippen.
Viele Prädikate prüfen den exakten Wert aus dem Text (z. B. Release-Tag), weil A die Werte in den Text geschrieben hat.

## Live-Lauf gestrichen (24.10.2026)

Entscheidung des Menschen: kein Live-Lauf (M7). Das Rückspiel bleibt das einzige Ergebnis von Demo 1, ohne Bestätigung und ohne K0.
Begründung und Folgen stehen in `docs/VORGABEN-v0.1.md`, Abschnitt „Abweichungen beim Bau“.
