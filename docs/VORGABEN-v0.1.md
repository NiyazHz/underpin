# quipu v0.1 – Vorgaben (vorregistriert)

Stand 23.10.2026. Vom Menschen freigegeben, nach unabhängigem Review überarbeitet. Die Änderungsliste
gegenüber dem Entwurf steht am Ende. Abweichungen beim Bau werden im Commit und im Ergebnis dokumentiert.

## 1 Motivation

Agenten und Menschen häufen Aussagen an, die auf anderen Aussagen, Befehlsausgaben und Quellen beruhen.
Fällt eine Grundlage weg oder veraltet sie, merkt das niemand. quipu ist ein **„Git für Wissen“**: ein lokales,
unveränderliches Buch aus Aussagen, Belegen und Abhängigkeiten. Es zeigt jederzeit, **warum** eine Aussage gilt,
**was** von ihr abhängt und **welche** Belege neu zu prüfen sind.

Unsere Messungen zeigen das Gegenteil eines Vertrauenssignals. In Phase 1b/1c (10 Modelle × 500 SWE-bench-Aufgaben)
sagten Belegmerkmale **nicht** voraus, ob eine Aussage stimmt:
- Drei Viertel der falschen Abgaben hatten einen frischen grünen Prüflauf.
- Ob der Beleg selbst ausgestellt oder fremd war, verbesserte die Vorhersage nicht.

quipu verspricht deshalb **Nachvollziehbarkeit, nicht Wahrheit**. Grün heißt „belegt, Belege reproduzierbar,
Grundlagen intakt, nicht widerrufen“, nicht „wahr“.

## 2 Ziele und Nicht-Ziele

**Ziele v0.1**
1. Append-only, inhaltsadressiertes Buch pro Projekt (`.quipu/`), als Textdateien git-freundlich.
2. Drei Belegarten mit Verfallsklasse: Befehl (auch mit Dateibezug), Quelle, Ableitung.
3. Abhängigkeiten, Storno mit Kaskade (Zustand „gefährdet“).
4. Verfall und `audit`: Belege mechanisch und sicher neu prüfen.
5. `why`: Begründung jedes Zustands. Graph-Ansicht in Grün/Gelb/Rot/Grau.
6. Strukturelle Erfassung über MCP-Server und Claude-Code-Hooks. Die CLI ist framework-unabhängig.

**Nicht-Ziele v0.1**
- Keine Wahrheitsvorhersage und kein Vertrauenswert aus Belegmerkmalen. Die Herkunft des Prüfmittels (eigen/fremd) wird nur protokolliert.
- Keine Extraktion von Aussagen aus Fließtext.
- Kein Mehrbenutzer-Sync, kein Remote, kein Merge.
  - **Konflikte bei Git-Branches** im Log werden nicht aufgelöst.
  - **`#n` ist zwischen Branches nicht stabil.** Stabil sind nur die Hashes.
- **`fsck` erkennt Beschädigung, schützt aber nicht vor Manipulation.** Wer schreiben kann, kann die Hash-Kette neu berechnen. Es gibt keine Signaturen.
- Kein LLM-Gedächtnis, keine Vektorsuche, kein Web-Server.
- `audit` prüft, ob ein Beleg reproduzierbar ist, nicht ob er stimmt.
- Nach v0.2 verschoben:
  - Bonität (Prognosen, `score`)
  - Verfallsklasse `version:`
  - `supersede`
  - `export --prolog`
  - Beweisbelege mit eigenem Typ (in v0.1 als `run --dateien`)

## 3 Datenmodell

**Speicher:**
- `.quipu/objects/<blake3>.json`: kanonisches JSON mit sortierten Schlüsseln, ohne Leerraum; unveränderlich.
- `.quipu/log.jsonl`: append-only. Jede Zeile trägt `prev` (Hash der vorigen Zeile), `zeit`, `autor` und `erfasst_durch` ∈ {cli, mcp, hook}.
- Schreiben unter Dateisperre.
- `#n` ist die laufende Nummer der Buchung im Log.

**Objekte enthalten nur Inhalt, keine Zeit und keinen Autor.** Zeit und Autor stehen im Log-Ereignis. Dieselbe Aussage
zweimal gebucht ergibt ein Objekt und zwei Ereignisse.

| Objekt | Felder |
|---|---|
| `aussage` | `text`, `art` (freier Tag), `beruht_auf: [hash]` (sortiert) |
| `beleg` | `aussage: hash`, `typ` ∈ {befehl, quelle, ableitung}, Nutzlast, `verfall`, `pruefmittel_von` ∈ {selbst, fremd, unbekannt} |

**Zyklenfreiheit:** `beruht_auf` enthält Hashes bereits existierender Objekte. Ein Zyklus würde einen Hash-Fixpunkt
verlangen und ist deshalb ausgeschlossen. Die Log-Reihenfolge ist eine topologische Ordnung. Die Auswertung läuft in einem Durchgang
in Log-Reihenfolge, von Hand geschrieben.

**Nutzlast je Belegart**

| Typ | Nutzlast | Prüfung (beim Buchen und bei `audit`) | Standard-Verfall |
|---|---|---|---|
| befehl | argv, cwd (relativ zur Wurzel), `erwarteter_exit` (Zahl oder `ungleich0`, Standard 0), optional `dateien: [globs]` | Ausführen; bestanden, wenn der Exit-Code passt | `dateien`, falls angegeben, sonst `ttl:7d` |
| quelle | URL (nur http/https), Extraktor (siehe unten), erwarteter Wert | Abrufen, extrahieren, mit dem erwarteten Wert vergleichen | `ttl:30d` |
| ableitung | Regeltext | keine eigene Prüfung | `nie` |

**Extraktoren für Quellen** (mechanisch und deterministisch):
- `--zitat "<text>"`: Der Text kommt im Inhalt vor. Vorher wird Leerraum zusammengefasst.
- `--json <pfad>`: Wert an einem JSON-Pfad (z. B. `.tag_name`, `.[0].commit.committer.date`), verglichen als kanonisches JSON.
- Zusatz `--stufen a,b,c`: Eine Zahl wird auf ihr Intervall abgebildet (< a, a–b, …). Verglichen wird das Intervall, nicht die Zahl.
  So lösen exakte Sternzahlen keine Fehlalarme aus.
- Zusatz `--datum-tag`: ISO-Zeitstempel auf das Datum gekürzt.

**Ereignisse:**
- `buchung(objekt)`
- `pruefung(beleg, ok|fehl, Exit-Code bzw. extrahierter Wert, Hashes der Dateien und des Inhalts)`. Die erste Prüfung beim Buchen zählt als `pruefung`.
- `storno(objekt, grund)`: Objekt ist eine Aussage oder ein einzelner Beleg.
- `beobachtung(argv, exit, ausgabe_hash)` vom Hook und `anheften(beobachtung, aussage)`.

**Verfall** wird immer gegen die **letzte erfolgreiche Prüfung** gemessen:
- `ttl:<dauer>`: Zeit seit der letzten erfolgreichen Prüfung.
- `dateien`: Die aktuellen Datei-Hashes weichen von denen der letzten erfolgreichen Prüfung ab.
- `bis:<zeitpunkt>`: absoluter Ablauf, für Aussagen, die durch bloßen Zeitablauf falsch werden (z. B. „letzter Commit vor höchstens 30 Tagen“).
- `nie`.

**Mehrere Belege:** Es gilt eine **Und-Regel**. Jeder nicht stornierte Beleg muss halten. Ein falscher Beleg wird einzeln storniert,
er wird nicht durch einen guten Beleg überdeckt. Begründung: Ein widersprechender Beleg darf eine Aussage nicht grün lassen.

**Zustände (abgeleitet, nie gespeichert)**

```
aktiv_beleg(A,B)  :- beleg(A,B), not storno(B).
rot(A)            :- storno(A).
rot(A)            :- aktiv_beleg(A,B), letzte_pruefung(B, fehl).
faellig(A)        :- aktiv_beleg(A,B), verfallen_seit_letzter_ok_pruefung(B), not rot(A).
unbelegt(A)       :- aussage(A), not hat_aktiven_beleg(A), not rot(A).
problem(A)        :- rot(A) ; faellig(A) ; unbelegt(A) ; gefaehrdet(A).
gefaehrdet(A)     :- beruht_auf(A,G), problem(G), not rot(A).
gueltig(A)        :- aussage(A), not rot(A), not faellig(A), not gefaehrdet(A), not unbelegt(A).
```

Farben: rot = rot, gelb = fällig oder gefährdet, grau = unbelegt, grün = gültig. Eine Prüfung ohne Ausführung
(trocken) ändert keinen Zustand.

## 4 Befehle und Akzeptanzkriterien

Rust-CLI, Binär `quipu`, Crate `quipu-ledger`. Jede Ausgabe gibt es auch als `--json`.

| Befehl | Akzeptanzkriterium (automatischer Test) |
|---|---|
| `init` | Zweiter Aufruf: kein Fehler, nichts überschrieben |
| `claim "<text>" [--auf #a,#b] [--art X]` | Gibt `#n` und Hash aus. Gleicher Inhalt ergibt gleichen Objekt-Hash und neues Ereignis. Unbekannte Grundlage wird abgewiesen |
| `run #n [--exit N\|ungleich0] [--dateien <globs>] -- <befehl>` | Bucht Beleg und erste Prüfung. Falscher Exit ⇒ Aussage rot. Negativer Fall: `--exit 1` mit Exit 1 ⇒ grün |
| `cite #n <url> (--zitat T \| --json P [--stufen …] [--datum-tag]) [--verfall …]` | Abgerufen, extrahiert, erwarteter Wert gespeichert. Zitat fehlt ⇒ abgewiesen (Exit 2) |
| `derive #n --regel "<text>"` | Ohne `beruht_auf` abgewiesen |
| `attach <beobachtung> #n` | Beleg mit `erfasst_durch=hook`, Exit-Code aus der Beobachtung |
| `retract #n\|<beleg> --grund T` | Gibt alle Aussagen mit Zustandsänderung aus. Kette A←B←C, Storno A ⇒ B und C gefährdet, sonst ändert sich nichts. Storno eines falschen Belegs ⇒ Aussage nicht mehr rot |
| `status [#n]` | Zustände stimmen mit dem `ascent`-Orakel überein (Property-Test, zufällige DAGs ≤ 300 Knoten, zufällige Storni, Prüfungen und Verfall, ≥ 1.000 Fälle) |
| `why #n` | Jeder nicht-grüne Zustand wird bis zu einer Ursache zurückverfolgt (Storno, fehlgeschlagene Prüfung mit Wert, Verfall mit Grund, fehlender Beleg). Test: Ursache in jedem Orakelfall erreichbar |
| `audit [--faellig\|--alle] [--trocken] [--ja]` | Siehe Sicherheit. Bestandene Prüfung macht fällig wieder grün und speichert neue Hashes |
| `show`, `log` | nur lesend |
| `graph --dot` / `graph --html` | HTML ist eine eigenständige Datei ohne Netzzugriff (Bibliothek eingebettet). Farben wie oben |
| `fsck` | Gekipptes Byte in Objekt oder Log ⇒ Fehler mit Ort |

**Sicherheit von `audit`:**
- Befehle laufen **nur**, wenn sie in der Allowlist `.quipu/erlaubt` stehen (exaktes argv oder Präfix), oder nach Bestätigung je Befehl.
- `--ja` bestätigt nur Belege mit `erfasst_durch=cli`.
- Belege aus **mcp oder hook** werden standardmäßig **nur trocken** geprüft: Sie werden gemeldet, aber nicht ausgeführt, außer sie stehen in der Allowlist.
- Quellen werden immer abgerufen (nur http/https, Zeitlimit, Größenlimit 5 MB).

**Test- und Rückspielmodus:** `audit --archiv <dir> --jetzt <zeit>` beantwortet Abrufe aus einem Archiv
(URL × Zeitpunkt → Antwort) und setzt die Uhr. Das ist nur in einem Buch erlaubt, das mit `init --rueckspiel` angelegt wurde,
damit echte Bücher keine gefälschte Zeit bekommen. Gebraucht wird der Modus für Demo 1 und für Tests ohne Netz.

**MCP-Server** (`quipu mcp`, stdio):
- Werkzeuge: `claim`, `cite`, `derive`, `attach`, `retract`, `status`, `why`.
- **Kein** Werkzeug führt Befehle aus.
- Befehlsbelege entstehen nur aus Hook-Beobachtungen (`attach`) oder über die CLI.
- In v0.2 nimmt MCP keine Auflösung vom Typ Befehl an.
- Akzeptanz: Claude Code bucht in einer isolierten Testsitzung eine Aussage mit angehefteter Beobachtung, und `status` über MCP stimmt mit der CLI überein.

**Claude-Code-Hooks** (Vorlage; quipu ändert keine Einstellungen, eingetragen wird von Hand):
- `PostToolUse` auf Bash schreibt eine `beobachtung`.
- `Stop` listet Aussagen der Sitzung ohne Beleg.
- **Spike in M0:** Feuert PostToolUse auch bei Exit ≠ 0? Steht der Exit-Code im Payload? Getestet wird nur mit isolierter Konfiguration,
  nie mit der echten `~/.claude`. Fällt eines davon weg, geht vor M3 eine Rückfrage an den Menschen.

**Nicht funktional:**
- Linux, ein Binary.
- Netzzugriff nur bei `cite` und `audit`.
- `status` auf 10.000 Aussagen unter 1 s.

## 5 Messplan

### Demo 1: Verfall und Kaskade an selbst erzeugter Recherche (Hauptmessung)

**Gegenstand:** die 40 meistbesternten öffentlichen GitHub-Repos mit Topic `mcp-server`, per Skript am Auswahltag
ausgewählt und eingefroren. Keine Vault-Daten.

**Basisfakten** (je Repo, mechanisch über `cite --json` aus der GitHub-REST-API):

| Fakt | Quelle und Extraktor | Verfall | im Rückspiel rekonstruierbar |
|---|---|---|---|
| neuestes Release-Tag | `/releases/latest` `.tag_name` | ttl:14d | ja (Release-Liste mit Datum) |
| Datum des letzten Commits | `/commits?per_page=1` `.[0].commit.committer.date --datum-tag` | ttl:14d | ja (`?until=`) |
| Sterne-Stufe | `/repos/o/r` `.stargazers_count --stufen 1000,5000,20000` | ttl:14d | nein |
| Lizenz | `.license.spdx_id` | ttl:30d | ja (Commits auf LICENSE) |
| archiviert | `.archived` | ttl:30d | nein |

200 Basisfakten. „Aktiv gepflegt (letzter Commit ≤ 30 Tage)“ ist **kein** Basisfakt, sondern eine Folgerung aus dem Datum,
mit Verfall `bis:<datum+30d>`. So wird Zeitablauf ohne Quellenänderung erfasst.

**Folgerungen:**
- Etwa 60, gebucht von **Agent A** über MCP, mit `beruht_auf`.
- **Mindestens die Hälfte** hängt an einem volatilen Fakt (Release-Tag, Commit-Datum, Sterne-Stufe). Prüft das Skript vor t0, ist das nicht erfüllt, ergänzt A weitere.

**Wahrheit, gegen Zirkularität:**
- **Agent B** (frisch, ohne Zugriff auf das Buch und auf `beruht_auf`) bekommt nur die Folgerungstexte und das Faktenschema.
  Er schreibt zu jeder Folgerung ein maschinell auswertbares Prädikat über die Faktentabelle.
- A sieht die Prädikate nie.
- Das Wahrheitsskript erhebt die Fakten unabhängig von quipu (eigener Python-Code) und wertet die Prädikate aus.
- Faktenschema, Repo-Liste, Folgerungen, Prädikate und Wahrheitsskript werden **vor t0** committet.

**Ablauf:**
1. **Rückspiel zuerst** (Backtest): t0 liegt 12 Wochen vor dem Start. Ein Archiv rekonstruiert die Antworten der API zu t0, t0+2, +4, +8 und +12 Wochen
   aus der Historie. Fakten, die nicht rekonstruierbar sind (Sterne, archiviert), bleiben im Rückspiel konstant.
   Folgerungen, die an ihnen hängen, werden im Rückspiel nicht gewertet.
2. A bucht zu t0 im Rückspielbuch. Danach folgt `audit --faellig` zu jedem Zeitpunkt.
3. **Live zur Bestätigung:** dieselbe Prozedur mit realem t0 (neues A, neues B, neue Vorregistrierung derselben Regeln), Inventur nach 2, 4, 8 und ggf. 12 Wochen.

**Leistung und Volumen:**
- Vor t0 schätzt ein Skript aus der Release- und Commit-Historie der 40 Repos die Änderungsrate je Fakt über 2/4/8/12 Wochen.
  Daraus folgt die erwartete Zahl kippender Folgerungen.
- Liegt die Erwartung unter 15, wird die Repo-Zahl vor t0 auf 80 verdoppelt.
- Folgerungen hängen über gemeinsame Fakten voneinander ab. Konfidenzintervalle nach Wilson unterschätzen deshalb die Unsicherheit. Zusätzlich wird ein Cluster-Bootstrap über Repos berichtet.

**Vergleichsverfahren:**

| | Verfahren | Markiert |
|---|---|---|
| V0 | kein Buch | nichts |
| V1 | nur TTL | jede Folgerung, deren Fakten älter als 14 Tage sind |
| **V1b** | Fakten neu prüfen, aber ohne Graph | bei jeder geänderten Basisaussage **alle** Folgerungen |
| V1c (nur berichtet) | Textbezug | Folgerungen, deren Text den Namen eines Repos mit geändertem Fakt enthält |
| V2 | quipu | rot oder gelb nach `audit` |

**Kennzahlen** (Hauptzeitpunkt 8 Wochen):
- **K0** Güte von `audit` auf Basisfakten: Recall und Präzision der fehlgeschlagenen Prüfungen gegen die Faktänderungen des Wahrheitsskripts.
  Nur live sinnvoll, im Rückspiel ist der Wert per Konstruktion 1.
- **K1** Anteil geänderter Basisfakten.
- **K2** Kaskaden-Recall: Anteil der gekippten Folgerungen, die V2 markiert. Wilson-KI und Cluster-Bootstrap.
  Berichtet über **alle** Folgerungen (**Hauptmaß**) und über die mit vollständigem `beruht_auf`.
- **K3** Fehlalarme: markierte Folgerungen, die laut Prädikat noch stimmen. Absolut und als Verhältnis V2/V1b und V2/V1.
- **K4** Vollständigkeit von `beruht_auf`: Anteil der Folgerungen, deren `beruht_auf` alle Fakten enthält, die das Prädikat von B liest.
- **K5** Prüfaufwand: Abrufe bei `audit` gegenüber einer kompletten Neuerhebung.

Hauptmaß ist K2 über alle Folgerungen, weil das die reale Nutzung abbildet, einschließlich vergessener Abhängigkeiten.

**Vorhersagen** (Rückspiel, 8 Wochen):
1. K1 ≥ 25 % bei Release-Tag und Commit-Datum zusammen.
2. K2 (alle) ≥ 0,85, K2 (vollständig) ≥ 0,95.
3. K3: 30–80 % der V2-Markierungen sind Fehlalarme.
4. Fehlalarme V2 ≤ 0,5 × V1b.
5. K4 zwischen 70 % und 95 %.
6. V1c erreicht einen Recall unter 0,7. Der Textbezug genügt also nicht.

**Bewertung des Rückspiels** (disjunkt und erschöpfend, in dieser Reihenfolge geprüft):
1. **Nicht auswertbar (endgültig):** Weniger als 10 gewertete Folgerungen sind bis Woche 12 gekippt. Dann werden nur K1/K4/K5 berichtet,
   ohne Erfolgsaussage. Das README sagt das.
2. **Misserfolg:** Untere Grenze des Wilson-KI von K2 (alle) < 0,70, oder Punktwert K2 (alle) < 0,85.
3. **Teilerfolg:** K2 (alle) ≥ 0,85, aber Fehlalarme V2 > 0,5 × V1b.
4. **Erfolg:** K2 (alle) ≥ 0,85 und Fehlalarme V2 ≤ 0,5 × V1b.

Ausgewertet wird bei 8 Wochen. Ist Stufe 1 bei 8 Wochen erreicht, aber nicht bei 12, gilt die Bewertung zu 12 Wochen.
**Live** gilt als Bestätigung, wenn es dieselbe Bewertungsstufe erreicht. Sonst wird beides berichtet, ohne eines zu bevorzugen.

### Demo 2: Coding-Agent-Sitzung (qualitativ)

- **Projekt:** selbst angelegtes kleines Beispielprojekt.
- **Aussagen:** Der Agent bucht Aussagen über das Verhalten, belegt mit Testläufen per Hook und `run --dateien`.
  Mindestens eine Aussage ist negativ (`--exit ungleich0`).
- **Änderungen:** drei geplante Codeänderungen (eine bricht etwas, eine ist neutral, eine ist ein Refactoring).
- **Berichtet wird:**
  - fällig/gefährdet je Änderung
  - wie viele davon `audit` wieder grün macht
  - Fehlalarme
  - Hook-Abdeckung: erfasste gegen tatsächliche Testläufe laut Sitzungsprotokoll

## 6 Abgrenzung

- **Corollary** (pre-alpha, Stand Phase 1): JTMS, `valid_until`, Retraktionskaskade. Persistenz, MCP und Graph stehen nur auf der Roadmap.
  Die Kernidee überschneidet sich stark. **Vor einer Veröffentlichung neu prüfen.**
- **Particles:** append-only, Widerruf läuft durch die Provenienz, MCP. Ebenfalls nah dran.
  quipu ergänzt typisierte, **wiederholbare** Belege mit Verfall und `audit`.
- **fireweed-mcp** (`verify_receipts`): prüft Belegquittungen, aber ohne Abhängigkeitskaskade (laut Dokumentation, Code nicht gelesen).
- **Trackinizer:** Graph mit `dependency_changed`-Kaskade und UI, ohne prüfbare Belege und Verfallsklassen.
- **Graphiti:** bitemporales LLM-Gedächtnis mit Invalidierung von Kanten. Eine Kaskade auf abgeleitete Aussagen ist **nicht dokumentiert, den Code habe ich nicht gelesen**.
- Eigene Beiträge von quipu:
  - Erfassung durch den Harness statt Selbstauskunft, wo möglich
  - sichere Wiederprüfung
  - eine vorregistrierte Messung von Kaskade und Verfall

## 7 Umfang und Meilensteine

| M | Inhalt | Ende, wenn |
|---|---|---|
| M0 | Vorgaben committet. Namensprüfung (erledigt: `quipu-ledger` frei auf crates.io, PyPI und npm). Cargo-Gerüst. **Hook-Spike isoliert** | Spike-Ergebnis dokumentiert |
| M1 | Speicher, Log mit Hash-Kette, Sperre. `init/claim/cite/run/derive/retract/status/show/log/fsck`. Auswertung in Log-Reihenfolge | Akzeptanztests grün, Property-Test gegen `ascent` grün |
| M2 | Verfall (ttl/dateien/bis/nie), `audit` mit Allowlist, Trockenmodus, Rückspielmodus, `why` | dto. |
| M3 | MCP-Server, Hook-Vorlagen, `attach` | isolierte Testsitzung erfolgreich |
| M4 | `graph --dot/--html` | Datei öffnet offline |
| M5 | Demo 1: Auswahl, Backtest der Änderungsrate, A/B, Vorregistrierung, Rückspiel und Auswertung | Ergebnisbericht Rückspiel |
| M6 | Demo 2, README mit FAQ (**ohne Nutzenzahlen vor Demo 1**) | **v0.1 fertig** (lokal) |
| M7 | Demo 1 live, Inventuren | Bestätigungsbericht, etwa 8–12 Wochen nach Live-t0 |

**Freigegebene Werkzeuge:** rustup stable (benutzerlokal, vorhanden: rustc 1.98.1).
Crates: `blake3`, `serde`, `serde_json`, `clap`, `rmcp`, `ascent` (nur Dev-Dependency), `proptest`, `tempfile`, `ureq` (HTTP mit rustls),
`fs4` (Dateisperre), `globset`. Eingebettete JS-Bibliothek für HTML: Cytoscape.js (MIT).
Alles darüber hinaus sage ich vorher an.

## 8 FAQ für einen skeptischen Interviewer (Entwurf für das README)

- **„Ist das nicht make oder DVC für Aussagen?“**
  Verwandt, und das ist Absicht. DVC verfolgt Dateien → Artefakte über Hashes. quipu verfolgt Aussagen mit verschiedenartigen Belegen
  (Quelle mit Extraktor, Befehl mit erwartetem Exit, Ableitung), Verfall durch Zeit, Storno als Ereignis und `why`.
  Wer nur Dateiartefakte hat, sollte DVC nehmen.
- **„Wer pflegt `beruht_auf`?“**
  Der Buchende, ausdrücklich. quipu rät keine Abhängigkeiten. Unvollständige Abhängigkeiten sind die Hauptschwäche.
  Demo 1 misst sie (K4), und das Hauptmaß schließt vergessene Abhängigkeiten ein.
- **„Grün sagt laut euren eigenen Daten nichts über wahr.“**
  Richtig, und deshalb verspricht quipu es nicht. Der Nutzen liegt in Gelb und Rot: zu wissen, was neu zu prüfen ist, wenn sich etwas ändert, und warum.
- **„Warum Datalog?“**
  Die Regeln sind rekursiv (Gefährdung über Ketten) mit geschichteter Negation. Datalog ist die kleinste Sprache, die das deklarativ und
  terminierend ausdrückt, und `why` ist dann einfach der Herleitungsbaum. Implementiert ist es von Hand in einem Durchgang, `ascent` dient als Test-Orakel.
- **„Demo 1 beruht doch auf MCP-Selbstauskunft?“**
  Teilweise. Die Basisfakten bucht A über `cite --json`. Abruf und Extraktion macht quipu selbst, der Agent liefert nur URL und Pfad.
  Folgerungen und `beruht_auf` sind Selbstauskunft, und genau das wird gemessen. Die Wahrheit kommt von Prädikaten eines zweiten, blinden Agenten.

## 9 Regeln für den Bau

- Kein Push, kein Remote, nichts systemweit.
- Keine Vault-Daten in Code, Tests, Demos oder Repo.
- Hook-Tests nur mit isolierter Konfiguration.
- Nach jedem Meilenstein eine kurze Meldung. Bei echten Entscheidungen anhalten.

## Änderungen gegenüber dem Entwurf

Entscheidungen des Menschen:
- Bonität nach v0.2.
- Namensprüfung vor M0, erledigt.
- `why` und die Auswertung von Hand, `ascent` nur als Orakel, `export --prolog` nach v0.2.
- Werkzeuge benutzerlokal freigegeben.

Muss-Änderungen aus dem Review:
1. A/B-Trennung gegen Zirkularität, alles vor t0 committet.
2. V1b als faire Vergleichsbasis (V1 bleibt, V1c zusätzlich).
3. K0 und mechanische Extraktoren (`--json`, `--stufen`, `--datum-tag`). „Aktiv ≤ 30 Tage“ wird Folgerung mit `bis:`.
4. Mindestens die Hälfte der Folgerungen volatil, Backtest der Änderungsrate, Wilson-KI und Cluster-Bootstrap, Abhängigkeit der Folgerungen genannt.
5. K2 über alle und über die vollständigen Folgerungen, Hauptmaß „alle“. Endzustand „nicht auswertbar (endgültig)“ bei Woche 12.
6. `zeit` und `autor` ins Log-Ereignis.
7. Verfall gegen die letzte erfolgreiche Prüfung, neue Hashes in `pruefung`.
8. Allowlist, Bestätigung, Trockenmodus für mcp/hook-Belege, MCP ohne Befehlsausführung.
9. `erwarteter_exit`.
10. Abgrenzung ehrlicher, Particles und fireweed ergänzt, Corollary vor der Veröffentlichung prüfen.

Soll-Änderungen:
- Umfang verkleinert: `prove` → `run --dateien`, `version:` und `supersede` nach v0.2.
- Rückspiel zuerst.
- Hook-Spike in M0.
- Nicht-Ziele ergänzt.
- Und-Regel für mehrere Belege.
- Erste Prüfung beim Buchen.
- Zyklenfreiheit ausdrücklich.
- README ohne Nutzenzahlen.
- FAQ.

Eigene Ergänzungen:
- Rückspielmodus (`--archiv/--jetzt`, nur in `init --rueckspiel`-Büchern).
- Storno einzelner Belege.
- Verfallsklasse `bis:`.
- Vorhersagen 2 und 5 an die neuen Maße angepasst, Vorhersage 6 neu.
- Bei < 15 erwarteten Kippungen wird die Repo-Zahl auf 80 verdoppelt.
- `attach`, `show` und `log` bleiben, obwohl nicht in der Soll-Liste: `attach` brauchen die Hooks, `show` und `log` sind nur lesend.

## Abweichungen beim Bau

- **M1:** `cite` heißt mit JSON-Extraktor `--json-pfad <pfad>` statt `--json <pfad>`, weil `--json` die globale Option für JSON-Ausgabe ist.
- **M1:** Statt `fs4` sperrt quipu mit `std::fs::File::lock` (stabil seit Rust 1.89). Eine Abhängigkeit weniger.
- **M1:** Wird gleicher Inhalt erneut gebucht, bekommt er eine neue Nummer `#n`. `status` zeigt die erste Nummer des Objekts.
- **M1:** `run` führt argv direkt aus, ohne Shell. Wer eine Shell braucht, schreibt `-- sh -c '…'`. Die Ausgabe des Befehls landet auf stderr.
- **M2:** `bis:` ist absolut. Eine bestandene Prüfung hebt den Verfall nicht auf, die Aussage muss neu gebucht werden.
- **M2:** Schlägt bei `audit` der Abruf einer Quelle fehl (Netz, HTTP-Fehler), wird keine Prüfung gebucht. Gemeldet wird „nicht gewertet“, nicht „widerlegt“.
  Greift der Extraktor nicht mehr (Zitat oder Pfad fehlt), gilt das als fehlgeschlagene Prüfung.
- **M2:** Ein Befehl, der sich bei `audit` nicht starten lässt, gilt als fehlgeschlagene Prüfung.
- **M2:** `--jetzt`/`--archiv` (auch über `QUIPU_JETZT`/`QUIPU_ARCHIV`) gelten für alle Befehle im Rückspielbuch, nicht nur für `audit`. Agent A muss zu t0 buchen können.
  Die Zeit darf nicht hinter die letzte Buchung zurückgehen.
- **M2:** Ohne Terminal und ohne `--ja` werden CLI-Belege bei `audit` nicht ausgeführt, außer sie stehen in der Allowlist.
- **M3:** Zusätzliches MCP-Werkzeug und CLI-Befehl `beobachtungen` (listet @n). Ohne das kann ein Agent nicht wissen, welche Beobachtung er anheften soll.
- **M3:** Beobachtungen speichern den Shell-Befehl. `attach` bucht ihn als argv `sh -c <befehl>`. Die Allowlist vergleicht dann die Wörter des Befehls.
  Präfixregeln (`… *`) gelten nur ohne Shell-Metazeichen, sonst nur exakte Gleichheit.
- **M3:** Datei-Hashes erhebt `attach` beim Anheften, nicht zum Zeitpunkt der Beobachtung. Ändern sich Dateien dazwischen, ist der Beleg ungenau.
- **M3:** Der MCP-Server ist dual-era: modern 2026-07-28 (`_meta`, `server/discover`, `resultType`) und legacy `initialize` für 2025-11-25 bis 2024-11-05.
  Er ist von Hand geschrieben statt mit `rmcp`.
- **M3:** Eigene `quipu …`-Aufrufe beobachtet der Hook nicht, damit sie das Log nicht füllen.
- **M4:** Die HTML-Ansicht zeigt nur Aussagen als Knoten. Belege und Gründe stehen in der Infotafel beim Anklicken.
  Die Darstellung im Browser ist **nicht geprüft**, auf dem Rechner gibt es keinen Browser. Geprüft sind Struktur, Escaping und dass nichts nachgeladen wird.
- **M3:** Clienttest am 24.10.2026 mit Claude Code 2.1.310 in isolierter Konfiguration erfolgreich (`docs/SPIKE-hooks.md`).
  Claude Code spricht die moderne Ära (`server/discover`, 2026-07-28). Der `Stop`-Hook ist ungeprüft.
- **M5:** Die Basisfakten bucht ein Skript, nicht Agent A. A liefert seine Folgerungen als JSON, ein Skript bucht sie über die CLI (Variante b).
  Nach der Power-Regel wurden es 80 Repos und 120 Folgerungen. Ergebnis: `demo1/ERGEBNIS.md` (Teilerfolg).
- **M7 gestrichen** (Entscheidung des Menschen, 24.10.2026): kein Live-Lauf von Demo 1. Gründe: 8–12 Wochen sind zu lang, und
  quipu wird nach Demo 1 weiterentwickelt, ein Live-Lauf würde also eine Version messen, die es dann nicht mehr gibt.
  Folge: Das Rückspiel ist **nicht live bestätigt** und K0 ist nicht gemessen. Das README sagt das.
  Ein Live-Lauf wird frühestens nach v0.2 neu vorregistriert.
- **M6:** `--dateien` nimmt mehrere Muster mit Komma. `run` und `attach` weisen ein Muster ab, das beim Buchen auf keine Datei passt: Der Beleg verfiele sonst nie. Gefunden in der Probeauswertung von Demo 2.
