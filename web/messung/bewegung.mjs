// Prüft das Bewegungsverhalten der 3D-Ansicht: kurzer Einflug, danach Ruhe; ohne Einflug bei prefers-reduced-motion;
// Taste R dreht und hört wieder auf; Hover hebt hervor, ohne abzudunkeln, flackert nicht beim Wackeln am Rand und
// verschwindet nach dem Verlassen; Auswahl zeigt Beschriftungen; keine Konsolen- oder CSP-Fehler.
// Aufruf: messung/mit-libs.sh node messung/bewegung.mjs http://127.0.0.1:7891 '#811'
import { chromium } from "playwright";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const suche = process.argv[3] ?? "#3";
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const ergebnis = { fehler: [] };
const gleich = (a, b) => a.equals(b);
// mittlere Helligkeit eines Bildschirmfotos (im Browser dekodiert)
const helligkeit = (page, png) =>
  page.evaluate(async (b64) => {
    const img = new Image();
    img.src = "data:image/png;base64," + b64;
    await img.decode();
    const c = new OffscreenCanvas(img.width, img.height);
    const x = c.getContext("2d");
    x.drawImage(img, 0, 0);
    const d = x.getImageData(0, 0, img.width, img.height).data;
    let s = 0;
    for (let k = 0; k < d.length; k += 4) s += d[k] + d[k + 1] + d[k + 2];
    return s / (d.length / 4) / 3;
  }, png.toString("base64"));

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
    r.beschriftungen_sichtbar = await page.evaluate(() => [...document.querySelectorAll(".marke")].filter((e) => getComputedStyle(e).opacity === "1").length);
    // Hover ohne Auswahl: Knoten liegt nach dem Flug in der Bildmitte
    await page.mouse.move(5, 400);
    await page.keyboard.press("Escape");
    await page.waitForTimeout(1500);
    const ruhe = await canvas();
    const c = await page.locator("canvas").boundingBox();
    const mx = c.x + c.width / 2;
    const my = c.y + c.height / 2;
    await page.mouse.move(mx, my);
    await page.waitForTimeout(800);
    const hov = await canvas();
    r.hover_erkannt = (await page.evaluate(() => window.__quipuHover?.i ?? null)) !== null;
    r.hover_helligkeit_ruhe_zu_hover = [await helligkeit(page, ruhe), await helligkeit(page, hov)].map((x) => +x.toFixed(2));
    r.hover_dunkelt_nicht_ab = r.hover_helligkeit_ruhe_zu_hover[1] >= r.hover_helligkeit_ruhe_zu_hover[0] - 0.5;
    // Wackeln über den Rand des Knotens: 40 kleine Schritte in 2 s
    const w0 = await page.evaluate(() => window.__quipuHover?.wechsel ?? 0);
    for (let k = 0; k < 40; k++) {
      await page.mouse.move(mx + 14 * Math.sin(k * 1.3), my + 10 * Math.cos(k * 0.9));
      await page.waitForTimeout(50);
    }
    await page.mouse.move(mx, my);
    await page.waitForTimeout(600);
    r.hover_wechsel_beim_wackeln = (await page.evaluate(() => window.__quipuHover?.wechsel ?? 0)) - w0;
    await page.mouse.move(5, 400);
    await page.waitForTimeout(1200);
    r.hover_verschwindet = gleich(ruhe, await canvas());
    await page.keyboard.press("/");
    await page.keyboard.type(suche);
    await page.waitForTimeout(400);
    await page.locator("header ul button").first().click();
    await page.waitForTimeout(2500);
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
