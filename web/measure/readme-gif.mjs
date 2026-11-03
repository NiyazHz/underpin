// Frames for the README GIF: 3D overview, timeline replay with a retraction cascade, then the 2D view of the top claim.
// Usage: measure/with-libs.sh node measure/readme-gif.mjs <url> <search> <out dir> [dark|light]
// Ledger and full commands: measure/gif-ledger.sh. Options via env: ZOOM, PAN (3D), DEPTH, ZOOM2 (2D).
// Writes frame-NNN.png and frames.json ([file, ms]); assemble them with measure/make-gif.py.
import { chromium } from "playwright";
import { mkdirSync, writeFileSync } from "node:fs";

const [url, search, out, scheme = "dark"] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1200, height: 680 }, colorScheme: scheme });
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
page.on("pageerror", (e) => errors.push(String(e)));
await page.goto(url);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.waitForTimeout(4000); // fly-in is over
// A small ledger fills only the middle of the overview: zoom in a little, then take the pointer off the graph
await page.mouse.move(600, 330);
for (let i = 0; i < Number(process.env.ZOOM ?? 4); i++) await page.mouse.wheel(0, -200), await page.waitForTimeout(150);
// Pan up (right drag) so that the evidence at the bottom stays in the picture
const pan = Number(process.env.PAN ?? 0);
if (pan) {
  await page.mouse.down({ button: "right" });
  for (let i = 1; i <= 8; i++) await page.mouse.move(600, 330 - (pan * i) / 8);
  await page.mouse.up({ button: "right" });
}
await page.waitForTimeout(3000); // let the damping settle
await page.mouse.move(1195, 300);

const frames = [];
let last = Date.now();
const shoot = async () => {
  const file = `frame-${String(frames.length).padStart(3, "0")}.png`;
  await page.screenshot({ path: `${out}/${file}` });
  const now = Date.now();
  if (frames.length) frames[frames.length - 1][1] = now - last;
  frames.push([file, 0]);
  last = now;
};
const record = async (ms) => {
  const end = Date.now() + ms;
  while (Date.now() < end) await shoot();
};

await record(600);
await page.getByRole("button", { name: "Timeline" }).click();
// Playback runs at 5 steps per second; record until the last step and hold it
for (let i = 0; i < 400; i++) {
  await shoot();
  if (await page.getByText(/Step (\d+)\/\1 /).count()) break;
}
await record(1400);
await page.keyboard.press("/");
await page.keyboard.type(search);
await page.waitForTimeout(300);
await page.locator("header ul button").first().click();
await record(1000);
await page.getByRole("button", { name: "2D" }).click();
await page.waitForSelector("svg g.cursor-pointer");
if (process.env.DEPTH) await page.getByRole("button", { name: process.env.DEPTH, exact: true }).click();
// 2D: zoom in a little around the selection (the wheel zooms around the pointer)
await page.waitForTimeout(600);
await page.mouse.move(400, 330);
for (let i = 0; i < Number(process.env.ZOOM2 ?? 0); i++) await page.mouse.wheel(0, -100), await page.waitForTimeout(100);
await page.mouse.move(1195, 300);
await record(1500);
frames[frames.length - 1][1] = 2500; // hold the end
writeFileSync(`${out}/frames.json`, JSON.stringify(frames));
console.log(JSON.stringify({ frames: frames.length, ms: frames.reduce((a, f) => a + f[1], 0), errors }));
await browser.close();
if (errors.length) process.exit(1);
