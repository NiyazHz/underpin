// Knotenstile in 3D zum Vergleich: je Stil Übersicht, Nahaufnahme, Hover (ohne Auswahl) und Auswahl, als ein Rasterbild.
// Aufruf: messung/mit-libs.sh node messung/stile.mjs http://127.0.0.1:7891 '#811' ziel.png [dark|light] [matt,satin,flach]
import { chromium } from "playwright";
import { mkdirSync, readFileSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const suche = process.argv[3] ?? "#3";
const ziel = process.argv[4] ?? "stile.png";
const schema = process.argv[5] ?? "dark";
const stile = (process.argv[6] ?? "matt,satin,flach").split(",");
const aus = new URL("./ergebnis/", import.meta.url).pathname;
mkdirSync(aus, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const fehler = [];
const reihen = [];
for (const stil of stile) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: schema });
  page.on("console", (m) => m.type() === "error" && fehler.push(`${stil}: ${m.text()}`));
  page.on("pageerror", (e) => fehler.push(`${stil}: ${e}`));
  await page.goto(`${url}/?stil=${stil}`);
  await page.waitForSelector("canvas", { timeout: 60000 });
  await page.waitForTimeout(4500);
  const bilder = [];
  const bild = async (name, nah = false) => {
    const p = `${aus}stil-${stil}-${name}-${schema}.png`;
    const el = page.locator("main > div").first();
    const b = await el.boundingBox();
    const clip = nah ? { x: b.x + b.width / 2 - 260, y: b.y + b.height / 2 - 170, width: 520, height: 320 } : b;
    await page.screenshot({ path: p, clip });
    bilder.push([name, p]);
  };
  await bild("übersicht");
  // Suche fliegt zum Knoten; Escape hebt die Auswahl auf, die Kamera bleibt: dann Hover über der Bildmitte
  await page.keyboard.press("/");
  await page.keyboard.type(suche);
  await page.waitForTimeout(400);
  await page.locator("header ul button").first().click();
  await page.waitForTimeout(2200);
  await page.mouse.move(5, 300);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(800);
  await bild("nah", true);
  const c = await page.locator("canvas").boundingBox();
  await page.mouse.move(c.x + c.width / 2 + 3, c.y + c.height / 2 + 2);
  await page.mouse.move(c.x + c.width / 2, c.y + c.height / 2);
  await page.waitForTimeout(800);
  await bild("hover");
  await page.mouse.click(c.x + c.width / 2, c.y + c.height / 2);
  await page.mouse.move(c.x + 5, c.y + 5);
  await page.waitForTimeout(1200);
  await bild("auswahl");
  reihen.push([stil, bilder]);
  await page.close();
}
const b64 = (p) => `data:image/png;base64,${readFileSync(p).toString("base64")}`;
const page = await browser.newPage({ viewport: { width: 2200, height: 400 } });
await page.setContent(`<!doctype html><body style="margin:0;background:#0b0e12;font:15px system-ui;color:#cfd6df">
<div style="display:grid;grid-template-columns:110px 1.2fr 0.95fr 1.2fr 1.2fr;gap:10px;padding:14px 16px;align-items:center">
<span></span>${["Übersicht", "Nahaufnahme", "Hover (ohne Auswahl)", "Auswahl (Rest abgedunkelt)"].map((t) => `<span>${t}</span>`).join("")}
${reihen
  .map(([stil, b], k) => `<b style="font-size:18px">${"ABC"[k]} · ${stil}</b>` + b.map(([, p]) => `<img src="${b64(p)}" style="width:100%;border-radius:6px;display:block">`).join(""))
  .join("")}
</div></body>`);
await page.locator("div").first().screenshot({ path: ziel });
console.log(JSON.stringify({ fehler, ziel }, null, 1));
await browser.close();
