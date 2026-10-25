# quipu v0.2a – Ergebnis: `quipu serve`

Stand 25.10.2026. Vorgabe: `docs/VORGABEN-v0.2a.md`. Gemessen auf dem Server (Intel Pentium Silver J5040, 4 Kerne,
Debian 12, ohne GPU-Zugriff für den Benutzer).

## Vorversuch: 10.000 Knoten

Synthetisches Rückspielbuch aus `examples/synth_buch.rs`:
- 5.000 Aussagen und 5.000 Belege, 10.971 Kanten, 12.051 Log-Zeilen.
- 5 Agenten, Ketten bis Ebene 6.
- Gemessen mit `examples/layout_messung.rs`.

| Messung | Ergebnis | Ziel |
|---|---|---|
| 3D-Layout kalt (100 Iterationen), Median aus 5 Läufen | **0,56 s** | < 1 s ✓ |
| Warmer Start (40 Iterationen), gleicher Graph | 0,23 s; Bewegung Median 0,4 %, p95 0,9 %, max 2,5 % der Breite | wenig Bewegung ✓ |
| Buch laden / Graph-Modell | 0,26 s / 0,02 s | – |
| Farben (Zustände aller Knoten) | 0,04 s | – |
| Zeitleiste, 1.500 Schritte | 0,024 s (naiv vorher 21 s) | – |
| Graph-JSON | 2,1 MB | – |

Die erste Fassung brauchte 7,6 s fürs Layout. Was sie beschleunigt hat:
- Leere Octree-Zellen werden nicht mehr besucht.
- Neue Knoten starten topologisch am Schwerpunkt ihrer Grundlagen.
- 100 statt 200 Iterationen.

**fps im Browser.** Gemessen mit Playwright/Chromium headless, Software-Rendering (SwiftShader), 1600×900, Szene dreht sich
dauernd (`?fps=1`), Median über 6–10 s:

| Buch | alles | ohne Kantenglättung | nur Knoten | nur Kanten | leere Szene |
|---|---|---|---|---|---|
| synthetisch, 10.000 Knoten | 2,8 | 4,4 | 5,2 | 17,6 | 60 |
| Demo 1, 1.002 Knoten | 21 | 29 | 33 | 60 | 60 |

**Das Ziel „etwa 60 fps bei 10.000 Knoten“ ist nicht nachgewiesen.**
- Die Werte sind nur eine Untergrenze: Die CPU rasterisiert jedes Bild selbst.
- Ohne Geometrie erreicht dieselbe Umgebung 60 fps. Die Kosten liegen also ganz in der Software-Rasterung.
- Auf einer echten GPU sind 10.000 instanzierte Quads und 11.000 Linien wenig Arbeit, gemessen ist das aber **nicht**.
- Der Mensch prüft auf dem Notebook mit `http://127.0.0.1:7878/?fps=1`. Zur Diagnose schalten `&aa0`, `&k0` und `&n0` Kantenglättung, Kanten und Knoten ab.

## Tests

- **Rust (`tests/serve.rs`, 7 Tests, grün):**
  - lauscht nur auf 127.0.0.1;
  - Host-Header: 403 für fremde Hosts, Port-Abweichung und ohne Port;
  - POST, PUT, DELETE und PATCH ergeben überall 405;
  - Buch und Projekt bleiben nach Aufruf aller Endpunkte byte-gleich;
  - HTML im Aussagetext kommt unverändert als JSON-String, mit `nosniff`;
  - CSP ohne Inline-Skripte, Path-Traversal liefert nichts;
  - SSE meldet eine neue Buchung in unter 2 s;
  - die Quellen enthalten kein `innerHTML` und kein `dangerouslySetInnerHTML`.
- **Zeitleiste (Unit-Test):** Die inkrementelle Zeitleiste ergibt nach jedem Schritt dieselben Farben wie die volle Auswertung, auch bei zeitlichem Verfall.
- **Browser (`web/messung/ansichten.mjs`):** Bildschirmfotos aller Ansichten, hell und dunkel, mit drei Büchern:
  - synthetisch;
  - Demo 1 (Rückspiel);
  - Demo 2 (nach dem Bruch).
  - Über den Rust-Server mit aktiver CSP: keine Konsolen- oder CSP-Fehler, kein Dialog geöffnet.

## Gestaltung nach den Bildschirmfotos

Die Fotos haben fünf Fehler gezeigt, alle sind behoben:
- Folgerungen standen als Turm in der Mitte. Ursache war der synthetische Generator, die Gruppen lagen zu nah beieinander.
- Die Kanten überdeckten alles. Sie sind jetzt durchscheinend und tragen nur bei Kaskaden Farbe.
- Gedimmte Knoten wurden auf hellem Hintergrund schwarz. Jetzt verblassen sie zum Hintergrund.
- In 2D standen die Belege alle unten. Jetzt sitzen sie direkt unter ihrer Aussage.
- In der Seitenleiste stand beim Abspielen die heutige Beschreibung neben der historischen Farbe. Jetzt steht dort „damals“ und „heute“.

## Ungeprüft

- fps auf echter GPU (siehe oben).
- Bedienung mit Maus und Touch über längere Zeit, z. B. Dreh- und Zoomgefühl.
- Verhalten mit Büchern deutlich über 10.000 Knoten.
- `cargo install --path .` auf dem Notebook.
