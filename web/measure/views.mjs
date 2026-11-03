// Screenshots of all views (3D, selection with sidebar, 2D, timeline, narrow) and an escaping check:
// a text with HTML/script must appear as text, no dialog may open, no console/CSP errors.
// Usage: measure/with-libs.sh node measure/views.mjs http://127.0.0.1:7891 [search text] [prefix]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const search = process.argv[3] ?? "#3";
const prefix = process.argv[4] ?? "";
const out = new URL("./results/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader"] });
const result = { errors: [], dialogs: 0, images: [] };
for (const scheme of ["light", "dark"]) {
  const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, colorScheme: scheme });
  page.on("console", (m) => m.type() === "error" && result.errors.push(m.text()));
  page.on("pageerror", (e) => result.errors.push(String(e)));
  page.on("dialog", async (d) => (result.dialogs++, await d.dismiss()));
  const shot = async (name) => {
    const p = `${out}${prefix}${name}-${scheme}.png`;
    await page.screenshot({ path: p });
    result.images.push(p);
  };
  await page.goto(url);
  await page.waitForSelector("canvas", { timeout: 60000 });
  await page.waitForTimeout(3000);
  await shot("3d");
  await page.keyboard.press("/");
  await page.keyboard.type(search);
  await page.waitForTimeout(500);
  await page.locator("header ul button").first().click();
  await page.waitForTimeout(2500);
  await shot("selection");
  if (scheme === "light") {
    const side = await page.locator("aside").innerText();
    result.sidebar = side.slice(0, 400);
    result.script_in_dom = await page.evaluate(() => document.querySelectorAll("aside script, aside img").length);
  }
  await page.getByRole("button", { name: "2D" }).click();
  await page.waitForTimeout(2000);
  await shot("2d");
  await page.getByRole("button", { name: "3D" }).click();
  await page.getByRole("button", { name: "Timeline" }).click();
  await page.waitForTimeout(4000);
  await shot("timeline");
  if (scheme === "light") {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.waitForTimeout(1500);
    await shot("narrow");
  }
  await page.close();
}
console.log(JSON.stringify(result, null, 1));
await browser.close();
