// v0.2a pilot: loads the UI headless, measures fps while rotating (?fps=1&rotate=1), load time,
// collects console errors and CSP violations and saves a screenshot.
// Usage: node measure/fps.mjs http://127.0.0.1:7891 [seconds=10] [extra URL parameters]
// Without a real GPU Chromium renders with SwiftShader (CPU): the fps are then only a lower bound.
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const seconds = Number(process.argv[3] ?? 10);
const extra = process.argv[4] ?? "";
const out = new URL("./results/", import.meta.url).pathname;
mkdirSync(out, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
const errors = [];
page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
page.on("pageerror", (e) => errors.push(String(e)));

const t0 = Date.now();
await page.goto(`${url}/?fps=1&rotate=1${extra}`);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.waitForFunction(() => (window.__underpinFps ?? []).length >= 1, null, { timeout: 60000 });
const loaded = (Date.now() - t0) / 1000;
await page.waitForTimeout(seconds * 1000);
const fps = await page.evaluate(() => window.__underpinFps);
const renderer = await page.evaluate(() => {
  const gl = document.createElement("canvas").getContext("webgl2");
  const ext = gl?.getExtension("WEBGL_debug_renderer_info");
  return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "unknown";
});
await page.screenshot({ path: `${out}3d.png` });
const header = await page.evaluate(() => document.querySelector("header")?.innerText ?? "");

const values = fps.slice(2).sort((a, b) => a - b);
const median = values.length ? values[Math.floor(values.length / 2)] : NaN;
console.log(JSON.stringify({ url, renderer, loaded_s: loaded, fps_median: median, fps_values: fps.map((x) => Math.round(x)), header: header.replace(/\s+/g, " ").slice(0, 200), errors }, null, 1));
await browser.close();
