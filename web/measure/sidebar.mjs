// Sidebar screenshots: select nodes by search (#n) and take a picture of each; fails on console errors.
// Usage: measure/with-libs.sh node measure/sidebar.mjs <url> <#n,#m,...> <out prefix> [dark|light]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";
import { dirname } from "node:path";

const [url, searches, prefix, scheme = "dark"] = process.argv.slice(2);
mkdirSync(dirname(prefix), { recursive: true });
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, colorScheme: scheme });
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(url);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.waitForTimeout(3000);
const summaries = [];
for (const s of searches.split(",")) {
  await page.keyboard.press("Escape");
  await page.keyboard.press("/");
  await page.keyboard.type(s);
  await page.waitForTimeout(300);
  await page.locator("header ul button").first().click();
  await page.waitForTimeout(1800);
  const summary = page.getByTestId("summary");
  if (await summary.count()) summaries.push([s, await summary.innerText()]);
  await page.mouse.move(5, 300);
  await page.screenshot({ path: `${prefix}-${s.replace("#", "n")}.png` });
}
console.log(JSON.stringify({ summaries, errors }, null, 1));
await browser.close();
if (errors.length) process.exit(1);
