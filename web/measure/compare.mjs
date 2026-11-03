// Before/after screenshots for the design: 3D overview, 3D with selection and hover, 2D with selection.
// Collects console and CSP errors. Without a real GPU Chromium renders with SwiftShader (CPU).
// Usage: measure/with-libs.sh node measure/compare.mjs http://127.0.0.1:7891 '#811' before [dark|light]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const search = process.argv[3] ?? "#3";
const prefix = process.argv[4] ?? "shot";
const scheme = process.argv[5] ?? "dark";
const out = new URL("./results/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, colorScheme: scheme });
const result = { errors: [], images: [] };
page.on("console", (m) => m.type() === "error" && result.errors.push(m.text()));
page.on("pageerror", (e) => result.errors.push(String(e)));
const shot = async (name) => {
  const p = `${out}${prefix}-${name}-${scheme}.png`;
  await page.screenshot({ path: p });
  result.images.push(p);
};
await page.goto(url);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.waitForTimeout(5000);
await shot("3d");
// Calm after the fly-in: two screenshots 2 s apart must be identical
const a = await page.screenshot();
await page.waitForTimeout(2000);
const b = await page.screenshot();
result.calm = a.equals(b);
await page.keyboard.press("/");
await page.keyboard.type(search);
await page.waitForTimeout(500);
await page.locator("header ul button").first().click();
await page.waitForTimeout(3000);
await shot("selection");
await page.getByRole("button", { name: "2D" }).click();
await page.waitForTimeout(2500);
await shot("2d");
console.log(JSON.stringify(result, null, 1));
await browser.close();
