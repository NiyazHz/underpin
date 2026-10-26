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

# Runde 2 (26.10.2026)

Rückmeldung des Menschen zu Runde 1: Hintergrund und 2D-Raster gefallen. Zu ändern: Der Schein wirkt nicht modern,
das Hover in 3D flackert, ein Klick in 2D zentriert sofort neu, das 2D-Raster ist links und rechts abgeschnitten.

## Was sich geändert hat

- **3D-Knoten ohne Schein:**
  - Der zweite Durchgang mit Schein ist entfernt.
  - Klare Zustandsfarben mit feiner dunkler Kontur, Fresnel-Kante und Nebel nach hinten (bis zu 50 % Hintergrundfarbe).
  - Kanten ebenfalls mit Nebel.
  - Kantenglättung per Alpha-to-Coverage.
  - Drei Stile zur Wahl (`?stil=`):
    - **matt:** weiches Licht, helle Kante;
    - **satin:** leichter Glanz und deutlichere Fresnel-Kante (Standard bis zur Entscheidung);
    - **flach:** Fläche mit leichtem Verlauf, hinten weichere Ränder als Tiefenunschärfe.
  - Bilder: `docs/bilder/v02c-r2-stile-*.png`.
- **Hover in 3D ohne Flackern:**
  - **Ursache:** Beim Hover wurde der Rest abgedunkelt und *verkleinert*. Dadurch änderte sich die Trefferfläche unter dem Zeiger, das Hover-Ziel sprang hin und her.
  - **Hervorheben statt Abdunkeln:**
    - Der Knoten wird größer und heller und bekommt einen Ring in der Vordergrundfarbe.
    - Seine direkten Nachbarn werden leicht hervorgehoben und bekommen einen schwachen Ring.
    - Die Kanten zur Nachbarschaft werden hell und ruhig. So unterscheiden sie sich vom bewegten, farbigen Fluss.
  - Abgedunkelt wird nur noch bei Auswahl (Klick) oder Suche.
  - **Gegen Flackern:**
    - Die Trefferfläche richtet sich nach der Grundgröße, nicht nach der hervorgehobenen.
    - Der aktuelle Knoten hat einen 1,5-fachen Fangradius und Vorrang.
    - Ein Wechsel wird nach 90 ms Ruhe gemeldet, das Verlassen nach 250 ms.
    - Die Stufen der Knoten und Kanten gleiten in 150 ms. Beschriftungen blenden per CSS in 150 ms über.
    - Mit reduced-motion springen sie.
  - Bei einem neuen Stand aus dem Live-Update wird ohne Übergang gesetzt, damit nichts aufblitzt.
- **2D-Navigation:**
  - Ein Klick wählt nur aus, die Seitenleiste zeigt die Details, das Zentrum bleibt.
  - Neu zentriert wird per Doppelklick, per Fokus-Knopf (⌖ oben rechts an der Karte unter dem Zeiger und an der Auswahl) oder von außen (Suche, Seitenleiste, Auswahl außerhalb des Teilgraphen).
  - Ein Verlauf mit bis zu 50 Zentren: Knopf `Zurück`, Rücktaste oder Alt+←.
  - Hover hebt ohne Abdunkeln hervor (Rand, Kanten in der Vordergrundfarbe), mit CSS-Übergang 150 ms.
  - Das Rad zoomt um den Zeiger.
- **2D-Raster:**
  - **Ursache des Abschneidens:** Die viewBox hatte das Seitenverhältnis des Inhalts, das Raster füllte nur sie.
  - Jetzt hat der Sichtbereich das Seitenverhältnis der Fläche.
  - Das Raster ist eine eigene CSS-Ebene über die ganze Fläche. Sie folgt Verschieben und Zoom, die Rasterweite verdoppelt oder halbiert sich (wirkt unendlich).
  - Am Rand wird das Raster weich auf 30 % ausgeblendet.
  - Große Einpassung höchstens 1:1, damit kleine Teilgraphen nicht riesig werden.

## Leistung (SwiftShader, 1600×900, Szene dreht, Median über 10 s)

| Buch | alt (f1da937) | Runde 1 | Runde 2 |
|---|---|---|---|
| synthetisch, 10.000 Knoten | 2,8 – 3,0 | 2,9 | **2,7 – 2,9** |
| Demo 1, 1.002 Knoten | 21 | 12 | **17,7** |

- **10k:**
  - Alt und neu wurden abwechselnd in derselben Sitzung gemessen, je zweimal. Der Unterschied von etwa 3 % liegt im Bereich der Schwankung.
  - Eine erste Fassung mit `fwidth` und zwei Kantenattributen lag bei 2,5 – 2,6. Deshalb rechnet jetzt der Vertex-Shader die Pixelgröße, und Fluss und Hover teilen sich ein Attribut.
  - Alpha-to-Coverage kostet hier messbar nichts (2,90 mit, 2,74 ohne).
- **1k:** Ohne den Schein-Durchgang ist es wieder deutlich schneller als in Runde 1. Die gebogenen Kanten kosten weiterhin etwas gegenüber alt.
- Die drei Stile sind gleich schnell (1k: 17,5 – 17,7; 10k: 2,6 – 2,7).
- Echte GPU: weiterhin ungeprüft.

## Geprüft

- **`web/messung/bewegung.mjs`:**
  - Einflug, Ruhe, R und reduced-motion wie in Runde 1.
  - Neu: Hover wird erkannt und dunkelt nicht ab (mittlere Helligkeit 37,3 → 37,7).
  - **Kein Wechsel beim Wackeln:** 40 Schritte bis 14 px um den Knoten in 2 s ergaben 0 Wechsel.
  - Nach dem Verlassen ist das Bild wieder identisch mit dem Ruhebild.
- **`web/messung/zweid.mjs` (hell und dunkel):**
  - Klick lässt das Zentrum stehen.
  - Der Fokus-Knopf erscheint.
  - Doppelklick und Fokus-Knopf zentrieren.
  - `Zurück` und die Rücktaste kehren zurück.
  - Keine Konsolen- oder CSP-Fehler.
- **`web/messung/stile.mjs`:** Bilder aller Stile hell und dunkel, ohne Fehler.
- **Rust:** 50 Tests grün, Clippy ohne Warnung.

## Ungeprüft

- Wie es auf echter GPU und mit echter Maus wirkt, insbesondere die Hover-Verzögerung (90 ms / 250 ms).
- Tiefenunschärfe (Stil flach) zeigt mit Alpha-to-Coverage bei 4-fach-MSAA sichtbare Stufen. Gut aussehen dürfte sie erst mit echtem Blending, was mehr kostet.
