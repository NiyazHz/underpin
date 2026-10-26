// Prüft das Bewegungsverhalten der 3D-Ansicht: kurzer Einflug, danach Ruhe; ohne Einflug bei prefers-reduced-motion;
// Taste R dreht und hört wieder auf; Auswahl zeigt Beschriftungen; keine Konsolen- oder CSP-Fehler.
// Aufruf: messung/mit-libs.sh node messung/bewegung.mjs http://127.0.0.1:7891 '#811'
import { chromium } from "playwright";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const suche = process.argv[3] ?? "#3";
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const ergebnis = { fehler: [] };
const gleich = (a, b) => a.equals(b);

for (const bewegung of ["no-preference", "reduce"]) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, reducedMotion: bewegung, colorScheme: "dark" });
  page.on("console", (m) => m.type() === "error" && ergebnis.fehler.push(m.text()));
  page.on("pageerror", (e) => ergebnis.fehler.push(String(e)));
  const canvas = async () => page.locator("canvas").screenshot();
  await page.goto(url);
  await page.waitForSelector("canvas", { timeout: 60000 });
  await page.waitForTimeout(700);
  const frueh = await canvas();
  await page.waitForTimeout(4000);
  const spaet = await canvas();
  await page.waitForTimeout(2500);
  const nochSpaeter = await canvas();
  const r = { einflug: !gleich(frueh, spaet), ruhig_danach: gleich(spaet, nochSpaeter) };
  if (bewegung === "no-preference") {
    await page.keyboard.press("r");
    await page.waitForTimeout(1500);
    const d1 = await canvas();
    await page.waitForTimeout(1500);
    r.taste_r_dreht = !gleich(d1, await canvas());
    await page.keyboard.press("r");
    await page.waitForTimeout(1000);
    const s1 = await canvas();
    await page.waitForTimeout(2000);
    r.taste_r_stoppt = gleich(s1, await canvas());
    await page.keyboard.press("/");
    await page.keyboard.type(suche);
    await page.waitForTimeout(400);
    await page.locator("header ul button").first().click();
    await page.waitForTimeout(2500);
    r.beschriftungen_sichtbar = await page.evaluate(() => [...document.querySelectorAll(".marke")].filter((e) => getComputedStyle(e).visibility === "visible").length);
    // Fluss läuft (Bild ändert sich), Kamera bleibt aber stehen: Ziel der Steuerung prüfen wir über zwei Bilder ohne Kanten nicht; nur Hinweis
    const f1 = await canvas();
    await page.waitForTimeout(700);
    r.fluss_animiert = !gleich(f1, await canvas());
  } else {
    r.einflug = !gleich(frueh, spaet);
  }
  ergebnis[bewegung] = r;
  await page.close();
}
console.log(JSON.stringify(ergebnis, null, 1));
await browser.close();
