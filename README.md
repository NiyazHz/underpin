# quipu

**Ein Buch für Behauptungen.** quipu hält fest, worauf eine Aussage beruht. Es prüft ihre Belege neu, wenn sie fällig werden,
und meldet, welche Schlüsse wackeln, wenn eine Grundlage kippt. Gedacht ist es für KI-Agenten und für Menschen, die mit ihnen arbeiten.

Stand: **v0.1, lokal, nicht veröffentlicht.** Crate `quipu-ledger`, Programm `quipu`.

## Das Problem

Bei der Arbeit fallen ständig Behauptungen: „Die Tests laufen durch“, „Bibliothek X steht unter MIT“, „Der Rabatt ist auf 30 % begrenzt“.
Im Moment, in dem sie gesagt werden, stimmen sie vielleicht. Dann ändert sich Code, eine Quelle wird aktualisiert, Zeit vergeht.
Die Behauptung steht weiter im Raum, und weitere Schlüsse bauen auf ihr auf. Niemand merkt, dass sie nicht mehr gedeckt ist.

quipu bucht jede Aussage mit ihren **Belegen** und ihren **Grundlagen**:
- **Befehl** mit erwartetem Exit-Code, optional an Dateien gebunden. Beispiel: `pytest` endet mit 0, solange sich `src/**` nicht ändert.
- **Quelle**: URL plus Extraktor (Zitat, JSON-Pfad, Stufen, Datum). Gespeichert wird der Wert, der dort stehen soll.
- **Ableitung** aus anderen Aussagen, mit einer Regel in Worten.

Jeder Beleg hat einen **Verfall**: `ttl:14d`, `bis:2026-12-31`, `dateien` (verfällt, sobald sich die Dateien ändern) oder `nie`.

## Was die Farben heißen

| Farbe | Zustand | Bedeutung |
|---|---|---|
| grün | gültig | belegt, Belege geprüft, Grundlagen intakt, nicht storniert |
| gelb | fällig / gefährdet | ein Beleg ist abgelaufen, oder eine Grundlage ist nicht mehr grün |
| grau | unbelegt | kein Beleg |
| rot | widerlegt / storniert | eine Prüfung ist fehlgeschlagen, oder die Aussage wurde zurückgezogen |

**Grün heißt nicht „wahr“.** Es heißt „belegt und nachprüfbar“. Unsere eigenen Vorstudien zeigen, dass Belegmerkmale nicht vorhersagen,
ob eine Aussage stimmt. Bei Agenten hatten drei Viertel der falschen Abgaben einen frischen grünen Testlauf.
Der Nutzen von quipu liegt in Gelb und Rot: zu wissen, **was** neu zu prüfen ist, wenn sich etwas ändert, und **warum**.

## Installation

Voraussetzung: Rust (stable, getestet mit 1.98) und ein C-Linker.

```
cargo install --path .
```

Das legt `quipu` nach `~/.cargo/bin`. Dieses Verzeichnis muss im PATH stehen. Unter fish fehlt es oft, dann hilft
`fish_add_path ~/.cargo/bin` (einmalig). Ohne Installation geht auch `cargo build --release`, dann liegt das Programm unter `target/release/quipu`.

## Schnellstart

Ein echter Durchlauf, gekürzt. `test.sh` prüft, dass `rabatt.txt` höchstens 30 enthält.

```
$ quipu init
$ quipu claim 'Der Rabatt ist auf 30 % begrenzt'
#1    grau  6a224104  [unbelegt]  Der Rabatt ist auf 30 % begrenzt
$ quipu run '#1' --dateien rabatt.txt -- ./test.sh
Beleg #2 c50fd8d3: Prüfung bestanden
$ quipu claim 'ripgrep steht unter der Unlicense'
$ quipu cite '#3' https://api.github.com/repos/BurntSushi/ripgrep --json-pfad .license.spdx_id --verfall ttl:30d
Beleg #4 cd690d8b: Prüfung bestanden
$ quipu claim 'Release 1.2 kann raus' --auf '#1,#3'
$ quipu derive '#5' --regel 'Rabattgrenze getestet, Lizenz der Abhängigkeit geprüft'
$ quipu status
#1    gruen 6a224104  [gültig]  Der Rabatt ist auf 30 % begrenzt
#3    gruen ea0d430d  [gültig]  ripgrep steht unter der Unlicense
#5    gruen 1eee8ae6  [gültig]  Release 1.2 kann raus
```

Jetzt ändert jemand den Rabatt:

```
$ echo 45 > rabatt.txt
$ quipu status
#1    gelb  6a224104  [fällig]  Der Rabatt ist auf 30 % begrenzt
#3    gruen ea0d430d  [gültig]  ripgrep steht unter der Unlicense
#5    gelb  1eee8ae6  [gefährdet]  Release 1.2 kann raus
$ quipu audit --ja
Beleg #2 c50fd8d3: FEHL: Exit 1  (Dateien seit letzter erfolgreicher Prüfung … geändert: rabatt.txt)
#1    rot   6a224104  [widerlegt]  Der Rabatt ist auf 30 % begrenzt
$ quipu why '#5'
#5    gelb  1eee8ae6  [gefährdet]  Release 1.2 kann raus
  - Beleg #6 (ableitung: Rabattgrenze getestet, Lizenz der Abhängigkeit geprüft): ohne Prüfung
  beruht auf:
    #1    rot   6a224104  [widerlegt]  Der Rabatt ist auf 30 % begrenzt
      - Beleg #2 (befehl: ./test.sh): Prüfung … FEHLGESCHLAGEN, Wert 1, erwartet Exit Code(0)
```

`quipu graph --html -o graph.html` schreibt den Graphen als eigenständige HTML-Datei, die offline funktioniert. `--dot` liefert ihn für Graphviz.

## Oberfläche: `quipu serve`

```
cd mein-projekt          # dort, wo .quipu/ liegt
quipu serve              # dann im Browser: http://127.0.0.1:7878
quipu serve --port 8080  # anderer Port; --port 0 wählt einen freien
```

Was man sieht:
- **3D-Überblick:**
  - Belege liegen unten, Folgerungen darüber, die Höhe ist die Abhängigkeitstiefe.
  - In der Ebene sind die Knoten nach Agent, Quelle oder Thema gruppiert.
  - Aussagen sind Kugeln, Belege Rauten. Je mehr Folgerungen eine Aussage hat, desto größer ist sie.
    Klare Zustandsfarben mit feiner Kontur, nach hinten verblassen die Knoten leicht (Nebel).
    Der Stil ist vorläufig wählbar: `?stil=matt`, `satin` (Standard) oder `flach`.
  - Kanten der Kaskade (nicht grüne Grundlage → gelbe oder rote Folgerung) sind eingefärbt.
  - Beim Laden fliegt die Kamera kurz ein und steht dann still. Danach bewegt sie sich nur durch den Nutzer.
  - Klick wählt aus, Doppelklick fliegt hin, Ziehen dreht, das Rad zoomt. `Pos1` oder der Knopf unten rechts zeigt wieder die Übersicht.
  - `R` oder der Knopf daneben schaltet eine langsame Rotation ein und aus, standardmäßig ist sie aus.
  - Der Zeiger hebt den Knoten und seine direkten Nachbarn hervor (größer, heller, Ring; ihre Kanten hell), ohne etwas abzudunkeln.
    Übergänge gleiten in 150 ms, ein Wechsel des Ziels wird erst nach kurzer Ruhe übernommen.
  - Eine Auswahl (Klick) dunkelt alles außerhalb ihres Umfelds ab und beschriftet die Nachbarn.
    Entlang des why-Pfads der Auswahl laufen Pulse in der Zustandsfarbe nach oben.
  - Bei `prefers-reduced-motion` entfallen Einflug, Kameraflüge und Pulse.
- **2D-Ansicht:** Grundlagen und Folgerungen um ein Zentrum als Schichtbild mit Karten, Tiefe wählbar.
  - Klick wählt nur aus und zeigt die Details in der Seitenleiste.
  - Doppelklick oder der Fokus-Knopf an der Karte zentriert neu. `Zurück` oder die Rücktaste gehen im Verlauf zurück.
  - Ziehen verschiebt, das Rad zoomt um den Zeiger. Das Punktraster füllt die ganze Fläche.
  - Der why-Pfad fließt, der Zeiger hebt die direkten Nachbarn hervor.
- **Seitenleiste:**
  - Zustand und Gründe, der why-Pfad zu den Grundlagen mit Problem, Belege, Grundlagen und Folgerungen.
  - Ein Klick springt zum jeweiligen Knoten.
  - Dazu Historie und Rohobjekt.
- **Kopfzeile:** Zähler je Zustand (Klick blendet aus), Suche nach Text, `#n` oder Hash (Taste `/`), Filter nach Agent.
- **Zeitleiste:** spielt das Log von vorn ab, mit Pause, Einzelschritt, Schieberegler und Tempo.
  - Neue Knoten erscheinen bei ihrer Buchung.
  - Farbwechsel laufen als Welle von den Belegen nach oben, so sieht man einen Storno durchschlagen.
  - Datei-Verfall fehlt in der Zeitleiste, weil frühere Dateistände nicht bekannt sind.
  - Im Live-Modus filtert dieselbe Leiste nach dem Buchungszeitraum.
- **Live-Updates:** Bucht ein Agent etwas, aktualisiert sich die Seite von selbst (Server-Sent Events). Der Graph bewegt sich dabei nur wenig.

Der Server ist **strikt lesend**:
- Er bindet nur an 127.0.0.1 und kennt nur GET.
- Er führt keine Befehle aus, ruft nichts im Netz ab und schreibt nichts.
- Gegen DNS-Rebinding prüft er den Host-Header.
- Er setzt eine strenge Content-Security-Policy ohne Inline-Skripte.
- Benutzertext wird nur als Text dargestellt.

Andere Benutzer **desselben Rechners** könnten den Port aber lesen, ein Zugriffstoken gibt es nicht.

![3D-Überblick über Demo 1: Kaskaden als orange Fächer, Stornos rot](docs/bilder/serve-demo1-3d-dark.png)

![2D-Ansicht in Demo 2: why-Pfad einer gefährdeten Aussage bis zum fehlgeschlagenen Test](docs/bilder/serve-demo2-2d-dark.png)

**fps-Anzeige:**
- `http://127.0.0.1:7878/?fps=1&drehen=1` dreht die Szene ständig und zeigt die Bildrate.
- Zur Diagnose schalten `&aa0`, `&k0` und `&n0` Kantenglättung, Kanten und Knoten ab.
- Auf dem Server ohne GPU wurden mit Software-Rendering 21 fps bei 1.000 Knoten und 3 fps bei 10.000 Knoten gemessen. Das ist nur eine Untergrenze, siehe `docs/ERGEBNIS-v0.2a.md`.

### Bauen auf einem anderen Rechner (z. B. Notebook)

```
git clone <ssh-adresse>/quipu.git && cd quipu
cargo install --path .        # die gebaute Oberfläche (web/dist) liegt im Repo, Node ist nicht nötig
```

Zwei Stolpersteine vom ersten Test:
- **Rechnername nicht auflösbar:** Ein kurzer Name wie `nuc` ist vom Notebook aus oft unbekannt. Statt des Namens die IP-Adresse nehmen,
  z. B. `ssh://dev@192.168.1.20/home/dev/projects/quipu`, oder einen Eintrag in `~/.ssh/config` anlegen (`Host nuc` mit `HostName 192.168.1.20`).
- **fish-Shell:** `~/.cargo/bin` steht nicht im PATH, `quipu` wird dann nicht gefunden. Abhilfe: `fish_add_path ~/.cargo/bin`.
  Für Claude Code geht auch `quipu init --claude --absolut`, das trägt den vollen Pfad ein.

Nur wer die Oberfläche ändert, braucht Node.js (ab 22) zum Bauen:

```
web/bauen.sh                  # npm ci --ignore-scripts && npm run build → web/dist
cargo install --path .        # bettet web/dist neu in die Binary ein
```

Zum Entwickeln: `quipu serve` im Buch starten, dann `cd web && npm run dev` (Vite leitet `/api` an Port 7878 weiter).

Mit vielen Knoten ausprobieren: `cargo run --release --example synth_buch -- /tmp/synth 10000`, dann `cd /tmp/synth && quipu serve`.
Das legt ein synthetisches Rückspielbuch an, mit Kaskaden und zeitlichem Verfall.

## Befehle

| Befehl | Zweck |
|---|---|
| `init [--claude [--ja]]` | Buch `.quipu/` anlegen; mit `--claude` auch die Claude-Code-Konfiguration (siehe unten) |
| `claim TEXT [--auf #a,#b] [--streng]` | Aussage buchen, optional mit Grundlagen; warnt, wenn eine Grundlage nicht grün ist |
| `run #n [--exit N\|ungleich0] [--dateien MUSTER] [--ausgabe-enthaelt T\|--ausgabe-regex M\|--ausgabe-gleich] -- argv…` | Befehl ausführen (ohne Shell) und als Beleg buchen, optional mit Abgleich der Ausgabe |
| `cite #n URL [--zitat T \| --json-pfad P [--stufen …] [--datum-tag]]` | Quelle abrufen und als Beleg buchen |
| `derive #n --regel TEXT [--verfall bis:…] [--streng]` | Ableitungsbeleg für eine Aussage mit Grundlagen; warnt wie `claim` |
| `retract OBJ --grund TEXT` | Aussage oder einzelnen Beleg stornieren |
| `audit [--alle] [--trocken] [--ja \| --nur-erlaubt] [--ohne-netz] [--streng]` | fällige Belege neu prüfen |
| `hooks install-git [--blockieren]` | pre-commit-Hook: `audit --nur-erlaubt` vor jedem Commit |
| `watch [--ruhe 2s]` | bei Dateiänderungen fällige Belege neu prüfen (nur Allowlist) |
| `cache leeren` | abgelegte Befehlsausgaben löschen |
| `status [#n]`, `why #n` | Zustände und ihre Begründung |
| `show`, `log`, `fsck` | Objekt ansehen, Ereignisse lesen, Unversehrtheit prüfen |
| `beobachtungen`, `attach @n #m [--ausgabe-…]` | vom Hook gesehene Befehle auflisten und als Beleg anheften |
| `serve [--port N]` | lesende Web-Oberfläche auf 127.0.0.1 |
| `graph --dot\|--html`, `mcp`, `hook` | Graph, MCP-Server, Claude-Code-Hook |

Alle Befehle kennen `--json`.

## Mit Claude Code

Im Projekt:

```
quipu init --claude          # zeigt, was in .mcp.json und .claude/settings.json dazukäme; schreibt nichts
quipu init --claude --ja     # legt das Buch an und führt beide Dateien zusammen
```

Vorhandene Einträge bleiben erhalten, ein zweiter Lauf ändert nichts. quipu schreibt nur in die projektlokalen Dateien.
Die globale Konfiguration (`~/.claude`, `$CLAUDE_CONFIG_DIR`) fasst es nie an. Liegt das Projekt direkt in `$HOME`, weist es ab.
Von Hand geht es auch, mit den Vorlagen in `docs/vorlagen/`.

Danach gilt:
- **Sitzungsstart:** Der Agent bekommt eine kurze Übersicht der roten, fälligen und gefährdeten Aussagen, höchstens 15 Zeilen.
  Ist alles grün, kommt nichts.
- Der **Hook** protokolliert jeden Bash-Befehl des Agenten mit Exit-Code als Beobachtung `@n`. Er bucht dabei **keine** Aussagen.
- Der Agent bucht über **MCP** Aussagen (`claim`, `cite`, `derive`) und heftet Beobachtungen als Beleg an (`beobachtungen`, `attach`).
- **Warnung:** Baut `claim --auf` oder `derive` auf einer Grundlage auf, die nicht grün ist, beginnt die Antwort mit `WARNUNG`,
  dem Warum und dem Vorschlag, erst neu zu prüfen. Gebucht wird trotzdem. Mit `--streng` (MCP: `streng`) wird abgewiesen.
- Am Ende der Sitzung erinnert der `Stop`-Hook an nicht-grüne Aussagen dieser Sitzung.
- SessionStart und Stop-Hook sind nur mit nachgebauten Eingaben getestet, **nicht live** mit Claude Code.
  Hook und MCP wurden am 24.10.2026 live mit Claude Code 2.1.310 getestet, in einer isolierten Konfiguration. Protokoll: `docs/SPIKE-hooks.md`.

**Ausgabe-Abgleich mit `attach`:** Das Log speichert von einer Beobachtung nur den Hash der Ausgabe. Für `--ausgabe-enthaelt` und
`--ausgabe-regex` muss der Hook die Ausgabe selbst ablegen. Das geschieht nur mit `quipu init --claude --ausgaben-merken`.
**Risiko:** Befehlsausgaben können Geheimnisse enthalten, etwa Umgebungsvariablen, Tokens oder Logs. Sie liegen dann unverschlüsselt in
`.quipu/cache/ausgaben/`, mit den Rechten 600 und per `.gitignore` ausgenommen. Nur der Abgleich liest sie, nie `serve`, MCP oder `graph`.
`quipu cache leeren` löscht sie. Ohne Zustimmung geht der Abgleich mit `quipu run` oder mit `attach --ausgabe-gleich`.

**Sicherheit:** Der MCP-Server führt **keine** Befehle aus. Belege, die über MCP oder den Hook gebucht wurden, prüft `audit` nur,
wenn ihr Befehl in `.quipu/erlaubt` steht: eine Regel je Zeile, z. B. `cargo test *`.
`--ja` gilt nur für Belege, die über die CLI gebucht wurden. `audit --trocken` zeigt vorher, was laufen würde.

### Automatisch prüfen: Git-Hook und `watch`

```
quipu hooks install-git              # vor jedem Commit: fällige Belege prüfen und melden
quipu hooks install-git --blockieren # ... und den Commit abbrechen, wenn eine Prüfung fehlschlägt
quipu watch                          # bei Dateiänderungen (nach 2 s Ruhe) fällige Belege prüfen
```

Beide führen nur Befehle aus `.quipu/erlaubt` aus und fragen nie nach. Der Git-Hook prüft den Arbeitsbaum, nicht den Index:
Wer mit `git add -p` nur einen Teil committet, bekommt das Ergebnis für alle Änderungen. Einen vorhandenen fremden `pre-commit`
überschreibt quipu nicht. `watch` fragt alle 500 ms Länge und Änderungszeit der Dateien hinter Datei-Belegen ab. Abgelaufene
Zeitspannen (`ttl`) lösen kein `watch` aus, nur Dateiänderungen.

### Warum der MCP-Server von Hand geschrieben ist

Er spricht JSON-RPC über stdio mit wenigen Methoden: `server/discover` bzw. `initialize`, `tools/list`, `tools/call` und `ping`.
Dafür das Rust-SDK `rmcp` einzubinden, hätte den async-Stapel in den MCP-Pfad gebracht. Der bleibt so synchron wie die CLI.
tokio und axum nutzt nur `quipu serve`.
Er unterstützt beide Generationen des Protokolls:
- **modern:** 2026-07-28, mit `_meta`, `server/discover` und `resultType`. Diese Version spricht Claude Code 2.1.310.
- **legacy:** `initialize` für 2025-11-25, 2025-06-18, 2025-03-26 und 2024-11-05.

Die Kehrseite: Ändert sich das Protokoll, müssen wir selbst nachziehen.

## Wie es gespeichert ist

- `.quipu/objects/<blake3>.json`: unveränderliche Objekte, kanonisches JSON.
- `.quipu/log.jsonl`: nur anhängend. Jede Zeile trägt den Hash der vorigen, mit Zeit, Autor und Kanal (cli, mcp oder hook).
- Textdateien, git-freundlich.
- `fsck` erkennt Beschädigung, schützt aber **nicht** vor Manipulation: Wer schreiben kann, kann die Kette neu berechnen.
- `#n` ist eine laufende Nummer und zwischen Git-Branches nicht stabil. Stabil sind die Hashes.

## Was wir gemessen haben (Demo 1, Rückspiel)

80 GitHub-Repos zum Thema MCP-Server, 381 Basisfakten, 120 Folgerungen eines Agenten (Sonnet 5.5).
Ob eine Folgerung stimmt, entscheiden Prädikate eines zweiten, blinden Agenten (Opus 5.5).
Die 12 Wochen zwischen 31.07. und 23.10.2026 haben wir aus der Historie nachgespielt. Die Vorregistrierung steht in `docs/VORGABEN-v0.1.md` und `demo1/`.

Ergebnis nach 8 Wochen: **Teilerfolg** nach der vorab festgelegten Bewertung.
- quipu hat alle **20 von 20** gekippten Folgerungen markiert.
- Es hat aber auch **40 Folgerungen markiert, die noch stimmten.**
  - „Alles neu prüfen“ markiert 62 solche Fehlalarme. quipu spart also 35 % davon.
  - Vorhergesagt war mindestens die Hälfte.
  - Die meisten Fehlalarme sind „X wird aktiv gepflegt“: Das Commit-Datum ändert sich, die Aussage bleibt wahr.

Einordnung:
- Die 20 von 20 sind im Rückspiel teilweise **konstruktionsbedingt**: `audit` sah genau die Daten, aus denen auch die Wahrheit kam,
  und der Agent hatte fast alle Abhängigkeiten angegeben (98 %).
- Die Daten waren extrem veränderlich, bei 92 % der Repos änderte sich etwas. Dort bringt Abhängigkeitsverfolgung wenig.
  Ob sie bei seltenen Änderungen und langen Ketten mehr bringt, ist **noch nicht gezeigt**.
- Ein Live-Lauf zur Bestätigung ist **gestrichen**. Das Ergebnis ist nicht live bestätigt.

Bericht: `demo1/ERGEBNIS.md`.

## Was wir gemessen haben (Demo 2, Coding-Sitzung)

Ein Agent (Sonnet 5.5 in Claude Code) hat ein kleines Python-Projekt erkundet und 10 Aussagen über sein Verhalten gebucht,
belegt mit Testläufen, die der Hook mitgeschnitten hat. Danach haben wir den Code dreimal geändert, jedes Mal auf einer eigenen Kopie.
Eine Fallstudie mit einer Sitzung, keine Statistik.

| Änderung | markiert | nach `audit` noch markiert | verpasst |
|---|---|---|---|
| Bruch (Rabattgrenze 30 → 50 %) | 9 von 10 | 5, alle zu Recht | 0 |
| Kommentar | 3 | 0 | 0 |
| Refactoring | 3 | 0 | 0 |

- Bei Kommentar und Refactoring hat `audit` nur 2 von 8 Testbefehlen neu ausgeführt und alle Fehlalarme selbst abgeräumt.
- Der Unterschied zu Demo 1: Hier ist jeder Beleg ein Test, den quipu einfach neu ausführen kann.
- Eine Grenze zeigte sich auch: Eine Aussage über die *Ausgabe* eines Befehls blieb nach dem Bruch grün,
  weil quipu nur den Exit-Code prüft.

Bericht: `demo2/ERGEBNIS.md`.

**Demo 2b (v0.2b, per Skript, ohne Agent):** dasselbe Buch, derselbe Bruch.
- Der Sitzungsstart zeigt 10 fällige und 2 gefährdete Aussagen.
- `derive` auf einer davon warnt.
- Der blockierende pre-commit-Hook prüft und bricht den Commit ab: 4 Prüfungen schlagen fehl, wie in Demo 2.
- Zu Fall #6: Der Ausgabe-Abgleich allein fängt ihn **nicht**, `kasse 19.99 30` gibt weiter 13.99 aus. Wird der Teil
  „Obergrenze 30 %“ eigens belegt, mit einem Befehl, der die Grenze ausgibt, wird er nur durch den Abgleich rot. Der Exit bleibt 0.
- Bericht: `demo2b/ERGEBNIS.md`.

## FAQ

**Ist das nicht make oder DVC für Aussagen?**
Verwandt, und das ist Absicht. DVC verfolgt Dateien und Artefakte über Hashes. quipu verfolgt Aussagen mit verschiedenartigen Belegen:
Quelle mit Extraktor, Befehl mit erwartetem Exit, Ableitung. Dazu kommen Verfall durch Zeit, Storno als Ereignis und `why`.
Wer nur Dateiartefakte hat, sollte DVC nehmen.

**Wer pflegt `beruht_auf`?**
Wer bucht, und zwar ausdrücklich. quipu errät keine Abhängigkeiten. Vergessene Abhängigkeiten sind die Hauptschwäche.

**Grün sagt laut euren eigenen Daten nichts über wahr.**
Richtig, und deshalb verspricht quipu es nicht.

**Warum so viele Fehlalarme?**
quipu sieht, dass sich eine Grundlage geändert hat, aber nicht, ob die Folgerung trotzdem noch gilt.
Gröbere Fakten, etwa „Commit-Alter ≤ 30 Tage“ statt des Datums, oder Folgerungen mit prüfbarer Regel könnten das senken. Das ist offen für v0.2.

**Warum Datalog?**
Die Regeln sind rekursiv (Gefährdung über Ketten) mit geschichteter Negation. Ausgewertet wird von Hand in einem Durchgang.
Die Datalog-Bibliothek `ascent` dient nur in den Tests als Orakel: Ein Property-Test vergleicht beide an 1.000 Fällen.

## Grenzen (Stand v0.2b)

- Ein Benutzer, ein Rechner. Kein Sync, kein Merge.
- Keine Extraktion von Aussagen aus Fließtext. Gebucht wird ausdrücklich.
- Der Hook sieht nur Bash-Befehle. Hintergrundbefehle haben keinen Exit-Code.
- `cmd || true` meldet Exit 0.
- Die Ausgabe prüft quipu nur, wenn der Beleg eine Erwartung trägt (`--ausgabe-…`). Eine Aussage, die mehr behauptet als ihr Beleg prüft, bleibt grün.
- Ein neu ausgeführter Test ist nur so gut wie sein Lauf. In Demo 2b ließ ein veralteter Python-Bytecode-Cache den Bruch zunächst grün aussehen.
- Ableitungen lassen sich nicht neu ausführen; sie werden nur gelb, wenn eine Grundlage wackelt.
- Die HTML-Ansicht von `quipu graph --html` ist im Browser noch nicht geprüft. `quipu serve` ist headless geprüft, aber nur mit Software-Rendering.

## Lizenz

MIT OR Apache-2.0 (laut `Cargo.toml`). Die eingebettete Bibliothek Cytoscape.js 3.30.2 steht unter MIT, siehe `vendor/cytoscape/`.
