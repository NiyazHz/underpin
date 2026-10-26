// Vorversuch v0.2a: lädt die Oberfläche headless, misst fps beim Drehen (?fps=1&drehen=1), Ladezeit,
// sammelt Konsolenfehler und CSP-Verstöße und speichert Bildschirmfotos.
// Aufruf: node messung/messen.mjs http://127.0.0.1:7891 [sekunden=10]
// Ohne echte GPU rendert Chromium mit SwiftShader (CPU): die fps sind dann nur eine Untergrenze.
import { chromium } from "playwright";
import { mkdirSync } from "node:fs";

const url = process.argv[2] ?? "http://127.0.0.1:7878";
const sekunden = Number(process.argv[3] ?? 10);
const extra = process.argv[4] ?? "";
const aus = new URL("./ergebnis/", import.meta.url).pathname;
mkdirSync(aus, { recursive: true });

const browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width: 1600, height: 900 } });
const fehler = [];
page.on("console", (m) => m.type() === "error" && fehler.push(m.text()));
page.on("pageerror", (e) => fehler.push(String(e)));

const t0 = Date.now();
await page.goto(`${url}/?fps=1&drehen=1${extra}`);
await page.waitForSelector("canvas", { timeout: 60000 });
await page.waitForFunction(() => (window.__quipuFps ?? []).length >= 1, null, { timeout: 60000 });
const geladen = (Date.now() - t0) / 1000;
await page.waitForTimeout(sekunden * 1000);
const fps = await page.evaluate(() => window.__quipuFps);
const renderer = await page.evaluate(() => {
  const gl = document.createElement("canvas").getContext("webgl2");
  const ext = gl?.getExtension("WEBGL_debug_renderer_info");
  return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : "unbekannt";
});
await page.screenshot({ path: `${aus}3d.png` });
const knoten = await page.evaluate(() => document.querySelector("header")?.innerText ?? "");

const werte = fps.slice(2).sort((a, b) => a - b);
const median = werte.length ? werte[Math.floor(werte.length / 2)] : NaN;
console.log(JSON.stringify({ url, renderer, geladen_s: geladen, fps_median: median, fps_werte: fps.map((x) => Math.round(x)), kopf: knoten.replace(/\s+/g, " ").slice(0, 200), fehler }, null, 1));
await browser.close();
