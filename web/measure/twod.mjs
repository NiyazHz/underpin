// Checks the 2D navigation: a click only selects (the center stays), double click and focus button re-center,
// Back (button, Backspace) goes back in the history; the grid fills the area also after panning and zooming.
// Usage: measure/with-libs.sh node measure/twod.mjs http://127.0.0.1:7891 '#811' [dark|light]
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const search = process.argv[3] ?? "#3";
const scheme = process.argv[4] ?? "dark";
const out = new URL("./results/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1440, height: 860 }, colorScheme: scheme });
const r = { errors: [] };
page.on("console", (m) => m.type() === "error" && r.errors.push(m.text()));
page.on("pageerror", (e) => r.errors.push(String(e)));
await page.goto(url);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.keyboard.press("/");
await page.keyboard.type(search);
await page.waitForTimeout(400);
await page.locator("header ul button").first().click();
await page.getByRole("button", { name: "2D" }).click();
await page.waitForSelector("svg g.cursor-pointer");
await page.waitForTimeout(800);
const center = () => page.locator("main span", { hasText: "nodes · click" }).innerText().then((t) => t.match(/around (#\d+)/)?.[1] ?? null);
const cards = page.locator("svg g.cursor-pointer");
r.center_start = await center();
await page.screenshot({ path: `${out}2d-start-${scheme}.png` });
// click another card (not the center)
const n = await cards.count();
let other = null;
for (let k = 0; k < n; k++) {
  const t = await cards.nth(k).locator("title").textContent();
  if (!t.startsWith(`${r.center_start} `)) {
    other = cards.nth(k);
    r.other = t.split(" ")[0];
    break;
  }
}
await other.click();
await page.waitForTimeout(700);
r.click_keeps_center = (await center()) === r.center_start;
r.buttons_visible = await page.locator("g.focus-btn").count();
await page.screenshot({ path: `${out}2d-click-${scheme}.png` });
await other.locator("rect").nth(1).dblclick({ position: { x: 60, y: 25 } }).catch(async () => await other.dblclick());
await page.waitForTimeout(1200);
r.double_click_centers = (await center()) === r.other;
await page.getByRole("button", { name: "Back" }).click();
await page.waitForTimeout(1200);
r.back = (await center()) === r.center_start;
// Focus button: hover a card, click the button
const k2 = cards.nth(Math.min(1, n - 1));
await k2.hover();
await page.waitForTimeout(300);
const button = k2.locator("g.focus-btn");
if (await button.count()) {
  const z0 = await center();
  await button.click();
  await page.waitForTimeout(1200);
  r.focus_button_centers = (await center()) !== z0;
  await page.mouse.move(700, 120);
  await page.keyboard.press("Backspace");
  await page.waitForTimeout(1200);
  r.backspace_goes_back = (await center()) === z0;
}
// Pan and zoom: the grid stays full-area
const svg = page.locator("main svg.cursor-grab");
const b = await svg.boundingBox();
await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
await page.mouse.down();
await page.mouse.move(b.x + b.width / 2 + 400, b.y + b.height / 2 + 150, { steps: 8 });
await page.mouse.up();
for (let k = 0; k < 6; k++) await page.mouse.wheel(0, 200);
await page.waitForTimeout(500);
await page.screenshot({ path: `${out}2d-panned-${scheme}.png` });
console.log(JSON.stringify(r, null, 1));
await browser.close();
