# quipu v0.2a – Vorgaben: `quipu serve` (Web-Oberfläche)

Stand 25.10.2026. Auftrag des Menschen, übermittelt von home-3f. Abweichungen beim Bau werden am Ende unter
„Abweichungen“ und im Commit dokumentiert. Reihenfolge danach: v0.2b (Messverbesserungen, vorregistriert),
dann Review und Veröffentlichung.

## 1 Ziel

Der Mensch benutzt quipu auf seinem Notebook selbst. `quipu serve` zeigt das Buch im Browser:
3D-Überblick, 2D-Arbeitsansicht, Seitenleiste, Suche/Filter, Zeitleiste. Die Architektur ist gängige Praxis:
Layout im Rust-Server, der Browser zeichnet nur, Assets in der Binary. Gestaltung und Bedienung sind eigenständig
für quipu entworfen (Belege, Kaskade, Zeitleiste). ForceAtlas2 und Barnes-Hut sind nach den Veröffentlichungen
umgesetzt (Jacomy et al. 2014; Barnes & Hut 1986).

**Nicht-Ziele:** Schreiben aus der Oberfläche, `audit` oder Befehle auslösen, Mehrbenutzerbetrieb, Zugriff
von anderen Rechnern, WASM-Layout.

## 2 Backend

- `quipu serve [--port N]`, Standardport 7878, `--port 0` wählt einen freien Port. Bindet **nur an 127.0.0.1**.
  Es gibt keine Option für eine andere Adresse.
- Rust, axum + tokio. Eigenes Modul `src/serve/`. Der MCP-Server und die CLI bleiben synchron.
- **Strikt lesend:**
  - nur GET/HEAD, alles andere ergibt 405;
  - kein Aufruf von `audit`, `run` oder `pruefen::befehl`, kein Netzabruf;
  - es wird nichts in `.quipu/` oder ins Projekt geschrieben.
  - Gelesen werden Log, Objekte und, wie bei `status`, die Dateien hinter Datei-Belegen (für deren Hashes).
- **JSON-API:**

  | Pfad | Inhalt |
  |---|---|
  | `/api/graph?gruppe=autor\|quelle\|art` | Knoten, Kanten, Farben, Ebenen, 3D-Positionen |
  | `/api/fokus?id=…&tiefe=k` | Teilgraph um einen Knoten (Grundlagen und Folgerungen) mit 2D-Schichtlayout |
  | `/api/knoten?id=…` | Aussage oder Beleg, Zustand, Gründe, Belege, why-Baum, Historie |
  | `/api/log?ab=n` | Log-Zeilen ab Index n |
  | `/api/zeitleiste` | Farbänderungen je Log-Schritt |
  | `/api/ereignisse` | SSE: `stand`, sobald sich das Log ändert, und eine Minuten-Meldung für zeitlichen Verfall |

- Die Zustände kommen aus denselben Funktionen wie `status`, `why` und `show` (`ops`, `eval`, `verfall`).
  Das Buch wird nur neu geladen, wenn sich Länge oder Änderungszeit des Logs ändern.
- **Sicherheit:**
  - Der Host-Header muss `127.0.0.1:PORT`, `localhost:PORT` oder `[::1]:PORT` sein, sonst 403. Das schützt gegen DNS-Rebinding.
  - Keine CORS-Header.
  - Strenge Content-Security-Policy ohne Inline-Skripte, `frame-ancestors 'none'`, `nosniff`, `no-referrer`.
  - Benutzertext wird nur als Text gerendert: kein `innerHTML`, kein `dangerouslySetInnerHTML`.

## 3 Layout (Rust, serverseitig)

- **Knoten:**
  - Aussagen und Belege.
  - Belege und Quellen liegen auf Ebene 0.
  - Für Aussagen gilt: Ebene = 1 + größte Ebene ihrer Grundlagen. Folgerungen liegen also oben.
- **Kanten:** Beleg → Aussage und Grundlage → Folgerung.
- **3D:**
  - z = Ebene, fest.
  - x/y nach ForceAtlas2: lineare Anziehung entlang der Kanten, Abstoßung (Grad+1)(Grad+1)/d über ein Barnes-Hut-Octree.
  - Ankerfedern ziehen zum Gruppenzentrum. Gruppen sind Agent (Autor), Quelle (Host oder Befehl) oder Thema (`art`).
  - Kräfte werden mit `std::thread::scope` parallel berechnet, ohne zusätzliche Crate.
- **Stabilität:**
  - Startpositionen sind deterministisch aus den Hashes.
  - Die Positionen werden im Speicher des Servers zwischengespeichert. Bei neuen Buchungen starten bekannte Knoten an ihrer alten Position, neue am Schwerpunkt ihrer Nachbarn. Wenige Iterationen und eine Feder zur alten Position halten die Bewegung klein.
  - Kein Plattencache, weil der Server strikt lesend ist.
- **2D (Fokus):**
  - Schichten nach Ebene, Reihenfolge per Baryzentrum-Heuristik (einige Durchläufe auf und ab).
  - Gedacht für Teilgraphen um einen Knoten, damit why-Pfade lesbar bleiben.

## 4 Frontend

- Vite + React + TypeScript + three.js über @react-three/fiber, Bedienelemente nach shadcn/ui (Tailwind, Radix).
- Knoten werden per Instancing gezeichnet, Kanten als ein `LineSegments`-Objekt.
- Das gebaute `web/dist/` wird mit rust-embed in die Binary eingebettet. Zur Laufzeit ist kein Node nötig.
- `web/dist/` wird **mit eingecheckt**, damit `cargo install --path .` auf dem Notebook ohne Node funktioniert.
  Neu gebaut wird mit `web/bauen.sh`.
- npm:
  - Lockfile, exakte Versionen, `ignore-scripts=true` in `web/.npmrc`.
  - Installiert wird mit `--before` auf ein Datum mindestens zwei Wochen zurück, gegen frisch veröffentlichte Pakete.
- **Umfang:** Frontend-Quelltext unter etwa 1.500 Zeilen, keine Datei über 400 Zeilen.

**Ansichten und Funktionen**
1. **3D-Überblick:** grün/gelb/rot/grau, Belege kleiner. Kanten in die Kaskade, also zu gelben oder roten Knoten, sind hervorgehoben.
2. **2D-Arbeitsansicht:** Schichtlayout des Fokus-Teilgraphen mit Beschriftung, why-Pfad hervorgehoben.
3. **Seitenleiste:** Aussage, Zustand, Gründe, Belege, why-Baum, Historie (Log-Zeilen des Objekts).
4. **Suche und Filter:** Suche über Text und `#n`, Filter nach Zustand, Agent und Zeitraum.
5. **Zeitleiste:** Das Log lässt sich abspielen, mit Start/Pause, Schieberegler und Geschwindigkeit.
   - Knoten erscheinen bei ihrer Buchung.
   - Farbwechsel laufen als Welle nach Ebene. Storno und Kaskade sind so sichtbar.
   - Die Farben je Schritt rechnet der Server aus dem Log-Präfix, mit der Zeit der Zeile als „jetzt“.
   - Datei-Verfall lässt sich historisch nicht rekonstruieren und wird in der Zeitleiste nicht gezeigt. Die Oberfläche sagt das.
6. **Navigation:**
   - Klick wählt aus, Doppelklick fokussiert.
   - „Springe zu Grundlage“ und „Springe zu Folgerung“ in der Seitenleiste.
   - Tastatur: `/` Suche, `Esc` abwählen.

## 5 Akzeptanz

**Vorversuch (zuerst, Ergebnis an home-3f):**
- Synthetisches Buch mit 10.000 Knoten, selbst erzeugt mit `examples/synth_buch.rs`.
- **Layout:** 3D-Layout in Rust unter 1 s (Release, dieser Rechner mit 4 Kernen), gemessen als Median aus 5 Läufen.
- **Zeichnen:** etwa 60 fps beim Drehen, gemessen headless mit Playwright/Chromium über `requestAnimationFrame` (Median über 5 s).
  - Läuft Chromium ohne echte GPU (SwiftShader), ist der Wert nur eine Untergrenze. Die echten fps bleiben **ungeprüft**, bis der Mensch sie auf dem Notebook mit der eingebauten fps-Anzeige (`?fps=1`) abliest.

**Tests (Rust, Integration gegen den laufenden Server):**
- **Netz:** Lauscht nur auf 127.0.0.1. Ein falscher Host-Header ergibt 403, `localhost` und `127.0.0.1` werden angenommen.
- **Methoden:** POST, PUT und DELETE ergeben auf allen Pfaden 405 bzw. 404.
- **Nur lesend:** Das Log und `.quipu/` sind nach Aufruf aller Endpunkte unverändert (Prüfsumme).
- **Escaping:** Text wie `<script>`/`<img onerror>` kommt als JSON-String an. Statische Antworten tragen CSP. Die Quellen enthalten kein `innerHTML` und kein `dangerouslySetInnerHTML`.
  - Dazu ein Playwright-Test, falls möglich: Eine solche Aussage wird als Text angezeigt, und kein Skript läuft.
- **SSE:** Nach `quipu claim` kommt innerhalb von 2 s ein `stand`-Ereignis.
- **Pfade:** Path-Traversal auf die eingebetteten Assets liefert nichts außerhalb von `dist/`.

**Ungeprüft bleibt, was einen echten Browser mit GPU braucht.** Das wird im Ergebnis so markiert.

## 6 Werkzeuge

- **Node.js v24.22.1 LTS:**
  - offizielles Tarball von nodejs.org nach `~/.local/node-v24.22.1`, geprüft gegen SHASUMS256;
  - nur zum Bauen;
  - kein globales npm in Systempfaden.
- **Playwright mit Chromium:** als Dev-Abhängigkeit in `web/`. Der Browser landet in `~/.cache/ms-playwright`, etwa 150–200 MB. Nur für die Messung und den Escaping-Test.
- **Rust-Crates:** axum, tokio, rust-embed, mime_guess (für Content-Type).
- Weitere neue Werkzeuge werden vorher angesagt.

## 7 Danach

- README-Abschnitt „Oberfläche“ mit Bauen (`web/bauen.sh`, optional) und Starten (`quipu serve`, Browser auf `http://127.0.0.1:7878`).
- Meldung an home-3f nach dem Vorversuch und nach jedem Meilenstein.

## Abweichungen

1. **Knoten als instanzierte Billboards statt instanzierter Kugel-Meshes:**
   - 4 statt 60 Vertices je Knoten, die Kugel wird im Shader schattiert.
   - Anklicken per Bildschirmprojektion statt Raycast.
   - Grund: Mit SwiftShader waren die Knoten der größte Kostenblock.
2. **Layout kalibriert:**
   - 100 Iterationen kalt, 40 warm.
   - θ = 1,5, Gruppenanker 0,05, Feder zur alten Position 2,0.
   - Gruppenzentren auf einem Kreis mit Radius 4·√n, Stapelhöhe ein Drittel der Breite.
3. **2D:** Belege sitzen direkt unter ihrer Aussage statt auf Ebene 0. Der Fokus-Teilgraph enthält die Belege aller enthaltenen Aussagen.
4. **Zeitleiste inkrementell:**
   - Die Regeln aus `eval::auswerten` sind dafür index-basiert nachgebaut.
   - Ein Test sichert, dass beide nach jedem Schritt dieselben Farben liefern.
5. **Generator als Bibliotheksmodul:** `serve::synth`, damit Tests ihn nutzen können.
   - Ketten reichen bis Ebene 6.
   - 85 % der Grundlagen stammen vom selben Agenten.
   - 10 % der Quellen haben `ttl:2h`.
6. **Playwright:**
   - Chromium brauchte 21 fehlende Debian-Pakete inklusive Schrift. Sie wurden benutzerlokal entpackt, mit Freigabe (Option A); Liste und Entfernen in `web/messung/LIBS.md`.
   - Der Browser-Download war mit 278 MB größer als die angesagten 150–200 MB.
7. **fps-Ziel nicht nachgewiesen:** Gemessen wurde nur mit SwiftShader (Untergrenze). Die Diagnose-Parameter `?aa0`, `?k0` und `?n0` sind hinzugekommen.
8. **Graph-JSON:** Hat zusätzlich je Knoten die Buchungszeit, für die Beschriftung des Zeitraum-Filters.

Ergebnis: `docs/ERGEBNIS-v0.2a.md`.
