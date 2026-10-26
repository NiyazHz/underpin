// Setzt mehrere Bilder mit Beschriftung in eine Reihe (zum Vergleich von Varianten).
// Aufruf: node messung/reihe.mjs ziel.png "Name A=a.png" "Name B=b.png" …
import { chromium } from "playwright";
import { readFileSync } from "node:fs";

const [ziel, ...teile] = process.argv.slice(2);
const b64 = (p) => `data:image/png;base64,${readFileSync(p).toString("base64")}`;
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 2400, height: 600 } });
await page.setContent(`<!doctype html><body style="margin:0;background:#0b0e12;font:22px system-ui;color:#cfd6df">
<div style="display:flex;gap:14px;padding:16px">
${teile
  .map((t) => t.split(/=(.*)/s))
  .map(([name, p]) => `<figure style="margin:0;flex:1"><figcaption style="margin-bottom:8px">${name}</figcaption><img src="${b64(p)}" style="width:100%;border-radius:8px;display:block"></figure>`)
  .join("")}
</div></body>`);
await page.locator("div").first().screenshot({ path: ziel });
await browser.close();
