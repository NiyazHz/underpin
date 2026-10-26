// Vorher-/Nachher-Bildschirmfotos für die Gestaltung: 3D-Überblick, 3D mit Auswahl und Hover, 2D mit Auswahl.
// Sammelt Konsolen- und CSP-Fehler. Ohne echte GPU rendert Chromium mit SwiftShader (CPU).
// Aufruf: messung/mit-libs.sh node messung/vergleich.mjs http://127.0.0.1:7891 '#811' vorher [dark|light]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const suche = process.argv[3] ?? "#3";
const praefix = process.argv[4] ?? "bild";
const schema = process.argv[5] ?? "dark";
const aus = new URL("./ergebnis/", import.meta.url).pathname;
mkdirSync(aus, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, colorScheme: schema });
const ergebnis = { fehler: [], bilder: [] };
page.on("console", (m) => m.type() === "error" && ergebnis.fehler.push(m.text()));
page.on("pageerror", (e) => ergebnis.fehler.push(String(e)));
const bild = async (name) => {
  const p = `${aus}${praefix}-${name}-${schema}.png`;
  await page.screenshot({ path: p });
  ergebnis.bilder.push(p);
};
await page.goto(url);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.waitForTimeout(5000);
await bild("3d");
// Ruhe nach dem Einflug: zwei Bilder im Abstand von 2 s müssen gleich sein
const a = await page.screenshot();
await page.waitForTimeout(2000);
const b = await page.screenshot();
ergebnis.ruhig = a.equals(b);
await page.keyboard.press("/");
await page.keyboard.type(suche);
await page.waitForTimeout(500);
await page.locator("header ul button").first().click();
await page.waitForTimeout(3000);
await bild("auswahl");
await page.getByRole("button", { name: "2D" }).click();
await page.waitForTimeout(2500);
await bild("2d");
console.log(JSON.stringify(ergebnis, null, 1));
await browser.close();
