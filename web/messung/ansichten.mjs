// Bildschirmfotos aller Ansichten (3D, Auswahl mit Seitenleiste, 2D, Zeitleiste, schmal) und Escaping-Prüfung:
// Ein Text mit HTML/Skript muss als Text erscheinen, kein Dialog darf aufgehen, keine Konsolen-/CSP-Fehler.
// Aufruf: messung/mit-libs.sh node messung/ansichten.mjs http://127.0.0.1:7891 [suchtext] [praefix]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const suche = process.argv[3] ?? "#3";
const praefix = process.argv[4] ?? "";
const aus = new URL("./ergebnis/", import.meta.url).pathname;
mkdirSync(aus, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader"] });
const ergebnis = { fehler: [], dialoge: 0, bilder: [] };
for (const schema of ["light", "dark"]) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, colorScheme: schema });
  page.on("console", (m) => m.type() === "error" && ergebnis.fehler.push(m.text()));
  page.on("pageerror", (e) => ergebnis.fehler.push(String(e)));
  page.on("dialog", async (d) => (ergebnis.dialoge++, await d.dismiss()));
  const bild = async (name) => {
    const p = `${aus}${praefix}${name}-${schema}.png`;
    await page.screenshot({ path: p });
    ergebnis.bilder.push(p);
  };
  await page.goto(url);
  await page.waitForSelector("canvas", { timeout: 60000 });
  await page.waitForTimeout(3000);
  await bild("3d");
  await page.keyboard.press("/");
  await page.keyboard.type(suche);
  await page.waitForTimeout(500);
  await page.locator("header ul button").first().click();
  await page.waitForTimeout(2500);
  await bild("auswahl");
  if (schema === "light") {
    const seite = await page.locator("aside").innerText();
    ergebnis.seitenleiste = seite.slice(0, 400);
    ergebnis.skript_im_dom = await page.evaluate(() => document.querySelectorAll("aside script, aside img").length);
  }
  await page.getByRole("button", { name: "2D" }).click();
  await page.waitForTimeout(2000);
  await bild("2d");
  await page.getByRole("button", { name: "3D" }).click();
  await page.getByRole("button", { name: "Zeitleiste" }).click();
  await page.waitForTimeout(4000);
  await bild("zeitleiste");
  if (schema === "light") {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForTimeout(1500);
    await bild("schmal");
  }
  await page.close();
}
console.log(JSON.stringify(ergebnis, null, 1));
await browser.close();
