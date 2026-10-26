// Prüft die 2D-Navigation: Klick wählt nur aus (Zentrum bleibt), Doppelklick und Fokus-Knopf zentrieren neu,
// Zurück (Knopf, Rücktaste) geht im Verlauf zurück; Raster füllt die Fläche auch nach Verschieben und Zoomen.
// Aufruf: messung/mit-libs.sh node messung/zweid.mjs http://127.0.0.1:7891 '#811' [dark|light]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const suche = process.argv[3] ?? "#3";
const schema = process.argv[4] ?? "dark";
const aus = new URL("./ergebnis/", import.meta.url).pathname;
mkdirSync(aus, { recursive: true });
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, colorScheme: schema });
const r = { fehler: [] };
page.on("console", (m) => m.type() === "error" && r.fehler.push(m.text()));
page.on("pageerror", (e) => r.fehler.push(String(e)));
await page.goto(url);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.keyboard.press("/");
await page.keyboard.type(suche);
await page.waitForTimeout(400);
await page.locator("header ul button").first().click();
await page.getByRole("button", { name: "2D" }).click();
await page.waitForSelector("svg g.cursor-pointer");
await page.waitForTimeout(800);
const zentrum = () => page.locator("main span", { hasText: "Knoten · Klick" }).innerText().then((t) => t.match(/um (#\d+)/)?.[1] ?? null);
const karten = page.locator("svg g.cursor-pointer");
r.zentrum_start = await zentrum();
await page.screenshot({ path: `${aus}2d-start-${schema}.png` });
// eine andere Karte (nicht das Zentrum) anklicken
const n = await karten.count();
let andere = null;
for (let k = 0; k < n; k++) {
  const t = await karten.nth(k).locator("title").textContent();
  if (!t.startsWith(`${r.zentrum_start} `)) {
    andere = karten.nth(k);
    r.andere = t.split(" ")[0];
    break;
  }
}
await andere.click();
await page.waitForTimeout(700);
r.klick_zentrum_bleibt = (await zentrum()) === r.zentrum_start;
r.knoepfe_sichtbar = await page.locator("g.fokus-knopf").count();
await page.screenshot({ path: `${aus}2d-klick-${schema}.png` });
await andere.locator("rect").nth(1).dblclick({ position: { x: 60, y: 25 } }).catch(async () => await andere.dblclick());
await page.waitForTimeout(1200);
r.doppelklick_zentriert = (await zentrum()) === r.andere;
await page.getByRole("button", { name: "Zurück" }).click();
await page.waitForTimeout(1200);
r.zurueck = (await zentrum()) === r.zentrum_start;
// Fokus-Knopf: Karte überfahren, Knopf klicken
const k2 = karten.nth(Math.min(1, n - 1));
await k2.hover();
await page.waitForTimeout(300);
const knopf = k2.locator("g.fokus-knopf");
if (await knopf.count()) {
  const z0 = await zentrum();
  await knopf.click();
  await page.waitForTimeout(1200);
  r.fokus_knopf_zentriert = (await zentrum()) !== z0;
  await page.mouse.move(700, 120);
  await page.keyboard.press("Backspace");
  await page.waitForTimeout(1200);
  r.ruecktaste_zurueck = (await zentrum()) === z0;
}
// Verschieben und Zoomen: Raster bleibt flächig
const svg = page.locator("main svg.cursor-grab");
const b = await svg.boundingBox();
await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
await page.mouse.down();
await page.mouse.move(b.x + b.width / 2 + 400, b.y + b.height / 2 + 150, { steps: 8 });
await page.mouse.up();
for (let k = 0; k < 6; k++) await page.mouse.wheel(0, 200);
await page.waitForTimeout(500);
await page.screenshot({ path: `${aus}2d-verschoben-${schema}.png` });
console.log(JSON.stringify(r, null, 1));
await browser.close();
