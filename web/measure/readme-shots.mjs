// Screenshots for the README: 3D overview of one ledger and 2D view with sidebar of another, plus errors.
// Usage: measure/with-libs.sh node measure/readme-shots.mjs <url 3d> <url 2d> <search for 2d> <out dir> [dark|light]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const [url3d, url2d, search, out, scheme = "dark"] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const errors = [];
const open = async (url) => {
  const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, deviceScaleFactor: 1.5, colorScheme: scheme });
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.goto(url);
  await page.waitForSelector("canvas", { timeout: 60000 });
  return page;
};
let page = await open(url3d);
await page.waitForTimeout(5000);
await page.screenshot({ path: `${out}/3d-${scheme}.png` });
await page.close();
page = await open(url2d);
await page.waitForTimeout(2000);
await page.keyboard.press("/");
await page.keyboard.type(search);
await page.waitForTimeout(400);
await page.locator("header ul button").first().click();
await page.getByRole("button", { name: "2D" }).click();
await page.waitForSelector("svg g.cursor-pointer");
await page.waitForTimeout(1500);
await page.mouse.move(5, 845);
await page.waitForTimeout(500);
await page.screenshot({ path: `${out}/2d-${scheme}.png` });
console.log(JSON.stringify({ errors }, null, 1));
await browser.close();
