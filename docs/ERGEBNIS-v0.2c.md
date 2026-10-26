# quipu v0.2c – Visualisierung überarbeitet (Runde 1)

Stand 26.10.2026. Auftrag des Menschen (über home-3f): keine Dauerrotation, ruhige Kamera, moderner und hübscher in 3D und 2D,
Leistung bei 10.000 Knoten halten, CSP wie bisher. Bilder: `docs/bilder/v02c-*.png` (Demo 1, 1.002 Knoten).

## Was sich geändert hat

- **Kamera:**
  - Kurzer Einflug, 2,6 s mit Easing. Danach steht sie in der Übersicht: Der ganze Graph ist im Bild, von vorn und 24° über der Ebene.
  - Danach bewegt sie sich nur durch den Nutzer, per Doppelklick (Flug 1 s zum Knoten) oder per `Pos1` (zurück zur Übersicht).
  - Rotation mit `R` oder Knopf, standardmäßig aus. Sie dreht ohne Dämpfung, ausgeschaltet steht sie sofort.
  - `prefers-reduced-motion`: kein Einflug, Flüge springen, keine Pulse.
- **Palette:** Eine Palette mit CSS-Variablen für 3D, 2D, Legende und Seitenleiste (grün, bernstein, grau, rot), je für hell und dunkel.
  Hintergrund ist Schiefer mit Lichtfleck und Vignette, kein reines Schwarz.
- **3D-Knoten:**
  - Aussagen sind Kugeln, Belege facettierte Rauten.
  - Schattierung mit Glanzpunkt, hellem Saum und feiner Kontur.
  - Größe nach Zahl der Folgerungen (logarithmisch, höchstens 1,9-fach).
  - Weicher Schein in einem eigenen Durchgang. Ab 4.000 Knoten scheinen nur hervorgehobene Knoten.
- **3D-Kanten:**
  - Kubische Kurven, die senkrecht aus der Grundlage steigen und senkrecht in die Folgerung münden.
  - Zur Folgerung hin werden sie kräftiger, so ist die Richtung erkennbar.
  - Eine Kaskade (nicht grüne Grundlage → gelbe oder rote Folgerung) erscheint in der Zustandsfarbe, alles andere blass.
  - Bei Auswahl laufen helle Pulse entlang des why-Pfads nach oben.
- **Hover und Auswahl:** Das Umfeld wird hervorgehoben, der Rest abgedunkelt und verkleinert.
  Beschriftungen zeigen den Knoten unter dem Zeiger, die Auswahl und bis zu 8 direkte Nachbarn (nicht grüne zuerst), ohne Überlappung.
- **2D:**
  - Karten mit Zustandsstreifen, Belege als Pillen mit Raute.
  - Weiche Kurven mit Pfeilspitzen, ein ruhiges Punktraster und Schatten (bis 250 Karten).
  - Der why-Pfad fließt, Hover hebt die direkten Nachbarn hervor.
- **Bedienelemente:** einheitliche Abstände und Radien, Zähler als Pillen, Legende und Kameraknöpfe in 3D.
  Systemschrift, weil eine eingebettete Schrift eine neue Abhängigkeit wäre.

## Leistung (Software-Rendering, SwiftShader, 1600×900, Szene dreht, Median über 8 s)

Alt (HEAD f1da937) und neu wurden nacheinander auf derselben Maschine gemessen:

| Buch | alt | neu | nur Knoten alt → neu | nur Kanten alt → neu |
|---|---|---|---|---|
| synthetisch, 10.000 Knoten | 2,8 | **2,9** | 4,7 → 4,6 | 7,0 → 6,2 |
| Demo 1, 1.002 Knoten | 21 | **12** | 27 → 16 | 34 → 26 |

- **10k:** gleich schnell. Dafür war eine Korrektur nötig:
  - Der Schein lief zuerst über alle 10.000 Instanzen, auch mit Größe 0 (1,8 fps).
  - Jetzt hat er eine eigene Geometrie, die nur die leuchtenden Knoten enthält.
- **1k:** mit Software-Rendering langsamer. Etwa die Hälfte davon kostet der Schein (ohne ihn 18 fps), dazu kommen größere Knoten und Kurven.
  - Auf einer echten GPU sind 1.000 Quads mit Schein wenig Arbeit, gemessen ist das aber **nicht**.
  - Gezeichnet wird nur bei Bewegung, nicht dauernd.
- Ungedreht und ohne Auswahl rendert die Szene nicht. Bei Auswahl mit why-Pfad rendert sie dauernd (Pulse), mit reduced-motion nicht.

## Geprüft

- **`web/messung/bewegung.mjs` (Chromium headless, Demo 1):**
  - Einflug ja, danach ruhig (zwei Bilder im Abstand von 2,5 s gleich);
  - mit reduced-motion kein Einflug;
  - `R` dreht, erneut `R` steht nach 1 s still;
  - die Auswahl zeigt 6 Beschriftungen, der Fluss animiert;
  - keine Konsolen- oder CSP-Fehler.
- **`web/messung/vergleich.mjs`:** Bilder hell und dunkel, ohne Fehler.
- **Rust-Tests:** alle 50 grün, Clippy ohne Warnung. Unverändert gilt der Test, dass die Quellen kein `innerHTML` enthalten.
  Beschriftungen setzen nur Text.
- **Nebenbei behoben:** Der v0.2b-Test zum Geheimnis über `serve` ließ bei einem Fehlschlag den Server weiterlaufen.
  Zwei solche Prozesse vom 25.10. liefen noch und sind beendet.
  `serve` und `watch` laufen in den Tests jetzt in einem Drop-Guard.

## Ungeprüft

- fps auf echter GPU.
- Ob Einflug, Pulse und Farben auf dem Notebook so ruhig wirken wie gedacht. Das ist die Frage an den Menschen.
