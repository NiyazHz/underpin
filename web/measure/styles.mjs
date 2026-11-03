// Node styles in 3D for comparison: per style overview, close-up, hover (without selection) and selection, as one grid image.
// Usage: measure/with-libs.sh node measure/styles.mjs http://127.0.0.1:7891 '#811' target.png [dark|light] [matte,satin,flat]
import { chromium } from "playwright";
import { mkdirSync, readFileSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const search = process.argv[3] ?? "#3";
const target = process.argv[4] ?? "styles.png";
const scheme = process.argv[5] ?? "dark";
const styles = (process.argv[6] ?? "matte,satin,flat").split(",");
const out = new URL("./results/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const errors = [];
const rows = [];
for (const style of styles) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: scheme });
  page.on("console", (m) => m.type() === "error" && errors.push(`${style}: ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`${style}: ${e}`));
  await page.goto(`${url}/?style=${style}`);
  await page.waitForSelector("canvas", { timeout: 60000 });
  await page.waitForTimeout(4500);
  const images = [];
  const shot = async (name, close = false) => {
    const p = `${out}style-${style}-${name}-${scheme}.png`;
    const el = page.locator("main > div").first();
    const b = await el.boundingBox();
    const clip = close ? { x: b.x + b.width / 2 - 260, y: b.y + b.height / 2 - 170, width: 520, height: 320 } : b;
    await page.screenshot({ path: p, clip });
    images.push([name, p]);
  };
  await shot("overview");
  // The search flies to the node; Escape clears the selection, the camera stays: then hover over the middle of the picture
  await page.keyboard.press("/");
  await page.keyboard.type(search);
  await page.waitForTimeout(400);
  await page.locator("header ul button").first().click();
  await page.waitForTimeout(2200);
  await page.mouse.move(5, 300);
  await page.keyboard.press("Escape");
  await page.waitForTimeout(800);
  await shot("close", true);
  const c = await page.locator("canvas").boundingBox();
  await page.mouse.move(c.x + c.width / 2 + 3, c.y + c.height / 2 + 2);
  await page.mouse.move(c.x + c.width / 2, c.y + c.height / 2);
  await page.waitForTimeout(800);
  await shot("hover");
  await page.mouse.click(c.x + c.width / 2, c.y + c.height / 2);
  await page.mouse.move(c.x + 5, c.y + 5);
  await page.waitForTimeout(1200);
  await shot("selection");
  rows.push([style, images]);
  await page.close();
}
const b64 = (p) => `data:image/png;base64,${readFileSync(p).toString("base64")}`;
const page = await browser.newPage({ viewport: { width: 2200, height: 400 } });
await page.setContent(`<!doctype html><body style="margin:0;background:#0b0e12;font:15px system-ui;color:#cfd6df">
<div style="display:grid;grid-template-columns:110px 1.2fr 0.95fr 1.2fr 1.2fr;gap:10px;padding:14px 16px;align-items:center">
<span></span>${["Overview", "Close-up", "Hover (no selection)", "Selection (rest dimmed)"].map((t) => `<span>${t}</span>`).join("")}
${rows
  .map(([style, b], k) => `<b style="font-size:18px">${"ABC"[k]} · ${style}</b>` + b.map(([, p]) => `<img src="${b64(p)}" style="width:100%;border-radius:6px;display:block">`).join(""))
  .join("")}
</div></body>`);
await page.locator("div").first().screenshot({ path: target });
console.log(JSON.stringify({ errors, target }, null, 1));
await browser.close();
